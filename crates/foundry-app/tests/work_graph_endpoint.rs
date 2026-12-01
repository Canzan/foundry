//! work-visualization — `GET /work/graph` over the real router and a real Postgres.
//!
//! Pins two things: a signed-out caller gets 401, and a signed-in member gets
//! only the projects of teams they belong to. The other team's project name,
//! issue title and link never appear in the response body.

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use foundry_app::{build_router, AppState, Notifier, SystemClock};
use foundry_store::{run_migrations, Store};
use secrecy::SecretString;
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;
use std::time::Duration;
use testcontainers_modules::postgres::Postgres;
use testcontainers_modules::testcontainers::runners::AsyncRunner;
use testcontainers_modules::testcontainers::{ContainerAsync, ImageExt};
use tower::ServiceExt;

const CSRF: &str = "work-graph-endpoint-csrf-token";
const PASSWORD: &str = "work-graph-endpoint-password";
const RITA: &str = "rita@example.com";
/// Titles the member's response must never contain: they belong to a team Rita is not on.
const HIDDEN_PROJECT: &str = "Vault";
const HIDDEN_ISSUE: &str = "classified roadmap item";

struct Harness {
    router: Router,
    _pg: ContainerAsync<Postgres>,
}

async fn harness() -> (Harness, Arc<Store>) {
    let pg = Postgres::default()
        .with_tag("16-alpine")
        .start()
        .await
        .expect("start postgres container");
    let host = pg.get_host().await.expect("host");
    let port = pg.get_host_port_ipv4(5432).await.expect("port");
    let pool = PgPoolOptions::new()
        .max_connections(8)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&format!(
            "postgres://postgres:postgres@{host}:{port}/postgres"
        ))
        .await
        .expect("connect pool");
    run_migrations(&pool).await.expect("run migrations");
    let store = Arc::new(Store::from_pool(pool));
    let state = AppState {
        oidc: None,
        store: store.clone(),
        session_secret: Arc::new(SecretString::new(
            "work-graph-endpoint-secret-thirty-two-bytes-or-more-yes".into(),
        )),
        machine_token_verifier: Arc::new(
            foundry_auth::MachineTokenVerifier::from_public_keys(&[
                "-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEAwtFPs8Jcuncc+E7dXqG/oolI3P6Hamrpd8zVKPvRmg0=\n-----END PUBLIC KEY-----\n"
                    .to_string(),
            ])
            .expect("fixed test public key is valid"),
        ),
        machine_token_signer: None,
        session_cookie_secure: false,
        db_schema: "public".into(),
        public_url: "http://foundry.test".into(),
        clock: Arc::new(SystemClock),
        integrations: Default::default(),
        notifier: Arc::new(Notifier::new(vec![])),
        revoke_rate_limiter: Arc::new(foundry_app::rate_limit::RevokeRateLimiter::default()),
        realtime_tx: foundry_realtime::build_broadcast(),
        sse_heartbeat_ms: foundry_app::DEFAULT_SSE_HEARTBEAT_MS,
        file_upload_max_mb: foundry_app::DEFAULT_FILE_UPLOAD_MAX_MB,
        db_unreachable: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        force_board_render_failure: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        test_migrations_dir: None,
        applied_migrations: Arc::new(std::sync::Mutex::new(
            foundry_store::MigrationReport::default(),
        )),
        test_migration_delay_ms: 0,
    };
    (
        Harness {
            router: build_router(state),
            _pg: pg,
        },
        store,
    )
}

async fn exec(store: &Store, sql: &str, binds: &[uuid::Uuid], what: &str) {
    let mut q = sqlx::query(sql);
    for b in binds {
        q = q.bind(*b);
    }
    q.execute(store.pool()).await.expect(what);
}

