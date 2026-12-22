//! The outcome of removing a person from a workspace
//! ([`crate::Store::remove_workspace_member`], team-membership OQ-9, DDD-11).
//!
//! Moved out of `teams.rs` in the workspace-owner prefactoring: this is a fact
//! about WORKSPACE membership, not about teams, and `teams.rs` held fourteen
//! types. Behaviour is unchanged; `teams` re-exports it at its former path.

use crate::teams::TeamPerson;

/// The outcome of [`crate::Store::remove_workspace_member`] (OQ-9, DDD-11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoveWorkspaceMemberOutcome {
    /// Their workspace membership and their rows on its teams were deleted.
    Removed,
    /// They are not a member of the workspace; nothing was written.
    NotMember,
    /// They are the workspace's only admin; nothing was written. Checked
    /// before `LastLead`. `person` is them, as the refusal copy names them.
    LastAdmin { person: TeamPerson },
    /// They own the workspace; removing them was refused; nothing was written
    /// (ADR-WO-001 decision 3). Checked after `LastAdmin` and before
    /// `LastLead`. `person` is them, as the refusal copy names them.
    IsOwner { person: TeamPerson },
    /// They are the last lead of `team_name` (the first such team by name);
    /// nothing was written. `person` is them, as the refusal copy names them.
    LastLead {
        team_name: String,
        person: TeamPerson,
    },
}
