//! foundry-app library — composition root pieces that need to be
//! reused by binary + acceptance harness.
//!
//! Slice 1 surface:
//! - [`AppState`] — shared state passed to handlers.
//! - [`build_router`] — pure router construction (testable).
//! - [`mint_bootstrap_if_needed`] — the startup hook that drives US-01.
//! - `/bootstrap` GET/POST — admin claim flow (US-05 scenarios 1-3).
//! - `/invites` POST — generate a shareable invite link (US-05 scenario 4).
//! - `/dashboard` GET — minimal post-claim landing (US-05 scenario 1 redirect target).

#![forbid(unsafe_code)]
#![deny(clippy::all)]

pub mod admin_cli;
pub mod admin_tokens;
pub mod api_docs;
pub mod attachments;
pub mod bootstrap;
pub mod clock;
pub mod comments;
pub mod csrf;
pub mod email_stop;
pub mod events;
pub mod instance_admin;
pub mod integrations;
pub mod integrations_cli;
pub mod invites_accept;
// bulk-move-issues: the bulk move form's POST handler.
pub mod issue_move;
pub mod issues;
pub mod keyboard;
pub mod lanes;
pub mod member_invites;
pub mod metrics_server;
pub mod nav;
pub mod notify;
pub mod oidc;
pub mod project_switcher;
pub mod projects;
pub mod rate_limit;
pub mod reset_password;
pub mod session;
pub mod signin;
pub mod teams;
pub mod unsubscribe;
pub mod views;
pub mod work_page;
pub mod work_project_map;
pub mod work_projects;
pub mod work_sunburst;
pub mod work_view;
pub mod workspace_members;
pub mod workspace_owner;

// release-version-footer US-RVF-02 — AC-5/AC-6/DDD-5 unit examples (DISTILL
// scaffold; DELIVER wires the `include!` seam over build.rs, DDD-12).
#[cfg(test)]
mod build_stamp_tests;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use foundry_realtime::EventPayload;
use foundry_store::Store;
use secrecy::{ExposeSecret, SecretString};
#[cfg(any(test, feature = "test-support"))]
use std::path::PathBuf;
#[cfg(any(test, feature = "test-support"))]
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
#[cfg(any(test, feature = "test-support"))]
use std::sync::Mutex;
use tokio::sync::broadcast;

/// Default SSE heartbeat interval (`:keepalive\n\n` comment lines)
/// so load balancers do not idle-kill a long-lived stream. Production
/// default is 25s per realtime-roadmap.md; the acceptance harness
/// overrides via `SSE_HEARTBEAT_MS_OVERRIDE` for the heartbeat
/// scenario in US-09.
pub const DEFAULT_SSE_HEARTBEAT_MS: u64 = 25_000;

pub use clock::{Clock, SystemClock};
pub use notify::{
    build_notifier, AllowAllSuppression, DeliveryError, DeliveryOutcome, EmailApiConfig,
    EmailApiProvider, LogProvider, Notification, NotificationEvent, NotificationProvider, Notifier,
    ProviderKind, SmtpConfig, SmtpProvider, StoreSuppression, SuppressionError, SuppressionPolicy,
    WebhookConfig, WebhookProvider, NOTIFICATION_DELIVERIES_METRIC,
    NOTIFICATION_SUPPRESSIONS_METRIC,
};

#[derive(Clone)]
pub struct AppState {
    pub store: Arc<Store>,
    pub session_secret: Arc<SecretString>,
    /// Feature A (US-W05b, ADR-W02) — the Ed25519 machine-token verifier,
    /// built at boot from `MACHINE_TOKEN_PUBLIC_KEYS` exactly as
    /// `session_secret` is built from `SESSION_SECRET`. Holds a SET of
    /// public keys to support overlapping-key rotation; tries each. The
    /// per-request bearer extractor (02-03, foundry-api) reads it via
    /// `FromRef`. Always present (every binary verifies).
    pub machine_token_verifier: Arc<foundry_auth::MachineTokenVerifier>,
    /// machine-token-admin-ux (US-MT00, ADR-MT01/DD1) — the OPTIONAL Ed25519
    /// SIGNER. `Some` ⇒ this binary is an ISSUER (the mint surface is offered);
    /// `None` ⇒ verifier-only (mint disabled + UI hidden / 403, graceful per
    /// OD1/DD2). Loaded in `main.rs` from `MACHINE_TOKEN_SIGNING_KEY` in the SAME
    /// block that already runs the boot self-test, retained ONLY after the probe
    /// passes (signer.md). NOT exposed via `FromRef`; the `admin_tokens` handler
    /// reads it directly from `State<AppState>` and passes it to
    /// `services.mint_token(signer, …)` (DD4 — confined to the mint call path).
    pub machine_token_signer: Option<Arc<foundry_auth::MachineTokenSigner>>,
    /// keycloak-sso — the OIDC relying party, or `None` when unconfigured.
    /// Mirrors `machine_token_signer`: absent config means the feature is simply
    /// off (no control rendered, both routes refuse), which is how CI and a
    /// contributor's run.sh work with no identity provider. Partial config is
    /// refused at boot instead, in main.rs.
    pub oidc: Option<std::sync::Arc<foundry_oidc::OidcProvider>>,
    pub session_cookie_secure: bool,
    /// Postgres schema where the `session` table lives. `"public"` in
    /// production, a per-scenario name like `"test_s17_ab12"` in the
    /// acceptance harness.
    pub db_schema: String,
    pub public_url: String,
    pub clock: Arc<dyn Clock>,
    /// external-integration-plugins — the integration settings and adapters
    /// (Slack app, secrets key), read per request. Installed at boot from the
    /// environment; the acceptance harness installs a scenario's settings
    /// after start (DISTILL DIST-4).
    pub integrations: integrations::IntegrationsHandle,
    /// The config-selected notification fan-out dispatcher (ADR-001/003).
    /// Replaces the single hard-wired `email` sender: a member action builds one
    /// structured [`notify::Notification`] and calls `notifier.notify(&n)`, which
    /// delivers it best-effort to every active provider. Built at the composition
    /// root by [`notify::build_notifier`] from `NOTIFICATION_PROVIDERS`.
    pub notifier: Arc<Notifier>,
    /// US-TMA05 (NFR-TMA-SEC-07 / OD-TMA-1) — the in-process per-principal
    /// revoke-storm guardrail. A token bucket keyed by the bound `user_id`,
    /// checked on the DELETE token route AFTER auth and BEFORE
    /// `Services::revoke_token`. Derived into the foundry-api adapter via
    /// `FromRef` exactly like `Services` / `machine_token_verifier`, so
    /// foundry-api reads the shared guardrail through the existing seam and
    /// gains no new crate dependency. The bucket reads `self.clock` so its
    /// refill is deterministic under the acceptance harness's `MockClock`.
    /// This is an adapter transport-rate policy, not a domain rule — it lives
    /// in the composition root, never in foundry-services.
    pub revoke_rate_limiter: Arc<rate_limit::RevokeRateLimiter>,
    /// Broadcast channel for realtime events. Cloning the sender is
    /// cheap (Arc inside); each SSE connection subscribes for a fresh
    /// Receiver. The pg-listener task is the sole publisher.
    pub realtime_tx: broadcast::Sender<EventPayload>,
    /// SSE keepalive interval in ms. Defaulted from
    /// `DEFAULT_SSE_HEARTBEAT_MS`; tests override via the harness
    /// helper `support::heartbeat_env::override_heartbeat_ms`.
    pub sse_heartbeat_ms: u64,
    /// US-11 — maximum upload size for issue attachments in MEGABYTES
    /// (NFR-PERF-02). Sourced from the `FILE_UPLOAD_MAX_MB` env var
    /// (default 10). Acceptance uses 10; production deployments may
    /// raise to 50.
    pub file_upload_max_mb: u64,
    /// US-02 (NFR-OBS-02) — test-only health-injection flag. When set,
    /// `/readyz` short-circuits to 503 without touching the real DB
    /// probe. Lets the multi-replica acceptance scenarios simulate
    /// "database unreachable" without poisoning the shared
    /// testcontainers Postgres for sibling scenarios.
    ///
    /// Compiled only under the `test-support` feature (or tests), so
    /// release builds never carry the seam. The production `/readyz`
    /// path remains the real DB round-trip.
    #[cfg(any(test, feature = "test-support"))]
    pub db_unreachable: Arc<AtomicBool>,
    /// US-B01 (error-and-observability.md §"Render-error handling") —
    /// test-only render-injection flag. When set, `GET` of the board view
    /// forces the board template render to return `Err` so the handler can
    /// be observed mapping a render failure to a CLEAN 500 (never a
    /// half-emitted page; an htmx-fragment request gets a 500 fragment).
    /// Mirrors [`Self::db_unreachable`] exactly: an `Arc<AtomicBool>` the
    /// acceptance harness flips per-scenario, compiled only under
    /// `cfg(any(test, feature = "test-support"))` so release builds never
    /// carry the seam.
    #[cfg(any(test, feature = "test-support"))]
    pub force_board_render_failure: Arc<AtomicBool>,
    /// US-04 — optional path to a runtime migrations directory the test
    /// harness has staged (typically a `tempfile::TempDir`). When `Some`,
    /// the boot helper runs migrations via
    /// `foundry_store::run_migrations_from_dir` instead of the compile-
    /// time `migrate!` macro. Production never sets this; the field is
    /// gated behind `test-support` so release builds without the feature
    /// do not carry it.
    #[cfg(any(test, feature = "test-support"))]
    pub test_migrations_dir: Option<PathBuf>,
    /// US-04 — per-replica record of which migration versions THIS
    /// replica observed as newly applied during boot. The "exactly one
    /// replica reports having applied schema update '0099'" assertion
    /// reads this from each replica's AppState. Shared
    /// `Arc<Mutex<MigrationReport>>` so the boot path can populate it
    /// from outside `AppState::clone()`. Released only via
    /// `applied_migration_versions()`.
    #[cfg(any(test, feature = "test-support"))]
    pub applied_migrations: Arc<Mutex<foundry_store::MigrationReport>>,
    /// US-04 — per-replica slow-migration delay in milliseconds. The
    /// boot path forwards this to
    /// `foundry_store::run_migrations_from_dir_with_delay`. Non-zero
    /// values are honoured ONLY when this replica has migration work
    /// to do (i.e. won the advisory-lock race); the loser observes
    /// no-op work and skips the sleep. This models the "winner is
    /// slow / loser blocks on the lock then proceeds" semantic the
    /// US-04 lock-race scenario asserts against.
    #[cfg(any(test, feature = "test-support"))]
    pub test_migration_delay_ms: u64,
}

