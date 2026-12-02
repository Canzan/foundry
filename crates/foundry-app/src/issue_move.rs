//! bulk-move-issues — the move form's POST handler.
//!
//! Route (mounted in `lib::build_router`, under the session + double-submit
//! CSRF layers like every other board POST):
//!
//! - `POST /team/{team_slug}/project/{project_slug}/issues/move`
//!   → `_csrf`, one repeated `issue` field per ticked card, and one `target`
//!   field whose value is the picker option `{team_slug}/{project_slug}`.
//!
//! No shipped handler owns a bulk form post over issues (`issues.rs` and
//! `lanes.rs` own the single-issue and lane posts), so this module is new and
//! keeps one responsibility: parse the form, call the ONE use case, render the
//! answer.
//!
//! The body is read as repeated PAIRS rather than into a struct: a form that
//! submits `issue` once per ticked card is the wire contract (D1), and a
//! struct field would keep only the last one — a one-issue move where three
//! were ticked. The de-duplication and the cap belong to
//! `BulkMoveSelection::try_new`, not here.
//!
//! The three answers, and nothing else (D15 — silence is never a refusal):
//!
//! | outcome | answer |
//! |---|---|
//! | moved | `303` to the TARGET board, where the issues now are |
//! | addressing refusal (`NotFound`) | the ONE uniform not-found page, naming neither board |
//! | validation refusal | her OWN board, re-rendered `422` with the reason in the house `.error` element |

use crate::bootstrap::{resource_not_found_page, SessionUser};
use crate::session::SESSION_KEY_USER_ID;
use crate::AppState;
use axum::extract::{Path, State};
use axum::http::header::{HeaderMap, HeaderValue, LOCATION};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use foundry_services::{issues as issue_service, Principal, ServiceError};
use tower_sessions::Session;

/// The move form's fields, as the body actually carries them.
struct MoveForm {
    /// Every ticked card's number, in submission order. Folded (sorted,
    /// de-duplicated) and bounded by `BulkMoveSelection::try_new`.
    numbers: Vec<i32>,
    /// The picker option value: `{team_slug}/{project_slug}`.
    target: Option<String>,
}

/// Parse the urlencoded body into the form's fields.
///
/// A value that is not an integer is DROPPED rather than refused: a hand-built
/// body naming `issue=abc` has ticked nothing, which the empty-selection
/// refusal already answers in words, and no issue number is ever rendered as
/// anything but an integer.
fn parse_move_form(body: &str) -> MoveForm {
    let pairs: Vec<(String, String)> = serde_urlencoded::from_str(body).unwrap_or_default();
    let mut numbers = Vec::new();
    let mut target = None;
    for (field, value) in pairs {
        match field.as_str() {
            "issue" => {
                if let Ok(number) = value.trim().parse::<i32>() {
                    numbers.push(number);
                }
            }
            // Last one wins: a select submits exactly one value, and a body
            // carrying two targets still names one board to move to.
            "target" => target = Some(value),
            _ => {}
        }
    }
    MoveForm { numbers, target }
}

/// Split a picker option value into its two stored slugs.
///
/// `None` for anything that is not exactly `{team_slug}/{project_slug}`, which
/// the caller answers with the uniform not-found page: an unparseable address
/// names no board, exactly as a never-existed one does.
fn split_target(target: &str) -> Option<(&str, &str)> {
    let (team_slug, project_slug) = target.split_once('/')?;
    if team_slug.is_empty() || project_slug.is_empty() || project_slug.contains('/') {
        return None;
    }
    Some((team_slug, project_slug))
}

/// `POST /team/{team_slug}/project/{project_slug}/issues/move`.
pub async fn move_issues(
    State(state): State<AppState>,
    Path((team_slug, project_slug)): Path<(String, String)>,
    session: Session,
    headers: HeaderMap,
    body: String,
) -> Response {
    let Some(user) = signed_in_user(&session).await else {
        return redirect_to("/sign-in");
    };
    let form = parse_move_form(&body);
    // An unparseable or absent target names no board: the uniform refusal, so
    // a hand-crafted body learns nothing about which boards exist (K7, D15).
    let Some(target) = form.target.as_deref().and_then(split_target) else {
        return resource_not_found_page();
    };

    let principal = Principal::Human {
        user_id: user.user_id,
        workspace_id: user.workspace_id,
    };
    // BOTH boards are resolved through the membership gate inside the use
    // case, BEFORE the transaction opens (K1, Y2): a stale picker option
    // cannot move anything.
    match issue_service::move_issues_to_project(
        &state.store,
        &principal,
        (&team_slug, &project_slug),
        target,
        &form.numbers,
    )
    .await
    {
        // The TARGET board, where the issues now are — addressed through the
        // one board-address owner, `nav::board_href`.
        Ok(moved) => redirect_to(&crate::nav::board_href(
            &moved.target_team_slug,
            &moved.target_project_slug,
        )),
        // The ONE uniform page: an unwritable target, an absent target and a
        // ticked issue that has already left all read the same (D12, B1, B2).
        Err(ServiceError::NotFound) | Err(ServiceError::Forbidden) => resource_not_found_page(),
        Err(ServiceError::Validation { message, .. }) => {
            crate::projects::board_response(
                &state,
                &headers,
                &user,
                &team_slug,
                &project_slug,
                crate::projects::BoardAnswer::refused_move(message),
            )
            .await
        }
        Err(err) => {
            tracing::error!(error = %err, "move_issues_to_project failed");
            (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response()
        }
    }
}

/// The signed-in viewer, or `None`. Mirrors the other board handlers' read of
/// the session (one key, never a request-supplied id).
async fn signed_in_user(session: &Session) -> Option<SessionUser> {
    session
        .get::<SessionUser>(SESSION_KEY_USER_ID)
        .await
        .ok()
        .flatten()
}

fn redirect_to(location: &str) -> Response {
    let mut response = StatusCode::SEE_OTHER.into_response();
    if let Ok(value) = HeaderValue::from_str(location) {
        response.headers_mut().insert(LOCATION, value);
    }
    response
}

#[cfg(test)]
mod move_form_tests {
    //! The adapter's own parsing: the repeated-field contract the served form
    //! posts, and the target address it carries.

    use super::{parse_move_form, split_target};

    /// Every ticked card arrives: a struct-shaped parse would keep only the
    /// last `issue`, moving one issue where three were ticked.
    #[test]
    fn every_repeated_issue_field_is_read() {
        let form = parse_move_form("_csrf=t&issue=1&issue=2&issue=3&target=web-team%2Fweb");
        assert_eq!(form.numbers, vec![1, 2, 3]);
        assert_eq!(form.target.as_deref(), Some("web-team/web"));
    }

    /// A body with no tick at all parses to an empty selection — which the
    /// domain refuses in words, rather than this parser inventing an answer.
    #[test]
    fn a_body_with_no_tick_carries_no_number() {
        let form = parse_move_form("_csrf=t&target=web-team%2Fweb");
        assert!(form.numbers.is_empty());
    }

    /// A target is exactly two slugs. Anything else names no board.
    #[test]
    fn only_a_two_slug_address_is_a_target() {
        assert_eq!(split_target("web-team/web"), Some(("web-team", "web")));
        assert_eq!(split_target("web"), None);
        assert_eq!(split_target("/web"), None);
        assert_eq!(split_target("web-team/"), None);
        assert_eq!(split_target("a/b/c"), None);
    }
}
