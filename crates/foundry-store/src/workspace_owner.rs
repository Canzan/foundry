//! Who owns a workspace, and the change of owner (ADR-WO-001 decisions 4 and 5).
//!
//! The owner is `workspace_memberships.is_owner` on exactly one admin's row.
//! The database keeps the two row-local laws (the `CHECK`
//! `workspace_memberships_owner_is_admin` and the partial unique index
//! `workspace_one_owner`, migration 0040); this module keeps the two facts a
//! single row cannot state: the change moves the flag from the standing owner to
//! another ADMIN of the SAME workspace, and it does so under the workspace lock,
//! so it is ordered against a concurrent demote or removal.
//!
//! Ownership is a label, not a permission: any workspace admin may take it, and
//! it grants nothing beyond admin (ADR-WO-001, Consequences).

use crate::teams::TeamPerson;
use crate::{Store, StoreError};
use foundry_core::WorkspaceRole;

/// The outcome of [`Store::set_workspace_owner`] (ADR-WO-001 decision 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetWorkspaceOwnerOutcome {
    /// The flag moved. `from` is the owner it left, `None` when the workspace
    /// had no owner (data written past the store, decision 5); `to` is the new
    /// owner, as the page names them.
    Changed {
        from: Option<TeamPerson>,
        to: TeamPerson,
    },
    /// They already own the workspace; nothing was written.
    Unchanged,
    /// They are not a member of the workspace, or a member but not an admin;
    /// nothing was written. The two read alike at the door: only a workspace
    /// admin can own the workspace.
    NotAdmin,
}

impl Store {
    /// The workspace's owner, or `None`.
    ///
    /// `None` is reachable only for a workspace whose memberships were written
    /// past the store (raw SQL, as in test fixtures) or that has no admin at all
    /// (ADR-WO-001 decision 5). Readers show nothing in place of a missing
    /// owner. The email is `users.email_display`, as the member pages show it.
    pub async fn workspace_owner(
        &self,
        workspace_id: uuid::Uuid,
    ) -> Result<Option<TeamPerson>, StoreError> {
        let row: Option<(uuid::Uuid, String, String)> = sqlx::query_as(
            "SELECT u.id, u.display_name, u.email_display
               FROM workspace_memberships m
               JOIN users u ON u.id = m.user_id
              WHERE m.workspace_id = $1 AND m.is_owner",
        )
        .bind(workspace_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|(user_id, display_name, email)| TeamPerson {
            user_id,
            display_name,
            email,
        }))
    }

    /// Make `user_id` the owner of `workspace_id`. One transaction:
    ///
    /// 1. the workspace row `FOR UPDATE`, which serialises two owner changes in
    ///    one workspace and conflicts with the `FOR NO KEY UPDATE` that
    ///    `set_workspace_role` and `remove_workspace_member` take, so an owner
    ///    change and a demote of its target are ordered;
    /// 2. the target's membership `FOR UPDATE`: no member, or a member who is
    ///    not an admin, is [`SetWorkspaceOwnerOutcome::NotAdmin`], and the
    ///    standing owner is [`SetWorkspaceOwnerOutcome::Unchanged`] — both write
    ///    nothing;
    /// 3. the standing owner's row, for `from`, and then the two writes: clear
    ///    the old flag, set the new one. Two statements, because the partial
    ///    unique index is checked per row — a single statement touching both
    ///    rows can see two owners mid-flight.
    pub async fn set_workspace_owner(
        &self,
        workspace_id: uuid::Uuid,
        user_id: uuid::Uuid,
    ) -> Result<SetWorkspaceOwnerOutcome, StoreError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT 1 FROM workspaces WHERE id = $1 FOR UPDATE")
            .bind(workspace_id)
            .execute(&mut *tx)
            .await?;
        let target: Option<(String, bool, String, String)> = sqlx::query_as(
            "SELECT m.role, m.is_owner, u.display_name, u.email_display
               FROM workspace_memberships m
               JOIN users u ON u.id = m.user_id
              WHERE m.workspace_id = $1 AND m.user_id = $2
                FOR UPDATE OF m",
        )
        .bind(workspace_id)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((role, already_owner, display_name, email)) = target else {
            tx.rollback().await?;
            return Ok(SetWorkspaceOwnerOutcome::NotAdmin);
        };
        if role != WorkspaceRole::Admin.as_str() {
            tx.rollback().await?;
            return Ok(SetWorkspaceOwnerOutcome::NotAdmin);
        }
        if already_owner {
            tx.rollback().await?;
            return Ok(SetWorkspaceOwnerOutcome::Unchanged);
        }
        let previous: Option<(uuid::Uuid, String, String)> = sqlx::query_as(
            "SELECT u.id, u.display_name, u.email_display
               FROM workspace_memberships m
               JOIN users u ON u.id = m.user_id
              WHERE m.workspace_id = $1 AND m.is_owner
                FOR UPDATE OF m",
        )
        .bind(workspace_id)
        .fetch_optional(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE workspace_memberships SET is_owner = false
              WHERE workspace_id = $1 AND is_owner",
        )
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE workspace_memberships SET is_owner = true
              WHERE workspace_id = $1 AND user_id = $2",
        )
        .bind(workspace_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(SetWorkspaceOwnerOutcome::Changed {
            from: previous.map(|(user_id, display_name, email)| TeamPerson {
                user_id,
                display_name,
                email,
            }),
            to: TeamPerson {
                user_id,
                display_name,
                email,
            },
        })
    }
}
