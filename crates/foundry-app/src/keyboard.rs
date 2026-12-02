//! US-12 — keyboard-nav server contracts.
//!
//! Three routes that back the client keyboard layer. Mind the tenses: this doc
//! previously described client handlers that did not exist, and these routes
//! shipped green for years without them. What follows describes only what is in
//! the tree today; if you change that, change this.
//!
//! The client is `static/js/keyboard.js` — one app-owned vanilla IIFE with a
//! single document-delegated `keydown` listener (ADR-001). As of slice 01 it
//! binds `?` and `Esc`; `c` / `/` / `j` / `k` / `Enter` are advertised by the
//! `SHORTCUTS` table below but **not yet bound** — slices 02-05 bind them
//! through the same dispatch point. The routes below are complete regardless;
//! they are the server half, and they are what the port-to-port suite
//! (`us_12_keyboard_nav.rs`) proves. Whether a key is bound is a browser-lane
//! question (`@needs-browser`), not a question these handlers can answer.
//!
//! - `GET /team/{team}/project/{slug}/issues/new`
//!   Serves the "new issue" modal. Emits a modal-shaped htmx fragment when
//!   `HX-Request: true` is present (no `<html>` wrapper, just the modal markup
//!   with the new-issue form). Without the header it falls back to a full page,
//!   so a no-JS client gets a usable form. The board's "New issue" button
//!   (`board.html:6`) is its live consumer today; the `c` shortcut is intended
//!   to reach the same route once slice 03 binds it.
//!
//! - `GET /team/{team}/project/{slug}/search?q=...`
//!   Returns a list of `<li class="search-result" data-issue-key="...">` items
//!   matching the query. Matching is case-insensitive substring match against
//!   title OR exact match against the issue key (PREFIX-N). It returns a BARE
//!   fragment with no full-page fork, so it has no no-JS path — a named limit
//!   (`architecture.md:411`), not an oversight. Slice 04 binds `/` to it.
//!
//! - `GET /keyboard-help`
//!   Renders the shortcut list: a `<dl>` with one `<dt data-shortcut="X">` /
//!   `<dd>` pair per `SHORTCUTS` entry, which is what the acceptance steps
//!   walk. Two live consumers: the sidebar/dashboard links (`sidebar.html:13`,
//!   `dashboard_root.html:32`) serve it as its own page — the no-JS path
//!   (NFR-4, ODD-8, kept deliberately by ADR-003) — and `keyboard.js` fetches
//!   it on `?` and renders it into `#kb-overlay-root` as an overlay. The fetch
//!   happens ON DEMAND and is not cached; there is no bootstrap.
//!
//!   Intentionally PUBLIC (no session required). This rationale is unchanged and
//!   independent of any client: `base.html` loads the keyboard layer on the
//!   sign-in page too, so gating the route behind a session would break the help
//!   exactly where a stuck user is most likely to ask for it. The shortcut list
//!   is not secret — it is the same list the sidebar link serves.
//!
//! Authorization on the team-scoped routes mirrors issues.rs / projects.rs:
//! signed-in user must belong to the project's team. Non-members get
//! 403; unknown teams/projects get 404.

use crate::bootstrap::{resource_not_found_page, SessionUser};
use crate::session::SESSION_KEY_USER_ID;
use crate::AppState;
use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::header::{HeaderMap, HeaderValue, CACHE_CONTROL, LOCATION, VARY};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use foundry_core::ProjectKey;
use serde::Deserialize;
use tower_sessions::Session;

const HX_REQUEST_HEADER: &str = "hx-request";

/// Every keyboard shortcut shipped in MVP. Update this list when
/// adding new shortcuts; the help overlay enumerates exactly this set
/// (the acceptance test asserts the list is complete).
const SHORTCUTS: &[(&str, &str)] = &[
    ("c", "Create issue"),
    ("/", "Search"),
    ("j", "Next"),
    ("k", "Previous"),
    ("Enter", "Open selected"),
    ("?", "Show this help"),
    ("Esc", "Close modal"),
];

