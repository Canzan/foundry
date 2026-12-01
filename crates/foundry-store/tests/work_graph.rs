//! work-visualization — the store write paths for milestones, parent issues and
//! dependency links, pinned against a real Postgres (testcontainers, @real-io).
//!
//! Behaviours (design §4): same-project parents and milestones; depth ≤ 3
//! including the moved subtree; parent and dependency cycles rejected; a
//! dependency may cross projects; self-links rejected; a milestone name is
//! unique per project. Cross-workspace rejection is code-only: the schema
//! allows one workspace per database (`uniq_one_workspace`), so it cannot be
//! seeded here.

use foundry_store::work_graph::WorkGraphError;
use foundry_store::{run_migrations, Store};
use sqlx::postgres::PgPoolOptions;
use std::time::Duration;
use testcontainers_modules::postgres::Postgres;
use testcontainers_modules::testcontainers::runners::AsyncRunner;
use testcontainers_modules::testcontainers::ImageExt;

async fn migrated_store() -> (
    Store,
    testcontainers_modules::testcontainers::ContainerAsync<Postgres>,
) {
    let container = Postgres::default()
        .with_tag("16-alpine")
        .start()
        .await
        .expect("start postgres container");
    let host = container.get_host().await.expect("container host");
    let port = container
        .get_host_port_ipv4(5432)
        .await
        .expect("container port");
    let url = format!("postgres://postgres:postgres@{host}:{port}/postgres");
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&url)
        .await
        .expect("connect pool");
    run_migrations(&pool).await.expect("run migrations");
    (Store::from_pool(pool), container)
}

/// One workspace, one user, one team; returns `(workspace_id, user_id, team_id)`.
async fn seed_base(store: &Store) -> (uuid::Uuid, uuid::Uuid, uuid::Uuid) {
    let workspace_id = uuid::Uuid::now_v7();
    let user_id = uuid::Uuid::now_v7();
    let team_id = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO workspaces (id, name) VALUES ($1, 'Work')")
        .bind(workspace_id)
        .execute(store.pool())
        .await
        .expect("insert workspace");
    sqlx::query(
        "INSERT INTO users (id, email_lower, email_display, display_name, password_hash)
              VALUES ($1, 'a@work.test', 'a@work.test', 'Author', 'x')",
    )
    .bind(user_id)
    .execute(store.pool())
    .await
    .expect("insert user");
    sqlx::query("INSERT INTO teams (id, workspace_id, name, slug) VALUES ($1, $2, 'T', 't')")
        .bind(team_id)
        .bind(workspace_id)
        .execute(store.pool())
        .await
        .expect("insert team");
    sqlx::query("INSERT INTO team_memberships (team_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(team_id)
        .bind(user_id)
        .execute(store.pool())
        .await
        .expect("insert team membership");
    (workspace_id, user_id, team_id)
}

/// A project with the two lanes the tests need; returns the project id.
async fn seed_project(
    store: &Store,
    workspace_id: uuid::Uuid,
    team_id: uuid::Uuid,
    prefix: &str,
) -> uuid::Uuid {
    let project_id = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO projects (id, team_id, workspace_id, name, slug, key_prefix)
              VALUES ($1, $2, $3, $4, $4, $5)",
    )
    .bind(project_id)
    .bind(team_id)
    .bind(workspace_id)
    .bind(format!("P{prefix}"))
    .bind(prefix)
    .execute(store.pool())
    .await
    .expect("insert project");
    for (slug, label, pos) in [("backlog", "Backlog", 0), ("done", "Done", 1)] {
        sqlx::query(
            "INSERT INTO lanes (id, project_id, workspace_id, slug, label, position)
                  VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(uuid::Uuid::now_v7())
        .bind(project_id)
        .bind(workspace_id)
        .bind(slug)
        .bind(label)
        .bind(pos)
        .execute(store.pool())
        .await
        .expect("insert lane");
    }
    project_id
}

async fn seed_issue(
    store: &Store,
    workspace_id: uuid::Uuid,
    project_id: uuid::Uuid,
    author_id: uuid::Uuid,
    number: i32,
) -> uuid::Uuid {
    let id = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO issues (id, project_id, workspace_id, number, title, state, author_id)
              VALUES ($1, $2, $3, $4, $5, 'backlog', $6)",
    )
    .bind(id)
    .bind(project_id)
    .bind(workspace_id)
    .bind(number)
    .bind(format!("Issue {number}"))
    .bind(author_id)
    .execute(store.pool())
    .await
    .expect("insert issue");
    id
}