/// A workspace member with a password, so the test can sign in through the form.
async fn seed_user(store: &Store, workspace_id: uuid::Uuid, email: &str) -> uuid::Uuid {
    let user_id = uuid::Uuid::now_v7();
    let hash = foundry_auth::hash_password(&SecretString::new(PASSWORD.into()))
        .await
        .expect("hash");
    sqlx::query(
        "INSERT INTO users (id, email_lower, email_display, display_name, password_hash)
              VALUES ($1, $2, $2, $2, $3)",
    )
    .bind(user_id)
    .bind(email)
    .bind(&hash)
    .execute(store.pool())
    .await
    .expect("seed user");
    sqlx::query(
        "INSERT INTO workspace_memberships (workspace_id, user_id, role) VALUES ($1, $2, 'member')",
    )
    .bind(workspace_id)
    .bind(user_id)
    .execute(store.pool())
    .await
    .expect("seed workspace membership");
    user_id
}

/// A team with one project, its lanes, and one issue; returns the project id.
async fn seed_team_project(
    store: &Store,
    workspace_id: uuid::Uuid,
    author: uuid::Uuid,
    team: (&str, &str, &str),
    issue_title: &str,
) -> uuid::Uuid {
    let (team_slug, project_name, key_prefix) = team;
    let team_id = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO teams (id, workspace_id, name, slug) VALUES ($1, $2, $3, $3)")
        .bind(team_id)
        .bind(workspace_id)
        .bind(team_slug)
        .execute(store.pool())
        .await
        .expect("seed team");
    let project_id = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO projects (id, team_id, workspace_id, name, slug, key_prefix)
              VALUES ($1, $2, $3, $4, $4, $5)",
    )
    .bind(project_id)
    .bind(team_id)
    .bind(workspace_id)
    .bind(project_name)
    .bind(key_prefix)
    .execute(store.pool())
    .await
    .expect("seed project");
    exec(
        store,
        "INSERT INTO lanes (id, project_id, workspace_id, slug, label, position)
         SELECT gen_random_uuid(), $1, $2, v.slug, v.label, v.position
           FROM (VALUES ('backlog', 'Backlog', 0), ('done', 'Done', 1))
                AS v (slug, label, position)",
        &[project_id, workspace_id],
        "seed lanes",
    )
    .await;
    sqlx::query(
        "INSERT INTO issues (id, project_id, workspace_id, number, title, state, author_id)
              VALUES ($1, $2, $3, 1, $4, 'backlog', $5)",
    )
    .bind(uuid::Uuid::now_v7())
    .bind(project_id)
    .bind(workspace_id)
    .bind(issue_title)
    .bind(author)
    .execute(store.pool())
    .await
    .expect("seed issue");
    project_id
}

/// Sign in through the password form; returns the session cookies.
async fn sign_in(router: &Router, email: &str) -> String {
    let body =
        serde_urlencoded::to_string([("_csrf", CSRF), ("email", email), ("password", PASSWORD)])
            .expect("encode form");
    let req = Request::builder()
        .method("POST")
        .uri("/sign-in")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, format!("foundry_csrf={CSRF}"))
        .body(Body::from(body))
        .expect("request");
    let resp = router.clone().oneshot(req).await.expect("response");
    assert_eq!(resp.status(), StatusCode::SEE_OTHER, "{email} signs in");
    resp.headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok()?.split(';').next().map(str::to_string))
        .collect::<Vec<_>>()
        .join("; ")
}

async fn get(router: &Router, uri: &str, session: &str) -> (StatusCode, Vec<u8>) {
    let req = Request::builder()
        .method("GET")
        .uri(uri)
        .header(header::COOKIE, session)
        .body(Body::empty())
        .expect("request");
    let resp = router.clone().oneshot(req).await.expect("response");
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .expect("body");
    (status, bytes.to_vec())
}