/// Default upload cap per NFR-PERF-02. The env var overrides this.
pub const DEFAULT_FILE_UPLOAD_MAX_MB: u64 = 10;

/// Expose the shared application-service handle to sub-routers (foundry-api's
/// `/api/v1` group) via axum's `FromRef`, so `foundry_api::routes::<AppState>()`
/// can extract `State<Services>` without foundry-api depending on foundry-app —
/// and WITHOUT foundry-api naming `foundry_store::Store` (the `Services` handle
/// owns the only `Arc<Store>`, the structural fact the `foundry-api ⊀
/// foundry-store` boundary-guard ban enforces). Cloning is an `Arc` clone.
impl axum::extract::FromRef<AppState> for foundry_services::Services {
    fn from_ref(state: &AppState) -> Self {
        foundry_services::Services::new(state.store.clone())
    }
}

/// Feature A (US-W05b) — expose the machine-token verifier to the
/// `foundry-api` bearer extractor (02-03) via `FromRef`, the same way
/// `Arc<Store>` is exposed, so foundry-api need not depend on foundry-app.
impl axum::extract::FromRef<AppState> for Arc<foundry_auth::MachineTokenVerifier> {
    fn from_ref(state: &AppState) -> Self {
        state.machine_token_verifier.clone()
    }
}

/// US-TMA05 — expose the per-principal revoke guardrail to the foundry-api
/// DELETE token handler as the `foundry_api::RevokeRateGuard` driven port via
/// `FromRef`, the same way the verifier is exposed. foundry-api extracts
/// `State<Arc<dyn RevokeRateGuard>>` and never names the concrete bucket, so it
/// depends on neither foundry-app nor a new crate. The guard binds the shared
/// limiter (bucket STATE persists across requests behind its own `Mutex`) to the
/// SHIPPED `clock` seam, so refill is deterministic under the harness MockClock.
impl axum::extract::FromRef<AppState> for Arc<dyn foundry_api::RevokeRateGuard> {
    fn from_ref(state: &AppState) -> Self {
        Arc::new(rate_limit::ClockedRevokeGuard::new(
            state.revoke_rate_limiter.clone(),
            state.clock.clone(),
        ))
    }
}

impl std::fmt::Debug for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState")
            .field("session_cookie_secure", &self.session_cookie_secure)
            .field("public_url", &self.public_url)
            .finish_non_exhaustive()
    }
}

/// Resolve the directory `ServeDir` serves `/static` from.
///
/// The deployed binary runs with the vendored `static/` directory `COPY`'d
/// alongside it (cwd-relative — `docs/feature/htmx-web-tier/design/assets.md`
/// §Dockerfile note), so a plain cwd-relative `static` is preferred when it
/// exists. The in-process acceptance harness, benches, and `cargo test` run
/// with a different cwd (the test package, not `crates/foundry-app/`), so we
/// fall back to the crate-local `static/` resolved at compile time via
/// `CARGO_MANIFEST_DIR`. This keeps ONE serving path correct in both
/// production and test without a runtime env var.
fn static_dir() -> std::path::PathBuf {
    let cwd_relative = std::path::PathBuf::from("static");
    if cwd_relative.is_dir() {
        return cwd_relative;
    }
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("static")
}

/// The `Cache-Control` value for a `/static` asset URL, path-aware so that only
/// content-addressed URLs are cached immutably (see the `build_router` static
/// route comment). App-owned JS under a `…/js/…*.js` path is served at a STABLE,
/// non-content-hashed URL, so it MUST revalidate (`no-cache`) — otherwise an
/// edited handler is pinned stale behind an unchanged URL for up to a year. The
/// content-hashed CSS and the pinned vendored libs keep the long-lived
/// `immutable` header. Match is on `…/js/….js` (robust to whether the nested
/// service sees the `/static` prefix): it targets the app JS directory and never
/// the vendored `/vendor/` libs or the hashed CSS.
fn static_cache_control_value(path: &str) -> &'static str {
    if path.contains("/js/") && path.ends_with(".js") {
        "no-cache"
    } else {
        "public, max-age=31536000, immutable"
    }
}

/// The `Cache-Control` for a `/static` response, given its STATUS as well as
/// its path.
///
/// Only a successful asset may carry a long-lived header. `ServeDir` answers a
/// missing root — or any missing file — with a plain 404, and stamping the
/// path-derived `immutable, max-age=1y` onto that 404 makes every intermediary
/// cache the error for a year at a URL that is, by design, never going to
/// change. That is not hypothetical: a deploy whose image omitted the `static/`
/// directory 404'd every asset, and a CDN pinned those 404s at the
/// content-addressed CSS and vendored-lib URLs. Fixing the origin did not clear
/// them — `cf-cache-status: HIT` kept serving the stale 404 — while the
/// `no-cache` app JS recovered on the next revalidation.
///
/// `no-store` rather than `no-cache` on the error path: there is nothing here
/// worth revalidating, and it is the one value no shared cache will retain.
fn static_cache_control_value_for(status: axum::http::StatusCode, path: &str) -> &'static str {
    if status.is_success() {
        static_cache_control_value(path)
    } else {
        "no-store"
    }
}

