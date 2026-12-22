//! The workspace owner page and its change door — `GET|POST /workspace/owner`
//! (workspace-owner ADR-WO-001 d6, d7).
//!
//! WHY-NEW-FILE: crates/foundry-app/src/workspace_owner.rs
//!   CLOSEST-EXISTING: crates/foundry-app/src/member_invites.rs (the admin-gated
//!     workspace member surface) and
//!     crates/foundry-app/src/integrations/handlers/workspace.rs (the workspace
//!     integrations page, which carries the way in to this page).
//!   EXTENSION-COST: `member_invites` owns invite issuance and member removal,
//!     whose gate answers a signed-out caller with the uniform 404; the owner
//!     doors answer a signed-out visitor with the shipped sign-in redirect and a
//!     signed-in non-admin with the uniform 404 (WO d6), so they carry a
//!     different refusal contract. The integrations handlers own the
//!     connections of a workspace, not who owns it.
//!
//! The doors, both gated on the shipped `is_workspace_admin`:
//!   GET  /workspace/owner — the owner line (nothing when the workspace has no
//!                           owner, WO d5) and one "Make owner" form per admin
//!                           who is not the owner (WO d7);
//!   POST /workspace/owner — `user_id` + `_csrf` → `Store::set_workspace_owner`.
//!                           `Changed` / `Unchanged` re-render the page, so the
//!                           admin reads who owns the workspace now; `NotAdmin`
//!                           and an unreadable `user_id` are a 409 carrying WO
//!                           d7's refusal, with nothing written.
//!
//! Mounted in `build_router` beside the workspace integrations page, on the
//! SHARED layer (UNDER `csrf_middleware` + `session_layer`): a real signed-in
//! `foundry_session` cookie + double-submit `_csrf` apply.
//!
//! LAYER-1e (ADR-002): the acting workspace comes from the SESSION
//! (`SessionUser.workspace_id`), never from request input; the only value this
//! surface parses from the body is the TARGET PERSON's id, which the store
//! checks against that workspace's admins.

use crate::bootstrap::{resource_not_found_page, SessionUser};
use crate::csrf::ensure_csrf_cookie;
use crate::session::SESSION_KEY_USER_ID;
use crate::AppState;
use askama::Template;
use axum::extract::{Form, State};
use axum::http::header::{HeaderMap, HeaderValue, SET_COOKIE};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Redirect, Response};
use foundry_store::SetWorkspaceOwnerOutcome;
use tower_sessions::Session;

mod candidate;
mod form;
mod page;

use candidate::OwnerCandidate;
pub use form::OwnerForm;
use page::OwnerPage;

/// The owner doors (WO d6), beside `integrations::handlers::WORKSPACE_PATH`.
pub const OWNER_PATH: &str = "/workspace/owner";

/// WO d7, copy ratified by the user on 2026-12-22: the target is not one of the
/// workspace's admins, so they cannot own it. Nothing was written.
pub const NOT_AN_ADMIN: &str = "Only a workspace admin can own the workspace.";

/// The owner page (workspace admins; a signed-out visitor is sent to sign in,
/// anyone else gets the uniform not-found page).
pub async fn show_owner(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
) -> Response {
    let user = match require_workspace_admin(&state, &session).await {
        Ok(user) => user,
        Err(response) => return response,
    };
    let (csrf, set_cookie) = ensure_csrf_cookie(&state, &headers);
    owner_page(&state, &user, csrf, set_cookie).await
}

