//! The workspace owner page's template (WO d6, d7).

use askama::Template;

#[derive(Template)]
#[template(path = "workspace_owner.html")]
pub(super) struct OwnerPage {
    pub(super) nav: crate::nav::NavContext,
    pub(super) csrf: String,
    /// The owner's display name, or `None` for a workspace nobody owns, which
    /// shows nothing in the owner's place (WO d5).
    pub(super) owner: Option<String>,
    /// One row per admin who is not the owner: the people the page offers
    /// "Make owner" (WO d7).
    pub(super) candidates: Vec<super::candidate::OwnerCandidate>,
    pub(super) owner_path: &'static str,
}
