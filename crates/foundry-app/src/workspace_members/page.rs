//! The workspace members page's template.

use askama::Template;

#[derive(Template)]
#[template(path = "workspace_members.html")]
pub(super) struct MembersPage {
    pub(super) nav: crate::nav::NavContext,
    pub(super) csrf: String,
    pub(super) workspace_name: String,
    /// What the last removal did, or `None` on a plain visit.
    pub(super) notice: Option<String>,
    /// One row per member, ordered by email.
    pub(super) rows: Vec<super::row::MemberRow>,
    pub(super) remove_path: &'static str,
}
