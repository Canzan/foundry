//! work-visualization — `GET /work`: the work map page (sunburst) for the
//! signed-in member.
//!
//! Visibility is the store's: `Store::work_graph` returns only the projects the
//! viewer's teams hold, so this module draws what it is given and nothing else.
//! The page is server-rendered SVG with no script, so it needs no CSP change.

use askama::Template;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use foundry_store::work_progress::roll_up;
use tower_sessions::Session;

use crate::bootstrap::SessionUser;
use crate::csrf::{ensure_csrf_cookie, response_with_optional_cookie};
use crate::nav::NavContext;
use crate::session::SESSION_KEY_USER_ID;
use crate::work_sunburst::{self, SunburstView};
use crate::AppState;

pub const WORK_PAGE_PATH: &str = "/work";

#[derive(Template)]
#[template(path = "work_view.html")]
pub struct WorkViewPage {
    pub nav: NavContext,
    pub csrf: String,
    pub sunburst: SunburstView,
}

/// `GET /work` — the work map for the signed-in member's visible projects.
pub async fn show(State(state): State<AppState>, session: Session, headers: HeaderMap) -> Response {
    let Some(user) = session
        .get::<SessionUser>(SESSION_KEY_USER_ID)
        .await
        .ok()
        .flatten()
    else {
        return (StatusCode::UNAUTHORIZED, "sign-in required").into_response();
    };

    let workspace = user.acting_workspace().workspace_id();
    let graph = match state.store.work_graph(workspace, user.user_id).await {
        Ok(graph) => graph,
        Err(err) => {
            tracing::error!(error = %err, "work map read failed");
            return (StatusCode::INTERNAL_SERVER_ERROR, "work map unavailable").into_response();
        }
    };
    let progress = roll_up(&graph);
    let sunburst = work_sunburst::build(&graph, &progress);

    let (csrf, set_cookie) = ensure_csrf_cookie(&state, &headers);
    let is_instance_admin = crate::nav::resolve_is_instance_admin(&state, user.user_id).await;
    let nav = NavContext::work_for(
        &state,
        user.user_id,
        workspace,
        is_instance_admin,
        csrf.clone(),
    )
    .await;

    let page = WorkViewPage {
        nav,
        csrf,
        sunburst,
    };
    match page.render() {
        Ok(html) => {
            response_with_optional_cookie(StatusCode::OK, Html(html).into_response(), set_cookie)
        }
        Err(err) => {
            tracing::error!(error = %err, "render work map failed");
            (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response()
        }
    }
}