/// Hand the workspace to the admin the form names (WO d4, d7). The page is
/// re-rendered on both accepted outcomes, so the admin reads the owner the
/// store now holds; a refusal is a 409 and writes nothing.
pub async fn submit_owner(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Form(form): Form<OwnerForm>,
) -> Response {
    let user = match require_workspace_admin(&state, &session).await {
        Ok(user) => user,
        Err(response) => return response,
    };
    // A `user_id` that is not a person's id names nobody, so it names no admin
    // of this workspace: the same refusal as a member target, and no write.
    let Some(target) = form.target() else {
        return (StatusCode::CONFLICT, NOT_AN_ADMIN).into_response();
    };
    let outcome = match state
        .store
        .set_workspace_owner(user.workspace_id, target)
        .await
    {
        Ok(outcome) => outcome,
        Err(err) => {
            tracing::error!(%err, "set_workspace_owner failed");
            return internal_error();
        }
    };
    match outcome {
        SetWorkspaceOwnerOutcome::Changed { .. } | SetWorkspaceOwnerOutcome::Unchanged => {
            let (csrf, set_cookie) = ensure_csrf_cookie(&state, &headers);
            owner_page(&state, &user, csrf, set_cookie).await
        }
        SetWorkspaceOwnerOutcome::NotAdmin => (StatusCode::CONFLICT, NOT_AN_ADMIN).into_response(),
    }
}

/// Render the page for `user`'s workspace: its owner, and the admins the page
/// offers it to.
async fn owner_page(
    state: &AppState,
    user: &SessionUser,
    csrf: String,
    set_cookie: Option<String>,
) -> Response {
    let owner = match state.store.workspace_owner(user.workspace_id).await {
        Ok(owner) => owner,
        Err(err) => {
            tracing::error!(%err, "workspace_owner read failed");
            return internal_error();
        }
    };
    let members = match state.store.list_users_in_workspace(user.workspace_id).await {
        Ok(members) => members,
        Err(err) => {
            tracing::error!(%err, "list_users_in_workspace failed for the owner page");
            return internal_error();
        }
    };
    let standing = owner.as_ref().map(|person| person.user_id);
    let candidates = members
        .into_iter()
        .filter(|(id, _, _, _, role)| {
            role == foundry_core::WorkspaceRole::Admin.as_str() && Some(*id) != standing
        })
        .map(|(id, _, display_name, _, _)| OwnerCandidate {
            user_id: id.to_string(),
            display_name,
        })
        .collect();
    let is_instance_admin = crate::nav::resolve_is_instance_admin(state, user.user_id).await;
    let nav = crate::nav::NavContext::home_for(
        state,
        user.user_id,
        user.workspace_id,
        is_instance_admin,
        csrf.clone(),
    )
    .await;
    let page = OwnerPage {
        nav,
        csrf,
        owner: owner.map(|person| person.display_name),
        candidates,
        owner_path: OWNER_PATH,
    };
    match page.render() {
        Ok(html) => {
            let mut response = Html(html).into_response();
            if let Some(cookie) = set_cookie {
                if let Ok(value) = HeaderValue::from_str(&cookie) {
                    response.headers_mut().insert(SET_COOKIE, value);
                }
            }
            response
        }
        Err(err) => {
            tracing::error!(error = %err, "workspace owner page render failed");
            internal_error()
        }
    }
}

/// The signed-in caller when they administer their own workspace (WO d6): a
/// signed-out visitor is sent to sign in, as from any page that needs a
/// session, and a signed-in caller without the right gets the uniform
/// not-found page. Fails closed on any store error.
async fn require_workspace_admin(
    state: &AppState,
    session: &Session,
) -> Result<SessionUser, Response> {
    let Some(user) = session
        .get::<SessionUser>(SESSION_KEY_USER_ID)
        .await
        .ok()
        .flatten()
    else {
        return Err(Redirect::to("/sign-in").into_response());
    };
    match state
        .store
        .is_workspace_admin(user.workspace_id, user.user_id)
        .await
    {
        Ok(true) => Ok(user),
        Ok(false) => Err(resource_not_found_page()),
        Err(err) => {
            tracing::warn!(error = %err, "is_workspace_admin probe failed for the owner doors; failing closed (404)");
            Err(resource_not_found_page())
        }
    }
}

fn internal_error() -> Response {
    (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response()
}