/// The ADR-006 ratification's own obligation on the help copy, and the reason it
/// lives here beside `SHORTCUTS` rather than in a template: it is part of what the
/// help ADVERTISES, and this table is the single source of that.
///
/// D-4 rejected roving tabindex, so the selection ring is not native focus. For a
/// screen-reader user in browse mode, `j`/`k` are the reader's OWN quick-nav keys
/// and never reach the page at all — until DOM focus lands on the board, which is
/// an ARIA composite, and the reader switches into focus mode. So `j`/`k` work
/// **once the board is focused**, and not before.
///
/// The user ratified that cost (Option A, 2026-07-15) **on the condition that the
/// qualifier travels with every KPI-4 claim and that the instruction reaches the
/// USER** — through the help overlay's own copy, which is the discoverability
/// surface this whole feature exists to make honest, not merely through the ADR.
/// An accepted cost nobody is told about is an undocumented bug: an AT user who
/// is never told stands on the board pressing `j` while nothing happens, which is
/// indistinguishable from the feature being absent.
///
/// The SECOND sentence carries UI-7's ratified cost (Option 1's fallback, 2026-07-16),
/// and it is here for the identical reason the first one is. `/` leaves the caret in
/// the search box, which is a text-entry context, so ADR-002 guard 4 correctly hands
/// `j`/`k`/`Enter` to the FIELD — they cannot reach the results until focus leaves it.
/// `Tab` is the way out that costs no carve-out (the browser consumes it natively), but
/// it is a keystroke Mei has no way to GUESS: a results list that silently ignores `j`
/// is indistinguishable from a results list that is not navigable at all, which is this
/// feature's own disease. Blur-on-results would have spent no keystroke, but measurement
/// killed it — at a human's pace it strands the typist mid-query (see upstream-issues.md
/// UI-7). So the cost is real, and a cost that is not written down is one the user pays
/// twice. Asserted by a scenario, not merely intended.
const SELECTION_INSTRUCTION: &str =
    "Screen reader or keyboard-only: press Tab to focus the board first, then j and k move the \
     selection. From the search box, press Tab to reach the results, then j and k move between \
     them and Enter opens the selected issue.";

// =========================================================================
// GET /team/:team/project/:slug/issues/new — new-issue modal
// =========================================================================

pub async fn show_new_issue_modal(
    State(state): State<AppState>,
    Path((team_slug, project_slug)): Path<(String, String)>,
    session: Session,
    headers: HeaderMap,
) -> Response {
    let Some(user) = signed_in_user(&session).await else {
        return redirect_to("/sign-in");
    };
    let team = match state
        .store
        .find_team_by_slug(user.workspace_id, &team_slug)
        .await
    {
        Ok(Some(t)) => t,
        Ok(None) => return resource_not_found_page(),
        Err(err) => return internal_error("find_team_by_slug", err),
    };
    match state.store.is_team_member(team.id, user.user_id).await {
        Ok(true) => {}
        Ok(false) => return resource_not_found_page(),
        Err(err) => return internal_error("is_team_member", err),
    }
    let project = match state
        .store
        .find_project_by_slug(team.id, &project_slug)
        .await
    {
        Ok(Some(p)) => p,
        Ok(None) => return resource_not_found_page(),
        Err(err) => return internal_error("find_project_by_slug", err),
    };
    let (csrf, set_cookie) = crate::csrf::ensure_csrf_cookie(&state, &headers);
    let action = format!("/team/{team_slug}/project/{project_slug}/issues");
    let body = if is_htmx(&headers) {
        // Modal fragment: just the modal element + form. No <html>
        // wrapper — htmx swaps this into the page DOM.
        render_modal_fragment(&action, &csrf, &project.name)
    } else {
        // Full page fallback. The form action is identical so a no-JS
        // submit posts to the same endpoint.
        render_modal_full_page(&action, &csrf, &project.name, &team_slug)
    };
    crate::csrf::response_with_optional_cookie(
        StatusCode::OK,
        Html(body).into_response(),
        set_cookie,
    )
}

