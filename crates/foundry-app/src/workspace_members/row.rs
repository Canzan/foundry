//! One member as the workspace members page shows them.

/// A member of the workspace: who they are, their role, and whether the page
/// offers to remove them: everyone but the owner, whom the store refuses to
/// remove (ADR-WO-001 d3), and but the admin who reads the page, who would lose
/// the page they act from.
pub(super) struct MemberRow {
    pub(super) email: String,
    pub(super) display_name: String,
    /// The role as the page shows it: "Admin" or "Member".
    pub(super) role: &'static str,
    pub(super) is_owner: bool,
    /// The page offers a Remove button on this row.
    pub(super) removable: bool,
}

impl MemberRow {
    pub(super) fn new(
        id: uuid::Uuid,
        email: String,
        display_name: String,
        role: &str,
        owner: Option<uuid::Uuid>,
        reader: uuid::Uuid,
    ) -> Self {
        let role = if role == foundry_core::WorkspaceRole::Admin.as_str() {
            "Admin"
        } else {
            "Member"
        };
        let is_owner = owner == Some(id);
        Self {
            email,
            display_name,
            role,
            is_owner,
            removable: !is_owner && id != reader,
        }
    }
}
