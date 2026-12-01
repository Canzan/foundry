//! Work graph — milestones, parent issues and dependency links
//! (work-visualization; design `docs/feature/work-visualization/design/architecture-design.md`
//! §3–§4; migration `0036_work_visualization.sql`).
//!
//! Write paths run in one transaction and take the rules that the schema cannot
//! express: parent depth ≤ [`MAX_PARENT_DEPTH`], parent and dependency cycles,
//! and same-workspace dependencies. Same-project parents and milestones are
//! enforced by the composite foreign keys.
//!
//! Concurrency: parent writes lock the project row `FOR UPDATE`; dependency
//! writes take a transaction advisory lock keyed on the workspace. Both
//! serialize the graph walk and the insert, so a concurrent write cannot
//! create a cycle the walk missed.

use crate::Store;

/// Maximum parent depth, counting the root as level 1 (design §4).
pub const MAX_PARENT_DEPTH: i64 = 3;

/// Walk bound for the recursive CTEs. Real chains are at most
/// [`MAX_PARENT_DEPTH`] deep; the bound is a guard against corrupt data, never
/// a limit a valid graph reaches.
pub(crate) const WALK_GUARD: i32 = 64;

/// Visibility prefix for the workspace graph reads. Binds `$1` = workspace and
/// `$2` = viewer. A project is visible when it is live, in the workspace, and
/// its team lists the viewer as a member — the same rule as the project list.
const VISIBLE_PROJECTS: &str = "WITH visible AS (
    SELECT p.id
      FROM live_projects p
      JOIN team_memberships tm ON tm.team_id = p.team_id AND tm.user_id = $2
     WHERE p.workspace_id = $1)";

#[derive(Debug, thiserror::Error)]
pub enum WorkGraphError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    /// The project, issue or milestone is absent, deleted, or in another project.
    #[error("not found")]
    NotFound,
    /// An issue cannot be its own parent or its own dependency.
    #[error("an issue cannot link to itself")]
    SelfLink,
    /// The new parent would put the issue or its subtree below level 3.
    #[error("parent depth would exceed {MAX_PARENT_DEPTH} levels")]
    DepthExceeded,
    /// The parent or dependency would close a cycle.
    #[error("the link would create a cycle")]
    Cycle,
    /// A dependency joins issues from two workspaces.
    #[error("dependencies must stay inside one workspace")]
    CrossWorkspace,
    /// A milestone with this name already exists in the project.
    #[error("a milestone with this name already exists in the project")]
    NameTaken,
}

#[derive(Debug, Clone)]
pub struct MilestoneRow {
    pub id: uuid::Uuid,
    pub project_id: uuid::Uuid,
    pub name: String,
    pub position: i32,
}

/// One issue as the visualization needs it. Lane `state` is the lane slug;
/// progress rules live in the read model, not here.
#[derive(Debug, Clone)]
pub struct GraphIssue {
    pub id: uuid::Uuid,
    pub project_id: uuid::Uuid,
    pub number: i32,
    pub title: String,
    pub state: String,
    pub milestone_id: Option<uuid::Uuid>,
    pub parent_issue_id: Option<uuid::Uuid>,
}

#[derive(Debug, Clone)]
pub struct GraphProject {
    pub id: uuid::Uuid,
    pub name: String,
    pub key_prefix: String,
    /// The parent project, when the viewer can see it. `None` makes this project a root.
    pub parent_id: Option<uuid::Uuid>,
}

/// The raw workspace graph. Progress roll-up is computed by the read model from
/// these facts, so the store returns facts and never a second authority.
#[derive(Debug, Clone, Default)]
pub struct WorkGraph {
    pub projects: Vec<GraphProject>,
    pub milestones: Vec<MilestoneRow>,
    pub issues: Vec<GraphIssue>,
    /// `(blocker_id, blocked_id)` pairs; either side may sit in any project of the workspace.
    pub dependencies: Vec<(uuid::Uuid, uuid::Uuid)>,
}

/// Row shape of the workspace issue read: id, project, number, title, state,
/// milestone, parent.
type IssueGraphRow = (
    uuid::Uuid,
    uuid::Uuid,
    i32,
    String,
    String,
    Option<uuid::Uuid>,
    Option<uuid::Uuid>,
);

fn is_unique_violation(err: &sqlx::Error) -> bool {
    matches!(err, sqlx::Error::Database(db) if db.code().as_deref() == Some("23505"))
}

fn is_fk_violation(err: &sqlx::Error) -> bool {
    matches!(err, sqlx::Error::Database(db) if db.code().as_deref() == Some("23503"))
}