/// Render the BARE htmx modal fragment (US-12 / US-R02). Renders the ONE shared
/// `partials/new_issue_modal.html` partial via the `NewIssueModal` view-model —
/// the SAME partial the full-page fallback includes (the one-partial rule,
/// NFR-WEBB-MAINT-02). Selector-and-substring-identical to the previous `format!`:
/// `data-modal="new-issue"`, `role="dialog"`, `aria-modal`, the identical
/// `action`, the hidden `_csrf` field, `input[name=title][autofocus]`. Stays BARE
/// (no `base.html`) so the htmx swap is not double-wrapped.
fn render_modal_fragment(action: &str, csrf_token: &str, project_name: &str) -> String {
    crate::views::NewIssueModal {
        project_name: project_name.to_string(),
        action: action.to_string(),
        csrf: csrf_token.to_string(),
        // A fresh dialog open carries no description (new-issue-dialog-description).
        description: String::new(),
    }
    .render()
    .expect("new_issue_modal partial renders from a fully-resolved, infallible view-model")
}

/// Render the no-JS new-issue FULL-PAGE fallback (US-R02). Extends `base.html`
/// (which links the vendored `/static` stylesheet + scripts, replacing the prior
/// bare `<head>`) and `{% include %}`s the SAME shared partial as the htmx
/// fragment — the form `action` is identical so a no-script submit posts to the
/// same endpoint.
fn render_modal_full_page(
    action: &str,
    csrf_token: &str,
    project_name: &str,
    team_slug: &str,
) -> String {
    crate::views::NewIssueModalPage {
        project_name: project_name.to_string(),
        action: action.to_string(),
        csrf: csrf_token.to_string(),
        team_slug: team_slug.to_string(),
        // A fresh full-page form open carries no description.
        description: String::new(),
    }
    .render()
    .expect("new_issue_modal_page.html renders from a fully-resolved, infallible view-model")
}

// =========================================================================
// GET /team/:team/project/:slug/search?q=... — search fragment
// =========================================================================

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    #[serde(default)]
    pub q: String,
}

pub async fn search_issues(
    State(state): State<AppState>,
    Path((team_slug, project_slug)): Path<(String, String)>,
    session: Session,
    Query(query): Query<SearchQuery>,
) -> Response {
    let Some(user) = signed_in_user(&session).await else {
        return redirect_to("/sign-in");
    };
    let team = match state
        .store
        .find_team_by_slug(user.workspace_id, &team_slug)
        .await
    {
        Ok(Some(t)) => t,
        Ok(None) => return resource_not_found_page(),
        Err(err) => return internal_error("find_team_by_slug", err),
    };
    match state.store.is_team_member(team.id, user.user_id).await {
        Ok(true) => {}
        Ok(false) => return resource_not_found_page(),
        Err(err) => return internal_error("is_team_member", err),
    }
    let project = match state
        .store
        .find_project_by_slug(team.id, &project_slug)
        .await
    {
        Ok(Some(p)) => p,
        Ok(None) => return resource_not_found_page(),
        Err(err) => return internal_error("find_project_by_slug", err),
    };
    let key_prefix = match ProjectKey::try_new(&project.key_prefix) {
        Ok(k) => k,
        Err(err) => return internal_error("project_key_prefix invalid", err),
    };
    let issues = match state.store.list_issues_by_project(project.id).await {
        Ok(rows) => rows,
        Err(err) => return internal_error("list_issues_by_project", err),
    };
    let matches = filter_matches(&issues, &query.q, key_prefix.as_str());
    if !matches.is_empty() {
        return Html(render_search_fragment(&matches, key_prefix.as_str())).into_response();
    }
    // Own-board behaviour is above and unchanged. Here the board answered
    // nothing — so if the query READS AS A KEY, it may be a key an issue left
    // behind when it moved to another board (bulk-move-issues K16): a member who
    // still has `WEB-1` in hand gets one pointer row telling her the key it
    // answers to now, instead of a dead end.
    //
    // The prefix comes from the QUERY, not from this board: she is looking for
    // the key she knows, and the board she searches is rarely the board the key
    // came from. The read itself is member-scoped on the board the issue is on
    // NOW, so a key whose issue she could not open answers exactly as a key
    // nobody ever used does.
    let Some((former_prefix, former_number)) = parse_key_query(&query.q) else {
        return Html(render_search_fragment(&[], key_prefix.as_str())).into_response();
    };
    let moved = match state
        .store
        .find_issue_by_former_key(
            user.workspace_id,
            user.user_id,
            &former_prefix,
            former_number,
        )
        .await
    {
        Ok(home) => home,
        Err(err) => return internal_error("find_issue_by_former_key", err),
    };
    let Some(home) = moved else {
        return Html(render_search_fragment(&[], key_prefix.as_str())).into_response();
    };
    Html(render_pointer_fragment(
        &home,
        &former_prefix,
        former_number,
    ))
    .into_response()
}