#[tokio::test]
async fn a_signed_out_caller_gets_401() {
    let (h, _store) = harness().await;
    let (status, _body) = get(&h.router, "/work/graph", "").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_member_sees_only_their_teams_projects_and_no_hidden_text() {
    let (h, store) = harness().await;
    let workspace_id = uuid::Uuid::now_v7();
    exec(
        &store,
        "INSERT INTO workspaces (id, name) VALUES ($1, 'Acme')",
        &[workspace_id],
        "seed workspace",
    )
    .await;
    let rita = seed_user(&store, workspace_id, RITA).await;
    let portal = seed_team_project(
        &store,
        workspace_id,
        rita,
        ("partners", "Portal", "PO"),
        "Ship the portal",
    )
    .await;
    // Rita is on Partners only. This project sits on a team she does not belong to.
    let other_author = seed_user(&store, workspace_id, "other@example.com").await;
    let _vault = seed_team_project(
        &store,
        workspace_id,
        other_author,
        ("backend", HIDDEN_PROJECT, "VA"),
        HIDDEN_ISSUE,
    )
    .await;
    exec(
        &store,
        "INSERT INTO team_memberships (team_id, user_id, role)
         SELECT t.id, $1, 'member' FROM teams t WHERE t.slug = 'partners'",
        &[rita],
        "add rita to partners",
    )
    .await;

    let session = sign_in(&h.router, RITA).await;
    let (status, body) = get(&h.router, "/work/graph", &session).await;
    assert_eq!(status, StatusCode::OK);

    let text = String::from_utf8(body).expect("utf-8 json");
    assert!(
        !text.contains(HIDDEN_PROJECT),
        "hidden project name leaked: {text}"
    );
    assert!(
        !text.contains(HIDDEN_ISSUE),
        "hidden issue title leaked: {text}"
    );

    let json: serde_json::Value = serde_json::from_str(&text).expect("json");
    let projects = json["projects"].as_array().expect("projects array");
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0]["name"], "Portal");
    assert_eq!(projects[0]["id"], portal.to_string());
    assert_eq!(projects[0]["progress"]["total"], 1);
    assert_eq!(projects[0]["progress"]["done"], 0);
    assert_eq!(projects[0]["progress"]["fraction"], 0.0);
    assert_eq!(json["issues"].as_array().expect("issues").len(), 1);
}

#[tokio::test]
async fn the_work_page_refuses_a_signed_out_caller() {
    let (h, _store) = harness().await;
    let (status, _body) = get(&h.router, "/work", "").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_work_page_draws_the_members_map_and_marks_its_menu_item() {
    let (h, store) = harness().await;
    let workspace_id = uuid::Uuid::now_v7();
    exec(
        &store,
        "INSERT INTO workspaces (id, name) VALUES ($1, 'Acme')",
        &[workspace_id],
        "seed workspace",
    )
    .await;
    let rita = seed_user(&store, workspace_id, RITA).await;
    seed_team_project(
        &store,
        workspace_id,
        rita,
        ("partners", "Portal", "PO"),
        "Ship the portal",
    )
    .await;
    let other_author = seed_user(&store, workspace_id, "other@example.com").await;
    seed_team_project(
        &store,
        workspace_id,
        other_author,
        ("backend", HIDDEN_PROJECT, "VA"),
        HIDDEN_ISSUE,
    )
    .await;
    exec(
        &store,
        "INSERT INTO team_memberships (team_id, user_id, role)
         SELECT t.id, $1, 'member' FROM teams t WHERE t.slug = 'partners'",
        &[rita],
        "add rita to partners",
    )
    .await;

    let session = sign_in(&h.router, RITA).await;
    let (status, body) = get(&h.router, "/work", &session).await;
    assert_eq!(status, StatusCode::OK);

    let html = String::from_utf8(body).expect("utf-8 html");
    assert!(
        html.contains("work-map__arc--not-started"),
        "the member's leaf is drawn"
    );
    assert!(html.contains("Portal"), "the member's project is listed");
    assert!(
        html.contains(r#"href="/work" aria-current="page""#),
        "the Work map menu item is the current page"
    );
    assert!(
        !html.contains(HIDDEN_PROJECT),
        "hidden project leaked: {html}"
    );
    assert!(!html.contains(HIDDEN_ISSUE), "hidden issue title leaked");
}