impl Store {
    /// Create a milestone at the end of the project's order.
    pub async fn create_milestone(
        &self,
        project_id: uuid::Uuid,
        name: &str,
    ) -> Result<MilestoneRow, WorkGraphError> {
        let mut tx = self.pool().begin().await?;
        let workspace_id: Option<(uuid::Uuid,)> =
            sqlx::query_as("SELECT workspace_id FROM live_projects WHERE id = $1 FOR KEY SHARE")
                .bind(project_id)
                .fetch_optional(&mut *tx)
                .await?;
        let Some((workspace_id,)) = workspace_id else {
            return Err(WorkGraphError::NotFound);
        };
        let (position,): (i32,) = sqlx::query_as(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM milestones WHERE project_id = $1",
        )
        .bind(project_id)
        .fetch_one(&mut *tx)
        .await?;
        let id = uuid::Uuid::now_v7();
        let inserted = sqlx::query(
            "INSERT INTO milestones (id, project_id, workspace_id, name, position)
                  VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(id)
        .bind(project_id)
        .bind(workspace_id)
        .bind(name)
        .bind(position)
        .execute(&mut *tx)
        .await;
        match inserted {
            Ok(_) => {}
            Err(err) if is_unique_violation(&err) => return Err(WorkGraphError::NameTaken),
            Err(err) => return Err(err.into()),
        }
        tx.commit().await?;
        Ok(MilestoneRow {
            id,
            project_id,
            name: name.to_owned(),
            position,
        })
    }

    /// Set or clear an issue's milestone. The composite FK refuses a milestone
    /// from another project, which surfaces as [`WorkGraphError::NotFound`].
    pub async fn set_issue_milestone(
        &self,
        project_id: uuid::Uuid,
        issue_id: uuid::Uuid,
        milestone_id: Option<uuid::Uuid>,
    ) -> Result<(), WorkGraphError> {
        let mut tx = self.pool().begin().await?;
        if !crate::project_lifecycle::lock_live_project(&mut tx, project_id).await? {
            return Err(WorkGraphError::NotFound);
        }
        lock_project(&mut tx, project_id).await?;
        let updated = sqlx::query(
            "UPDATE issues SET milestone_id = $3
              WHERE id = $2 AND project_id = $1",
        )
        .bind(project_id)
        .bind(issue_id)
        .bind(milestone_id)
        .execute(&mut *tx)
        .await;
        match updated {
            Ok(done) if done.rows_affected() == 1 => {}
            Ok(_) => return Err(WorkGraphError::NotFound),
            Err(err) if is_fk_violation(&err) => return Err(WorkGraphError::NotFound),
            Err(err) => return Err(err.into()),
        }
        tx.commit().await?;
        Ok(())
    }

    /// Set or clear an issue's parent. Refuses self-parenting, a parent that is
    /// already a descendant (cycle), and any shape that puts a level below
    /// [`MAX_PARENT_DEPTH`].
    pub async fn set_issue_parent(
        &self,
        project_id: uuid::Uuid,
        issue_id: uuid::Uuid,
        parent_id: Option<uuid::Uuid>,
    ) -> Result<(), WorkGraphError> {
        let Some(parent_id) = parent_id else {
            return self.clear_issue_parent(project_id, issue_id).await;
        };
        if parent_id == issue_id {
            return Err(WorkGraphError::SelfLink);
        }
        let mut tx = self.pool().begin().await?;
        if !crate::project_lifecycle::lock_live_project(&mut tx, project_id).await? {
            return Err(WorkGraphError::NotFound);
        }
        lock_project(&mut tx, project_id).await?;

        require_issue(&mut tx, project_id, issue_id).await?;
        require_issue(&mut tx, project_id, parent_id).await?;

        // Ancestors of the new parent, parent first, up to the root. The child
        // must not appear among them, or the link closes a cycle.
        let ancestors: Vec<(uuid::Uuid,)> = sqlx::query_as(
            "WITH RECURSIVE up(id, parent_issue_id, n) AS (
                 SELECT id, parent_issue_id, 1 FROM issues WHERE project_id = $1 AND id = $2
                 UNION ALL
                 SELECT i.id, i.parent_issue_id, up.n + 1
                   FROM issues i JOIN up ON i.id = up.parent_issue_id
                  WHERE i.project_id = $1 AND up.n < $3
             )
             SELECT id FROM up",
        )
        .bind(project_id)
        .bind(parent_id)
        .bind(WALK_GUARD)
        .fetch_all(&mut *tx)
        .await?;
        if ancestors.iter().any(|(id,)| *id == issue_id) {
            return Err(WorkGraphError::Cycle);
        }
        // `ancestors` holds the chain from the parent to the root, so its length
        // is the parent's level. The child sits one level below it.
        let parent_level = ancestors.len() as i64;

        // Height of the child's subtree: the deepest descendant below the child,
        // counted in levels. Moving the child moves the whole subtree with it.
        let (subtree_height,): (i32,) = sqlx::query_as(
            "WITH RECURSIVE down(id, n) AS (
                 SELECT id, 0 FROM issues WHERE project_id = $1 AND id = $2
                 UNION ALL
                 SELECT i.id, down.n + 1
                   FROM issues i JOIN down ON i.parent_issue_id = down.id
                  WHERE i.project_id = $1 AND down.n < $3
             )
             SELECT COALESCE(MAX(n), 0) FROM down",
        )
        .bind(project_id)
        .bind(issue_id)
        .bind(WALK_GUARD)
        .fetch_one(&mut *tx)
        .await?;

