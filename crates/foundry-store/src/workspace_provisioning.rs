//! Provisioning an ADDITIONAL workspace and its first admin
//! (multi-workspace-provisioning, ADR-002/003).
//!
//! An email names at most one user (`users.email_lower` is unique), and a user
//! may belong to several workspaces. So the first admin is either a NEW user,
//! who gets an invite to set a password, or the user the email already names,
//! who signs in with the account they have and gets no invite: accepting an
//! invite would set that account's password.

use crate::{Store, StoreError, ROLE_ADMIN};

/// Who became the first admin of a provisioned workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvisionedFirstAdmin {
    /// No user had the email: the user was created with the id the caller
    /// gave, and the invite was written.
    NewUser,
    /// The email already named this user: they joined as admin and owner, and
    /// no user or invite was written.
    ExistingUser { user_id: uuid::Uuid },
}

impl Store {
    /// Atomically provision a NEW workspace + its first admin, who also owns it
    /// (ADR-WO-001 decision 2). Every row commits together or not at all, and
    /// no existing workspace is touched.
    ///
    /// When no user has `admin_email_lower`, the user is created with
    /// `admin_user_id` and `admin_password_hash`, and the invite `invite_id` is
    /// written. When a user already has it, that user joins instead, and the
    /// user and invite arguments are not used. The insert-or-read is one
    /// statement pair under the email's unique index, so a user created at the
    /// same moment is joined, never refused.
    #[allow(clippy::too_many_arguments)]
    pub async fn provision_workspace(
        &self,
        workspace_id: uuid::Uuid,
        workspace_name: &str,
        admin_user_id: uuid::Uuid,
        admin_email_lower: &str,
        admin_email_display: &str,
        admin_display_name: &str,
        admin_password_hash: &str,
        invite_id: uuid::Uuid,
        invite_expires_at: time::OffsetDateTime,
    ) -> Result<ProvisionedFirstAdmin, StoreError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("INSERT INTO workspaces (id, name) VALUES ($1, $2)")
            .bind(workspace_id)
            .bind(workspace_name)
            .execute(&mut *tx)
            .await?;
        let created: Option<uuid::Uuid> = sqlx::query_scalar(
            "INSERT INTO users (id, email_lower, email_display, display_name, password_hash)
                  VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (email_lower) DO NOTHING
               RETURNING id",
        )
        .bind(admin_user_id)
        .bind(admin_email_lower)
        .bind(admin_email_display)
        .bind(admin_display_name)
        .bind(admin_password_hash)
        .fetch_optional(&mut *tx)
        .await?;
        let first_admin = match created {
            Some(_) => ProvisionedFirstAdmin::NewUser,
            None => {
                let user_id: uuid::Uuid =
                    sqlx::query_scalar("SELECT id FROM users WHERE email_lower = $1")
                        .bind(admin_email_lower)
                        .fetch_one(&mut *tx)
                        .await?;
                ProvisionedFirstAdmin::ExistingUser { user_id }
            }
        };
        let member_id = match first_admin {
            ProvisionedFirstAdmin::NewUser => admin_user_id,
            ProvisionedFirstAdmin::ExistingUser { user_id } => user_id,
        };
        sqlx::query(
            "INSERT INTO workspace_memberships (workspace_id, user_id, role, is_owner)
                  VALUES ($1, $2, $3, true)",
        )
        .bind(workspace_id)
        .bind(member_id)
        .bind(ROLE_ADMIN)
        .execute(&mut *tx)
        .await?;
        if first_admin == ProvisionedFirstAdmin::NewUser {
            sqlx::query(
                "INSERT INTO invites (id, workspace_id, invitee_email, created_by, expires_at)
                      VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(invite_id)
            .bind(workspace_id)
            .bind(admin_email_lower)
            .bind(admin_user_id)
            .bind(invite_expires_at)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(first_admin)
    }
}
