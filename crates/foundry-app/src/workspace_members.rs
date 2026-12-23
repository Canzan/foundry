//! The workspace members page — `GET /workspace/members`: who belongs to the
//! acting workspace, with a Remove button for each member the page may offer.
//!
//! WHY-NEW-FILE: crates/foundry-app/src/workspace_members.rs
//!   CLOSEST-EXISTING: crates/foundry-app/src/member_invites.rs (invite
//!     issuance and the removal door `POST /workspace/members/remove`, whose
//!     answer is this page again) and crates/foundry-app/src/teams.rs (a TEAM's
//!     members page, not the workspace's).
//!   EXTENSION-COST: `member_invites` owns the two writes; the page is a read
//!     with its own template types, and both writes render it.
//!
//! Gated like the removal door (`member_invites::require_workspace_admin`): a
//! signed-out visitor is sent to sign in, and anyone who is not an admin of
//! the acting workspace gets the uniform 404 (ADR-002 as amended 2026-12-22).
//! The owner gets no Remove button: the store refuses to remove the owner
//! (ADR-WO-001 d3). Nor does the admin who reads the page: removing themself
//! would take away the page they act from.

use crate::bootstrap::SessionUser;
use crate::csrf::ensure_csrf_cookie;
use crate::AppState;
use askama::Template;
use axum::extract::State;
use axum::http::header::{HeaderMap, HeaderValue, SET_COOKIE};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use tower_sessions::Session;

mod page;
mod row;

use page::MembersPage;
use row::MemberRow;

/// The members page.
pub const MEMBERS_PATH: &str = "/workspace/members";

/// The removal door the page's Remove buttons post to (`member_invites`).
pub const REMOVE_PATH: &str = "/workspace/members/remove";

/// `GET /workspace/members` — the page, for a workspace admin.
pub async fn show_members(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
) -> Response {
    let (admin, workspace_name) =
        match crate::member_invites::require_workspace_admin(&state, &session).await {
            Ok(found) => found,
            Err(refusal) => return refusal,
        };
    members_page(
        &state,
        &admin,
        &workspace_name,
        &headers,
        None,
        StatusCode::OK,
    )
    .await
}

/// Render the members page of `admin`'s workspace with `status`, and with
/// `notice` above the list when a removal has just answered.
pub(crate) async fn members_page(
    state: &AppState,
    admin: &SessionUser,
    workspace_name: &str,
    headers: &HeaderMap,
    notice: Option<String>,
    status: StatusCode,
) -> Response {
    let owner = match state.store.workspace_owner(admin.workspace_id).await {
        Ok(owner) => owner.map(|person| person.user_id),
        Err(err) => {
            tracing::error!(%err, "workspace_owner read failed for the members page");
            return internal_error();
        }
    };
    let members = match state
        .store
        .list_users_in_workspace(admin.workspace_id)
        .await
    {
        Ok(members) => members,
        Err(err) => {
            tracing::error!(%err, "list_users_in_workspace failed for the members page");
            return internal_error();
        }
    };
    let rows = members
        .into_iter()
        .map(|(id, email, display_name, _, role)| {
            MemberRow::new(id, email, display_name, &role, owner, admin.user_id)
        })
        .collect();
    let (csrf, set_cookie) = ensure_csrf_cookie(state, headers);
    let is_instance_admin = crate::nav::resolve_is_instance_admin(state, admin.user_id).await;
    let nav = crate::nav::NavContext::members_for(
        state,
        admin.user_id,
        admin.workspace_id,
        is_instance_admin,
        csrf.clone(),
    )
    .await;
    let page = MembersPage {
        nav,
        csrf,
        workspace_name: workspace_name.to_string(),
        notice,
        rows,
        remove_path: REMOVE_PATH,
    };
    match page.render() {
        Ok(html) => {
            let mut response = (status, Html(html)).into_response();
            if let Some(cookie) = set_cookie {
                if let Ok(value) = HeaderValue::from_str(&cookie) {
                    response.headers_mut().insert(SET_COOKIE, value);
                }
            }
            response
        }
        Err(err) => {
            tracing::error!(error = %err, "workspace members page render failed");
            internal_error()
        }
    }
}

fn internal_error() -> Response {
    (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response()
}