/// The query read as an issue key: `(PREFIX, N)` for a trimmed `PREFIX-N`, and
/// `None` for anything else — a title substring, a bare number, a negative or
/// unparsable number, or an empty query.
///
/// The prefix is upper-cased because that is the one form a key is ever stored
/// and shown in (`ProjectKey`), so `web-1` typed in a hurry finds what `WEB-1`
/// finds. The exact-key path of [`filter_matches`] compares case-insensitively
/// for the same reason.
fn parse_key_query(query: &str) -> Option<(String, i32)> {
    let (prefix, number) = query.trim().rsplit_once('-')?;
    if prefix.is_empty() || !prefix.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let number: i32 = number.parse().ok()?;
    if number <= 0 {
        return None;
    }
    Some((prefix.to_ascii_uppercase(), number))
}

/// Filter `issues` by either an exact-key match (`PREFIX-N`) or a
/// case-insensitive substring match against the title. An empty query
/// returns every issue, so a client can distinguish "no query" from "query
/// matched nothing". No client consumes this yet — `/` is unbound until slice 04.
fn filter_matches<'a>(
    issues: &'a [foundry_store::IssueRow],
    query: &str,
    key_prefix: &str,
) -> Vec<&'a foundry_store::IssueRow> {
    let q = query.trim();
    if q.is_empty() {
        return issues.iter().collect();
    }
    // Exact-key path: `AUTH-2` matches issue number 2 exactly.
    if let Some((prefix, number_str)) = q.rsplit_once('-') {
        if prefix.eq_ignore_ascii_case(key_prefix) {
            if let Ok(n) = number_str.parse::<i32>() {
                return issues.iter().filter(|i| i.number == n).collect();
            }
        }
    }
    // Substring path: title contains the query (case-insensitive).
    let needle = q.to_ascii_lowercase();
    issues
        .iter()
        .filter(|i| i.title.to_ascii_lowercase().contains(&needle))
        .collect()
}

/// Render the BARE htmx search-results fragment (US-K01 / US-12) from the
/// `partials/search_results.html` Askama partial via the `SearchResults`
/// view-model. Selector-and-substring-identical to the previous `format!`:
/// the `ul.search-results` wrapper with one `li.search-result[data-issue-key]`
/// (each carrying its `.key` + `.title` spans) per match, AND the empty
/// `ul.search-results[data-empty="true"]` no-match state. Stays BARE (no
/// `base.html`) so the fragment swap is not double-wrapped. Askama
/// auto-escapes the key/title (replacing the manual `html_escape`).
fn render_search_fragment(matches: &[&foundry_store::IssueRow], key_prefix: &str) -> String {
    crate::views::SearchResults {
        items: matches
            .iter()
            .map(|i| crate::views::SearchResultRow {
                key: format!("{key_prefix}-{n}", n = i.number),
                title: i.title.clone(),
                // A row of this board's own issues; it renders exactly as it
                // always has.
                formerly: None,
            })
            .collect(),
    }
    .render()
    .expect("search_results partial renders from a fully-resolved, infallible view-model")
}

/// The ONE pointer row a key an issue left behind answers with
/// (bulk-move-issues K16): the key the issue carries today, its title, the
/// address it answers to, and the key she searched for, so she can tell this is
/// her issue.
///
/// It renders through the SAME `search_results.html` partial as every other
/// result, so a client that can read one row can read this one.
fn render_pointer_fragment(
    home: &foundry_store::issue_move::FormerKeyHome,
    former_prefix: &str,
    former_number: i32,
) -> String {
    crate::views::SearchResults {
        items: vec![crate::views::SearchResultRow {
            key: home.key(),
            title: home.title.clone(),
            formerly: Some(crate::views::FormerKeyPointer {
                former_key: format!("{former_prefix}-{former_number}"),
                address: home.address(),
            }),
        }],
    }
    .render()
    .expect("search_results partial renders from a fully-resolved, infallible view-model")
}

