//! Workspace member-invite issuance web surface — `/workspace/invites`
//! (workspace-member-invites US-01).
//!
//! WHY-NEW-FILE: crates/foundry-app/src/member_invites.rs
//!   CLOSEST-EXISTING: crates/foundry-app/src/bootstrap.rs (`create_invite`)
//!   EXTENSION-COST: `create_invite` is an UNGATED POST-only handler that returns a
//!     401 for a missing session and trusts `SessionUser.workspace_id` blindly; the
//!     member-invite surface is an ADMIN-GATED GET+POST pair that must refuse a
//!     non-admin / signed-out caller with the SHIPPED non-enumerable uniform 404
//!     (NFR-1) and render an admin form — folding both into `create_invite` would
//!     entangle the bootstrap claim-flow's invite minting with a distinct
//!     admin-gated workspace surface (different authz, different GET render, different
//!     refusal posture).
//!   PARALLEL-RATIONALE: this surface is gated INSIDE the handler by the SHIPPED
//!     `is_workspace_admin` (a different authz boundary from `create_invite`'s bare
//!     session check) and serves a GET admin form with a non-enumerable 404 for
//!     non-admins — a different request shape (GET+POST), authz boundary, and refusal
//!     contract from the bootstrap invite minter; it mirrors the `instance_admin`
//!     issuance idiom (gated GET+POST + fragment) rather than `create_invite`.
//!
//! A NEW admin-gated web driving adapter mirroring the shipped `bootstrap::create_invite`
//! (insert_invite + InviteToken::new + emit link + best-effort email) and the
//! `instance_admin` issuance idiom (gated GET form + POST fragment):
//!   GET  /workspace/invites — admin → one-email-field form + CSRF cookie;
//!                             non-admin / signed-out → non-enumerable uniform 404.
//!   POST /workspace/invites — email + `_csrf` → `is_workspace_admin` gate → resolve
//!                             the admin's workspace from `SessionUser` → `insert_invite`
//!                             (`created_by = the inviter`, `invitee_email = the typed
//!                             email`) → `InviteToken::new` → emit the signed
//!                             `/invites/accept` link → best-effort email → render the
//!                             "invite sent" fragment. A blank email re-renders the
//!                             form inline with an error (NO invite). A non-admin /
//!                             signed-out caller gets the uniform 404; CSRF is enforced
//!                             by the surrounding `csrf_middleware`.
//!
//! Mounted in `build_router` on the SHARED layer (UNDER `csrf_middleware` +
//! `session_layer`) alongside `/admin/tokens` + `/workspace/switch` — a real
//! signed-in `foundry_session` cookie + double-submit `_csrf` apply.
//!
//! LAYER-1e (D7): this handler scopes nothing by a request-parsed workspace id — it
//! resolves the acting workspace from the SESSION (`SessionUser.workspace_id`, stamped
//! by `resolve_active_workspace` at sign-in) and gates on the SHIPPED
//! `is_workspace_admin`, so it does NOT trip the tenant-scoping detector (no
//! check_arch allow-list line needed).

use crate::bootstrap::{resource_not_found_page, SessionUser};
use crate::csrf::{build_csrf_cookie, extract_csrf_cookie, generate_token};
use crate::session::SESSION_KEY_USER_ID;
use crate::teams::TeamNotice;
use crate::views::{MemberInviteForm, MemberInviteSent};
use crate::AppState;
use askama::Template;
use axum::extract::{Form, State};
use axum::http::header::{HeaderMap, HeaderValue, COOKIE, SET_COOKIE};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use foundry_store::RemoveWorkspaceMemberOutcome;
use serde::Deserialize;
use tower_sessions::Session;

/// How long a freshly-issued member invite is valid (mirrors `bootstrap::create_invite`).
const INVITE_TTL_DAYS: i64 = 7;
const BLANK_EMAIL_ERROR: &str = "Enter an email address to invite a member.";