/// Axum middleware that stamps the path- and status-aware `Cache-Control`
/// ([`static_cache_control_value_for`]) onto every `/static` response.
async fn static_cache_control(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let path = req.uri().path().to_owned();
    let mut resp = next.run(req).await;
    let value = static_cache_control_value_for(resp.status(), &path);
    resp.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static(value),
    );
    resp
}

#[cfg(test)]
mod static_cache_policy_tests {
    use super::static_cache_control_value;

    #[test]
    fn app_js_revalidates_while_hashed_css_and_vendored_libs_stay_immutable() {
        // The bug this guards: `/static/js/board-dnd.js` was served
        // `immutable, max-age=1y` at a non-content-hashed URL, so an edited
        // handler was pinned stale in the browser for a year. App JS must
        // revalidate so JS changes reach browsers.
        assert_eq!(
            static_cache_control_value("/static/js/board-dnd.js"),
            "no-cache"
        );
        // Content-hashed CSS + pinned vendored libs stay long-lived immutable
        // (their URLs are content-addressed / version-pinned).
        assert!(
            static_cache_control_value("/static/css/foundry.64177327.css").contains("immutable")
        );
        assert!(static_cache_control_value("/static/vendor/htmx.min.js").contains("immutable"));
    }

    #[test]
    fn an_error_response_is_never_cached_however_immutable_its_path_looks() {
        use super::static_cache_control_value_for;
        use axum::http::StatusCode;

        // The bug this guards: the header was chosen from the PATH alone and
        // stamped regardless of status, so a 404 at a content-addressed URL
        // went out as `immutable, max-age=1y`. A deploy whose image omitted the
        // static/ directory 404'd every asset, and a CDN pinned those 404s for
        // a year at exactly the URLs that can never change to bust the cache.
        // Repairing the origin did not clear them.
        for path in [
            "/static/css/foundry.64177327.css",
            "/static/vendor/htmx.min.js",
            "/static/js/board-dnd.js",
        ] {
            assert_eq!(
                static_cache_control_value_for(StatusCode::NOT_FOUND, path),
                "no-store",
                "a 404 at {path} must not be cacheable"
            );
            assert_eq!(
                static_cache_control_value_for(StatusCode::INTERNAL_SERVER_ERROR, path),
                "no-store",
                "a 5xx at {path} must not be cacheable"
            );
        }

        // A success still gets the full path-aware policy — the fix must not
        // quietly disable immutable caching for the assets that earn it.
        assert!(
            static_cache_control_value_for(StatusCode::OK, "/static/css/foundry.64177327.css")
                .contains("immutable")
        );
        assert_eq!(
            static_cache_control_value_for(StatusCode::OK, "/static/js/board-dnd.js"),
            "no-cache"
        );
    }
}