// =========================================================================
// GET /keyboard-help — shortcut help overlay (public)
// =========================================================================

/// Which body `GET /keyboard-help` answers. Exactly two, decided ONCE from the
/// request headers by [`help_variant`] (ui-bare-pages ADR-BARE-PAGES-002).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HelpVariant {
    /// The framed page a top-level navigation lands on.
    Page,
    /// The bare overlay fragment every other client is given — today's body.
    Fragment,
}

/// The one request header the arm is decided from, and therefore the one header
/// the answer declares itself to depend on (ui-bare-pages ADR-BARE-PAGES-001).
const SEC_FETCH_DEST_HEADER: &str = "sec-fetch-dest";

/// TOTAL over every header map. `document` — the destination ONLY a top-level
/// navigation carries, and one a page script cannot set — answers the framed
/// page; every other declared destination, every value this does not recognise,
/// and an absent header answer the fragment, which is the safe arm and today's
/// behaviour.
fn help_variant(headers: &HeaderMap) -> HelpVariant {
    match headers
        .get(SEC_FETCH_DEST_HEADER)
        .and_then(|value| value.to_str().ok())
    {
        Some(destination) if destination.eq_ignore_ascii_case("document") => HelpVariant::Page,
        _ => HelpVariant::Fragment,
    }
}

pub async fn show_keyboard_help(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
) -> Response {
    // Render the BARE htmx help overlay (US-K02 / US-12) from the
    // `partials/keyboard_help.html` Askama partial via the `KeyboardHelp`
    // view-model. Selector-and-substring-identical to the previous `format!`:
    // `section.keyboard-help[role="dialog"][aria-label="Keyboard shortcuts"]`
    // with the `header>h2` heading and one `dt[data-shortcut]`+`dd` pair per
    // shortcut. Stays BARE (no `base.html`). Askama auto-escapes key/label
    // (replacing the manual `html_escape`).
    if help_variant(&headers) == HelpVariant::Fragment {
        let body = crate::views::KeyboardHelp {
            entries: shortcut_entries(),
            selection_instruction: SELECTION_INSTRUCTION.to_string(),
        }
        .render()
        .expect("keyboard_help partial renders from a fully-resolved, infallible view-model");
        // The fragment body is identical for every client of this arm and
        // carries no identity, and keyboard.js fetches it on every press, so it
        // stays KEEPABLE: forbidding its reuse would cost a round trip for
        // nothing. It still names both dependencies.
        return with_cache_contract(Html(body).into_response(), Keepable::Yes);
    }
    // THE PAGE ARM, and WHICH FRAME it takes follows WHO IS ASKING
    // (ADR-BARE-PAGES-002, user ruling of 2026-11-21). The frame choice is NOT
    // an authorization decision: the route stays PUBLIC and refuses nobody, so
    // the help is still readable from the sign-in page where a stuck operator
    // asks for it.
    //
    // A session alone is not an acting identity. The session cookie outlives
    // the account: an administrator removes her at four o'clock and her browser
    // still holds the cookie. The rail would then be assembled from the neutral
    // fallback and greet her as "there" in "your workspace" — a page that reads
    // as a defect of her account rather than as the shortcut list she asked
    // for. So the store must still answer for her before she is given a frame
    // that names a workspace, and the read is the SHIPPED membership-joined
    // resolution. A store error takes the same arm as a missing membership:
    // fail-closed to the public card, which names nobody and refuses nothing.
    let framed = match signed_in_user(&session).await {
        Some(user) => match state.store.resolve_active_workspace(user.user_id).await {
            Ok(Some(_)) => Some(user),
            Ok(None) => None,
            Err(err) => {
                tracing::error!(error = %err, "keyboard help: resolve_active_workspace failed; card frame");
                None
            }
        },
        None => None,
    };
    let Some(user) = framed else {
        let body = crate::views::KeyboardHelpPage {
            entries: shortcut_entries(),
            selection_instruction: SELECTION_INSTRUCTION.to_string(),
        }
        .render()
        .expect("keyboard_help_page renders from a fully-resolved, infallible view-model");
        return with_cache_contract(Html(body).into_response(), Keepable::No);
    };
    // THE FRAME'S INPUTS, assembled exactly as the shipped caller at
    // `projects.rs::show_create_form` assembles them — one mint, one authority
    // read, one nav call, and the mint's cookie carried on the answer.
    //
    // The CSRF mint is not decoration here: the rail footer's sign-out form
    // renders `nav.csrf`, and the POST is checked by comparing that value with
    // the `foundry_csrf` cookie. A frame assembled without the mint, or one
    // whose Set-Cookie is dropped on the way out, LOOKS right and refuses the
    // single press on it — from this page alone, while every other page's
    // sign-out still works.
    let (csrf, set_cookie) = crate::csrf::ensure_csrf_cookie(&state, &headers);
    let is_instance_admin = crate::nav::resolve_is_instance_admin(&state, user.user_id).await;
    // `home_for`, not a section of this page's own: the shortcut list owns no
    // primary rail member, and `home_for` is the shipped answer for every page
    // that owns none, so exactly one member stays marked and no new nav rule
    // appears.
    let nav = crate::nav::NavContext::home_for(
        &state,
        user.user_id,
        user.workspace_id,
        is_instance_admin,
        csrf,
    )
    .await;
    let body = crate::views::KeyboardHelpAppPage {
        entries: shortcut_entries(),
        selection_instruction: SELECTION_INSTRUCTION.to_string(),
        nav,
    }
    .render()
    .expect("keyboard_help_app_page renders from a fully-resolved, infallible view-model");
    let answer = crate::csrf::response_with_optional_cookie(
        StatusCode::OK,
        Html(body).into_response(),
        set_cookie,
    );
    with_cache_contract(answer, Keepable::No)
}

