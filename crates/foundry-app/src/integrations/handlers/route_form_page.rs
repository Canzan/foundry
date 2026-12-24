//! The route form as a page: its fields as the template reads them, and the
//! options its pickers offer (K-4, K-6, DDR-25). The door builds it.

use crate::integrations::no_connection::ConnectionWords;
use askama::Template;
use foundry_integrations::MessageLines;

/// The chat events (D-2), as the form offers them.
pub(super) const EVENT_CHOICES: [(&str, &str); 4] = [
    ("issue.created", "New issue"),
    ("issue.moved", "Issue moved"),
    ("comment.added", "New comment"),
    ("issue.deleted", "Issue deleted"),
];

/// The content levels (D-3); Summary is the default (OD-6).
pub(super) const LEVEL_CHOICES: [(&str, &str); 3] = [
    ("link_only", "Link only"),
    ("summary", "Summary"),
    ("summary_with_comment", "Summary with comment text"),
];

#[derive(Template)]
#[template(path = "integrations/route_form.html")]
pub(super) struct RouteFormPage {
    pub(super) nav: crate::nav::NavContext,
    pub(super) csrf: String,
    pub(super) heading: String,
    /// Where Save posts: the new route, or the edited one.
    pub(super) action_path: String,
    pub(super) test_path: String,
    pub(super) preview_path: String,
    pub(super) notice: Option<String>,
    /// K-5 for the chosen channel.
    pub(super) audience: Option<String>,
    /// K-6 when the chosen channel is shared with another organisation.
    pub(super) shared_channel: Option<String>,
    pub(super) shared_tick: bool,
    pub(super) shared_confirmed: bool,
    /// The preview, once asked for; `Some(None)` when there is no issue yet.
    pub(super) preview: Option<Option<MessageLines>>,
    pub(super) no_issue_yet: String,
    /// What shows in the form's place without a usable connection of the
    /// form's kind, and the fix a workspace admin is offered (ADR-IW-001).
    pub(super) no_connection: Option<ConnectionWords>,
    pub(super) channels: Vec<Choice>,
    pub(super) events: Vec<Choice>,
    pub(super) lanes: Vec<Choice>,
    pub(super) levels: Vec<Choice>,
    /// The Slack picker's note on private channels; none for a Matrix room.
    pub(super) private_channels: Option<&'static str>,
    /// The kind the form posts: the door's, so every door it reaches applies
    /// the route's kind (ADR-IW-001).
    pub(super) kind: &'static str,
    /// A new Matrix route: its room is typed, not picked.
    pub(super) typed_room: bool,
    /// Send test on the form: Slack's only. A saved Matrix route's test is
    /// on the project page (ADR-EIP-006 decision 2).
    pub(super) send_test: bool,
}

/// One option of the form: its value, its label, and whether it is chosen.
pub(super) struct Choice {
    pub(super) value: String,
    pub(super) label: String,
    pub(super) chosen: bool,
}

pub(super) fn choices(table: &[(&str, &str)], chosen: impl Fn(&str) -> bool) -> Vec<Choice> {
    table
        .iter()
        .map(|(value, label)| Choice {
            value: value.to_string(),
            label: label.to_string(),
            chosen: chosen(value),
        })
        .collect()
}
