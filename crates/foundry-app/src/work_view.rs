//! work-visualization — `GET /work/graph`: the signed-in member's work graph
//! with progress, as JSON for the sunburst view.
//!
//! Identity is the session user's only. The workspace comes from the resolved
//! session (`ActingWorkspace`), never a request parameter. The store returns
//! only projects whose team the member belongs to, so the response never names
//! a hidden project, issue or link. Read-only: no CSRF token is needed.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use foundry_store::work_graph::WorkGraphError;
use foundry_store::work_progress::{roll_up, Progress};
use serde::Serialize;
use tower_sessions::Session;

use crate::bootstrap::SessionUser;
use crate::session::SESSION_KEY_USER_ID;
use crate::AppState;

pub const WORK_GRAPH_PATH: &str = "/work/graph";

/// Done, total and fraction for one node. `fraction` is `null` when nothing
/// counts under the node, which the view shows as "no progress" rather than 0%.
#[derive(Debug, Serialize)]
pub struct ProgressView {
    pub done: u32,
    pub total: u32,
    pub fraction: Option<f64>,
}

impl From<Progress> for ProgressView {
    fn from(progress: Progress) -> Self {
        Self {
            done: progress.done,
            total: progress.total,
            fraction: progress.fraction(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ProjectView {
    pub id: uuid::Uuid,
    pub name: String,
    pub key_prefix: String,
    pub progress: ProgressView,
}

#[derive(Debug, Serialize)]
pub struct MilestoneView {
    pub id: uuid::Uuid,
    pub project_id: uuid::Uuid,
    pub name: String,
    pub position: i32,
    pub progress: ProgressView,
}

#[derive(Debug, Serialize)]
pub struct IssueView {
    pub id: uuid::Uuid,
    pub project_id: uuid::Uuid,
    pub number: i32,
    pub title: String,
    pub state: String,
    pub milestone_id: Option<uuid::Uuid>,
    pub parent_issue_id: Option<uuid::Uuid>,
    pub progress: ProgressView,
}

#[derive(Debug, Serialize)]
pub struct DependencyView {
    pub blocker_id: uuid::Uuid,
    pub blocked_id: uuid::Uuid,
}

#[derive(Debug, Serialize)]
pub struct WorkGraphView {
    pub projects: Vec<ProjectView>,
    pub milestones: Vec<MilestoneView>,
    pub issues: Vec<IssueView>,
    pub dependencies: Vec<DependencyView>,
}

/// `GET /work/graph` — the signed-in member's visible work graph with progress.
pub async fn show(State(state): State<AppState>, session: Session) -> Response {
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
        Err(err) => return graph_error(err),
    };
    let progress = roll_up(&graph);
    let progress_of = |map: &std::collections::HashMap<uuid::Uuid, Progress>, id: uuid::Uuid| {
        ProgressView::from(map.get(&id).copied().unwrap_or_default())
    };

    let view = WorkGraphView {
        projects: graph
            .projects
            .iter()
            .map(|project| ProjectView {
                id: project.id,
                name: project.name.clone(),
                key_prefix: project.key_prefix.clone(),
                progress: progress_of(&progress.by_project, project.id),
            })
            .collect(),
        milestones: graph
            .milestones
            .iter()
            .map(|milestone| MilestoneView {
                id: milestone.id,
                project_id: milestone.project_id,
                name: milestone.name.clone(),
                position: milestone.position,
                progress: progress_of(&progress.by_milestone, milestone.id),
            })
            .collect(),
        issues: graph
            .issues
            .iter()
            .map(|issue| IssueView {
                id: issue.id,
                project_id: issue.project_id,
                number: issue.number,
                title: issue.title.clone(),
                state: issue.state.clone(),
                milestone_id: issue.milestone_id,
                parent_issue_id: issue.parent_issue_id,
                progress: progress_of(&progress.by_issue, issue.id),
            })
            .collect(),
        dependencies: graph
            .dependencies
            .iter()
            .map(|(blocker_id, blocked_id)| DependencyView {
                blocker_id: *blocker_id,
                blocked_id: *blocked_id,
            })
            .collect(),
    };

    Json(view).into_response()
}

/// Every store failure on this read is an internal error. The body names no
/// detail, so no database text reaches the browser.
fn graph_error(err: WorkGraphError) -> Response {
    tracing::error!(error = %err, "work graph read failed");
    (StatusCode::INTERNAL_SERVER_ERROR, "work graph unavailable").into_response()
}