/// Whether a cache may keep an answer of this route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keepable {
    Yes,
    No,
}

/// The cache contract EVERY answer of this route carries, set in ONE place
/// beside the decisions it describes (ADR-BARE-PAGES-002).
///
/// `Vary` names BOTH request facts the answer is chosen from: the declared
/// destination picks the body, and the cookie picks the frame. A cache told
/// only one of the two, or neither, may hand the page body to the overlay's
/// fetch, the bare list to a browser opening the address, or one operator's
/// framed page — which names her workspace in the rail — to the next reader of
/// the same address. Every one of those defects is visible only at the cache
/// and only to the OTHER reader, which is why the header goes on every arm and
/// not only on the new one.
///
/// `no-store` goes on the PAGE arms alone. Naming the cookie is not enough for
/// them: a private cache keyed on a cookie that has since been CLEARED is free
/// to show her workspace again through the back button, to her or to whoever
/// opens the browser next.
fn with_cache_contract(mut response: Response, keepable: Keepable) -> Response {
    response
        .headers_mut()
        .insert(VARY, HeaderValue::from_static("Sec-Fetch-Dest, Cookie"));
    if keepable == Keepable::No {
        response
            .headers_mut()
            .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    response
}

/// The advertised rows, built from [`SHORTCUTS`] and from nothing else. The ONE
/// builder every arm of this route derives its rows from, so an added row
/// reaches each arm together; an arm with a list of its own is the drift the
/// `SHORTCUTS` comment warns about.
fn shortcut_entries() -> Vec<crate::views::ShortcutEntry> {
    SHORTCUTS
        .iter()
        .map(|(key, label)| crate::views::ShortcutEntry {
            key: (*key).to_string(),
            label: (*label).to_string(),
        })
        .collect()
}

// =========================================================================
// internals (mirror issues.rs / projects.rs)
// =========================================================================

async fn signed_in_user(session: &Session) -> Option<SessionUser> {
    session
        .get::<SessionUser>(SESSION_KEY_USER_ID)
        .await
        .ok()
        .flatten()
}

fn is_htmx(headers: &HeaderMap) -> bool {
    headers
        .get(HX_REQUEST_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

fn redirect_to(location: &str) -> Response {
    let mut hdrs = HeaderMap::new();
    if let Ok(v) = HeaderValue::from_str(location) {
        hdrs.insert(LOCATION, v);
    }
    (StatusCode::SEE_OTHER, hdrs, "").into_response()
}

fn internal_error<E: std::fmt::Display>(label: &str, err: E) -> Response {
    tracing::error!(error = %err, "{label} failed");
    (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response()
}