        let deepest_level = parent_level + 1 + i64::from(subtree_height);
        if deepest_level > MAX_PARENT_DEPTH {
            return Err(WorkGraphError::DepthExceeded);
        }

        sqlx::query("UPDATE issues SET parent_issue_id = $3 WHERE project_id = $1 AND id = $2")
            .bind(project_id)
            .bind(issue_id)
            .bind(parent_id)
            .execute(&mut *tx)
            .await
            .map_err(map_fk_to_not_found)?;
        tx.commit().await?;
        Ok(())
    }

    async fn clear_issue_parent(
        &self,
        project_id: uuid::Uuid,
        issue_id: uuid::Uuid,
    ) -> Result<(), WorkGraphError> {
        let mut tx = self.pool().begin().await?;
        if !crate::project_lifecycle::lock_live_project(&mut tx, project_id).await? {
            return Err(WorkGraphError::NotFound);
        }
        lock_project(&mut tx, project_id).await?;
        require_issue(&mut tx, project_id, issue_id).await?;
        sqlx::query("UPDATE issues SET parent_issue_id = NULL WHERE project_id = $1 AND id = $2")
            .bind(project_id)
            .bind(issue_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Add `blocker -> blocked`. Both issues must be in one workspace; they may
    /// be in different projects. Refuses a link that closes a cycle. Returns
    /// `Ok(false)` when the link already exists.
    pub async fn add_issue_dependency(
        &self,
        blocker_id: uuid::Uuid,
        blocked_id: uuid::Uuid,
    ) -> Result<bool, WorkGraphError> {
        if blocker_id == blocked_id {
            return Err(WorkGraphError::SelfLink);
        }
        let mut tx = self.pool().begin().await?;

        let rows: Vec<(uuid::Uuid, uuid::Uuid)> =
            sqlx::query_as("SELECT id, workspace_id FROM issues WHERE id = ANY($1)")
                .bind(vec![blocker_id, blocked_id])
                .fetch_all(&mut *tx)
                .await?;
        let workspace_of = |id: uuid::Uuid| rows.iter().find(|(i, _)| *i == id).map(|(_, w)| *w);
        let (Some(blocker_ws), Some(blocked_ws)) =
            (workspace_of(blocker_id), workspace_of(blocked_id))
        else {
            return Err(WorkGraphError::NotFound);
        };
        if blocker_ws != blocked_ws {
            return Err(WorkGraphError::CrossWorkspace);
        }

        // Serialize dependency writes for this workspace so the reachability
        // check and the insert see the same graph.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text, 0))")
            .bind(blocker_ws)
            .execute(&mut *tx)
            .await?;

        // A cycle exists when `blocker` is already reachable from `blocked`
        // following blocker -> blocked edges.
        let (closes_cycle,): (bool,) = sqlx::query_as(
            "WITH RECURSIVE reach(id) AS (
                 SELECT blocked_id FROM issue_dependencies WHERE blocker_id = $1
                 UNION
                 SELECT d.blocked_id FROM issue_dependencies d JOIN reach ON d.blocker_id = reach.id
             )
             SELECT EXISTS (SELECT 1 FROM reach WHERE id = $2)",
        )
        .bind(blocked_id)
        .bind(blocker_id)
        .fetch_one(&mut *tx)
        .await?;
        if closes_cycle {
            return Err(WorkGraphError::Cycle);
        }

        let inserted = sqlx::query(
            "INSERT INTO issue_dependencies (blocker_id, blocked_id)
                  VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(blocker_id)
        .bind(blocked_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(inserted.rows_affected() == 1)
    }

    /// Remove `blocker -> blocked`. Returns `Ok(false)` when no such link exists.
    pub async fn remove_issue_dependency(
        &self,
        blocker_id: uuid::Uuid,
        blocked_id: uuid::Uuid,
    ) -> Result<bool, WorkGraphError> {
        let done =
            sqlx::query("DELETE FROM issue_dependencies WHERE blocker_id = $1 AND blocked_id = $2")
                .bind(blocker_id)
                .bind(blocked_id)
                .execute(self.pool())
                .await?;
        Ok(done.rows_affected() == 1)
    }

    /// The workspace graph as `viewer_id` may see it, for the visualization
    /// read model. "Visible" follows the project list rule: a live project in
    /// the workspace whose team the viewer belongs to. Milestones and issues are
    /// returned only for visible projects. A dependency is returned only when
    /// both ends are visible, so no hidden title or id leaks through a link.
    pub async fn work_graph(
        &self,
        workspace_id: uuid::Uuid,
        viewer_id: uuid::Uuid,
    ) -> Result<WorkGraph, WorkGraphError> {
        let projects: Vec<(uuid::Uuid, String, String, Option<uuid::Uuid>)> =
            sqlx::query_as(&format!(
                "{VISIBLE_PROJECTS}
             SELECT p.id, p.name, p.key_prefix, p.parent_project_id
               FROM live_projects p JOIN visible v ON v.id = p.id
              ORDER BY p.name, p.id"
            ))
            .bind(workspace_id)
            .bind(viewer_id)
            .fetch_all(self.pool())
            .await?;

        let milestones: Vec<(uuid::Uuid, uuid::Uuid, String, i32)> = sqlx::query_as(&format!(
            "{VISIBLE_PROJECTS}
             SELECT m.id, m.project_id, m.name, m.position
               FROM milestones m JOIN visible v ON v.id = m.project_id
              ORDER BY m.project_id, m.position"
        ))
        .bind(workspace_id)
        .bind(viewer_id)
        .fetch_all(self.pool())
        .await?;

        let issues: Vec<IssueGraphRow> = sqlx::query_as(&format!(
            "{VISIBLE_PROJECTS}
             SELECT i.id, i.project_id, i.number, i.title, i.state,
                    i.milestone_id, i.parent_issue_id
               FROM issues i JOIN visible v ON v.id = i.project_id
              ORDER BY i.project_id, i.number"
        ))
        .bind(workspace_id)
        .bind(viewer_id)
        .fetch_all(self.pool())
        .await?;

        let dependencies: Vec<(uuid::Uuid, uuid::Uuid)> = sqlx::query_as(&format!(
            "{VISIBLE_PROJECTS}
             SELECT d.blocker_id, d.blocked_id
               FROM issue_dependencies d
               JOIN issues bi ON bi.id = d.blocker_id
               JOIN issues di ON di.id = d.blocked_id
              WHERE bi.project_id IN (SELECT id FROM visible)
                AND di.project_id IN (SELECT id FROM visible)"
        ))
        .bind(workspace_id)
        .bind(viewer_id)
        .fetch_all(self.pool())
        .await?;

        Ok(WorkGraph {
            projects: projects
                .into_iter()
                .map(|(id, name, key_prefix, parent_id)| GraphProject {
                    id,
                    name,
                    key_prefix,
                    parent_id,
                })
                .collect(),
            milestones: milestones
                .into_iter()
                .map(|(id, project_id, name, position)| MilestoneRow {
                    id,
                    project_id,
                    name,
                    position,
                })
                .collect(),
            issues: issues
                .into_iter()
                .map(
                    |(id, project_id, number, title, state, milestone_id, parent_issue_id)| {
                        GraphIssue {
                            id,
                            project_id,
                            number,
                            title,
                            state,
                            milestone_id,
                            parent_issue_id,
                        }
                    },
                )
                .collect(),
            dependencies,
        })
    }
}

/// Lock the project row for the rest of the transaction. Parent writes hold it
/// so the ancestor walk and the update see one graph. A missing or deleted
/// project is [`WorkGraphError::NotFound`].
async fn lock_project(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    project_id: uuid::Uuid,
) -> Result<(), WorkGraphError> {
    let locked: Option<(uuid::Uuid,)> =
        sqlx::query_as("SELECT id FROM live_projects WHERE id = $1 FOR UPDATE")
            .bind(project_id)
            .fetch_optional(&mut **tx)
            .await?;
    match locked {
        Some(_) => Ok(()),
        None => Err(WorkGraphError::NotFound),
    }
}

async fn require_issue(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    project_id: uuid::Uuid,
    issue_id: uuid::Uuid,
) -> Result<(), WorkGraphError> {
    let found: Option<(uuid::Uuid,)> =
        sqlx::query_as("SELECT id FROM issues WHERE project_id = $1 AND id = $2")
            .bind(project_id)
            .bind(issue_id)
            .fetch_optional(&mut **tx)
            .await?;
    match found {
        Some(_) => Ok(()),
        None => Err(WorkGraphError::NotFound),
    }
}

fn map_fk_to_not_found(err: sqlx::Error) -> WorkGraphError {
    if is_fk_violation(&err) {
        WorkGraphError::NotFound
    } else {
        err.into()
    }
}