/// Build the axum router for slice 1.
pub fn build_router(state: AppState) -> Router {
    let session_layer = session::build_session_layer(
        state.store.pool().clone(),
        &state.db_schema,
        state.session_cookie_secure,
    );
    // US-11 attachments: separate sub-router so the per-route
    // DefaultBodyLimit cap rides only on the upload POST and doesn't
    // affect the rest of the surface.
    let attachment_routes = attachments::build_routes(state.clone());
    // Feature B (US-B02 / design/assets.md) — vendored static assets served by
    // the binary itself: pure pre-vendored blobs under
    // `crates/foundry-app/static/` (the vendored htmx `.min.js` + the content-hashed
    // `foundry.<hash>.css`), served via `tower_http::services::ServeDir` (already
    // a dep). Mounted on the base router OUTSIDE the session + CSRF layers —
    // `/static` is GET-only public, non-secret, vendored content that needs no
    // auth. ServeDir refuses `..` traversal by construction (US-B02 traversal
    // @error).
    //
    // Cache policy is PATH-AWARE (`static_cache_control`): `immutable,
    // max-age=1y` is only safe when the URL is content-addressed. It applies to
    // the content-hashed CSS (`foundry.<sha256-prefix>.css` — a CSS edit changes
    // the hash → the filename → the URL, so `immutable` never pins stale CSS,
    // ADR-B03) and the pinned vendored libs. App-owned JS under `…/js/…*.js`
    // lives at a STABLE, non-hashed URL (`/static/js/board-dnd.js`) that does
    // NOT change when its bytes change, so it gets `no-cache` (revalidate)
    // instead — otherwise an edited handler is pinned stale behind an unchanged
    // URL for up to a year (the card-ranking bug: browsers kept running the old
    // `board-dnd.js` and never re-fetched the fixed one). ServeDir supplies
    // ETag/Last-Modified, so revalidation is a cheap conditional GET (304 when
    // unchanged). See VENDOR.md.
    let static_service = tower::ServiceBuilder::new()
        .layer(axum::middleware::from_fn(static_cache_control))
        .service(tower_http::services::ServeDir::new(static_dir()));
    let router = Router::new()
        .nest_service("/static", static_service)
        .merge(attachment_routes)
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz));
    // US-02 test-only long-running endpoint. Compiled only under the
    // `test-support` feature so production builds never expose it.
    // The acceptance crate enables `test-support` (see
    // foundry-acceptance/Cargo.toml); the binary build of `foundry`
    // does not. SIGTERM-drain + in-flight-completes scenarios POST to
    // this endpoint to occupy a request slot for ~3 seconds while
    // other steps run against /readyz / GET /dashboard concurrently.
    #[cfg(any(test, feature = "test-support"))]
    let router = router.route("/__test/slow", get(test_slow));
    router
        .route("/dashboard", get(bootstrap::dashboard))
        .route(work_page::WORK_PAGE_PATH, get(work_page::show))
        .route(work_view::WORK_GRAPH_PATH, get(work_view::show))
        .route(work_projects::WORK_PROJECTS_PATH, get(work_projects::show))
        .route(
            work_projects::WORK_PROJECT_PARENT_PATH,
            post(work_projects::submit_parent),
        )
        .route(
            "/bootstrap",
            get(bootstrap::show_form).post(bootstrap::submit),
        )
        .route("/invites", post(bootstrap::create_invite))
        .route(
            "/sign-in",
            get(signin::show_form).post(signin::submit_signin),
        )
        .route("/sign-out", post(signin::submit_signout))
        // keycloak-sso — the federated door. Mounted HERE beside the PUBLIC
        // /sign-in and /bootstrap (the visitor is signed OUT), so both sit under
        // csrf_middleware + session_layer below. The callback is a GET, so
        // `state` — not the double-submit token — is its request-forgery
        // defence, exactly as the OIDC spec intends.
        .route(oidc::START_PATH, get(oidc::start))
        .route(oidc::CALLBACK_PATH, get(oidc::callback))
        // invite-accept-flow 01-01 (ADR-001/003/004) — the PUBLIC claim-your-account
        // route pair. Mounted HERE, alongside the PUBLIC `/sign-in` + `/bootstrap`
        // (NOT behind the instance-admin gate — the invitee is signed OUT), so it
        // sits UNDER `csrf_middleware` + `session_layer` below: the GET mints the
        // double-submit CSRF cookie (signed-out, like sign-in) and the POST is
        // CSRF-screened before the handler runs. GET verifies the signed
        // `InviteToken` + advisory liveness and renders the set-password form; POST
        // runs the min-12 policy, the one-TX consume+write, the session establish,
        // and the 303 onto the workspace (invites_accept.rs).
        .route(
            "/invites/accept",
            get(invites_accept::show_accept_form).post(invites_accept::submit_accept),
        )
        // recipient-notification-preferences 01-01 (ADR-001/002) — the PUBLIC
        // signed-link unsubscribe pair. Mounted HERE alongside the other PUBLIC
        // signed-out routes so it sits UNDER `csrf_middleware` + `session_layer`
        // below: the GET is non-destructive (renders the state-aware confirm page +
        // mints the double-submit CSRF cookie), the POST is CSRF-screened before the
        // handler writes/clears the opt-out row. A bad token → the uniform
        // non-enumerable refusal (unsubscribe.rs).
        .route(
            "/unsubscribe",
            get(unsubscribe::show_confirm).post(unsubscribe::submit_confirm),
        )
        // external-integration-plugins US-EIP-11 (ADR-EIP-007 decision 5,
        // DDR-16): a project email's signed stop link. The GET confirm changes
        // nothing; the POST confirm is CSRF-checked; the one-click POST is a
        // mail client's (RFC 8058), CSRF-exempt and signature-authenticated.
        .route(
            email_stop::EMAIL_STOP_PATH,
            get(email_stop::show_confirm).post(email_stop::confirm),
        )
        .route(
            email_stop::EMAIL_STOP_ONE_CLICK_PATH,
            post(email_stop::one_click),
        )
        // multi-workspace-tenancy 02-05 (ADR-005) — the multi-membership active-
        // workspace switcher. Mounted HERE so it sits UNDER `csrf_middleware` +
        // `session_layer` below (a real signed-in cookie + double-submit `_csrf`,
        // like every browser POST). Membership-guarded + fail-closed inside the
        // handler (Store::set_active_workspace).
        .route("/workspace/switch", post(session::submit_switch))
        // workspace-member-invites 01-01 (US-01) — the admin-gated member-invite
        // ISSUANCE surface. Mounted HERE on the SHARED layer (UNDER `csrf_middleware`
        // + `session_layer` below) alongside `/admin/tokens` + `/workspace/switch`: a
        // real signed-in `foundry_session` cookie + double-submit `_csrf` apply. The
        // handler gates on the SHIPPED `is_workspace_admin` (D7) — a non-admin /
        // signed-out caller gets the SHIPPED non-enumerable uniform 404 (NFR-1). It
        // resolves the acting workspace from the SESSION (no request-parsed workspace
        // id), so it is LAYER-1e safe (no check_arch allow-list line). The POST
        // inserts the invite (`created_by = the inviter`) + signs + emits the accept
        // link + best-effort email + renders the "invite sent" fragment
        // (member_invites.rs).
        .route(
            "/workspace/invites",
            get(member_invites::show_invite_form).post(member_invites::submit_invite),
        )
        // notification-delivery-providers 06-01 (US-06) — the admin-gated
        // member-removal trigger. Same shared layer (UNDER `csrf_middleware` +
        // `session_layer`): a real signed-in cookie + double-submit `_csrf` apply.
        // Gated INSIDE the handler by the SHIPPED `is_workspace_admin` (signed-out →
        // sign in; non-admin → uniform 404). Deletes the membership + emits ONE
        // `member_removed` notification through `notify()` (member_invites.rs),
        // then answers with the members page below and a notice.
        .route(
            workspace_members::REMOVE_PATH,
            post(member_invites::submit_remove_member),
        )
        // The workspace members page: who belongs to the workspace, with the
        // Remove buttons that post to the door above (workspace_members.rs).
        .route(
            workspace_members::MEMBERS_PATH,
            get(workspace_members::show_members),
        )
        .route(
            "/forgot-password",
            get(signin::show_forgot_form).post(signin::submit_forgot),
        )
        // The other half of that flow. `submit_forgot` has always emailed
        // `{public_url}/reset-password?token=…`; until this route existed the link
        // 404'd, so the feature ended at the inbox. PUBLIC (the user is signed
        // out by definition) and on the same shared layer as `/sign-in` and
        // `/invites/accept`: `csrf_middleware` + `session_layer` apply, so the
        // POST needs the double-submit `_csrf` like every other form.
        .route(
            "/reset-password",
            get(reset_password::show_reset_form).post(reset_password::submit_reset),
        )
        // notification-delivery-providers 06-01 (US-06) — the signed-in
        // account-owner password-change trigger. Same shared layer (UNDER
        // `csrf_middleware` + `session_layer`): a real signed-in cookie +
        // double-submit `_csrf` apply. Writes the new `password_hash` + emits ONE
        // `password_changed` notification through `notify()` (signin.rs).
        .route(
            "/account/password",
            post(signin::submit_change_password),
        )
        // recipient-notification-preferences 05-01 (US-05) — the signed-in
        // per-workspace notification status page. Same shared layer (UNDER
        // `csrf_middleware` + `session_layer`): a real signed-in `foundry_session`
        // cookie applies (a plain GET, no CSRF body). Identity is the SESSION
        // user's ONLY (never a request-supplied email — NFR-6 least-privilege);
        // a signed-out caller gets the SHIPPED non-enumerable uniform 404
        // (unsubscribe.rs::show_notifications).
        .route(
            "/account/notifications",
            get(unsubscribe::show_notifications),
        )
        // recipient-notification-preferences (US-06, ADR-006): the SIGNED-IN
        // resubscribe. Same shared layer (UNDER `csrf_middleware` + `session_layer`):
        // a real signed-in `foundry_session` cookie + double-submit `_csrf` apply.
        // Identity is the SESSION user's ONLY (never a request-supplied email — NFR-6);
        // clears the caller's own `(email_lower, workspace_id)` opt-out row, idempotent
        // (BR-8). A signed-out / non-member caller gets the non-enumerable uniform 404
        // (unsubscribe.rs::resubscribe_notifications).
        .route(
            "/account/notifications/resubscribe",
            post(unsubscribe::resubscribe_notifications),
        )
        // notification-preferences-ui (FR-1/FR-4) — the signed-in settings shell
        // (OD-1 canonical `/account/settings`) hosting the notifications section,
        // plus the NEW signed-in per-workspace MUTE action (OD-3). Same shared
        // layer (UNDER `csrf_middleware` + `session_layer`): the GET is a plain
        // signed-in read (no CSRF body); the mute POST is a double-submit `_csrf`
        // browser POST. Identity is the SESSION user's ONLY (never a request-
        // supplied email — NFR-1 least-privilege); a signed-out / non-member
        // caller gets the SHIPPED non-enumerable uniform 404
        // (unsubscribe.rs::show_settings / mute_notifications).
        .route("/account/settings", get(unsubscribe::show_settings))
        .route(
            "/account/settings/mute",
            post(unsubscribe::mute_notifications),
        )
        // external-integration-plugins US-EIP-10 (ADR-EIP-007): the member's
        // project email choices; CSRF-checked, the SESSION user's only, and a
        // choice for a project they cannot open gets the uniform 404.
        .route(
            integrations::project_emails::PROJECT_EMAILS_PATH,
            post(integrations::project_emails::save),
        )
        .route(
            "/team/{team_slug}/projects/new",
            get(projects::show_create_form),
        )
        .route("/team/{team_slug}/projects", post(projects::submit_create))
        .route(
            "/team/{team_slug}/project/{project_slug}",
            get(projects::show_board),
        )
        // issue-change-history ADR-002 §3 (US-04) — the project change-report
        // page + its `?format=csv` export. Workspace-scoped via the SAME project
        // resolution the board uses; reads `list_project_changes` (one source of
        // truth). UNDER `csrf_middleware` + `session_layer` like the other HTML
        // reads (a plain GET, no CSRF body).
        .route(
            "/team/{team_slug}/project/{project_slug}/report",
            get(projects::show_report),
        )
        // The issue CREATE POST carries a `description` up to
        // DESCRIPTION_MAX_LEN (262144) CHARACTERS (counted with chars(), so the
        // limit is in chars, not bytes). The worst case is the WIDEST char: a
        // 4-byte emoji urlencodes to 12 bytes (`%F0%9F%98%80`), so an at-bound
        // body is ~3.0 MB plus title + `_csrf`. An EXPLICIT, SCOPED per-route
        // DefaultBodyLimit (following the US-11 attachments precedent) sets this
        // endpoint's ceiling to 4 MiB — matching the CSRF buffer cap — WITHOUT
        // broadly loosening the rest of the form surface (sign-in etc. keep
        // axum's default limit). This MUST track CSRF_BODY_BUFFER_MAX_BYTES: a
        // body that clears the outer CSRF buffer would otherwise be rejected here
        // (413) at the `Form` extractor. The earlier 2 MiB reasoned only about
        // 2-byte chars and truncated CJK/emoji descriptions at the char limit.
        // The app-level length guard in `create_issue` still returns a clean 400
        // for anything over the char bound; this limit only bounds raw bytes for
        // DoS safety.
        .route(
            "/team/{team_slug}/project/{project_slug}/issues",
            post(issues::submit_create).layer(DefaultBodyLimit::max(4 * 1024 * 1024)),
        )
        .route(
            "/team/{team_slug}/project/{project_slug}/issues/new",
            get(keyboard::show_new_issue_modal),
        )
        // bulk-move-issues (D1) — the board's move form: `_csrf`, one repeated
        // `issue` field per ticked card and one `target` board address.
        // Mounted HERE, under `csrf::csrf_middleware` + `session_layer`, like
        // every other board POST, so a tokenless post is refused by the
        // pre-handler. Both boards are re-resolved through the membership gate
        // inside the use case, so a stale picker option moves nothing.
        .route(
            "/team/{team_slug}/project/{project_slug}/issues/move",
            post(issue_move::move_issues),
        )
        .route(
            "/team/{team_slug}/project/{project_slug}/search",
            get(keyboard::search_issues),
        )
        .route(
            "/team/{team_slug}/project/{project_slug}/issues/{issue_number}/state",
            post(issues::submit_state_change),
        )
        // board-lane-management (D7/D10) — the lane-delete dialog GET (a SAFE
        // read, no `_csrf`) + the mutating confirm POST (form `_csrf`; the
        // CSRF middleware pre-handler refuses a tokenless POST). Mounted HERE,
        // UNDER `csrf::csrf_middleware` + `session_layer`, like every board
        // surface. Refusals on BOTH verbs are the uniform non-enumerable 404
        // (deliberate 404-vs-403 asymmetry vs `show_board` — DESIGN
        // refinement 4). Lane slugs in the path are immutable identity (D9);
        // handlers resolve them against stored rows, never derive them.
        // RED scaffold handlers (lanes.rs, ADR-025).
        .route(
            "/team/{team_slug}/project/{project_slug}/lanes/{lane_slug}/delete",
            get(lanes::show_delete_lane_dialog).post(lanes::submit_delete_lane),
        )
        // board-lane-overflow-menu — the ⋯ menu's other three items reach here
        // (adr-board-lane-003/-004/-005). Mounted on the SAME layer as the
        // delete route above (UNDER `csrf::csrf_middleware` + `session_layer`):
        // the dialog GETs are safe reads carrying no `_csrf`; the confirm POSTs
        // are mutating htmx forms whose tokenless case the middleware refuses
        // BEFORE these handlers run. Refusals on BOTH verbs are the uniform
        // non-enumerable 404, including an unrecognised `{side}` — which must
        // be indistinguishable from an unknown lane, never a 400, or the pair
        // becomes an enumeration oracle for which lanes a project has (DD6).
        //
        // Mounted at DISTILL as clean-501 RED scaffolds (ADR-025). They are
        // mounted NOW, rather than at DELIVER, precisely so the authz scenarios
        // stay honest: an unrouted path answers the exact uniform 404 those
        // scenarios assert, and would pass for the wrong reason.
        .route(
            "/team/{team_slug}/project/{project_slug}/lanes/{lane_slug}/edit",
            get(lanes::show_edit_lane_dialog).post(lanes::submit_edit_lane),
        )
        .route(
            "/team/{team_slug}/project/{project_slug}/lanes/{lane_slug}/insert/{side}",
            get(lanes::show_insert_lane_dialog).post(lanes::submit_insert_lane),
        )
        // board-lane-reorder — the move confirm. POST-only: a move needs no
        // dialog (D12), so there is deliberately no GET counterpart. Both
        // callers land here — the ⋯ menu's two Move items (hx-post) and the
        // column-header drag (fetch + x-csrf-token) — because one write seam
        // with two callers cannot drift (DDD-8). The destination is named by
        // NEIGHBOUR SLUG in the body, never a numeric position
        // (ADR-BOARD-LANE-006/D7). Mounted at DISTILL as a clean-501 RED
        // scaffold, for the same honesty reason as the two routes above.
        .route(
            "/team/{team_slug}/project/{project_slug}/lanes/{lane_slug}/move",
            post(lanes::submit_move_lane),
        )
        // issue-edit-dialog (ADR-001) — GET the pre-filled edit dialog, POST the
        // save. Same shared layer (UNDER `csrf_middleware` + `session_layer`): the
        // save is a double-submit `_csrf` browser POST, and the no-JS fallback is a
        // native `method="post"` form (so POST, not PATCH). Tenancy is scoped by the
        // resolved acting workspace inside the service (ADR-002); a foreign issue
        // 404s non-enumerably (ADR-003).
        // The issue EDIT POST carries a `description` up to DESCRIPTION_MAX_LEN
        // (262144) chars, exactly like the CREATE POST above — so it needs the
        // SAME explicit 4 MiB per-route ceiling (mirroring the create-route limit)
        // to receive an at-bound 4-byte-char body through the raised CSRF buffer.
        // The app-level guard in `edit_issue_details` still returns a clean 400
        // for anything over the char bound; this only bounds raw bytes.
        .route(
            "/team/{team_slug}/project/{project_slug}/issues/{issue_number}/edit",
            get(issues::show_edit_form)
                .post(issues::submit_edit)
                .layer(DefaultBodyLimit::max(4 * 1024 * 1024)),
        )
        // issue-card-delete (DISTILL scaffold, ADR-025): the GET+POST confirm
        // pair — deliberately NOT the DELETE verb, so the whole path works with
        // scripting disabled (ADR-ISSUE-DELETE-002). Mounted now so a request
        // reaches a handler rather than the 404 fallback; the handlers answer
        // 501 until DELIVER. Covered by the layer-wide csrf_middleware exactly
        // like the edit pair above, with no per-route work.
        .route(
            "/team/{team_slug}/project/{project_slug}/issues/{issue_number}/delete",
            get(issues::show_delete_form).post(issues::submit_delete),
        )
        .route(
            "/team/{team_slug}/project/{project_slug}/events",
            get(events::sse_stream),
        )
        .route(
            "/team/{team_slug}/project/{project_slug}/issues/{issue_number}",
            get(comments::show_issue),
        )
        .route(
            "/team/{team_slug}/project/{project_slug}/issues/{issue_number}/comments",
            post(comments::submit_comment),
        )
        // Slice-5 (US-10 deferred ACs): edit + delete + edit-form + cancel.
        .route(
            "/team/{team_slug}/project/{project_slug}/issues/{issue_number}/comments/{comment_id}/edit",
            get(comments::show_edit_form),
        )
        .route(
            "/team/{team_slug}/project/{project_slug}/issues/{issue_number}/comments/{comment_id}",
            get(comments::show_single_comment)
                .patch(comments::submit_edit_comment)
                .delete(comments::submit_delete_comment),
        )
        .route("/keyboard-help", get(keyboard::show_keyboard_help))
        // machine-token-admin-ux (ADR-MT03/DD5) — the browser admin surface for
        // machine-token issuance + lifecycle. Mounted HERE, ALONGSIDE the HTML
        // routes, so it sits UNDER `csrf::csrf_middleware` + `session_layer`
        // below (double-submit `_csrf` + tower-sessions apply unchanged,
        // NFR-MT-SEC-07) — NOT the CSRF-exempt `/api/v1` mount. Workspace is
        // implicit from the session (OD3). RED scaffold handlers (admin_tokens.rs).
        .route(
            "/admin/tokens",
            get(admin_tokens::show_index).post(admin_tokens::submit_mint),
        )
        .route(
            "/admin/tokens/{jti}/revoke",
            post(admin_tokens::submit_revoke),
        )
        // web-provisioning-flow 01-01 (ADR-001 / D2) — the INSTANCE super-admin
        // provisioning surface. Mounted HERE, ALONGSIDE the HTML routes, so it
        // sits UNDER `csrf::csrf_middleware` + `session_layer` below (a real
        // signed-in `foundry_session` cookie + double-submit `_csrf`, like every
        // browser POST). The `require_instance_admin` session gate inside the
        // handler refuses a signed-out / non-super-admin caller with the SHIPPED
        // non-enumerable uniform 404 (ADR-002). Drives the SHIPPED
        // `Services::provision_workspace` use-case (instance_admin.rs).
        .route(
            "/admin/instance/workspaces",
            get(instance_admin::show_dashboard).post(instance_admin::submit_provision),
        )
        // web-provisioning-flow 01-03 (ADR-001 / D1) — the INSTANCE super-admin
        // grant surface. Same mount (UNDER `csrf_middleware` + `session_layer`):
        // the `require_instance_admin` gate refuses a signed-out / non-super-admin
        // caller with the SHIPPED non-enumerable uniform 404 (ADR-002). Drives the
        // SHIPPED grant path (`user_id_by_email` + idempotent `grant_instance_admin`,
        // the CLI's proven backend legs) and renders a non-committal confirmation
        // fragment (instance_admin.rs).
        .route(
            "/admin/instance/super-admins",
            post(instance_admin::submit_grant),
        )
        // instance-admin-project-rename (D5) — the per-row rename POST. Same
        // mount (UNDER `csrf_middleware` + `session_layer`, mirroring
        // `/admin/tokens/{jti}/revoke`'s verb-suffix shape): the rename form is
        // an htmx mutating trigger carrying the hidden `_csrf` field. The path
        // param is Path<String>, parsed to Uuid IN the handler so a malformed
        // id gets the SAME uniform 404 as a non-admin (no 400 enumeration
        // oracle).
        .route(
            "/admin/instance/projects/{project_id}/rename",
            post(instance_admin::submit_project_rename),
        )
        // instance-admin-workspace-rename (DDD-1/7) — the per-workspace rename
        // POST, beside the project rename: same mount (UNDER `csrf_middleware`
        // + `session_layer`), Path<String> parsed in the handler so a malformed
        // id gets the SAME uniform 404 as a non-admin.
        .route(
            "/admin/instance/workspaces/{workspace_id}/rename",
            post(instance_admin::submit_workspace_rename),
        )
        // team-membership 01-01 (DDD-2): the teams index and a team's members page,
        // on the SHARED layer (UNDER `csrf_middleware` + `session_layer`). Authority
        // is applied inside `foundry_services::teams` (ADR-TEAM-MEMBERSHIP-003);
        // every refusal is the uniform 404 (DDD-5). Tenancy comes only from the
        // session workspace, so these are LAYER-1e safe.
        .route("/teams", get(teams::show_teams).post(teams::submit_create))
        .route("/teams/default", post(teams::submit_default))
        .route(
            "/team/{team_slug}/members",
            get(teams::show_members).post(teams::submit_add),
        )
        .route(
            "/team/{team_slug}/members/{user_id}/role",
            post(teams::submit_role),
        )
        .route(
            "/team/{team_slug}/members/{user_id}/remove",
            post(teams::submit_remove),
        )
        // team-lifecycle 04-02 (DDD-17, ADR-TEAM-LIFECYCLE-003): the rename,
        // `Manage` (an admin or the team's lead), else the uniform 404.
        .route("/team/{team_slug}/rename", post(teams::submit_rename))
        // project-lifecycle 01-04 (DDD-23): a project's rename from the members
        // page, `Manage` read per request (INV-PL-8), else the uniform 404.
        .route(
            "/team/{team_slug}/project/{project_slug}/rename",
            post(teams::submit_project_rename),
        )
        // project-lifecycle 02-06/02-07 (DDD-12/23/27): a project's delete
        // confirm page (read-only) and the delete, `Manage` read per request,
        // else the uniform 404; the delete answers the 200 members page.
        .route(
            "/team/{team_slug}/project/{project_slug}/delete",
            get(teams::show_project_delete).post(teams::submit_project_delete),
        )
        // team-lifecycle 02-02 (DDD-18, ADR-TEAM-LIFECYCLE-004): the delete
        // page and the delete, both `Administer` only, else the uniform 404.
        .route(
            "/team/{team_slug}/delete",
            get(teams::show_delete).post(teams::submit_delete),
        )
        // external-integration-plugins (DESIGN [REF] Driving Ports): the
        // workspace integrations doors (workspace admins) and a project's
        // integrations page (Manage). All under csrf_middleware + session_layer;
        // every refusal is the uniform 404. Slack's return is a GET whose
        // session-held `state` is its request-forgery defence (ADR-EIP-005).
        // instance-integration-setup (US-IIS-01): the instance integrations
        // page, behind `require_instance_admin` (the uniform 404 otherwise).
        .route(
            integrations::handlers::INSTANCE_PATH,
            get(integrations::handlers::show_instance),
        )
        // US-IIS-02: Generate, behind the same guard; carries `_csrf`.
        .route(
            integrations::handlers::SECRETS_KEY_PATH,
            post(integrations::handlers::generate_secrets_key),
        )
        // US-IIS-06: Move, behind the same guard; carries `_csrf`.
        .route(
            integrations::handlers::MOVE_PATH,
            post(integrations::handlers::move_to_secrets_key),
        )
        // US-IIS-07: I-23's replace page and its one control, behind the same
        // guard; the post carries `_csrf` and nothing else.
        .route(
            integrations::handlers::REPLACE_PATH,
            get(integrations::handlers::show_secrets_key_replace)
                .post(integrations::handlers::replace_secrets_key),
        )
        // US-IIS-07 AC 3: I-28's start over page, behind the same guard. Its
        // post, which discards the credentials this Foundry cannot open,
        // lands with that apply.
        .route(
            integrations::handlers::START_OVER_PATH,
            get(integrations::handlers::show_secrets_key_start_over)
                .post(integrations::handlers::start_over_secrets_key),
        )
        // US-IIS-03: save the Slack app, behind the same guard; carries `_csrf`.
        .route(
            integrations::handlers::SLACK_APP_PATH,
            post(integrations::handlers::save_slack_app),
        )
        // US-IIS-05: I-14's confirm page and its one control, behind the same
        // guard; the post carries `_csrf` and nothing else.
        .route(
            integrations::handlers::SLACK_CONFIRM_PATH,
            get(integrations::handlers::show_slack_confirm)
                .post(integrations::handlers::confirm_slack_app),
        )
        // US-IIS-05 AC 3: I-15's remove page and its one control, behind the
        // same guard; the post carries `_csrf` and nothing else.
        .route(
            integrations::handlers::SLACK_REMOVE_PATH,
            get(integrations::handlers::show_slack_remove)
                .post(integrations::handlers::remove_slack_app),
        )
        .route(
            integrations::handlers::WORKSPACE_PATH,
            get(integrations::handlers::show_workspace),
        )
        // workspace-owner (ADR-WO-001 d6): the owner page and its change door,
        // beside the workspace integrations page that links to it. Same shared
        // layer (UNDER `csrf_middleware` + `session_layer`): a real signed-in
        // cookie + double-submit `_csrf` apply. Gated INSIDE the handler on the
        // SHIPPED `is_workspace_admin` — a signed-in non-admin gets the uniform
        // 404, a signed-out visitor the sign-in redirect.
        .route(
            workspace_owner::OWNER_PATH,
            get(workspace_owner::show_owner).post(workspace_owner::submit_owner),
        )
        .route(
            integrations::handlers::SETUP_PATH,
            get(integrations::handlers::show_slack_setup),
        )
        .route(
            integrations::handlers::INSTALL_PATH,
            get(integrations::handlers::start_slack_install),
        )
        .route(
            integrations::handlers::RETURN_PATH,
            get(integrations::handlers::finish_slack_install),
        )
        .route(
            integrations::handlers::MATRIX_CONNECT_PATH,
            post(integrations::handlers::connect_matrix),
        )
        .route(
            integrations::handlers::MATRIX_TEST_PATH,
            post(integrations::handlers::test_matrix),
        )
        .route(
            integrations::handlers::DISCONNECT_PATH,
            get(integrations::handlers::show_slack_disconnect)
                .post(integrations::handlers::disconnect_slack),
        )
        .route(
            integrations::handlers::MATRIX_DISCONNECT_PATH,
            get(integrations::handlers::show_matrix_disconnect)
                .post(integrations::handlers::disconnect_matrix),
        )
        // ADR-EIP-008 d2 and discord-test-connection D1: Discord's three
        // workspace-admin doors.
        .route(
            integrations::handlers::DISCORD_CONNECT_PATH,
            post(integrations::handlers::connect_discord),
        )
        .route(
            integrations::handlers::DISCORD_TEST_PATH,
            post(integrations::handlers::test_discord),
        )
        .route(
            integrations::handlers::DISCORD_DISCONNECT_PATH,
            get(integrations::handlers::show_discord_disconnect)
                .post(integrations::handlers::disconnect_discord),
        )
        // DDR-11: Slack's Events API, signed by Slack (CSRF-exempt: no
        // browser, no cookie; the signature is its forgery defence).
        .route(
            integrations::slack::EVENTS_PATH,
            post(integrations::handlers::slack_events),
        )
        .route(
            "/team/{team_slug}/project/{project_slug}/integrations",
            get(integrations::handlers::show_project),
        )
        // DDR-25: the route form, its preview (asks no vendor, writes nothing),
        // Send test (one K-7 message, no row) and the route save (no send).
        // Manage only.
        .route(
            "/team/{team_slug}/project/{project_slug}/integrations/routes/new",
            get(integrations::handlers::show_new_route),
        )
        .route(
            "/team/{team_slug}/project/{project_slug}/integrations/routes/preview",
            post(integrations::handlers::preview_route),
        )
        .route(
            "/team/{team_slug}/project/{project_slug}/integrations/routes/test",
            post(integrations::handlers::send_test),
        )
        .route(
            "/team/{team_slug}/project/{project_slug}/integrations/routes",
            post(integrations::handlers::create_route),
        )
        // US-EIP-05: a route's delivery history, Manage only.
        .route(
            "/team/{team_slug}/project/{project_slug}/integrations/routes/{route_id}/history",
            get(integrations::handlers::show_route_history),
        )
        // US-EIP-07: pause, resume, edit and delete a route (Manage only),
        // each audited. Delete is a GET dialog plus a POST confirm; every
        // POST carries the double-submit token.
        .route(
            "/team/{team_slug}/project/{project_slug}/integrations/routes/{route_id}/pause",
            post(integrations::handlers::pause_route),
        )
        .route(
            "/team/{team_slug}/project/{project_slug}/integrations/routes/{route_id}/resume",
            post(integrations::handlers::resume_route),
        )
        .route(
            "/team/{team_slug}/project/{project_slug}/integrations/routes/{route_id}/edit",
            get(integrations::handlers::show_edit_route).post(integrations::handlers::edit_route),
        )
        .route(
            "/team/{team_slug}/project/{project_slug}/integrations/routes/{route_id}/delete",
            get(integrations::handlers::show_delete_route)
                .post(integrations::handlers::delete_route),
        )
        .route("/", get(signin::dashboard_root))
        // Non-enumerability (ADR-002, web-provisioning-flow): a path with NO
        // route is refused with the SAME uniform `resource_not_found_page()` the
        // tenancy/instance-admin gates return for a foreign-or-missing resource.
        // Without this, axum's default fallback returns a bare empty-body 404,
        // which DIFFERS from the gated-surface refusal — a body oracle that lets
        // an attacker distinguish "the admin surface exists but you can't reach
        // it" (styled 404 page) from "this path never existed" (empty 404). The
        // fallback collapses both to one byte-identical refusal, so the
        // `/admin/instance/…` signed-out refusal is indistinguishable from a
        // never-existed path (ADR-002 response-mapping contract).
        .fallback(uniform_not_found)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            csrf::csrf_middleware,
        ))
        .layer(session_layer)
        // api-openapi-document slice 03 (DDD-15, DDD-23) — the public API page.
        // Merged AFTER `session_layer` so neither it nor `csrf_middleware` wraps
        // it (it reads no session and sets no cookie), and BEFORE
        // `request_tracking_layer` so it is counted like every route. Its
        // content policy rides on its own route only (ADR-API-OPENAPI-004).
        .merge(api_docs::routes::<AppState>())
        // Feature A (US-W05b) — the JSON `/api/v1` surface contributed by the
        // foundry-api driving adapter (api-contract.md §"Route surface"). It is
        // a PEER of the HTML routes over the shared `foundry-services` seam.
        // Slice 2 mounts it OUTSIDE the session + CSRF layers (auth.md
        // §Coexistence): a machine request carries a bearer JWT and NO cookie,
        // so CSRF-exemption is correct by construction and the foundry-api
        // `MachinePrincipal` extractor authenticates instead. The browser
        // cookie path's session/CSRF behaviour is byte-for-byte unchanged
        // (NFR-WEB-API-SEC-01) — those layers simply do not run on `/api/v1`.
        .merge(foundry_api::routes::<AppState>())
        // Slice 6 (ADR-010) — one tower layer per request emits
        // `http_requests_total{path,method,status}` + the matching
        // duration histogram. Sits at the same tower-stack position as
        // CSRF / session — composes naturally with all existing layers.
        // The layer applies to every routed request uniformly; zero
        // handler-signature changes.
        .layer(metrics_server::request_tracking_layer())
        .with_state(state)
}

