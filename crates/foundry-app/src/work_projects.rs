//! work-visualization — the project map page: `GET /work/projects`, and the
//! parent editor: `POST /work/projects/parent`.
//!
//! Visibility is the store's: `Store::work_graph` returns only the projects the
//! viewer's teams hold, so the map draws what it is given. Only a workspace
//! admin may set a parent (the same rule as member removal). A non-admin gets a
//! uniform 404, so the editor is not revealed to them.

use askama::Template;
use axum::extract::{Form, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use foundry_store::work_graph::{WorkGraph, WorkGraphError};
use foundry_store::work_progress::roll_up;
use serde::Deserialize;
use tower_sessions::Session;
use uuid::Uuid;

use crate::bootstrap::SessionUser;
use crate::csrf::{ensure_csrf_cookie, response_with_optional_cookie};
use crate::nav::NavContext;
use crate::session::SESSION_KEY_USER_ID;
use crate::work_project_map::{self, ProjectMapView};
use crate::AppState;

pub const WORK_PROJECTS_PATH: &str = "/work/projects";
pub const WORK_PROJECT_PARENT_PATH: &str = "/work/projects/parent";

/// The `<option>` value for "no parent".
const NO_PARENT: &str = "";

/// One project in the parent editor: its id and name, and the parents it may take.
pub struct ParentEditRow {
    pub id: String,
    pub name: String,
    pub options: Vec<ParentOption>,
}

/// One candidate parent. `id` is [`NO_PARENT`] for the "no parent" choice.
pub struct ParentOption {
    pub id: String,
    pub name: String,
    pub selected: bool,
}

#[derive(Template)]
#[template(path = "work_projects.html")]
pub struct WorkProjectsPage {
    pub nav: NavContext,
    pub csrf: String,
    pub map: ProjectMapView,
    pub can_edit: bool,
    pub editors: Vec<ParentEditRow>,
}

/// The parent-set form: one project and its new parent (empty for none).
#[derive(Deserialize)]
pub struct ParentForm {
    pub project_id: Uuid,
    #[serde(default)]
    pub parent_id: String,
    #[serde(rename = "_csrf", default)]
    pub _csrf: Option<String>,
}

/// `GET /work/projects` — the project map for the signed-in member's visible projects.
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
            tracing::error!(error = %err, "project map read failed");
            return (StatusCode::INTERNAL_SERVER_ERROR, "project map unavailable").into_response();
        }
    };
    let map = work_project_map::build(&graph, &roll_up(&graph));

    let can_edit = is_admin(&state, workspace, user.user_id).await;
    let editors = if can_edit {
        editor_rows(&graph)
    } else {
        Vec::new()
    };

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

    let page = WorkProjectsPage {
        nav,
        csrf,
        map,
        can_edit,
        editors,
    };
    match page.render() {
        Ok(html) => {
            response_with_optional_cookie(StatusCode::OK, Html(html).into_response(), set_cookie)
        }
        Err(err) => {
            tracing::error!(error = %err, "render project map failed");
            (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response()
        }
    }
}

/// `POST /work/projects/parent` — set one project's parent (workspace admins only).
pub async fn submit_parent(
    State(state): State<AppState>,
    session: Session,
    Form(form): Form<ParentForm>,
) -> Response {
    let Some(user) = session
        .get::<SessionUser>(SESSION_KEY_USER_ID)
        .await
        .ok()
        .flatten()
    else {
        return (StatusCode::UNAUTHORIZED, "sign-in required").into_response();
    };
    let workspace = user.acting_workspace().workspace_id();
    if !is_admin(&state, workspace, user.user_id).await {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    }

    let parent = match form.parent_id.trim() {
        NO_PARENT => None,
        raw => match Uuid::parse_str(raw) {
            Ok(id) => Some(id),
            Err(_) => return (StatusCode::BAD_REQUEST, "invalid parent").into_response(),
        },
    };

    match state
        .store
        .set_project_parent(workspace, form.project_id, parent)
        .await
    {
        Ok(()) => Redirect::to(WORK_PROJECTS_PATH).into_response(),
        Err(WorkGraphError::NotFound) => (StatusCode::NOT_FOUND, "not found").into_response(),
        Err(WorkGraphError::SelfLink) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            "a project cannot be its own parent",
        )
            .into_response(),
        Err(WorkGraphError::Cycle) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            "that parent would create a cycle",
        )
            .into_response(),
        Err(WorkGraphError::Sqlx(err)) => {
            tracing::error!(error = %err, "set project parent failed");
            (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response()
        }
        Err(other) => (StatusCode::UNPROCESSABLE_ENTITY, other.to_string()).into_response(),
    }
}

/// Is the viewer a workspace admin? A read failure counts as "no", so the editor stays hidden.
async fn is_admin(state: &AppState, workspace: Uuid, user_id: Uuid) -> bool {
    match state.store.is_workspace_admin(workspace, user_id).await {
        Ok(admin) => admin,
        Err(err) => {
            tracing::error!(error = %err, "work projects: admin check failed");
            false
        }
    }
}

/// One editor row per visible project. Its options are "no parent" and every
/// other visible project; the current parent is selected.
fn editor_rows(graph: &WorkGraph) -> Vec<ParentEditRow> {
    graph
        .projects
        .iter()
        .map(|project| {
            let no_parent = ParentOption {
                id: NO_PARENT.to_owned(),
                name: "No parent (root)".to_owned(),
                selected: project.parent_id.is_none(),
            };
            let others = graph
                .projects
                .iter()
                .filter(|other| other.id != project.id)
                .map(|other| ParentOption {
                    id: other.id.to_string(),
                    name: other.name.clone(),
                    selected: project.parent_id == Some(other.id),
                });
            ParentEditRow {
                id: project.id.to_string(),
                name: project.name.clone(),
                options: std::iter::once(no_parent).chain(others).collect(),
            }
        })
        .collect()
}
