//! Instance super-admin web surface — `/admin/instance/…` (web-provisioning-flow).
//!
//! A NEW WEB DRIVING ADAPTER over the ALREADY-SHIPPED `Services::provision_workspace`
//! use-case + `is_instance_admin` authz (the CLI legs shipped in
//! us-mwt-slice-06-provision-and-prove; this is the browser surface CLI-first v1
//! deferred — multi-workspace-provisioning ADR-002 D2 → realised HERE).
//!
//! Mounted in `build_router` ALONGSIDE the HTML routes (so under
//! `csrf::csrf_middleware` + `session_layer` — NOT the CSRF-exempt `/api/v1`
//! mount). The super-admin is a browser human, so the session cookie +
//! double-submit `_csrf` field both apply (ADR-002 / G5).
//!
//! Step 01-01 implements the WALKING SKELETON: the thinnest end-to-end web
//! vertical proving a signed-in super-admin can provision a NEW isolated
//! workspace from the browser:
//!   - `POST /admin/instance/workspaces` (`submit_provision`): the
//!     `require_instance_admin` session gate (the web analogue of the CLI's
//!     fail-closed `is_instance_admin` gate — a non-super-admin / signed-out
//!     caller gets the SHIPPED non-enumerable uniform 404, ADR-002); parse the
//!     form (workspace name + first-admin email) with a valid `_csrf`; call the
//!     SHIPPED `Services::provision_workspace`; email the first-admin invite
//!     link best-effort and render the full success page reporting the new
//!     workspace id + the first-admin invite link.
//!
//! The instance dashboard GET (01-02), the grant surface (01-03/04), the
//! non-enumerable refusal matrix (02-xx), and the legacy-route retirement (03-01)
//! are LATER steps — not implemented here.
//!
//! LAYER-1e (ADR-004 / D6): this file is INSTANCE-scoped, not tenant-scoped — it
//! legitimately drives the super-admin provisioning path that creates a brand-new
//! workspace id (it does not scope a tenant query by a request-parsed workspace
//! id). Its stem is on the `xtask/src/check_arch/` tenant-scoping allow-list.