#[tokio::test]
async fn milestone_names_are_unique_per_project() {
    let (store, _container) = migrated_store().await;
    let (ws, _user, team) = seed_base(&store).await;
    let project = seed_project(&store, ws, team, "AA").await;

    let first = store
        .create_milestone(project, "Launch")
        .await
        .expect("create");
    assert_eq!(first.position, 0);
    let second = store
        .create_milestone(project, "Beta")
        .await
        .expect("create");
    assert_eq!(second.position, 1);

    let dup = store.create_milestone(project, "Launch").await;
    assert!(matches!(dup, Err(WorkGraphError::NameTaken)), "got {dup:?}");
}

#[tokio::test]
async fn parent_depth_is_capped_at_three_levels_including_the_moved_subtree() {
    let (store, _container) = migrated_store().await;
    let (ws, user, team) = seed_base(&store).await;
    let project = seed_project(&store, ws, team, "BB").await;
    let a = seed_issue(&store, ws, project, user, 1).await;
    let b = seed_issue(&store, ws, project, user, 2).await;
    let c = seed_issue(&store, ws, project, user, 3).await;
    let d = seed_issue(&store, ws, project, user, 4).await;

    // a -> b -> c is three levels: allowed.
    store
        .set_issue_parent(project, b, Some(a))
        .await
        .expect("b under a");
    store
        .set_issue_parent(project, c, Some(b))
        .await
        .expect("c under b");

    // d under c would be level 4: refused.
    let too_deep = store.set_issue_parent(project, d, Some(c)).await;
    assert!(
        matches!(too_deep, Err(WorkGraphError::DepthExceeded)),
        "got {too_deep:?}"
    );

    // Moving b (which has child c below it) under a fresh root chain must count
    // c's subtree too: x -> y, then b under y is level 3 with c at level 4.
    let x = seed_issue(&store, ws, project, user, 5).await;
    let y = seed_issue(&store, ws, project, user, 6).await;
    store
        .set_issue_parent(project, y, Some(x))
        .await
        .expect("y under x");
    let moved = store.set_issue_parent(project, b, Some(y)).await;
    assert!(
        matches!(moved, Err(WorkGraphError::DepthExceeded)),
        "got {moved:?}"
    );
}

#[tokio::test]
async fn project_parent_is_set_read_back_and_refused_on_self_and_cycle() {
    let (store, _container) = migrated_store().await;
    let (ws, user, team) = seed_base(&store).await;
    let root = seed_project(&store, ws, team, "RT").await;
    let child = seed_project(&store, ws, team, "CH").await;
    let grandchild = seed_project(&store, ws, team, "GC").await;

    store
        .set_project_parent(ws, child, Some(root))
        .await
        .expect("child under root");
    store
        .set_project_parent(ws, grandchild, Some(child))
        .await
        .expect("grandchild under child");

    let graph = store.work_graph(ws, user).await.expect("work graph");
    let parent_of = |id| {
        graph
            .projects
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| p.parent_id)
    };
    assert_eq!(parent_of(child), Some(root), "parent is read back");
    assert_eq!(parent_of(grandchild), Some(child));
    assert_eq!(parent_of(root), None, "root has no parent");

    let itself = store.set_project_parent(ws, root, Some(root)).await;
    assert!(
        matches!(itself, Err(WorkGraphError::SelfLink)),
        "got {itself:?}"
    );
    // root under grandchild closes root -> child -> grandchild -> root.
    let cycle = store.set_project_parent(ws, root, Some(grandchild)).await;
    assert!(matches!(cycle, Err(WorkGraphError::Cycle)), "got {cycle:?}");

    store
        .set_project_parent(ws, grandchild, None)
        .await
        .expect("clear parent");
    let graph = store.work_graph(ws, user).await.expect("work graph");
    assert_eq!(
        graph
            .projects
            .iter()
            .find(|p| p.id == grandchild)
            .and_then(|p| p.parent_id),
        None
    );
}

