//! US-11 — issue-attachment handlers.
//!
//! Routes (mounted in `lib::build_router`):
//!
//! - `POST /team/{team}/project/{project}/issues/{issue_number}/attachments`
//!   → multipart upload. CSRF-protected, member-only. Pulls the first
//!   `file=` part, enforces `FILE_UPLOAD_MAX_MB`, persists via the
//!   store (with SHA-256 captured at insert), then either returns an
//!   htmx fragment listing the new row or 303 → back to the issue page.
//!
//! - `GET /team/{team}/project/{project}/issues/{issue_number}/attachments/{id}`
//!   → streams the stored bytea back with the recorded `Content-Type`
//!   and a `Content-Disposition: attachment; filename="..."` header.
//!   Member-only; non-members get 403.
//!
//! Authorisation mirrors comments / issues — sign-in -> team-member ->
//! issue lookup -> store call. The per-route `DefaultBodyLimit::max(N)`
//! middleware enforces the size cap BEFORE the multipart extractor
//! starts buffering, so a 25 MB upload to a 10 MB instance is never
//! buffered. An upload whose declared `Content-Length` is over the cap is
//! refused before the multipart extractor runs, but its body is read and
//! discarded first (bounded by [`OVER_CAP_DRAIN_MAX_BYTES`] and
//! [`OVER_CAP_DRAIN_TIMEOUT`]): a server that answers and closes with the
//! body unread makes the kernel reset the connection, and the reset can
//! discard the 413 before the client, which sends the whole body first,
//! reads it.
//!
//! Filename sanitization: we strip path separators (`/`, `\`) and
//! control characters before persisting. We do NOT sniff content-type
//! magic bytes in this slice — the multipart-recorded type is what the
//! browser sent, what we store, and what we serve back. The acceptance
//! contract is "round-trip preserves what the user uploaded", not
//! "we re-derive a canonical type".

use crate::bootstrap::{resource_not_found_page, SessionUser};
use crate::session::SESSION_KEY_USER_ID;
use crate::views::{AttachmentRow, ErrorFragment, PayloadTooLarge};
use crate::AppState;
use askama::Template;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, FromRequest, Multipart, Path, Request, State};
use axum::http::header::{
    HeaderMap, HeaderValue, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_TYPE, LOCATION,
};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use foundry_store::{AttachmentInsertError, IssueLookupRow};
use futures::StreamExt as _;
use sha2::{Digest, Sha256};
use std::time::Duration;
use tower_sessions::Session;

/// The most bytes of an over-cap upload the server reads and discards before
/// it sends the 413. Past this, it answers anyway and the connection closes.
pub const OVER_CAP_DRAIN_MAX_BYTES: u64 = 64 * 1024 * 1024;

/// The longest the server reads an over-cap upload before it sends the 413.
pub const OVER_CAP_DRAIN_TIMEOUT: Duration = Duration::from_secs(10);

/// Construct the US-11 routes with their per-route body-size limit.
/// The size cap is computed from `state.file_upload_max_mb` at router
/// build time so AppState mutations during tests are respected.
pub fn build_routes(state: AppState) -> Router<AppState> {
    let cap_bytes = (state.file_upload_max_mb as usize).saturating_mul(1024 * 1024);
    Router::new()
        .route(
            "/team/{team_slug}/project/{project_slug}/issues/{issue_number}/attachments",
            post(submit_upload).layer(DefaultBodyLimit::max(cap_bytes)),
        )
        .route(
            "/team/{team_slug}/project/{project_slug}/issues/{issue_number}/attachments/{attachment_id}",
            get(download_attachment),
        )
}

// ------------- POST /.../issues/{n}/attachments  (multipart upload) ----------

