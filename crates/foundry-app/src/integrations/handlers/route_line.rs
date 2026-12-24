//! One route as the project page lists it, and the K-9 facts its status is
//! derived from (K-9, DDR-19, ADR-EIP-006 decision 2).

use super::routes::stored_kind;
use foundry_integrations::{
    ChannelKind, ConnectionState, FinishedDelivery, ReasonCode, RouteFacts, RouteStatus,
};
use foundry_store::integrations::ProjectRoute;

/// What a route of a kind this replica does not know reads as, until the
/// replica that wrote it is the one serving the page (ADR-EIP-008 d1, R-D7).
const UNKNOWN_KIND: &str = "Unknown kind";

/// One route as the project page lists it.
pub(super) struct RouteLine {
    pub(super) id: uuid::Uuid,
    pub(super) destination_label: String,
    pub(super) status: String,
    pub(super) history_path: String,
    pub(super) edit_path: String,
    pub(super) delete_path: String,
    /// Pause, or Resume for a route paused or stopped by a refusal.
    pub(super) toggle_path: String,
    pub(super) toggle_label: &'static str,
    /// A Matrix route offers Send test once saved (ADR-EIP-006 decision 2),
    /// while the workspace's Matrix connection is connected.
    pub(super) send_test: bool,
}

/// A stored route, its K-9 status (derived, DDR-19) and its history page
/// under the project's integrations path `base`; Send test on a Matrix route
/// when the workspace's Matrix connection is `matrix_testable`.
pub(super) fn route_line(route: &ProjectRoute, base: &str, matrix_testable: bool) -> RouteLine {
    let kind = stored_kind(&route.kind);
    let stopped = route.paused || route.problem_reason.is_some();
    let (toggle, toggle_label) = if stopped {
        ("resume", "Resume")
    } else {
        ("pause", "Pause")
    };
    let route_path = format!("{base}/routes/{}", route.id);
    RouteLine {
        id: route.id,
        destination_label: route.destination_label.clone(),
        status: match kind {
            Some(kind) => RouteStatus::derive(&route_facts(route, kind))
                .words_naming(&route.destination_label, route.bot_user_id.as_deref()),
            None => UNKNOWN_KIND.to_string(),
        },
        history_path: format!("{route_path}/history"),
        edit_path: format!("{route_path}/edit"),
        delete_path: format!("{route_path}/delete"),
        toggle_path: format!("{route_path}/{toggle}"),
        toggle_label,
        send_test: kind.is_some()
            && matrix_testable
            && route.kind == foundry_services::integrations::MATRIX,
    }
}

/// What K-9's status is derived from, read from the stored route.
fn route_facts(route: &ProjectRoute, kind: ChannelKind) -> RouteFacts {
    RouteFacts {
        kind,
        paused: route.paused,
        connection_state: route
            .connection_state
            .as_deref()
            .and_then(ConnectionState::from_wire_name),
        problem: route
            .problem_reason
            .as_deref()
            .and_then(ReasonCode::from_wire_name),
        missing_lane: route.missing_lane.clone(),
        newest_finished: route.newest_finished.as_ref().map(|finished| {
            FinishedDelivery::read(
                &finished.status,
                finished.final_reason.as_deref(),
                finished.issue_key.as_deref(),
            )
        }),
        head_failed: route
            .head_failed
            .as_ref()
            .map(|reason| reason.as_deref().and_then(ReasonCode::from_wire_name)),
        last_delivered_at: route.last_delivered_at,
    }
}