#[tokio::test]
async fn parent_cycles_and_self_parents_are_refused() {
    let (store, _container) = migrated_store().await;
    let (ws, user, team) = seed_base(&store).await;
    let project = seed_project(&store, ws, team, "CC").await;
    let a = seed_issue(&store, ws, project, user, 1).await;
    let b = seed_issue(&store, ws, project, user, 2).await;
    store
        .set_issue_parent(project, b, Some(a))
        .await
        .expect("b under a");

    let itself = store.set_issue_parent(project, a, Some(a)).await;
    assert!(
        matches!(itself, Err(WorkGraphError::SelfLink)),
        "got {itself:?}"
    );

    // a under b closes a -> b -> a.
    let cycle = store.set_issue_parent(project, a, Some(b)).await;
    assert!(matches!(cycle, Err(WorkGraphError::Cycle)), "got {cycle:?}");
}

#[tokio::test]
async fn parent_must_be_in_the_same_project() {
    let (store, _container) = migrated_store().await;
    let (ws, user, team) = seed_base(&store).await;
    let p1 = seed_project(&store, ws, team, "DD").await;
    let p2 = seed_project(&store, ws, team, "EE").await;
    let child = seed_issue(&store, ws, p1, user, 1).await;
    let other = seed_issue(&store, ws, p2, user, 1).await;

    let cross = store.set_issue_parent(p1, child, Some(other)).await;
    assert!(
        matches!(cross, Err(WorkGraphError::NotFound)),
        "got {cross:?}"
    );
}

#[tokio::test]
async fn dependencies_may_cross_projects_but_not_close_a_cycle() {
    let (store, _container) = migrated_store().await;
    let (ws, user, team) = seed_base(&store).await;
    let p1 = seed_project(&store, ws, team, "FF").await;
    let p2 = seed_project(&store, ws, team, "GG").await;
    let a = seed_issue(&store, ws, p1, user, 1).await;
    let b = seed_issue(&store, ws, p2, user, 1).await;
    let c = seed_issue(&store, ws, p2, user, 2).await;

    assert!(store.add_issue_dependency(a, b).await.expect("a blocks b"));
    assert!(store.add_issue_dependency(b, c).await.expect("b blocks c"));

    // c blocks a would close a -> b -> c -> a.
    let cycle = store.add_issue_dependency(c, a).await;
    assert!(matches!(cycle, Err(WorkGraphError::Cycle)), "got {cycle:?}");

    let self_link = store.add_issue_dependency(a, a).await;
    assert!(
        matches!(self_link, Err(WorkGraphError::SelfLink)),
        "got {self_link:?}"
    );

    // Adding an existing link is a no-op, not an error.
    assert!(!store.add_issue_dependency(a, b).await.expect("repeat"));

    assert!(store.remove_issue_dependency(a, b).await.expect("remove"));
    assert!(!store
        .remove_issue_dependency(a, b)
        .await
        .expect("remove again"));
}

#[tokio::test]
async fn work_graph_returns_projects_milestones_issues_and_links() {
    let (store, _container) = migrated_store().await;
    let (ws, user, team) = seed_base(&store).await;
    let p1 = seed_project(&store, ws, team, "HH").await;
    let p2 = seed_project(&store, ws, team, "II").await;
    let m = store
        .create_milestone(p1, "Launch")
        .await
        .expect("milestone");
    let parent = seed_issue(&store, ws, p1, user, 1).await;
    let child = seed_issue(&store, ws, p1, user, 2).await;
    let other = seed_issue(&store, ws, p2, user, 1).await;

    store
        .set_issue_parent(p1, child, Some(parent))
        .await
        .expect("parent");
    store
        .set_issue_milestone(p1, child, Some(m.id))
        .await
        .expect("milestone link");
    store
        .add_issue_dependency(child, other)
        .await
        .expect("cross-project link");

    let graph = store.work_graph(ws, user).await.expect("graph");
    assert_eq!(graph.projects.len(), 2);
    assert_eq!(graph.milestones.len(), 1);
    assert_eq!(graph.issues.len(), 3);
    assert_eq!(graph.dependencies, vec![(child, other)]);

    let child_row = graph.issues.iter().find(|i| i.id == child).expect("child");
    assert_eq!(child_row.parent_issue_id, Some(parent));
    assert_eq!(child_row.milestone_id, Some(m.id));
}