use crate::bootstrap::{resource_not_found_page, SessionUser};
use crate::csrf::{build_csrf_cookie, generate_token};
use crate::session::SESSION_KEY_USER_ID;
use crate::views::{
    InstanceDashboardPage, InstanceGrantConfirmedFragment, InstanceProjectRowView,
    InstanceProvisionedFragment, InstanceWorkspaceHeadView, InstanceWorkspaceRow,
};
use crate::AppState;
use askama::Template;
use axum::extract::State;
use axum::http::header::{COOKIE, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use foundry_core::{WorkspaceName, WorkspaceNameError};
use foundry_services::provisioning::ProvisionRequest;
use foundry_services::ServiceError;
use secrecy::SecretString;
use serde::Deserialize;
use tower_sessions::Session;

/// How long a freshly-provisioned first-admin invite is valid. Mirrors the CLI
/// provisioning leg (`admin_cli.rs` — `now + 7 days`).
const INVITE_TTL_DAYS: i64 = 7;

/// The web provision form: a workspace `name` + the first admin's `email`. The
/// double-submit `_csrf` token is enforced by the surrounding `csrf_middleware`
/// BEFORE this handler runs; the field is accepted (and ignored) here.
#[derive(Debug, Deserialize)]
pub struct ProvisionForm {
    pub name: String,
    pub email: String,
    #[serde(rename = "_csrf", default)]
    _csrf: Option<String>,
}

/// `GET /admin/instance/workspaces` — the instance super-admin DASHBOARD: the
/// full-page (no-JS) entry point of the surface (web-provisioning-flow 01-02,
/// ADR-001 / D1). Resolves the signed-in INSTANCE super-admin from the session
/// (`require_instance_admin`); a signed-out caller is sent to sign in, and a
/// signed-in non-super-admin gets the SHIPPED non-enumerable uniform 404
/// (`resource_not_found_page`, ADR-002 as amended) — byte-identical to a never-existed path. On a pass it renders the
/// existing-workspace list (the thin `list_workspaces` read, D4) plus BOTH
/// state-changing forms (provision + grant), each carrying the double-submit
/// `_csrf` field the surrounding `csrf_middleware` enforces on the POST.
pub async fn show_dashboard(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
) -> Response {
    let user = match require_instance_admin(&state, &session).await {
        Ok(user) => user,
        Err(refusal) => return refusal,
    };
    render_dashboard(&state, &user, &headers, ProvisionFormEcho::blank()).await
}

/// What the Provision form shows: blank on the GET; on a refused name, the
/// rule's copy plus the name and email exactly as submitted
/// (instance-workspace-name-rule D9/DDD-8).
struct ProvisionFormEcho {
    error: Option<String>,
    name: String,
    email: String,
}

impl ProvisionFormEcho {
    fn blank() -> Self {
        Self {
            error: None,
            name: String::new(),
            email: String::new(),
        }
    }

    fn refused(form: ProvisionForm, err: WorkspaceNameError) -> Self {
        Self {
            error: Some(err.to_string()),
            name: form.name,
            email: form.email,
        }
    }

    /// 422 when the form carries a refusal, 200 otherwise.
    fn status(&self) -> StatusCode {
        if self.error.is_some() {
            StatusCode::UNPROCESSABLE_ENTITY
        } else {
            StatusCode::OK
        }
    }
}

/// The ONE dashboard page assembly, shared by the GET and the 422 re-render of
/// a refused provision, so the refusal page cannot drift from the dashboard.
/// The caller has already passed `require_instance_admin`.
async fn render_dashboard(
    state: &AppState,
    user: &SessionUser,
    headers: &HeaderMap,
    provision: ProvisionFormEcho,
) -> Response {
    let (csrf, set_cookie) = ensure_csrf_cookie(state, headers);
    let mut projects_by_workspace = match state.store.list_projects_for_instance().await {
        Ok(rows) => group_project_rows_by_workspace(rows, &csrf),
        Err(err) => return internal_error("list_projects_for_instance", err),
    };
    let workspaces = match state.store.list_workspaces().await {
        Ok(rows) => rows
            .into_iter()
            .map(|(id, name)| InstanceWorkspaceRow {
                workspace_id: id.to_string(),
                head: workspace_head_view(id, name, csrf.clone()),
                projects: projects_by_workspace.remove(&id).unwrap_or_default(),
            })
            .collect(),
        Err(err) => return internal_error("list_workspaces", err),
    };
    // The caller already passed the fail-closed instance-admin gate
    // (`require_instance_admin`), so the rail's Instance-admin item is present (true);
    // the footer sign-out form reuses the SAME `csrf` double-submit token minted for
    // the provision/grant forms above (04-03).
    let nav = crate::nav::NavContext::home_for(
        state,
        user.user_id,
        user.workspace_id,
        true,
        csrf.clone(),
    )
    .await;
    let status = provision.status();
    let page = InstanceDashboardPage {
        csrf,
        workspaces,
        nav,
        provision_error: provision.error,
        provision_name: provision.name,
        provision_email: provision.email,
    };
    match page.render() {
        Ok(html) => {
            let mut resp = html_with_optional_cookie(html, set_cookie);
            *resp.status_mut() = status;
            resp
        }
        Err(err) => internal_error("render instance_dashboard", err),
    }
}

/// Group the ONE instance-wide project read by workspace (no per-workspace
/// N+1, instance-admin-project-rename 01-01); the per-workspace name order
/// falls out of the query's `ORDER BY p.name`.
fn group_project_rows_by_workspace(
    rows: Vec<foundry_store::InstanceProjectRow>,
    csrf: &str,
) -> std::collections::HashMap<uuid::Uuid, Vec<InstanceProjectRowView>> {
    let mut by_workspace: std::collections::HashMap<uuid::Uuid, Vec<InstanceProjectRowView>> =
        std::collections::HashMap::new();
    for row in rows {
        let workspace_id = row.workspace_id;
        by_workspace
            .entry(workspace_id)
            .or_default()
            .push(project_row_view(row, csrf.to_string()));
    }
    by_workspace
}

/// Adapt one store row + the request's CSRF token into the row partial's
/// view-model — the SAME shape whether rendered by the dashboard loop or
/// returned verbatim as the rename-success fragment (the one-partial rule).
fn project_row_view(
    row: foundry_store::InstanceProjectRow,
    csrf: String,
) -> InstanceProjectRowView {
    InstanceProjectRowView {
        project_id: row.project_id.to_string(),
        name: row.name,
        key_prefix: row.key_prefix,
        team_name: row.team_name,
        csrf,
    }
}

/// The workspace row's head view-model — the SAME shape whether rendered by the
/// dashboard loop or returned bare as the rename's 200 fragment (DDD-7).
fn workspace_head_view(
    workspace_id: uuid::Uuid,
    name: String,
    csrf: String,
) -> InstanceWorkspaceHeadView {
    InstanceWorkspaceHeadView {
        workspace_id: workspace_id.to_string(),
        name,
        csrf,
    }
}

/// Assemble the 200 HTML response, attaching the freshly-minted double-submit
/// CSRF cookie when `ensure_csrf_cookie` produced one.
fn html_with_optional_cookie(html: String, set_cookie: Option<String>) -> Response {
    let mut resp = Html(html).into_response();
    if let Some(cookie) = set_cookie {
        if let Ok(value) = HeaderValue::from_str(&cookie) {
            resp.headers_mut().insert(SET_COOKIE, value);
        }
    }
    resp
}

/// `POST /admin/instance/workspaces` — provision a NEW isolated workspace + first
/// admin from the browser (US-MWT07 web leg, walking skeleton).
///
/// CSRF is enforced by the surrounding `csrf::csrf_middleware` (a POST with no
/// valid `_csrf` is refused BEFORE this handler runs — ADR-002 / G5). The handler
/// resolves the signed-in INSTANCE super-admin from the session
/// (`require_instance_admin`); a signed-out caller is sent to sign in, and a
/// signed-in non-super-admin gets the SHIPPED non-enumerable uniform 404
/// (`resource_not_found_page`, ADR-002 as amended) — byte-identical to a never-existed path.
/// On a pass it drives the SHIPPED `Services::provision_workspace` use-case (which
/// re-checks `is_instance_admin`, defence-in-depth), emails the first-admin invite
/// link best-effort (the member-invite idiom — a delivery problem never fails the
/// provision), and renders the full success page carrying the new workspace id +
/// the first-admin invite link.
pub async fn submit_provision(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    axum::extract::Form(form): axum::extract::Form<ProvisionForm>,
) -> Response {
    let admin = match require_instance_admin(&state, &session).await {
        Ok(user) => user,
        Err(refusal) => return refusal,
    };
    // The name is looked at only AFTER the authz gate, so a non-admin keeps the
    // uniform 404 whatever the name (D8). A refusal never logs the raw name (DDD-11).
    let workspace_name = match WorkspaceName::try_new(&form.name) {
        Ok(valid) => valid,
        Err(err) => {
            let echo = ProvisionFormEcho::refused(form, err);
            return render_dashboard(&state, &admin, &headers, echo).await;
        }
    };
    let shown_name = workspace_name.as_str().to_string();

    let now = state.clock.now();
    let request = ProvisionRequest {
        acting_user_id: admin.user_id,
        workspace_name,
        admin_email: form.email.trim(),
        admin_password: SecretString::new(generate_initial_password().into()),
        invite_expires_at: now + time::Duration::days(INVITE_TTL_DAYS),
    };

    let services = foundry_services::Services::new(state.store.clone());
    match services.provision_workspace(request).await {
        Ok(provisioned) => {
            let invite_link = match provisioned.invite_id {
                Some(invite_id) => match build_invite_link(&state, invite_id, &provisioned) {
                    Ok(link) => Some(link),
                    Err(err) => return internal_error("sign invite link", err),
                },
                None => None,
            };
            let first_admin_email = form.email.trim().to_string();

            // Email the invite link to the first admin, mirroring the member-invite
            // idiom (`member_invites::submit_invite` / `bootstrap::create_invite`):
            // best-effort — a delivery problem never fails the provision; the link
            // is still rendered for the operator to relay. `workspace_id: Some(..)`
            // arms the suppression gate, and the signed per-(email, workspace)
            // unsubscribe link rides along (recipient-notification-preferences).
            let unsubscribe_line = crate::unsubscribe::unsubscribe_link_line(
                &state,
                &first_admin_email,
                provisioned.workspace_id,
            );
            let body = match &invite_link {
                Some(link) => format!(
                    "You are the first admin of the new {shown_name} Foundry workspace. \
                     Accept the invitation here:\n\n{link}\n\nThis link is valid \
                     for {INVITE_TTL_DAYS} days.{unsubscribe_line}",
                ),
                None => format!(
                    "You are the first admin of the new {shown_name} Foundry workspace. \
                     Sign in with your account and switch to {shown_name}:\n\n\
                     {}/sign-in{unsubscribe_line}",
                    state.public_url.trim_end_matches('/'),
                ),
            };
            let notification = crate::notify::Notification {
                event: crate::notify::NotificationEvent::WorkspaceInvite,
                recipient: first_admin_email.clone(),
                subject: "You are the first admin of a new Foundry workspace".to_string(),
                body,
                workspace_id: Some(provisioned.workspace_id),
            };
            state.notifier.notify(&notification).await;

            // The success page extends `app_shell.html` (the form posts full-page,
            // no htmx), so it needs the shared sidebar carrier + a cookie-matched
            // `_csrf` for the rail's sign-out form — same assembly as the dashboard.
            let (csrf, set_cookie) = ensure_csrf_cookie(&state, &headers);
            let nav = crate::nav::NavContext::home_for(
                &state,
                admin.user_id,
                admin.workspace_id,
                true,
                csrf,
            )
            .await;
            let fragment = InstanceProvisionedFragment {
                workspace_id: provisioned.workspace_id.to_string(),
                workspace_name: shown_name,
                first_admin_email,
                invite_link,
                nav,
            };
            match fragment.render() {
                Ok(html) => html_with_optional_cookie(html, set_cookie),
                Err(err) => internal_error("render instance_provisioned", err),
            }
        }
        // Defence-in-depth: the use-case re-checks the super-admin gate and
        // refuses non-enumerably — collapse to the SAME uniform 404 the session
        // gate returns (no oracle that the surface or target exists).
        Err(ServiceError::Forbidden) | Err(ServiceError::NotFound) => resource_not_found_page(),
        Err(other) => internal_error("provision_workspace", other),
    }
}

/// The web grant form: the operator `email` to grant super-admin. The
/// double-submit `_csrf` token is enforced by the surrounding `csrf_middleware`
/// BEFORE this handler runs; the field is accepted (and ignored) here.
#[derive(Debug, Deserialize)]
pub struct GrantForm {
    pub email: String,
    #[serde(rename = "_csrf", default)]
    _csrf: Option<String>,
}

/// `POST /admin/instance/super-admins` — grant a user INSTANCE super-admin from
/// the browser (web-provisioning-flow 01-03, ADR-001 / D1; ADR-004 reuse).
///
/// CSRF is enforced by the surrounding `csrf::csrf_middleware` (a POST with no
/// valid `_csrf` is refused BEFORE this handler runs — ADR-002 / G5). The handler
/// resolves the signed-in INSTANCE super-admin from the session
/// (`require_instance_admin`); a signed-out caller is sent to sign in, and a
/// signed-in non-super-admin gets the SHIPPED non-enumerable uniform 404
/// (`resource_not_found_page`, ADR-002 as amended) — byte-identical to a never-existed path.
///
/// On a pass it drives the SHIPPED grant path verbatim (the CLI's proven backend
/// legs): resolve the operator by email (`user_id_by_email`), then record the
/// grant via the idempotent `grant_instance_admin` (`INSERT … ON CONFLICT DO
/// NOTHING`). It renders a NON-COMMITTAL confirmation fragment: the SAME response
/// whether or not the email matched a real user (D2 (g) — the grant form is not a
/// user-enumeration oracle), so an unknown email is a silent no-op confirmed
/// identically.
pub async fn submit_grant(
    State(state): State<AppState>,
    session: Session,
    axum::extract::Form(form): axum::extract::Form<GrantForm>,
) -> Response {
    if let Err(refusal) = require_instance_admin(&state, &session).await {
        return refusal;
    }

    let email = form.email.trim().to_string();
    let email_lower = email.to_ascii_lowercase();

    // Resolve the operator by email, then grant. An unknown email is a silent
    // no-op (no enumeration oracle): we render the SAME confirmation either way.
    match state.store.user_id_by_email(&email_lower).await {
        Ok(Some(operator_id)) => {
            if let Err(err) = state.store.grant_instance_admin(operator_id).await {
                return internal_error("grant_instance_admin", err);
            }
        }
        Ok(None) => {}
        Err(err) => return internal_error("user_id_by_email", err),
    }

    let fragment = InstanceGrantConfirmedFragment { email };
    match fragment.render() {
        Ok(html) => Html(html).into_response(),
        Err(err) => internal_error("render instance_grant_confirmed", err),
    }
}

// ----------------------------------------------------------------- internals

/// Resolve the signed-in INSTANCE super-admin from the session (the web analogue
/// of the CLI's fail-closed `is_instance_admin` gate). A signed-out visitor gets
/// the redirect to sign in; a signed-in user who is not an `instance_admins` row
/// gets the SHIPPED non-enumerable uniform 404 (ADR-002 as amended 2026-12-22). A session-store ERROR fails
/// closed identically but is logged so an operator can tell a broken store from
/// ordinary non-admin traffic (mirrors `admin_tokens::resolve_admin`).
pub(crate) async fn require_instance_admin(
    state: &AppState,
    session: &Session,
) -> Result<SessionUser, Response> {
    let user = match session.get::<SessionUser>(SESSION_KEY_USER_ID).await {
        Ok(Some(user)) => user,
        Ok(None) => return Err(crate::session::sign_in_redirect()),
        Err(err) => {
            tracing::warn!(
                error = %err,
                "session store error resolving super-admin for /admin/instance; failing closed (404)"
            );
            return Err(resource_not_found_page());
        }
    };
    match state.store.is_instance_admin(user.user_id).await {
        Ok(true) => Ok(user),
        Err(err) => {
            tracing::warn!(
                error = %err,
                "is_instance_admin probe failed; failing closed (404)"
            );
            Err(resource_not_found_page())
        }
        Ok(false) => Err(resource_not_found_page()),
    }
}

/// Build the (informational) first-admin invite link from the provisioned invite
/// row, mirroring the CLI provisioning leg (`admin_cli.rs`): the signed
/// `/invites/accept?id=…&sig=…` URL rooted at `state.public_url`. Per D5 the link
/// is RENDERED for the operator to relay — there is NO accept route in v1.
fn build_invite_link(
    state: &AppState,
    invite_id: uuid::Uuid,
    provisioned: &foundry_services::provisioning::Provisioned,
) -> Result<String, foundry_auth::AuthError> {
    let token = foundry_auth::InviteToken::new(
        invite_id,
        provisioned.invite_expires_at,
        &state.session_secret,
    )?;
    Ok(format!(
        "{}/invites/accept?id={}&sig={}",
        state.public_url.trim_end_matches('/'),
        invite_id,
        urlencoding::encode(&token.signature),
    ))
}

/// A random initial credential for the provisioned first admin. The first admin
/// resets it by accepting the emitted invite link; it is never shown to the
/// super-admin (it exists only so the admin row is well-formed). Mirrors the
/// CLI's `generate_provisioning_password`.
fn generate_initial_password() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Reuse the request's existing double-submit `foundry_csrf` cookie when present,
/// else mint one (mirrors `admin_tokens::ensure_csrf_cookie`). The returned token
/// is rendered into the dashboard forms' hidden `_csrf` field; the optional cookie
/// is attached to the response so a fresh visitor's first POST has a matching pair.
fn ensure_csrf_cookie(state: &AppState, headers: &HeaderMap) -> (String, Option<String>) {
    let existing = headers
        .get(COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(crate::csrf::extract_csrf_cookie);
    if let Some(token) = existing {
        return (token, None);
    }
    let token = generate_token();
    let cookie = build_csrf_cookie(&token, state.session_cookie_secure);
    (token, Some(cookie))
}

fn internal_error<E: std::fmt::Display>(label: &str, err: E) -> Response {
    tracing::error!(error = %err, "{label} failed");
    (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response()
}

// ===========================================================================
// instance-admin-project-rename — the rename write surface
// (`docs/feature/instance-admin-project-rename/design/component-boundaries.md`).
//
// Mounted in `build_router` ALONGSIDE the other `/admin/instance/…` routes (so
// UNDER `csrf::csrf_middleware` + `session_layer` — never the CSRF-exempt
// `/api/v1` mount; D5). The handler owns the HTTP mapping ONLY (copy +
// status); classification is service-owned (`foundry_services::projects`).
// ===========================================================================

/// The rename form: the new display `name`. The double-submit `_csrf` token is
/// enforced by the surrounding `csrf_middleware` BEFORE this handler runs; the
/// field is accepted (and ignored) here.
#[derive(Debug, Deserialize)]
pub struct RenameForm {
    pub name: String,
    #[serde(rename = "_csrf", default)]
    _csrf: Option<String>,
}

/// `POST /admin/instance/projects/{project_id}/rename` — correct a project's
/// display name in place (US-IAPR-02/03). Display name ONLY: slug, board and
/// report URLs, key_prefix, and issue keys are byte-identical before and after
/// (D1 / ADR-PROJECT-RENAME-001).
///
/// The path is `Path<String>`, parsed to `Uuid` IN the handler: a malformed id
/// renders the SAME uniform 404 as a non-admin — no 400-vs-404 enumeration
/// oracle (axum's default `Path<Uuid>` rejection would leak a 400). Success
/// and no-op both answer 200 with the bare row partial (one-partial rule);
/// validation refusals answer 422 with the bare `ErrorFragment` (marker
/// `project-rename-error`) carrying the D4 copy verbatim.
pub async fn submit_project_rename(
    State(state): State<AppState>,
    axum::extract::Path(project_id): axum::extract::Path<String>,
    session: Session,
    headers: HeaderMap,
    axum::extract::Form(form): axum::extract::Form<RenameForm>,
) -> Response {
    let admin = match require_instance_admin(&state, &session).await {
        Ok(user) => user,
        Err(refusal) => return refusal,
    };
    let Ok(project_id) = project_id.parse::<uuid::Uuid>() else {
        return resource_not_found_page();
    };
    let services = foundry_services::Services::new(state.store.clone());
    let outcome = services
        .rename_project(foundry_services::projects::RenameProjectRequest {
            acting_user_id: admin.user_id,
            project_id,
            new_name: &form.name,
        })
        .await;
    use foundry_services::projects::{RenameOutcome, RenameProjectError};
    match outcome {
        // Quiet no-op and real rename render the SAME re-mounted row (D4).
        Ok(RenameOutcome::Renamed { .. }) | Ok(RenameOutcome::NoOp { .. }) => {
            render_project_row_fragment(&state, &headers, project_id).await
        }
        // Defence-in-depth refusals and unknown ids collapse to the SAME
        // uniform 404 the session gate returns (no enumeration oracle, D5).
        Err(RenameProjectError::Forbidden) | Err(RenameProjectError::NotFound) => {
            resource_not_found_page()
        }
        // The copy's one home is ProjectNameError's Display (DDD-4): never
        // match a rule variant here, so a new arm reaches this door unedited.
        Err(RenameProjectError::InvalidName(err)) => {
            rename_error_fragment(PROJECT_RENAME_ERROR_MARKER, &err.to_string())
        }
        Err(RenameProjectError::Store(err)) => internal_error("rename_project", err),
    }
}

// ===========================================================================
// instance-admin-workspace-rename — the workspace rename write surface
// (feature-delta.md DESIGN DDD-1/7/8). Same mount and HTTP-only mapping as the
// project rename above; classification is service-owned
// (`foundry_services::workspaces`).
// ===========================================================================

/// `POST /admin/instance/workspaces/{workspace_id}/rename` — correct a
/// workspace's display name in place, with the change on record (US-IAWR-01).
///
/// `Path<String>` parsed to `Uuid` IN the handler: a malformed id, a non-admin,
/// and an unknown id all render the SAME uniform 404 (no enumeration oracle).
/// Success and no-op answer 200 with the bare head partial rendered from the
/// outcome's name (DDD-8, no re-read); validation refusals answer 422 with the
/// bare `ErrorFragment` (marker `workspace-rename-error`) carrying the D3 copy.
pub async fn submit_workspace_rename(
    State(state): State<AppState>,
    axum::extract::Path(workspace_id): axum::extract::Path<String>,
    session: Session,
    headers: HeaderMap,
    axum::extract::Form(form): axum::extract::Form<RenameForm>,
) -> Response {
    let admin = match require_instance_admin(&state, &session).await {
        Ok(user) => user,
        Err(refusal) => return refusal,
    };
    let Ok(workspace_id) = workspace_id.parse::<uuid::Uuid>() else {
        return resource_not_found_page();
    };
    let services = foundry_services::Services::new(state.store.clone());
    let outcome = services
        .rename_workspace(foundry_services::workspaces::RenameWorkspaceRequest {
            acting_user_id: admin.user_id,
            workspace_id,
            new_name: &form.name,
        })
        .await;
    use foundry_services::workspaces::{RenameWorkspaceError, WorkspaceRenameOutcome};
    match outcome {
        Ok(WorkspaceRenameOutcome::Renamed { name })
        | Ok(WorkspaceRenameOutcome::NoOp { name }) => {
            let (csrf, set_cookie) = ensure_csrf_cookie(&state, &headers);
            match workspace_head_view(workspace_id, name, csrf).render() {
                Ok(html) => html_with_optional_cookie(html, set_cookie),
                Err(err) => internal_error("render instance_workspace_head", err),
            }
        }
        Err(RenameWorkspaceError::Forbidden) | Err(RenameWorkspaceError::NotFound) => {
            resource_not_found_page()
        }
        // The copy is the rule's own `Display` (D3/DDD-3): never match a
        // variant here, so a new refusal reaches this door with no edit.
        Err(RenameWorkspaceError::InvalidName(err)) => {
            rename_error_fragment(WORKSPACE_RENAME_ERROR_MARKER, &err.to_string())
        }
        Err(RenameWorkspaceError::Store(err)) => internal_error("rename_workspace", err),
    }
}

/// Re-render the ONE row partial (`partials/instance_project_row.html`) as the
/// 200 success fragment — the SAME partial the dashboard loop renders, name
/// freshly read, form re-mounted with a `_csrf` token via `ensure_csrf_cookie`.
/// Reuses the shipped instance-wide listing read (no new store port for a
/// homelab-scale row lookup); a row vanished mid-flight (rename racing a
/// delete) collapses to the uniform 404. A BARE fragment — never `base.html`
/// (double-wrap hazard).
async fn render_project_row_fragment(
    state: &AppState,
    headers: &HeaderMap,
    project_id: uuid::Uuid,
) -> Response {
    let rows = match state.store.list_projects_for_instance().await {
        Ok(rows) => rows,
        Err(err) => return internal_error("list_projects_for_instance", err),
    };
    let Some(row) = rows.into_iter().find(|r| r.project_id == project_id) else {
        return resource_not_found_page();
    };
    let (csrf, set_cookie) = ensure_csrf_cookie(state, headers);
    match project_row_view(row, csrf).render() {
        Ok(html) => html_with_optional_cookie(html, set_cookie),
        Err(err) => internal_error("render instance_project_row", err),
    }
}

/// The byte-stable scraper markers of the two rename surfaces' 422 fragments.
const PROJECT_RENAME_ERROR_MARKER: &str = "project-rename-error";
const WORKSPACE_RENAME_ERROR_MARKER: &str = "workspace-rename-error";

/// The 422 refusal: the SHARED bare `error_fragment.html` parameterized with
/// the surface's byte-stable marker (form-errors.js routes it into the
/// submitting row's `[data-error-slot]`, D6).
fn rename_error_fragment(marker: &str, message: &str) -> Response {
    let body = crate::views::ErrorFragment {
        fragment_marker: marker.to_string(),
        message: message.to_string(),
    }
    .render()
    .expect("error_fragment.html renders from a fully-resolved, infallible view-model");
    (StatusCode::UNPROCESSABLE_ENTITY, Html(body)).into_response()
}

/// In-crate unit tests for the two PURE response-assembly helpers (the
/// `board_render_tests` precedent — no `AppState`, no store). Added by DELIVER
/// Phase 5 mutation testing: both helpers' no-op `Default::default()` mutants
/// survived the unit layer because their contracts (the 422 fragment shape and
/// the cookie-attach rule) were pinned only by the slow acceptance lane — the
/// @real-io trap. The full HTTP mapping stays acceptance-pinned (@iapr).
#[cfg(test)]
mod response_helper_tests {
    use super::*;

    async fn body_string(resp: Response) -> String {
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .expect("read response body");
        String::from_utf8(bytes.to_vec()).expect("utf-8 body")
    }

    /// The rename refusal is a 422 BARE fragment carrying the byte-stable
    /// `project-rename-error` marker (form-errors.js routes it into the row's
    /// `[data-error-slot]`, D6) and the exact copy the handler chose.
    #[tokio::test]
    async fn rename_error_fragment_is_a_422_with_marker_and_copy() {
        let copy = foundry_core::ProjectNameError::Empty.to_string();
        let resp = rename_error_fragment(PROJECT_RENAME_ERROR_MARKER, &copy);
        assert_eq!(
            resp.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "a validation refusal must answer 422"
        );
        let body = body_string(resp).await;
        assert!(
            body.contains(r#"data-hx-fragment="project-rename-error""#),
            "the fragment must carry the byte-stable scraper marker; body was:\n{body}"
        );
        assert!(
            body.contains(&copy),
            "the fragment must carry the handler's copy verbatim; body was:\n{body}"
        );
    }

    /// The 200 assembly carries the rendered html and attaches SET_COOKIE
    /// exactly when `ensure_csrf_cookie` minted one.
    #[tokio::test]
    async fn html_with_optional_cookie_carries_html_and_attaches_cookie_iff_minted() {
        let minted = html_with_optional_cookie(
            "<div data-project-row>row</div>".to_string(),
            Some("foundry_csrf=abc; Path=/".to_string()),
        );
        assert_eq!(minted.status(), StatusCode::OK);
        assert_eq!(
            minted
                .headers()
                .get(SET_COOKIE)
                .and_then(|v| v.to_str().ok()),
            Some("foundry_csrf=abc; Path=/"),
            "a freshly-minted CSRF cookie must be attached"
        );
        assert!(
            body_string(minted)
                .await
                .contains("<div data-project-row>row</div>"),
            "the response body must be the rendered html"
        );

        let reused = html_with_optional_cookie("<div>row</div>".to_string(), None);
        assert!(
            reused.headers().get(SET_COOKIE).is_none(),
            "no cookie was minted, so none may be attached"
        );
        assert!(
            body_string(reused).await.contains("<div>row</div>"),
            "the response body must still be the rendered html"
        );
    }
}