#[derive(Debug, Deserialize)]
pub struct IssueForm {
    #[serde(default)]
    pub email: Option<String>,
    #[serde(rename = "_csrf", default)]
    _csrf: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RemoveMemberForm {
    #[serde(default)]
    pub email: Option<String>,
    #[serde(rename = "_csrf", default)]
    _csrf: Option<String>,
}

// ------------------------------------------------------- GET /workspace/invites

/// Render the one-email-field member-invite form for a signed-in WORKSPACE ADMIN,
/// naming the workspace + minting the double-submit CSRF cookie. A non-admin /
/// signed-out caller gets the SHIPPED non-enumerable uniform 404 (NFR-1) —
/// byte-identical to a never-existed path, no oracle the surface exists.
pub async fn show_invite_form(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
) -> Response {
    let (admin, workspace_name) = match require_workspace_admin(&state, &session).await {
        Ok(found) => found,
        Err(refusal) => return refusal,
    };
    let (csrf_token, set_cookie) = ensure_csrf_cookie(&state, &headers);
    // The rail footer reuses the SAME `csrf_token` minted for the invite form (so the
    // sign-out form is cookie-matched) and the admin's REAL instance-admin authority
    // (a workspace admin is not necessarily an instance super-admin) — 04-03.
    let is_instance_admin = crate::nav::resolve_is_instance_admin(&state, admin.user_id).await;
    let nav = crate::nav::NavContext::invites_for(
        &state,
        admin.user_id,
        admin.workspace_id,
        is_instance_admin,
        csrf_token.clone(),
    )
    .await;
    render_form(&csrf_token, &workspace_name, None, set_cookie, nav)
}

// ------------------------------------------------------ POST /workspace/invites

/// Issue a member invite for the typed email (US-01). CSRF is enforced by the
/// surrounding `csrf_middleware`. Gates on `is_workspace_admin`; a non-admin /
/// signed-out caller gets the uniform 404. A blank email re-renders the form inline
/// (NO invite). On a valid email: `insert_invite` (`created_by = the inviter`,
/// `invitee_email = the typed email`), `InviteToken::new`, emit the signed accept
/// link, best-effort email (a send failure is non-fatal — the link is still
/// rendered), and render the "invite sent" fragment.
pub async fn submit_invite(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Form(form): Form<IssueForm>,
) -> Response {
    let (admin, workspace_name) = match require_workspace_admin(&state, &session).await {
        Ok(found) => found,
        Err(refusal) => return refusal,
    };

    // Mint (or reuse) the double-submit CSRF cookie ONCE for the whole surface so the
    // rail footer sign-out form is cookie-matched on BOTH the blank-email re-render AND
    // the "invite sent" confirmation (04-03 D1). `set_cookie` is attached to whichever
    // response path renders. The rail's Instance-admin item follows the admin's REAL
    // instance-admin authority (04-03 D2).
    let (csrf_token, set_cookie) = ensure_csrf_cookie(&state, &headers);
    let is_instance_admin = crate::nav::resolve_is_instance_admin(&state, admin.user_id).await;
    // Shared sidebar carrier for the (full-page) invite surface — used by the
    // blank-email re-render below AND the "invite sent" confirmation. Both are
    // mutually-exclusive paths, so `nav` moves into exactly one.
    let nav = crate::nav::NavContext::invites_for(
        &state,
        admin.user_id,
        admin.workspace_id,
        is_instance_admin,
        csrf_token.clone(),
    )
    .await;

    let email = form.email.as_deref().map(str::trim).unwrap_or("");
    if email.is_empty() {
        return render_form(
            &csrf_token,
            &workspace_name,
            Some(BLANK_EMAIL_ERROR),
            set_cookie,
            nav,
        );
    }

    let invite_id = uuid::Uuid::now_v7();
    let now = state.clock.now();
    let expires_at = now + time::Duration::days(INVITE_TTL_DAYS);

    if let Err(err) = state
        .store
        .insert_invite(
            invite_id,
            admin.workspace_id,
            Some(email),
            admin.user_id,
            expires_at,
        )
        .await
    {
        tracing::error!(%err, "insert_invite (member) failed");
        return (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response();
    }

    let token = match foundry_auth::InviteToken::new(invite_id, expires_at, &state.session_secret) {
        Ok(t) => t,
        Err(err) => {
            tracing::error!(%err, "InviteToken::new (member) failed");
            return (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response();
        }
    };
    let invite_url = format!(
        "{}/invites/accept?id={}&sig={}",
        state.public_url.trim_end_matches('/'),
        invite_id,
        urlencoding::encode(&token.signature),
    );

    // Best-effort email — a send failure is non-fatal; the link is still rendered.
    let subject = "You have been invited to a Foundry workspace";
    // recipient-notification-preferences (ADR-001/002): append the signed, per-(email,
    // workspace) unsubscribe link to this SUPPRESSIBLE email body so the recipient can
    // opt out with one click (mirrors `bootstrap::create_invite`). Best-effort: a
    // signing failure simply omits the link (the invite still sends).
    let unsubscribe_line =
        crate::unsubscribe::unsubscribe_link_line(&state, email, admin.workspace_id);
    let body = format!(
        "You have been invited to join the {workspace_name} workspace. Accept the \
         invitation here:\n\n{invite_url}\n\nThis link is valid for 7 days.{unsubscribe_line}",
    );
    // Best-effort delivery — a failure is non-fatal; the link is still rendered.
    let notification = crate::notify::Notification {
        event: crate::notify::NotificationEvent::MemberInvite,
        recipient: email.to_string(),
        subject: subject.to_string(),
        body,
        // recipient-notification-preferences (ADR-003): suppressible ⇒ arm the gate.
        workspace_id: Some(admin.workspace_id),
    };
    state.notifier.notify(&notification).await;

    let fragment = MemberInviteSent {
        invitee_email: email.to_string(),
        invite_url,
        nav,
    };
    match fragment.render() {
        Ok(html) => {
            // Attach the freshly-minted CSRF cookie (if any) so the rendered rail's
            // sign-out `_csrf` matches the cookie the browser now holds (04-03 D1).
            let mut resp = Html(html).into_response();
            if let Some(cookie) = set_cookie {
                if let Ok(value) = HeaderValue::from_str(&cookie) {
                    resp.headers_mut().insert(SET_COOKIE, value);
                }
            }
            resp
        }
        Err(err) => {
            tracing::error!(%err, "render member_invite_sent failed");
            (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response()
        }
    }
}

// ------------------------------------------------ POST /workspace/members/remove

/// Remove a member from the acting workspace (notification-delivery-providers
/// US-06 — the `member_removed` trigger), from the Remove buttons of the
/// workspace members page. Admin-gated by the SHIPPED `is_workspace_admin` (a
/// signed-out visitor is sent to sign in; a non-admin gets the non-enumerable
/// uniform 404, NFR-1). The answer is the members page again with a notice:
/// 200 when the member was removed, 409 with the refusal when nothing changed. CSRF is enforced by the surrounding `csrf_middleware`.
/// Performs the real state change (deletes the workspace membership and their
/// rows on its teams, team-membership OQ-9; a team's last lead is refused with a
/// 409 and no notification, DDD-8/DDD-11), then emits
/// ONE structured notification to the removed person best-effort through the
/// config-selected providers (`notify()` is infallible — a delivery problem is
/// contained and never fails this request, NFR-5), exactly like the invite idiom.
pub async fn submit_remove_member(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Form(form): Form<RemoveMemberForm>,
) -> Response {
    let (admin, workspace_name) = match require_workspace_admin(&state, &session).await {
        Ok(found) => found,
        Err(refusal) => return refusal,
    };

    let email = form.email.as_deref().map(str::trim).unwrap_or("");
    if email.is_empty() {
        return (StatusCode::BAD_REQUEST, "email required").into_response();
    }
    let email_lower = email.to_ascii_lowercase();

    let target = match state.store.find_user_by_email(&email_lower).await {
        Ok(Some(user)) => user,
        Ok(None) => return resource_not_found_page(),
        Err(err) => {
            tracing::warn!(error = %err, "find_user_by_email failed during member removal; failing closed (404)");
            return resource_not_found_page();
        }
    };

    let outcome = match state
        .store
        .remove_workspace_member(admin.workspace_id, target.id)
        .await
    {
        Ok(outcome) => outcome,
        Err(err) => {
            tracing::error!(%err, "remove_workspace_member failed");
            return (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response();
        }
    };

    match outcome {
        RemoveWorkspaceMemberOutcome::Removed => {}
        // D1: the target exists globally but was NOT a member of the acting
        // workspace. Nothing changed, so we must NOT emit a false `member_removed`
        // to a non-member. Refuse with the SHIPPED non-enumerable 404 (consistent
        // with this surface's other refusals) and do NOT notify.
        RemoveWorkspaceMemberOutcome::NotMember => return resource_not_found_page(),
        // They are the workspace's only admin: removing them would leave no one
        // to administer it. Nothing changed: a 409, and no notification.
        RemoveWorkspaceMemberOutcome::LastAdmin { person } => {
            let notice = last_admin_notice(&person.display_name, &person.email, &workspace_name);
            return refused(&state, &admin, &workspace_name, &headers, notice).await;
        }
        // workspace-owner (WO d3/d7): they own the workspace, and the owner stays
        // a member. Answered after `LastAdmin` and before `LastLead`. Nothing
        // changed: a 409, and no notification.
        RemoveWorkspaceMemberOutcome::IsOwner { person } => {
            let notice = owner_notice(&person.display_name);
            return refused(&state, &admin, &workspace_name, &headers, notice).await;
        }
        // OQ-9 (DDD-8, DDD-11): they are a team's last lead. Nothing changed: a
        // 409 in this route's plain-text family, and no notification.
        RemoveWorkspaceMemberOutcome::LastLead { team_name, person } => {
            let notice = TeamNotice::LastLeadOf {
                name: person.display_name,
                email: person.email,
                team: team_name,
            };
            return refused(
                &state,
                &admin,
                &workspace_name,
                &headers,
                notice.to_string(),
            )
            .await;
        }
    }

    // A membership was actually removed — best-effort, non-fatal delivery through
    // the config-selected providers (NFR-5).
    let notification = crate::notify::Notification {
        event: crate::notify::NotificationEvent::MemberRemoved,
        recipient: email.to_string(),
        subject: "You were removed from a Foundry workspace".to_string(),
        body: "Your access to the workspace has been removed by an administrator.".to_string(),
        // recipient-notification-preferences (ADR-003): MANDATORY ⇒ never suppressed;
        // `None` means the gate skips the lookup entirely (NFR-3 structural).
        workspace_id: None,
    };
    state.notifier.notify(&notification).await;

    let notice = format!("{email} is no longer a member of {workspace_name}.");
    crate::workspace_members::members_page(
        &state,
        &admin,
        &workspace_name,
        &headers,
        Some(notice),
        StatusCode::OK,
    )
    .await
}

/// A refused removal: nothing changed, and the members page shows why (409).
async fn refused(
    state: &AppState,
    admin: &SessionUser,
    workspace_name: &str,
    headers: &HeaderMap,
    notice: String,
) -> Response {
    crate::workspace_members::members_page(
        state,
        admin,
        workspace_name,
        headers,
        Some(notice),
        StatusCode::CONFLICT,
    )
    .await
}

// ----------------------------------------------------------------- internals

/// The refusal for removing a workspace's only admin, in the shape of the
/// last-lead refusal (`TeamNotice::LastLeadOf`).
fn last_admin_notice(name: &str, email: &str, workspace: &str) -> String {
    format!("{name} ({email}) is the only admin of {workspace}. Make someone else an admin first.")
}

/// The refusal for demoting or removing the workspace's owner, in the shape of
/// the last-admin refusal. Copy ratified by the user (ADR-WO-001 d7), verbatim.
fn owner_notice(name: &str) -> String {
    format!("{name} owns this workspace. Make another admin the owner first.")
}

/// Resolve the signed-in WORKSPACE ADMIN from the session (the issuance authz gate).
/// Returns `Some((user, workspace_name))` only when there IS a session AND the user
/// is an `admin`-role member of their acting workspace. A signed-out visitor gets
/// the redirect to sign in; anyone else gets the SHIPPED non-enumerable uniform
/// 404 (ADR-002 as amended 2026-12-22). Fails closed on any store error.
pub(crate) async fn require_workspace_admin(
    state: &AppState,
    session: &Session,
) -> Result<(SessionUser, String), Response> {
    let user = match session.get::<SessionUser>(SESSION_KEY_USER_ID).await {
        Ok(Some(user)) => user,
        Ok(None) => return Err(crate::session::sign_in_redirect()),
        Err(err) => {
            tracing::warn!(error = %err, "session store error resolving workspace admin for /workspace/invites; failing closed (404)");
            return Err(resource_not_found_page());
        }
    };
    match state
        .store
        .is_workspace_admin(user.workspace_id, user.user_id)
        .await
    {
        Ok(true) => {}
        Ok(false) => return Err(resource_not_found_page()),
        Err(err) => {
            tracing::warn!(error = %err, "is_workspace_admin probe failed; failing closed (404)");
            return Err(resource_not_found_page());
        }
    }
    let workspace_name = match state.store.resolve_active_workspace(user.user_id).await {
        Ok(Some((_id, name))) => name,
        _ => return Err(resource_not_found_page()),
    };
    Ok((user, workspace_name))
}

/// Render the member-invite form (with an optional inline error), attaching the
/// optional freshly-minted CSRF cookie so a first visitor's POST has a matching pair.
fn render_form(
    csrf_token: &str,
    workspace_name: &str,
    error: Option<&str>,
    set_cookie: Option<String>,
    nav: crate::nav::NavContext,
) -> Response {
    let body = MemberInviteForm {
        csrf_token: csrf_token.to_string(),
        workspace_name: workspace_name.to_string(),
        error: error.map(str::to_string),
        nav,
    }
    .render()
    .expect("member_invite_form.html renders");
    let mut resp = Html(body).into_response();
    if let Some(cookie) = set_cookie {
        if let Ok(value) = HeaderValue::from_str(&cookie) {
            resp.headers_mut().insert(SET_COOKIE, value);
        }
    }
    resp
}

/// Reuse the request's existing double-submit `foundry_csrf` cookie when present,
/// else mint one (mirrors `instance_admin::ensure_csrf_cookie`).
fn ensure_csrf_cookie(state: &AppState, headers: &HeaderMap) -> (String, Option<String>) {
    let existing = headers
        .get(COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(extract_csrf_cookie);
    if let Some(token) = existing {
        return (token, None);
    }
    let token = generate_token();
    let cookie = build_csrf_cookie(&token, state.session_cookie_secure);
    (token, Some(cookie))
}