pub async fn submit_upload(
    State(state): State<AppState>,
    Path((team_slug, project_slug, issue_number)): Path<(String, String, i32)>,
    session: Session,
    headers: HeaderMap,
    request: Request,
) -> Response {
    let Some(user) = signed_in_user(&session).await else {
        return unauthorized_response();
    };

    // Upfront Content-Length cap. axum's `DefaultBodyLimit` only fires
    // when the limited body is actually CONSUMED, and stops reading at the
    // cap with the rest unread. Refuse here on the declared length, but read
    // and discard the body first: answering with it unread makes the kernel
    // reset the connection, which can lose the 413 before the client reads it.
    let cap_bytes = state.file_upload_max_mb.saturating_mul(1024 * 1024);
    if let Some(declared) = headers
        .get(CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
    {
        if declared > cap_bytes {
            discard_body(request.into_body()).await;
            return payload_too_large(state.file_upload_max_mb);
        }
    }

    // Auth gate: team + membership. Same shape as issues.rs / comments.rs.
    // Cross-tenant / missing-resource refusals (ADR-003 / NFR-MWT-SEC-02): the
    // team + issue lookups are scoped by the actor's workspace, so a FOREIGN
    // team/issue resolves to `None` exactly as a never-existed one does — BOTH
    // render the SINGLE uniform `resource_not_found_page()` (no echoed team/
    // project slug, no team-vs-issue body-shape difference), so a foreign upload
    // is byte-identical to a never-existed upload and leaks nothing about the
    // foreign issue's existence (matching `download_attachment`).
    // The intra-workspace membership failure converged on the SAME uniform 404
    // in step 04-01, so a non-member reach is byte-identical to a foreign one.
    let issue =
        match resolve_member_issue(&state, &user, &team_slug, &project_slug, issue_number).await {
            Ok(issue) => issue,
            Err(refusal) => return refusal,
        };

    // Pull the first file part. Returns 413 if the body exceeds the
    // per-route DefaultBodyLimit cap (axum surfaces this as a
    // PayloadTooLarge error from `next_field`).
    let multipart = match Multipart::from_request(request, &state).await {
        Ok(multipart) => multipart,
        Err(rejection) => return rejection.into_response(),
    };
    let (filename, content_type, bytes) = match extract_file_part(multipart).await {
        Ok(parts) => parts,
        Err(UploadError::TooLarge) => return payload_too_large(state.file_upload_max_mb),
        Err(UploadError::Missing) => return bad_request_fragment("Upload is missing a file part"),
        Err(UploadError::Other(err)) => {
            return internal_error("multipart extraction", err);
        }
    };

    // Re-check the byte length explicitly — DefaultBodyLimit covers
    // total request bytes (incl. multipart envelope); a borderline
    // upload that overflows by a few bytes after envelope strip
    // should still 413, not silently truncate.
    let cap_bytes = state.file_upload_max_mb.saturating_mul(1024 * 1024) as usize;
    if bytes.len() > cap_bytes {
        return payload_too_large(state.file_upload_max_mb);
    }

    let cleaned_filename = sanitize_filename(&filename);
    if cleaned_filename.is_empty() {
        return bad_request_fragment("Filename is required");
    }
    let recorded_content_type = if content_type.is_empty() {
        "application/octet-stream".to_string()
    } else {
        content_type
    };

    let sha = sha256_hex(&bytes);
    let attachment_id = uuid::Uuid::now_v7();
    match state
        .store
        .insert_attachment(
            attachment_id,
            issue.issue_id,
            issue.workspace_id,
            user.user_id,
            &cleaned_filename,
            &recorded_content_type,
            &sha,
            &bytes,
        )
        .await
    {
        Ok(row) => {
            if is_htmx(&headers) {
                let fragment = render_attachment_row_oob(&row.filename, row.size_bytes);
                return (StatusCode::OK, Html(fragment)).into_response();
            }
            // Plain redirect back to the issue page (same shape as
            // comments.rs full-page submit).
            redirect_to(&format!(
                "/team/{team_slug}/project/{project_slug}/issues/{issue_number}"
            ))
        }
        Err(AttachmentInsertError::IssueNotFound) => resource_not_found_page(),
        Err(AttachmentInsertError::Store(err)) => internal_error("insert_attachment", err),
    }
}

// ---------- GET /.../issues/{n}/attachments/{id}  (download) -----------------

pub async fn download_attachment(
    State(state): State<AppState>,
    Path((team_slug, project_slug, issue_number, attachment_id)): Path<(
        String,
        String,
        i32,
        uuid::Uuid,
    )>,
    session: Session,
) -> Response {
    let Some(user) = signed_in_user(&session).await else {
        return unauthorized_response();
    };

    // Scope the team lookup by the acting workspace (ADR-002): a team that
    // belongs to a FOREIGN workspace resolves to `None` exactly as a
    // never-existed slug does, and BOTH collapse to the SINGLE uniform
    // `resource_not_found_page` (ADR-003 / NFR-MWT-SEC-02) — no team slug is
    // echoed, so a cross-tenant reach and a missing-id reach are byte-identical
    // (no enumeration oracle). This matches the board/issue/comment read paths.
    // A non-member of a team in their own workspace gets the same uniform 404
    // as a foreign or missing team (converged in step 04-01).
    //
    // The attachment is served only through the address of its own issue: the
    // issue is resolved from (team, project, number), and an unknown project or
    // issue, or an attachment of any other issue, is the SAME uniform 404 a
    // never-existed id gets (ADR-003; fix-issue-attachment-scoping Defect 2).
    let issue =
        match resolve_member_issue(&state, &user, &team_slug, &project_slug, issue_number).await {
            Ok(issue) => issue,
            Err(refusal) => return refusal,
        };

    match state
        .store
        .find_attachment_for_issue(attachment_id, issue.issue_id)
        .await
    {
        Ok(Some(row)) => attachment_download_response(&row),
        Ok(None) => resource_not_found_page(),
        Err(err) => internal_error("find_attachment_for_issue", err),
    }
}

// ---------- helpers ----------------------------------------------------------

/// Resolve the issue an attachment URL names: the team (in the caller's
/// workspace, and only if the caller is a member), then the project and issue
/// number under it. `Err` carries the refusal to send, always the single
/// uniform not-found page, so an unknown team, project or issue and a team the
/// caller is not on are indistinguishable and no slug is echoed.
async fn resolve_member_issue(
    state: &AppState,
    user: &SessionUser,
    team_slug: &str,
    project_slug: &str,
    issue_number: i32,
) -> Result<IssueLookupRow, Response> {
    let team = match state
        .store
        .find_team_by_slug(user.workspace_id, team_slug)
        .await
    {
        Ok(Some(t)) => t,
        Ok(None) => return Err(resource_not_found_page()),
        Err(err) => return Err(internal_error("find_team_by_slug", err)),
    };
    match state.store.is_team_member(team.id, user.user_id).await {
        Ok(true) => {}
        Ok(false) => return Err(resource_not_found_page()),
        Err(err) => return Err(internal_error("is_team_member", err)),
    }
    match state
        .store
        .find_issue_by_team_project_number(team.id, project_slug, issue_number)
        .await
    {
        Ok(Some(issue)) => Ok(issue),
        Ok(None) => Err(resource_not_found_page()),
        Err(err) => Err(internal_error("find_issue_by_team_project_number", err)),
    }
}

#[derive(Debug)]
enum UploadError {
    Missing,
    TooLarge,
    Other(String),
}

async fn extract_file_part(
    mut multipart: Multipart,
) -> Result<(String, String, Vec<u8>), UploadError> {
    loop {
        match multipart.next_field().await {
            Ok(Some(field)) => {
                // Treat the first part with a filename as the upload.
                // Some clients post the file under name="file"; we
                // accept any part as long as it has a filename so the
                // test driver doesn't need to negotiate a name.
                let Some(filename) = field.file_name().map(|s| s.to_string()) else {
                    // Non-file field (e.g. _csrf) — skip.
                    continue;
                };
                let content_type = field
                    .content_type()
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                let bytes = match field.bytes().await {
                    Ok(b) => b.to_vec(),
                    Err(err) => {
                        // axum surfaces a PayloadTooLarge error here
                        // when DefaultBodyLimit is exceeded.
                        let status = err.status();
                        if status == StatusCode::PAYLOAD_TOO_LARGE {
                            return Err(UploadError::TooLarge);
                        }
                        return Err(UploadError::Other(err.to_string()));
                    }
                };
                return Ok((filename, content_type, bytes));
            }
            Ok(None) => return Err(UploadError::Missing),
            Err(err) => {
                let status = err.status();
                if status == StatusCode::PAYLOAD_TOO_LARGE {
                    return Err(UploadError::TooLarge);
                }
                return Err(UploadError::Other(err.to_string()));
            }
        }
    }
}

/// Read and drop a refused upload's body, so the 413 that follows reaches the
/// client. Bounded by [`OVER_CAP_DRAIN_MAX_BYTES`] and
/// [`OVER_CAP_DRAIN_TIMEOUT`]; a read error ends it early. Nothing is kept.
async fn discard_body(body: Body) {
    let mut chunks = body.into_data_stream();
    let mut read: u64 = 0;
    let _ = tokio::time::timeout(OVER_CAP_DRAIN_TIMEOUT, async {
        while let Some(Ok(chunk)) = chunks.next().await {
            read = read.saturating_add(chunk.len() as u64);
            if read >= OVER_CAP_DRAIN_MAX_BYTES {
                break;
            }
        }
    })
    .await;
}

fn sanitize_filename(input: &str) -> String {
    input
        .chars()
        .filter(|c| !matches!(*c, '/' | '\\') && !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    let digest = h.finalize();
    digest.iter().map(|b| format!("{:02x}", b)).collect()
}

async fn signed_in_user(session: &Session) -> Option<SessionUser> {
    session
        .get::<SessionUser>(SESSION_KEY_USER_ID)
        .await
        .ok()
        .flatten()
}

fn unauthorized_response() -> Response {
    (StatusCode::UNAUTHORIZED, "sign-in required").into_response()
}

fn redirect_to(location: &str) -> Response {
    let mut hdrs = HeaderMap::new();
    if let Ok(v) = HeaderValue::from_str(location) {
        hdrs.insert(LOCATION, v);
    }
    (StatusCode::SEE_OTHER, hdrs, "").into_response()
}

fn payload_too_large(limit_mb: u64) -> Response {
    // US-R05: the too-large body now renders through the shared base layout
    // (links the vendored /static stylesheet). The 413 status is the byte-stable
    // control-flow contract and is UNCHANGED — body only.
    let body = PayloadTooLarge { limit_mb }
        .render()
        .expect("payload_too_large.html renders");
    (StatusCode::PAYLOAD_TOO_LARGE, Html(body)).into_response()
}

fn internal_error<E: std::fmt::Display>(label: &str, err: E) -> Response {
    tracing::error!(error = %err, "{label} failed");
    (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response()
}

fn bad_request_fragment(message: &str) -> Response {
    // US-R05: reuse the SHARED bare error fragment (the same template US-R01 /
    // US-R03 render). The `attachment-upload-error` marker is byte-stable; the
    // message is auto-escaped (matching the previous `html_escape`). A BARE
    // fragment — it MUST NOT extend base.html (NFR-WEBB-COMPAT-02).
    let body = ErrorFragment {
        fragment_marker: "attachment-upload-error".to_string(),
        message: message.to_string(),
    }
    .render()
    .expect("error_fragment.html renders");
    (StatusCode::BAD_REQUEST, Html(body)).into_response()
}

fn is_htmx(headers: &HeaderMap) -> bool {
    headers
        .get("hx-request")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

fn render_attachment_row_oob(filename: &str, size_bytes: i64) -> String {
    // US-R05: the live-append row now renders the ONE shared
    // `partials/attachment_row.html` wrapped by the OOB envelope (one-partial
    // rule). Selector-and-substring-identical to the previous `format!`:
    // `hx-swap-oob="beforeend:[data-attachment-list]"`, `<li class="attachment"
    // data-filename>`, the `.filename` + `.size` spans. Fields auto-escaped.
    AttachmentRow {
        filename: filename.to_string(),
        size_label: humanize_size(size_bytes),
    }
    .render()
    .expect("attachment_row_oob.html renders")
}

/// Format `size_bytes` for the issue page. Uses MB once the value would
/// round to at least 1 MB; kB below that. The acceptance scenario
/// asserts the literal "9 MB" label on a 9 442 304-byte upload.
pub(crate) fn humanize_size(size_bytes: i64) -> String {
    const MB: i64 = 1024 * 1024;
    const KB: i64 = 1024;
    if size_bytes >= MB {
        let mb = (size_bytes + MB / 2) / MB;
        format!("{mb} MB")
    } else if size_bytes >= KB {
        let kb = (size_bytes + KB / 2) / KB;
        format!("{kb} KB")
    } else {
        format!("{size_bytes} B")
    }
}

fn attachment_download_response(row: &foundry_store::AttachmentRow) -> Response {
    let mut headers = HeaderMap::new();
    if let Ok(v) = HeaderValue::from_str(&row.content_type) {
        headers.insert(CONTENT_TYPE, v);
    }
    // Quote the filename and escape any embedded backslash/double-quote
    // per RFC 6266 quoted-string rules.
    let safe_filename = row.filename.replace('\\', "\\\\").replace('"', "\\\"");
    let cd = format!("attachment; filename=\"{safe_filename}\"");
    if let Ok(v) = HeaderValue::from_str(&cd) {
        headers.insert(CONTENT_DISPOSITION, v);
    }
    (StatusCode::OK, headers, row.content.clone()).into_response()
}