/// Router fallback for any unmatched path: the SHIPPED uniform
/// `resource_not_found_page()` (ADR-002 non-enumerability). A never-existed path
/// is refused BYTE-IDENTICALLY to a gated surface's signed-out/non-member refusal,
/// so neither status nor body reveals whether a path corresponds to a real-but-
/// forbidden resource or to nothing at all.
async fn uniform_not_found() -> Response {
    bootstrap::resource_not_found_page()
}

async fn healthz() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

async fn readyz(State(state): State<AppState>) -> impl IntoResponse {
    // US-02 NFR-OBS-02: the acceptance harness can flip a test-only
    // flag to short-circuit /readyz without touching the real DB. This
    // simulates the "Postgres unreachable" condition for every replica
    // sharing the same flag, WITHOUT killing the shared testcontainers
    // Postgres (which would poison sibling scenarios). The seam is
    // compiled only under cfg(any(test, feature = "test-support")); the
    // release-feature path falls straight through to the probe below.
    #[cfg(any(test, feature = "test-support"))]
    {
        use std::sync::atomic::Ordering;
        if state.db_unreachable.load(Ordering::SeqCst) {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                r#"{"status":"not_ready","reason":"db_unreachable","detail":"injected"}"#,
            )
                .into_response();
        }
    }
    match state.store.probe().await {
        Ok(_) => (StatusCode::OK, r#"{"status":"ready"}"#).into_response(),
        Err(err) => (
            StatusCode::SERVICE_UNAVAILABLE,
            format!(r#"{{"status":"not_ready","reason":"db_unreachable","detail":"{err}"}}"#),
        )
            .into_response(),
    }
}

/// If no workspace exists yet, mint a bootstrap token, persist its
/// hash, and return the URL the operator should visit. Returns `None`
/// when the instance is already claimed.
pub async fn mint_bootstrap_if_needed(
    store: &Store,
    public_url: &str,
) -> anyhow::Result<Option<String>> {
    if store.any_workspace_exists().await? {
        return Ok(None);
    }
    let token = foundry_auth::BootstrapToken::generate();
    let expires_at = time::OffsetDateTime::now_utc() + time::Duration::minutes(30);
    store
        .insert_bootstrap_token(uuid::Uuid::now_v7(), &token.hash, expires_at)
        .await?;
    let url = format!(
        "{}/bootstrap?token={}",
        public_url.trim_end_matches('/'),
        token.raw.expose_secret()
    );
    Ok(Some(url))
}

/// Format the single canonical bootstrap log line.
pub fn bootstrap_log_line(url: &str) -> String {
    format!("[BOOTSTRAP] Visit {url} to claim admin")
}

/// US-02 test-only long-running endpoint. Holds the handler open for
/// ~3 seconds so the "long-running request that is being served by a
/// specific replica" + "SIGTERM-drain" scenarios can model a request
/// that overlaps replica shutdown.
///
/// Returns `200 OK` with the body `slow-done` once the sleep elapses.
/// The acceptance harness POSTs to this endpoint, then sends shutdown
/// to the same replica, then awaits the response.
///
/// Compiled only under `cfg(any(test, feature = "test-support"))`;
/// production binaries never carry this route.
#[cfg(any(test, feature = "test-support"))]
async fn test_slow() -> impl IntoResponse {
    tokio::time::sleep(std::time::Duration::from_millis(3000)).await;
    (StatusCode::OK, "slow-done")
}

#[cfg(any(test, feature = "test-support"))]
pub mod test_support {
    //! Helpers exposed only to the acceptance suite. Gated behind the
    //! `test-support` feature so release builds never carry them.

    use super::*;
    use std::net::SocketAddr;
    use tokio::net::TcpListener;

    pub struct TestApp {
        pub addr: SocketAddr,
        pub state: AppState,
        pub shutdown: tokio::sync::oneshot::Sender<()>,
        /// Background pg_listener task — kept so the test harness can
        /// abort it at scenario teardown (the per-scenario schema is
        /// dropped; the listener's connection would otherwise log
        /// noisily on the way down).
        pub listener_task: Option<tokio::task::JoinHandle<()>>,
        /// The integrations delivery worker, built as `main.rs` builds it; it
        /// idles until the scenario installs integrations that run one.
        pub worker_task: Option<tokio::task::JoinHandle<()>>,
    }

    impl Drop for TestApp {
        fn drop(&mut self) {
            for task in [self.listener_task.take(), self.worker_task.take()]
                .into_iter()
                .flatten()
            {
                task.abort();
            }
        }
    }

    /// Spin up the slice-1 router on an ephemeral port.
    ///
    /// Bound to `0.0.0.0`, not `127.0.0.1`, so the `@needs-browser` lane's
    /// CONTAINERISED Chrome can reach it: the browser runs in
    /// `selenium/standalone-chrome` (which bundles a matched chromedriver, so
    /// host version skew is impossible by construction) and reaches the host
    /// through `--host-resolver-rules=MAP 127.0.0.1 host.docker.internal`. A
    /// listener on loopback would refuse that connection.
    ///
    /// `addr` is still reported as `127.0.0.1:<port>` below, so every existing
    /// `base_url()` caller — 216 of them, plus 46 browser navigations — is
    /// untouched: the host reaches it on loopback, the container reaches the
    /// same string via the resolver rule.
    ///
    /// This is TEST-SUPPORT code (`spawn_app` is only reachable from the
    /// acceptance harness and foundry-app's own tests); the shipped server
    /// binds from `FOUNDRY_HOST` and is unaffected.
    pub async fn spawn_app(state: AppState) -> anyhow::Result<TestApp> {
        let router = build_router(state.clone());
        let listener = TcpListener::bind("0.0.0.0:0").await?;
        let port = listener.local_addr()?.port();
        // Report loopback: host-side reqwest keeps talking to 127.0.0.1, and
        // the browser container maps that name to the host gateway.
        let addr: std::net::SocketAddr = ([127, 0, 0, 1], port).into();
        let (tx, rx) = tokio::sync::oneshot::channel::<()>();
        tokio::spawn(async move {
            axum::serve(listener, router)
                .with_graceful_shutdown(async move {
                    let _ = rx.await;
                })
                .await
                .ok();
        });
        let worker_task = integrations::start(&state);
        Ok(TestApp {
            addr,
            state,
            shutdown: tx,
            listener_task: None,
            worker_task: Some(worker_task),
        })
    }

    /// As [`spawn_app`] but also spawns the pg_listener background
    /// task against `database_url`. Used by US-09+ scenarios where
    /// the SSE handler needs a live broadcast feed.
    pub async fn spawn_app_with_listener(
        state: AppState,
        database_url: String,
    ) -> anyhow::Result<TestApp> {
        let mut app = spawn_app(state.clone()).await?;
        let task = foundry_realtime::spawn_pg_listener(database_url, state.realtime_tx.clone());
        app.listener_task = Some(task);
        Ok(app)
    }

    /// US-04 boot helper: if `state.test_migrations_dir` is Some, run
    /// `foundry_store::run_migrations_from_dir(pool, dir)` against the
    /// shared pool under the advisory lock. Mirrors the slice-1
    /// production boot semantics (which uses the compile-time
    /// `migrate!`) but lets the US-04 acceptance suite stage runtime
    /// migrations into a `tempfile::TempDir` per scenario.
    ///
    /// On success, records the per-invocation [`MigrationReport`] into
    /// `state.applied_migrations` so per-replica assertions can read
    /// what THIS replica applied vs observed as already-applied. On
    /// failure (e.g. the deliberately-broken 0099), returns the
    /// underlying error and leaves `applied_migrations` untouched.
    ///
    /// Callers that do NOT set `test_migrations_dir` get a no-op
    /// (the caller-built pool's migrations are assumed pre-applied,
    /// which matches the slice-1 harness contract).
    pub async fn boot_test_migrations(state: &AppState) -> Result<(), foundry_store::StoreError> {
        if let Some(dir) = &state.test_migrations_dir {
            let report = foundry_store::run_migrations_from_dir_with_delay(
                state.store.pool(),
                dir.as_path(),
                state.test_migration_delay_ms,
            )
            .await?;
            if let Ok(mut slot) = state.applied_migrations.lock() {
                *slot = report;
            }
        }
        Ok(())
    }
}
