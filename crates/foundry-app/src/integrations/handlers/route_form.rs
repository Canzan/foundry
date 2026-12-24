//! The route form's own values: the fields as posted, and the answer a door
//! gives with them (DDR-25, K-4, K-6). The page the door renders from them is
//! [`super::route_form_page::RouteFormPage`]; the door is
//! [`super::route_door::RouteDoor`].

use super::CANNOT_POST;
use axum::http::StatusCode;
use foundry_integrations::MessageLines;

/// The field prefix carrying a channel's name, `channel_label.{id}`.
const CHANNEL_LABEL_FIELD: &str = "channel_label.";

/// What the route form submitted.
#[derive(Debug, Clone, Default)]
pub(super) struct RouteForm {
    pub(super) kind: String,
    pub(super) destination: String,
    /// Each offered channel's name, by its id, as the picker showed it: so a
    /// preview, which asks Slack nothing, still names the channel (K-5).
    pub(super) channel_labels: Vec<(String, String)>,
    pub(super) events: Vec<String>,
    pub(super) content_level: String,
    pub(super) lanes: Vec<String>,
    pub(super) shared_confirmed: bool,
}

impl RouteForm {
    pub(super) fn read(fields: &[(String, String)]) -> Self {
        let mut form = RouteForm {
            content_level: "summary".to_string(),
            ..RouteForm::default()
        };
        for (name, value) in fields {
            match name.as_str() {
                "kind" => form.kind = value.clone(),
                "destination" => form.destination = value.clone(),
                "events" => form.events.push(value.clone()),
                "content_level" => form.content_level = value.clone(),
                "lanes" => form.lanes.push(value.clone()),
                "shared_confirmed" => form.shared_confirmed = true,
                other => {
                    if let Some(id) = other.strip_prefix(CHANNEL_LABEL_FIELD) {
                        form.channel_labels.push((id.to_string(), value.clone()));
                    }
                }
            }
        }
        form
    }

    /// The chosen channel's name as the picker showed it, else its id.
    pub(super) fn destination_label(&self) -> String {
        self.channel_labels
            .iter()
            .find(|(id, _)| *id == self.destination)
            .map_or_else(|| self.destination.clone(), |(_, label)| label.clone())
    }

    /// A fresh form: New issue at Summary, for `destination`.
    pub(super) fn new(destination: Option<String>) -> Self {
        RouteForm {
            destination: destination.unwrap_or_default(),
            events: vec!["issue.created".to_string()],
            content_level: "summary".to_string(),
            ..RouteForm::default()
        }
    }
}

/// What a route form answer shows beside the form.
pub(super) struct FormAnswer {
    pub(super) notice: Option<String>,
    pub(super) status: StatusCode,
    pub(super) preview: Option<Option<MessageLines>>,
}

impl FormAnswer {
    pub(super) fn with(notice: Option<&str>, status: StatusCode) -> Self {
        Self {
            notice: notice.map(str::to_string),
            status,
            preview: None,
        }
    }

    pub(super) fn plain() -> Self {
        Self::with(None, StatusCode::OK)
    }

    /// The destination check refused the channel (Save and Send test alike).
    pub(super) fn cannot_post() -> Self {
        Self::with(Some(CANNOT_POST), StatusCode::UNPROCESSABLE_ENTITY)
    }

    /// Refused without a usable connection of the form's kind: its cause
    /// shows in the form's place, K-19 included (ADR-IW-001, DD-2).
    pub(super) fn refused() -> Self {
        Self::with(None, StatusCode::UNPROCESSABLE_ENTITY)
    }

    /// A preview: it never asks the channel catalogue for the list (DDR-25).
    pub(super) fn preview(lines: Option<MessageLines>) -> Self {
        Self {
            preview: Some(lines),
            ..Self::plain()
        }
    }

    /// Whether this answer's form asks the kind's catalogue for its channels:
    /// a preview never does (DDR-25).
    pub(super) fn asks_the_catalogue(&self) -> bool {
        self.preview.is_none()
    }
}