#[tokio::test]
async fn deleting_a_parent_leaves_children_top_level() {
    let (store, _container) = migrated_store().await;
    let (ws, user, team) = seed_base(&store).await;
    let project = seed_project(&store, ws, team, "JJ").await;
    let parent = seed_issue(&store, ws, project, user, 1).await;
    let child = seed_issue(&store, ws, project, user, 2).await;
    store
        .set_issue_parent(project, child, Some(parent))
        .await
        .expect("parent");

    sqlx::query("DELETE FROM issues WHERE id = $1")
        .bind(parent)
        .execute(store.pool())
        .await
        .expect("delete parent");

    let graph = store.work_graph(ws, user).await.expect("graph");
    let child_row = graph
        .issues
        .iter()
        .find(|i| i.id == child)
        .expect("child survives");
    assert_eq!(child_row.parent_issue_id, None);
}

#[tokio::test]
async fn work_progress_rolls_leaf_states_up_through_parents_milestones_and_projects() {
    let (store, _container) = migrated_store().await;
    let (ws, user, team) = seed_base(&store).await;
    let project = seed_project(&store, ws, team, "KK").await;
    let milestone = store
        .create_milestone(project, "Launch")
        .await
        .expect("milestone");
    let parent = seed_issue(&store, ws, project, user, 1).await;
    let done_child = seed_issue(&store, ws, project, user, 2).await;
    let open_child = seed_issue(&store, ws, project, user, 3).await;
    let cancelled_child = seed_issue(&store, ws, project, user, 4).await;

    store
        .set_issue_parent(project, done_child, Some(parent))
        .await
        .expect("done child");
    store
        .set_issue_parent(project, open_child, Some(parent))
        .await
        .expect("open child");
    store
        .set_issue_parent(project, cancelled_child, Some(parent))
        .await
        .expect("cancelled child");
    store
        .set_issue_milestone(project, done_child, Some(milestone.id))
        .await
        .expect("milestone link");
    sqlx::query("UPDATE issues SET state = 'done' WHERE id = $1")
        .bind(done_child)
        .execute(store.pool())
        .await
        .expect("mark done");
    // The lane FK requires the lane to exist: the seed only creates backlog and done.
    sqlx::query(
        "INSERT INTO lanes (id, project_id, workspace_id, slug, label, position)
              VALUES ($1, $2, $3, 'cancelled', 'Cancelled', 2)",
    )
    .bind(uuid::Uuid::now_v7())
    .bind(project)
    .bind(ws)
    .execute(store.pool())
    .await
    .expect("insert cancelled lane");
    sqlx::query("UPDATE issues SET state = 'cancelled' WHERE id = $1")
        .bind(cancelled_child)
        .execute(store.pool())
        .await
        .expect("mark cancelled");

    let progress = store.work_progress(ws, user).await.expect("progress");
    // Cancelled child is excluded: the parent is 1 done of 2 counted leaves.
    let parent_progress = progress.by_issue[&parent];
    assert_eq!(parent_progress.done, 1);
    assert_eq!(parent_progress.total, 2);
    assert_eq!(progress.by_project[&project].total, 2);
    assert_eq!(progress.by_milestone[&milestone.id].done, 1);
    assert_eq!(progress.by_milestone[&milestone.id].total, 1);
}

#[tokio::test]
async fn work_graph_hides_projects_and_links_outside_the_viewers_teams() {
    let (store, _container) = migrated_store().await;
    let (ws, user, team) = seed_base(&store).await;
    let visible_project = seed_project(&store, ws, team, "LL").await;

    // A second team the viewer does not belong to, with its own project.
    let hidden_team = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO teams (id, workspace_id, name, slug) VALUES ($1, $2, 'U', 'u')")
        .bind(hidden_team)
        .bind(ws)
        .execute(store.pool())
        .await
        .expect("insert hidden team");
    let hidden_project = seed_project(&store, ws, hidden_team, "MM").await;

    let shown = seed_issue(&store, ws, visible_project, user, 1).await;
    let secret = seed_issue(&store, ws, hidden_project, user, 1).await;
    store
        .add_issue_dependency(shown, secret)
        .await
        .expect("cross-team link");

    // The member sees their own project, and the link into the hidden team is dropped.
    let graph = store.work_graph(ws, user).await.expect("member graph");
    assert_eq!(graph.projects.len(), 1);
    assert_eq!(graph.projects[0].id, visible_project);
    assert!(graph.issues.iter().all(|i| i.project_id == visible_project));
    assert!(graph.dependencies.is_empty());

    // A viewer with no team membership sees nothing at all.
    let stranger = uuid::Uuid::now_v7();
    let empty = store
        .work_graph(ws, stranger)
        .await
        .expect("stranger graph");
    assert!(empty.projects.is_empty());
    assert!(empty.issues.is_empty());
}
