//! Step definitions for `tests/features/bulk-move-issues-01-move.feature` and
//! `tests/features/bulk-move-issues-02-rights.feature` — moving a handful of
//! ticked issues from one board onto another, and who may do it where.
//!
//! DRIVING PORT ONLY. Every stimulus is an HTTP request against the
//! in-process axum router: the board page GET (which must render one tick box
//! per card, named `issue` and carrying that card's number, plus a "Move to"
//! picker whose option VALUE is the target board's own address), the move form
//! POST, the two served board pages, the target board's change report and the
//! moved issue's own page. Nothing here calls a store, service or domain
//! function of the move itself: the selection is read out of the rendered form
//! and posted straight back, so the stimulus is the move's real wire contract
//! rather than a guess at it. Turning select mode on and ticking a card is
//! script-driven and is NOT observed by these steps — the ticked state and its
//! size are recorded untested, with their owner, in the acceptance brief.
//!
//! The seeding Givens are PRECONDITIONS, not the behaviour under test, and
//! write through the harness pool like every other board feature's fixture
//! (the shipped `a workspace "Acme" exists with a member "Mei" on team
//! "Backend"` Given from feature_board_new_issue and `Mei is signed in` from
//! us_07_project_create are REUSED unchanged and are not redefined here).
//! Lane rows are written explicitly rather than through the grandfather seed,
//! because the whole point of the fixture is two boards with DIFFERENT lists:
//! one list name the two boards share byte for byte, and one list the target
//! board does not own at all.
//!
//! EXPECTED VALUES COME FROM THE FIXTURE, never from a production helper: the
//! target numbers (PLAT-5, PLAT-6, PLAT-7) are the three numbers Platform has
//! not handed out yet, and the landing lists are named in the scenarios. No
//! step recomputes a key, a lane choice or a position with the code under
//! test.
//!
//! RIGHTS AND REFUSALS. The second member of the fixture exists for one
//! reason: a board Mei is on no team of is only observable at all by someone
//! who may read it, so "that board gained nothing" is read by its own member
//! rather than from the database. A refusal aimed at a board she may not open
//! is compared BYTE FOR BYTE against the same form aimed at a board that never
//! existed; a refusal the board can decide without writing anything is read as
//! the house error element with something in it (the wording is not pinned —
//! silence is the failure, not a particular sentence).
//!
//! LAYER: real adapter + real HTTP (`@real-io`) — real Postgres through the
//! shared testcontainer and a per-scenario schema, the real session store and
//! the real double-submit CSRF middleware. Example-based: the broad input,
//! ordering, placement and offering laws live with the pure plan in
//! foundry-core and the page builder's own tests.

use crate::support::harness::{establish_session, get_with_cookie, InProcHarness, PostOutcome};
use crate::world::FoundryWorld;
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use reqwest::redirect::Policy;
use scraper::{Html, Selector};
use secrecy::SecretString;
use sqlx::PgPool;
use std::collections::HashMap;

const TEST_NOW: &str = "2026-01-15T12:00:00Z";
const MEI_EMAIL: &str = "mei@acme.com";
const MEMBER_PASSWORD: &str = "mei-correct-horse-battery-staple";
/// The member of the OTHER team: the only person who can look at the board Mei
/// cannot, which is what makes "that board gained nothing" observable at all.
const RAVI_EMAIL: &str = "ravi@acme.com";
const RAVI_PASSWORD: &str = "ravi-correct-horse-battery-staple";
const WORKSPACE_NAME: &str = "Acme";
/// Title every seeded card carries unless a scenario names its own.
const SEED_TITLE: &str = "Seeded issue";
/// The board of the same-board refusal scenario — a FIXTURE value: the Gherkin
/// names this board twice in that scenario's When (the board she posts from and
/// the board she picks as the destination), so the refusal has to be about it.
const SAME_BOARD: &str = "Web";

fn now_anchor() -> time::OffsetDateTime {
    time::OffsetDateTime::parse(TEST_NOW, &time::format_description::well_known::Rfc3339)
        .expect("parse anchor")
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(Policy::none())
        .cookie_store(false)
        .build()
        .expect("build reqwest client")
}

async fn ensure_harness(world: &mut FoundryWorld) {
    if world.harness.is_none() {
        world.harness = Some(InProcHarness::spawn(now_anchor()).await);
    }
    if world.http.is_none() {
        world.http = Some(client());
    }
}

fn harness(world: &FoundryWorld) -> &InProcHarness {
    world.harness.as_ref().expect("harness spawned by a Given")
}

fn pool(world: &FoundryWorld) -> PgPool {
    harness(world).app.state.store.pool().clone()
}

fn http(world: &FoundryWorld) -> reqwest::Client {
    world.http.as_ref().expect("http client").clone()
}

fn record_outcome(world: &mut FoundryWorld, outcome: PostOutcome) {
    world.last_status = Some(outcome.status);
    world.last_headers = Some(outcome.headers);
    world.last_body = Some(outcome.body);
}

fn served_body(world: &FoundryWorld) -> String {
    world
        .last_body
        .clone()
        .expect("a When step must have fetched a page before this assertion")
}

// ===========================================================================
// Small text helpers (fixture language, not production rules)
// ===========================================================================

/// Split a spoken list ("WEB-1, WEB-2 and WEB-3", "PLAT-3, PLAT-4 then
/// PLAT-7") into its items, in the order spoken.
fn spoken_list(phrase: &str) -> Vec<String> {
    phrase
        .split(',')
        .flat_map(|part| part.split(" and "))
        .flat_map(|part| part.split(" then "))
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .collect()
}

fn number_of(key: &str) -> i32 {
    key.rsplit_once('-')
        .and_then(|(_, number)| number.parse().ok())
        .unwrap_or_else(|| panic!("issue key {key:?} must end in -N"))
}

fn prefix_of(key: &str) -> String {
    key.rsplit_once('-')
        .map(|(prefix, _)| prefix.to_string())
        .unwrap_or_else(|| panic!("issue key {key:?} must contain a -"))
}

fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            dash = false;
        } else if !out.is_empty() && !dash {
            out.push('-');
            dash = true;
        }
    }
    out.trim_end_matches('-').to_string()
}

/// The lane slug a list label mints: lower case, every run of non-alphanumeric
/// characters folded to one underscore ("In-Progress" → `in_progress`).
fn list_slug(label: &str) -> String {
    let mut out = String::new();
    let mut underscore = false;
    for ch in label.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            underscore = false;
        } else if !out.is_empty() && !underscore {
            out.push('_');
            underscore = true;
        }
    }
    out.trim_end_matches('_').to_string()
}

// ===========================================================================
// Reading the served pages
// ===========================================================================

/// Every column of a served board page: its visible list name and the keys of
/// its cards, both in rendered order.
fn board_lists(body: &str) -> Vec<(String, Vec<String>)> {
    let doc = Html::parse_document(body);
    let column = Selector::parse("section.column").expect("valid selector");
    let heading = Selector::parse("h3").expect("valid selector");
    let card = Selector::parse("article.issue-card").expect("valid selector");
    doc.select(&column)
        .map(|col| {
            let label = col
                .select(&heading)
                .next()
                .map(|h| h.text().collect::<String>().trim().to_string())
                .unwrap_or_default();
            let keys = col
                .select(&card)
                .map(|c| {
                    c.value()
                        .attr("data-issue-key")
                        .unwrap_or_default()
                        .to_string()
                })
                .collect();
            (label, keys)
        })
        .collect()
}

/// The keys of every card a served board page shows, in rendered order.
fn board_keys(body: &str) -> Vec<String> {
    let lists = board_lists(body);
    assert!(
        !lists.is_empty(),
        "WHAT: the page carries no board columns at all. \
         WHY: every board observation of this feature reads the cards a board \
         shows, so a page with no columns proves nothing. \
         HOW: serve the board page for this address. Body was: {body}"
    );
    lists.into_iter().flat_map(|(_, keys)| keys).collect()
}

/// The value of the tick box the named card carries — the number the move form
/// submits for that card.
fn tick_value(body: &str, key: &str) -> String {
    let doc = Html::parse_document(body);
    let card = Selector::parse("article.issue-card").expect("valid selector");
    let tick = Selector::parse(r#"input[name="issue"]"#).expect("valid selector");
    let found = doc
        .select(&card)
        .find(|c| c.value().attr("data-issue-key") == Some(key));
    let card = found.unwrap_or_else(|| {
        panic!(
            "WHAT: the board shows no card for {key}. \
             WHY: a member cannot tick a card the board does not render, so the \
             move cannot be driven at all. \
             HOW: render {key} on this board. Body was: {body}"
        )
    });
    let input = card.select(&tick).next().unwrap_or_else(|| {
        panic!(
            "WHAT: the card for {key} carries no tick box named \"issue\". \
             WHY: the tick box IS the selection the move form submits; without \
             it select mode cannot name this card and the move is unreachable \
             with scripting off. \
             HOW: render one tick box named \"issue\" inside every issue card, \
             carrying that card's number. Card markup was: {html}",
            html = card.html()
        )
    });
    let value = input.value().attr("value").unwrap_or_default().to_string();
    assert!(
        !value.is_empty(),
        "WHAT: the tick box of {key} submits an empty value. \
         WHY: the move form identifies each ticked card by its number, so an \
         empty value names no issue. \
         HOW: set the tick box value to the card's issue number."
    );
    value
}

/// Every option the "Move to" picker offers as `(visible text, value)`, or
/// `None` when the page offers no such picker at all.
fn picker_options(body: &str) -> Option<Vec<(String, String)>> {
    let doc = Html::parse_document(body);
    let picker = Selector::parse(r#"select[name="target"]"#).expect("valid selector");
    let option = Selector::parse("option").expect("valid selector");
    let select = doc.select(&picker).next()?;
    Some(
        select
            .select(&option)
            .map(|o| {
                (
                    o.text().collect::<String>().trim().to_string(),
                    o.value().attr("value").unwrap_or_default().to_string(),
                )
            })
            .collect(),
    )
}

/// The "Move to" picker's option value for the named board — the address the
/// move form submits as its target.
fn picker_value(body: &str, board_name: &str) -> String {
    let offered = picker_options(body).unwrap_or_else(|| {
        panic!(
            "WHAT: the board page offers no \"Move to\" picker named \"target\". \
             WHY: the picker is where a member chooses the board to move to, and \
             its option value is the only address the move accepts. \
             HOW: render a select named \"target\" on the board page, holding one \
             option per board the member can open. Body was: {body}"
        )
    });
    let chosen = offered
        .iter()
        .find(|(text, _)| text == board_name)
        .or_else(|| offered.iter().find(|(text, _)| text.contains(board_name)));
    let (_, value) = chosen.unwrap_or_else(|| {
        panic!(
            "WHAT: the \"Move to\" picker offers no option for the {board_name:?} board. \
             WHY: a member who cannot choose the target board cannot move anything there. \
             HOW: offer every board of this workspace the member can open. \
             Offered: {offered:?}"
        )
    });
    assert!(
        !value.is_empty(),
        "WHAT: the {board_name:?} option in the picker carries an empty value. \
         WHY: the option value is the address the move posts; an empty one names \
         no board. \
         HOW: set each option value to that board's own address."
    );
    value.clone()
}

/// One change row of the served change report.
struct ReportRow {
    key: String,
    field: String,
    old: String,
    new: String,
}

fn report_rows(body: &str) -> Vec<ReportRow> {
    let doc = Html::parse_document(body);
    let container = Selector::parse("[data-change-report]").expect("valid selector");
    assert!(
        doc.select(&container).next().is_some(),
        "WHAT: the page carries no change report. \
         WHY: the report is where a reader learns which board an issue came \
         from and under which key. \
         HOW: serve the change report for this board. Body was: {body}"
    );
    let row = Selector::parse("[data-change-report] .report-event").expect("valid selector");
    let old_cell = Selector::parse(".old").expect("valid selector");
    let new_cell = Selector::parse(".new").expect("valid selector");
    let cell_text = |element: &scraper::ElementRef<'_>, selector: &Selector| {
        element
            .select(selector)
            .next()
            .map(|c| c.text().collect::<String>().trim().to_string())
            .unwrap_or_default()
    };
    doc.select(&row)
        .map(|r| ReportRow {
            key: r
                .value()
                .attr("data-issue-key")
                .unwrap_or_default()
                .to_string(),
            field: r
                .value()
                .attr("data-change-field")
                .unwrap_or_default()
                .to_string(),
            old: cell_text(&r, &old_cell),
            new: cell_text(&r, &new_cell),
        })
        .collect()
}

// ===========================================================================
// Addresses (read back from the store, never re-derived from a display name)
// ===========================================================================

async fn board_path_by_name(world: &FoundryWorld, board_name: &str) -> String {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT t.slug, p.slug FROM projects p JOIN teams t ON t.id = p.team_id
          WHERE p.name = $1",
    )
    .bind(board_name)
    .fetch_optional(&pool(world))
    .await
    .expect("query the board address");
    let (team_slug, project_slug) =
        row.unwrap_or_else(|| panic!("the {board_name:?} board must be seeded by a Given"));
    format!("/team/{team_slug}/project/{project_slug}")
}

async fn board_path_by_prefix(world: &FoundryWorld, key_prefix: &str) -> String {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT t.slug, p.slug FROM projects p JOIN teams t ON t.id = p.team_id
          WHERE p.key_prefix = $1",
    )
    .bind(key_prefix)
    .fetch_optional(&pool(world))
    .await
    .expect("query the board address");
    let (team_slug, project_slug) = row
        .unwrap_or_else(|| panic!("a board with key prefix {key_prefix:?} must be seeded first"));
    format!("/team/{team_slug}/project/{project_slug}")
}

// ===========================================================================
// Authenticated requests
// ===========================================================================

/// Mint a CSRF cookie + token. The cookie is independent of the session (see
/// `support::harness::signed_in_post`), so the two are paired by the caller.
async fn mint_csrf(harness: &InProcHarness, http: &reqwest::Client) -> String {
    let base = harness.base_url();
    let response = http
        .get(format!("{base}/sign-in"))
        .send()
        .await
        .expect("get /sign-in for a csrf cookie");
    response
        .headers()
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|cookie| cookie.starts_with("foundry_csrf="))
        .and_then(|cookie| cookie.strip_prefix("foundry_csrf="))
        .and_then(|rest| rest.split(';').next())
        .expect("/sign-in must mint a foundry_csrf cookie")
        .to_string()
}

/// Sign the named member in and return the cookie header plus the CSRF token
/// to submit with a form.
async fn cookies_for(world: &FoundryWorld, email: &str, password: &str) -> (String, String) {
    let client = http(world);
    let session = establish_session(harness(world), &client, email, password).await;
    let csrf = mint_csrf(harness(world), &client).await;
    (format!("{session}; foundry_csrf={csrf}"), csrf)
}

/// Sign Mei in and return the cookie header plus the CSRF token to submit.
async fn mei_cookies(world: &FoundryWorld) -> (String, String) {
    cookies_for(world, MEI_EMAIL, MEMBER_PASSWORD).await
}

/// GET `path` as the named member and record the answer for the following
/// assertions. A read needs no CSRF token, so only the session is established.
async fn open_as(world: &mut FoundryWorld, email: &str, password: &str, path: &str) -> PostOutcome {
    ensure_harness(world).await;
    let session = establish_session(harness(world), &http(world), email, password).await;
    let outcome = get_with_cookie(harness(world), &http(world), path, &session).await;
    world.last_status = Some(outcome.status);
    world.last_headers = Some(outcome.headers.clone());
    world.last_body = Some(outcome.body.clone());
    outcome
}

/// GET `path` as Mei and record the answer for the following assertions.
async fn open_as_mei(world: &mut FoundryWorld, path: &str) -> PostOutcome {
    open_as(world, MEI_EMAIL, MEMBER_PASSWORD, path).await
}

/// A member of the named board's own team: Mei where she is one, otherwise the
/// member whose team owns that board. A board nobody who can read it looks at
/// cannot be observed at all, and the move's whole promise is about who may
/// reach which board.
async fn reader_of_board(world: &FoundryWorld, board_name: &str) -> (&'static str, &'static str) {
    let (mei_may_read,): (bool,) = sqlx::query_as(
        "SELECT EXISTS (
             SELECT 1 FROM projects p
               JOIN team_memberships tm ON tm.team_id = p.team_id
               JOIN users u ON u.id = tm.user_id
              WHERE p.name = $1 AND u.email_lower = $2)",
    )
    .bind(board_name)
    .bind(MEI_EMAIL)
    .fetch_one(&pool(world))
    .await
    .expect("ask whether Mei is a member of the board's team");
    if mei_may_read {
        (MEI_EMAIL, MEMBER_PASSWORD)
    } else {
        (RAVI_EMAIL, RAVI_PASSWORD)
    }
}

/// GET `path` as a member who may read the named board.
async fn open_board_page(world: &mut FoundryWorld, board_name: &str, path: &str) -> PostOutcome {
    let (email, password) = reader_of_board(world, board_name).await;
    open_as(world, email, password, path).await
}

/// Submit the move form of `source_path` as Mei, with the fields given, and
/// record the answer. The one place a move is posted: every scenario, offered
/// or hand-crafted, goes through this.
async fn post_move_form(world: &mut FoundryWorld, source_path: &str, fields: &[(&str, String)]) {
    ensure_harness(world).await;
    let (cookie, csrf) = mei_cookies(world).await;
    let mut form: Vec<(&str, String)> = vec![("_csrf", csrf)];
    form.extend(fields.iter().cloned());
    let base = harness(world).base_url();
    let response = http(world)
        .post(format!("{base}{source_path}/issues/move"))
        .header(reqwest::header::COOKIE, cookie)
        .form(&form)
        .send()
        .await
        .expect("post the move form");
    let outcome = PostOutcome {
        status: response.status(),
        headers: response.headers().clone(),
        body: response.text().await.unwrap_or_default(),
    };
    record_outcome(world, outcome);
}

// ===========================================================================
// Given — the two boards, their lists and their cards
// ===========================================================================

#[given(regex = r#"^Mei also belongs to team "([^"]+)"$"#)]
async fn mei_also_belongs_to_team(world: &mut FoundryWorld, team: String) {
    ensure_harness(world).await;
    let pool = pool(world);
    let (workspace,): (uuid::Uuid,) = sqlx::query_as("SELECT id FROM workspaces WHERE name = $1")
        .bind(WORKSPACE_NAME)
        .fetch_one(&pool)
        .await
        .expect("the workspace Given must run first");
    let (user,): (uuid::Uuid,) = sqlx::query_as("SELECT id FROM users WHERE email_lower = $1")
        .bind(MEI_EMAIL)
        .fetch_one(&pool)
        .await
        .expect("the member Given must run first");
    let team_id = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO teams (id, workspace_id, name, slug) VALUES ($1, $2, $3, $4)")
        .bind(team_id)
        .bind(workspace)
        .bind(&team)
        .bind(slugify(&team))
        .execute(&pool)
        .await
        .expect("insert the second team");
    sqlx::query("INSERT INTO team_memberships (team_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(team_id)
        .bind(user)
        .execute(&pool)
        .await
        .expect("insert the second team membership");
}

#[given(regex = r#"^team "([^"]+)" has the "([^"]+)" board \(key "([^"]+)"\) with lists (.+)$"#)]
async fn team_has_board_with_lists(
    world: &mut FoundryWorld,
    team: String,
    board: String,
    key_prefix: String,
    lists: String,
) {
    ensure_harness(world).await;
    let pool = pool(world);
    let (workspace,): (uuid::Uuid,) = sqlx::query_as("SELECT id FROM workspaces WHERE name = $1")
        .bind(WORKSPACE_NAME)
        .fetch_one(&pool)
        .await
        .expect("the workspace Given must run first");
    let (team_id,): (uuid::Uuid,) =
        sqlx::query_as("SELECT id FROM teams WHERE workspace_id = $1 AND name = $2")
            .bind(workspace)
            .bind(&team)
            .fetch_one(&pool)
            .await
            .unwrap_or_else(|e| panic!("team {team:?} must exist before its board: {e}"));
    let project_id = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO projects (id, team_id, workspace_id, name, slug, key_prefix, next_issue_number)
              VALUES ($1, $2, $3, $4, $5, $6, 1)",
    )
    .bind(project_id)
    .bind(team_id)
    .bind(workspace)
    .bind(&board)
    .bind(slugify(&board))
    .bind(&key_prefix)
    .execute(&pool)
    .await
    .expect("insert the board");
    for (position, label) in spoken_list(&lists).iter().enumerate() {
        sqlx::query(
            "INSERT INTO lanes (id, project_id, workspace_id, slug, label, position)
                  VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(uuid::Uuid::now_v7())
        .bind(project_id)
        .bind(workspace)
        .bind(list_slug(label))
        .bind(label)
        .bind(position as i32)
        .execute(&pool)
        .await
        .expect("insert the board's list");
    }
}

#[given(regex = r#"^the "([^"]+)" board holds:$"#)]
async fn board_holds(world: &mut FoundryWorld, board: String, step: &Step) {
    ensure_harness(world).await;
    let pool = pool(world);
    let (project_id, workspace): (uuid::Uuid, uuid::Uuid) =
        sqlx::query_as("SELECT id, workspace_id FROM projects WHERE name = $1")
            .bind(&board)
            .fetch_one(&pool)
            .await
            .unwrap_or_else(|e| panic!("the {board:?} board must be seeded first: {e}"));
    let (author,): (uuid::Uuid,) = sqlx::query_as("SELECT id FROM users WHERE email_lower = $1")
        .bind(MEI_EMAIL)
        .fetch_one(&pool)
        .await
        .expect("the member Given must run first");

    let table = step.table.as_ref().expect("an issue/list data table");
    let mut filled: HashMap<String, i32> = HashMap::new();
    let mut highest = 0;
    for row in table.rows.iter().skip(1) {
        let key = row[0].trim().to_string();
        let list = row[1].trim().to_string();
        let number = number_of(&key);
        let (slug,): (String,) =
            sqlx::query_as("SELECT slug FROM lanes WHERE project_id = $1 AND label = $2")
                .bind(project_id)
                .bind(&list)
                .fetch_one(&pool)
                .await
                .unwrap_or_else(|e| panic!("the {board:?} board must own a {list:?} list: {e}"));
        let position = {
            let next = filled.entry(slug.clone()).or_insert(0);
            let position = *next;
            *next += 1;
            position
        };
        sqlx::query(
            "INSERT INTO issues
                  (id, project_id, workspace_id, number, title, description_md, state, position, author_id)
                  VALUES ($1, $2, $3, $4, $5, '', $6, $7, $8)",
        )
        .bind(uuid::Uuid::now_v7())
        .bind(project_id)
        .bind(workspace)
        .bind(number)
        .bind(SEED_TITLE)
        .bind(&slug)
        .bind(position)
        .bind(author)
        .execute(&pool)
        .await
        .expect("insert the seeded card");
        highest = highest.max(number);
    }
    // The board has handed out every number up to the highest seeded one, so
    // the next issue it numbers is the one after it. This is what makes a
    // re-key distinguishable from a kept number on the target board.
    sqlx::query("UPDATE projects SET next_issue_number = $1 WHERE id = $2")
        .bind(highest + 1)
        .bind(project_id)
        .execute(&pool)
        .await
        .expect("set the board's next issue number");
}

#[given(
    regex = r#"^([A-Z]+-\d+) reads "([^"]+)", with the comment "([^"]+)" and the file "([^"]+)"$"#
)]
async fn issue_reads_with_children(
    world: &mut FoundryWorld,
    key: String,
    title: String,
    comment: String,
    filename: String,
) {
    ensure_harness(world).await;
    let pool = pool(world);
    let (issue_id, workspace): (uuid::Uuid, uuid::Uuid) = sqlx::query_as(
        "SELECT i.id, i.workspace_id FROM issues i JOIN projects p ON p.id = i.project_id
          WHERE p.key_prefix = $1 AND i.number = $2",
    )
    .bind(prefix_of(&key))
    .bind(number_of(&key))
    .fetch_one(&pool)
    .await
    .unwrap_or_else(|e| panic!("{key} must be seeded before it is described: {e}"));
    let (author,): (uuid::Uuid,) = sqlx::query_as("SELECT id FROM users WHERE email_lower = $1")
        .bind(MEI_EMAIL)
        .fetch_one(&pool)
        .await
        .expect("the member Given must run first");
    sqlx::query("UPDATE issues SET title = $1 WHERE id = $2")
        .bind(&title)
        .bind(issue_id)
        .execute(&pool)
        .await
        .expect("title the issue");
    sqlx::query(
        "INSERT INTO comments (id, workspace_id, issue_id, author_id, body_markdown, body_html)
              VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(uuid::Uuid::now_v7())
    .bind(workspace)
    .bind(issue_id)
    .bind(author)
    .bind(&comment)
    .bind(format!("<p>{comment}</p>"))
    .execute(&pool)
    .await
    .expect("seed the comment");
    let bytes: &[u8] = b"stack trace of the failing submit";
    sqlx::query(
        "INSERT INTO issue_attachments
              (id, issue_id, workspace_id, uploader_id, filename, content_type, size_bytes, sha256_hex, content)
              VALUES ($1, $2, $3, $4, $5, 'text/plain', $6, $7, $8)",
    )
    .bind(uuid::Uuid::now_v7())
    .bind(issue_id)
    .bind(workspace)
    .bind(author)
    .bind(&filename)
    .bind(bytes.len() as i64)
    .bind(format!("{:0>64}", "beef"))
    .bind(bytes)
    .execute(&pool)
    .await
    .expect("seed the attachment");
}

// ===========================================================================
// The move itself — read the real form, post the real form
// ===========================================================================

/// Tick the named cards on the board they sit on and submit the move form to
/// the named board. The tick values and the target address are READ OUT of the
/// rendered page, so the stimulus is the member's own form, not a guess at it.
///
/// Registered as both Given and When: later scenarios observe the board AFTER
/// this same move, so the move is their precondition and the read is their
/// stimulus (one stimulus per scenario).
#[given(regex = r#"^Mei ticks (.+) and moves them to the "([^"]+)" board$"#)]
#[when(regex = r#"^Mei ticks (.+) and moves them to the "([^"]+)" board$"#)]
async fn tick_and_move(world: &mut FoundryWorld, ticked: String, target_board: String) {
    ensure_harness(world).await;
    let keys = spoken_list(&ticked);
    assert!(
        !keys.is_empty(),
        "the scenario must name at least one card to tick"
    );
    let source_path = board_path_by_prefix(world, &prefix_of(&keys[0])).await;
    let (cookie, _csrf) = mei_cookies(world).await;

    let board = get_with_cookie(harness(world), &http(world), &source_path, &cookie).await;
    assert!(
        board.status.is_success(),
        "WHAT: the board page answered {status} instead of showing the board. \
         WHY: select mode and the \"Move to\" picker live on that page, so the \
         move cannot be started without it. \
         HOW: serve the board page to a member of its team. Body was: {body}",
        status = board.status,
        body = board.body
    );
    let ticks: Vec<String> = keys
        .iter()
        .map(|key| tick_value(&board.body, key))
        .collect();
    let target = picker_value(&board.body, &target_board);

    let mut fields: Vec<(&str, String)> = vec![("target", target)];
    for tick in &ticks {
        fields.push(("issue", tick.clone()));
    }
    post_move_form(world, &source_path, &fields).await;
}

// ===========================================================================
// When — the member reads a surface
// ===========================================================================

#[when(regex = r#"^Mei opens the "([^"]+)" board$"#)]
async fn mei_opens_board(world: &mut FoundryWorld, board: String) {
    read_board_as(world, &board, MEI_EMAIL, MEMBER_PASSWORD).await;
}

#[when(regex = r#"^Ravi opens the "([^"]+)" board$"#)]
async fn ravi_opens_board(world: &mut FoundryWorld, board: String) {
    read_board_as(world, &board, RAVI_EMAIL, RAVI_PASSWORD).await;
}

/// Serve the named board to the named member and keep the answer for the
/// assertions that follow.
async fn read_board_as(world: &mut FoundryWorld, board: &str, email: &str, password: &str) {
    ensure_harness(world).await;
    let path = board_path_by_name(world, board).await;
    let outcome = open_as(world, email, password, &path).await;
    assert!(
        outcome.status.is_success(),
        "WHAT: the {board:?} board answered {status} instead of showing its cards. \
         WHY: the board a member can open is where she sees what moved and what \
         stayed, and what she is offered. \
         HOW: serve the board page to a member of its team. Body was: {body}",
        status = outcome.status,
        body = outcome.body
    );
}

#[when(regex = r#"^Mei opens ([A-Z]+-\d+)$"#)]
async fn mei_opens_issue(world: &mut FoundryWorld, key: String) {
    ensure_harness(world).await;
    let board = board_path_by_prefix(world, &prefix_of(&key)).await;
    let path = format!("{board}/issues/{number}", number = number_of(&key));
    let outcome = open_as_mei(world, &path).await;
    assert!(
        outcome.status.is_success(),
        "WHAT: {key} answered {status} on the board it was moved to. \
         WHY: a moved issue must be readable at its new key, otherwise the move \
         lost the issue rather than moving it. \
         HOW: serve the issue under the board it now belongs to. Body was: {body}",
        status = outcome.status,
        body = outcome.body
    );
}

#[when(regex = r#"^Mei opens the "([^"]+)" board change report$"#)]
async fn mei_opens_report(world: &mut FoundryWorld, board: String) {
    ensure_harness(world).await;
    let path = format!("{}/report", board_path_by_name(world, &board).await);
    let outcome = open_as_mei(world, &path).await;
    assert!(
        outcome.status.is_success(),
        "WHAT: the {board:?} change report answered {status}. \
         WHY: the report is where a reader finds the board an issue came from \
         and the key it carried there. \
         HOW: serve the change report to a member of the board's team. \
         Body was: {body}",
        status = outcome.status,
        body = outcome.body
    );
}

// ===========================================================================
// Then — what the member sees
// ===========================================================================

#[then(regex = r#"^Mei arrives on the "([^"]+)" board$"#)]
async fn mei_arrives_on_board(world: &mut FoundryWorld, board: String) {
    let expected = board_path_by_name(world, &board).await;
    let status = world.last_status.expect("the move must have answered");
    assert_eq!(
        status,
        reqwest::StatusCode::SEE_OTHER,
        "WHAT: the move answered {status} instead of sending her to the {board:?} board. \
         WHY: a member who has just moved her issues must land where they went, \
         not on a page she has to guess at. \
         HOW: answer the move with a redirect to the target board. Body was: {body:?}",
        body = world.last_body
    );
    let location = world
        .last_headers
        .as_ref()
        .and_then(|headers| headers.get(reqwest::header::LOCATION))
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    assert!(
        location.ends_with(&expected),
        "WHAT: the move sent her to {location:?} instead of the {board:?} board at {expected:?}. \
         WHY: the issues are on the target board now, so that is the board she \
         must be looking at. \
         HOW: redirect to the target board's own address."
    );
    // Follow the redirect exactly as a browser does, so the cards she actually
    // sees are the ones the next assertions read.
    let outcome = open_as_mei(world, &expected).await;
    assert!(
        outcome.status.is_success(),
        "WHAT: the board she was sent to answered {status}. \
         WHY: landing on a page that will not render is the same as not landing. \
         HOW: serve the target board to the member who just moved into it.",
        status = outcome.status
    );
}

#[then(regex = r#"^that board shows the cards (.+)$"#)]
async fn board_shows_cards(world: &mut FoundryWorld, expected: String) {
    let body = served_body(world);
    let shown = board_keys(&body);
    for key in spoken_list(&expected) {
        assert!(
            shown.contains(&key),
            "WHAT: the board shows no card {key}; it shows {shown:?}. \
             WHY: a moved issue must appear on the board it was moved to, keyed \
             under that board's own prefix and a number that board had not \
             handed out. \
             HOW: move the issue into this board and key it there."
        );
    }
}

#[then(regex = r#"^no card on that board carries a ([A-Z]+) key$"#)]
async fn no_card_carries_prefix(world: &mut FoundryWorld, prefix: String) {
    let body = served_body(world);
    let shown = board_keys(&body);
    let stale: Vec<&String> = shown
        .iter()
        .filter(|key| key.starts_with(&format!("{prefix}-")))
        .collect();
    assert!(
        stale.is_empty(),
        "WHAT: the board still shows {stale:?}, keyed under the {prefix} prefix. \
         WHY: an issue that has moved belongs to this board's key space; keeping \
         its old number hands the same key out twice. \
         HOW: re-key every moved issue under the target board's prefix."
    );
}

#[then(regex = r#"^that board shows the card ([A-Z]+-\d+) alone$"#)]
async fn board_shows_card_alone(world: &mut FoundryWorld, key: String) {
    let body = served_body(world);
    let shown = board_keys(&body);
    assert_eq!(
        shown,
        vec![key.clone()],
        "WHAT: the board shows {shown:?} where only {key} should remain. \
         WHY: every ticked issue has left this board, and the issue she did not \
         tick must still be here — a part-moved batch is the failure this \
         observation exists to catch. \
         HOW: move the whole ticked set, and nothing else, off this board."
    );
}

#[then(regex = r#"^the (\w+) list reads (.+) top to bottom$"#)]
async fn list_reads(world: &mut FoundryWorld, list: String, expected: String) {
    let body = served_body(world);
    assert_list_reads(&body, &list, &expected);
}

/// The named list of a served board page reads exactly the spoken cards, in
/// that order. The one comparison both the move observations and the
/// nothing-changed observations use.
fn assert_list_reads(body: &str, list: &str, expected: &str) {
    let lists = board_lists(body);
    let found = lists.iter().find(|(label, _)| label.as_str() == list);
    let (_, shown) = found.unwrap_or_else(|| {
        panic!(
            "WHAT: the board has no {list} list; it shows {labels:?}. \
             WHY: a moved issue lands in the list of the same name or in the \
             board's first list, so both lists must be on the board. \
             HOW: serve the board's own lists.",
            labels = lists.iter().map(|(label, _)| label).collect::<Vec<_>>()
        )
    });
    let wanted = spoken_list(expected);
    assert_eq!(
        shown, &wanted,
        "WHAT: the {list} list reads {shown:?} instead of {wanted:?}. \
         WHY: a moved issue appends to the bottom of the list it lands in, in \
         the order it held on the board it left, and the cards already there \
         keep their order. \
         HOW: place each moved card at the bottom of its landing list, in source \
         order, and leave the cards already there alone."
    );
}

#[then(regex = r#"^it still reads "([^"]+)"$"#)]
async fn issue_still_reads(world: &mut FoundryWorld, title: String) {
    let body = served_body(world);
    let doc = Html::parse_document(&body);
    let heading = Selector::parse("h2.issue-title").expect("valid selector");
    let shown = doc
        .select(&heading)
        .next()
        .map(|h| h.text().collect::<String>().trim().to_string())
        .unwrap_or_default();
    assert_eq!(
        shown, title,
        "WHAT: the moved issue reads {shown:?} instead of {title:?}. \
         WHY: a move carries the whole issue; its words are not rewritten by \
         changing the board it lives on. \
         HOW: move the issue itself rather than copying parts of it."
    );
}

#[then(regex = r#"^it still carries the comment "([^"]+)"$"#)]
async fn issue_still_carries_comment(world: &mut FoundryWorld, comment: String) {
    let body = served_body(world);
    let doc = Html::parse_document(&body);
    let list = Selector::parse("[data-comment-list]").expect("valid selector");
    let shown = doc
        .select(&list)
        .next()
        .map(|section| section.text().collect::<String>())
        .unwrap_or_default();
    assert!(
        shown.contains(&comment),
        "WHAT: the moved issue shows no comment {comment:?}; its comments read \
         {shown:?}. \
         WHY: comments travel with the issue — a move that drops the \
         conversation has lost part of the issue. \
         HOW: move the issue without touching its comments."
    );
}

#[then(regex = r#"^it still carries the file "([^"]+)"$"#)]
async fn issue_still_carries_file(world: &mut FoundryWorld, filename: String) {
    let body = served_body(world);
    let doc = Html::parse_document(&body);
    let attachment = Selector::parse("[data-attachment-list] .attachment").expect("valid selector");
    let shown: Vec<String> = doc
        .select(&attachment)
        .map(|a| {
            a.value()
                .attr("data-filename")
                .unwrap_or_default()
                .to_string()
        })
        .collect();
    assert!(
        shown.contains(&filename),
        "WHAT: the moved issue shows no file {filename:?}; it shows {shown:?}. \
         WHY: attachments travel with the issue — a move that drops them has \
         lost part of the issue. \
         HOW: move the issue without touching its files."
    );
}

#[then(regex = r#"^the report names where each issue came from:$"#)]
async fn report_names_origins(world: &mut FoundryWorld, step: &Step) {
    let body = served_body(world);
    let rows = report_rows(&body);
    let table = step.table.as_ref().expect("an issue/was/board data table");
    for row in table.rows.iter().skip(1) {
        let key = row[0].trim();
        let old_key = row[1].trim();
        let old_board = row[2].trim();
        let moved: Vec<&ReportRow> = rows
            .iter()
            .filter(|r| r.key == key && r.field == "project")
            .collect();
        assert_eq!(
            moved.len(),
            1,
            "WHAT: the report holds {count} rows about the board {key} belongs \
             to, not one. \
             WHY: one move writes one such line, and that line is how somebody \
             holding the old key finds the issue again. \
             HOW: record the move once per issue. Rows were: {all:?}",
            count = moved.len(),
            all = rows
                .iter()
                .map(|r| (r.key.clone(), r.field.clone()))
                .collect::<Vec<_>>()
        );
        let line = moved[0];
        assert!(
            line.old.contains(old_key),
            "WHAT: the line about {key} reads {old:?}, which does not name its \
             old key {old_key}. \
             WHY: the old key is what a reader holding a stale reference has in \
             hand. \
             HOW: name the old key in the line.",
            old = line.old
        );
        assert!(
            line.old.contains(old_board),
            "WHAT: the line about {key} reads {old:?}, which does not name the \
             {old_board} board it came from. \
             WHY: the old key means nothing without the board it belonged to. \
             HOW: name the board the issue left in the line.",
            old = line.old
        );
        assert!(
            line.new.contains(key),
            "WHAT: the line about {key} reads {new:?} as its new side, which does \
             not name {key}. \
             WHY: the line joins the old key to the key the issue carries now. \
             HOW: name the new key in the line.",
            new = line.new
        );
    }
}

#[then(regex = r#"^([A-Z]+-\d+) is the only moved issue the report shows in a new list$"#)]
async fn only_one_relisted(world: &mut FoundryWorld, key: String) {
    let body = served_body(world);
    let rows = report_rows(&body);
    let mut relisted: Vec<String> = rows
        .iter()
        .filter(|r| r.field == "status")
        .map(|r| r.key.clone())
        .collect();
    relisted.sort();
    relisted.dedup();
    assert_eq!(
        relisted,
        vec![key.clone()],
        "WHAT: the report shows {relisted:?} in a new list, not {key} alone. \
         WHY: only the issue whose list the target board does not own changes \
         list; an issue that landed in the list of the same name did not move \
         list at all. \
         HOW: record a list change only where the landing list differs from the \
         list the issue left."
    );
}

// ===========================================================================
// Rights and refusals — which boards are offered, and what a refused move
// leaves behind
// ===========================================================================

/// What a board is called, where it lives and how its cards are keyed — the
/// three ways a page could name a board a member may not open.
struct BoardIdentity {
    name: String,
    address: String,
    card_prefix: String,
}

async fn board_identity(world: &FoundryWorld, board_name: &str) -> BoardIdentity {
    let row: Option<(String, String, String)> = sqlx::query_as(
        "SELECT t.slug, p.slug, p.key_prefix FROM projects p JOIN teams t ON t.id = p.team_id
          WHERE p.name = $1",
    )
    .bind(board_name)
    .fetch_optional(&pool(world))
    .await
    .expect("query the board identity");
    let (team_slug, project_slug, key_prefix) =
        row.unwrap_or_else(|| panic!("the {board_name:?} board must be seeded by a Given"));
    BoardIdentity {
        name: board_name.to_string(),
        address: format!("{team_slug}/{project_slug}"),
        card_prefix: format!("{key_prefix}-"),
    }
}

/// The first non-empty message the page carries in the house error element —
/// the shape every form refusal in this app renders.
fn error_text(body: &str) -> Option<String> {
    rendered_refusal(body).map(|refusal| refusal.message)
}

/// The refusal as a reader meets it: the sentence, and whether that element
/// POINTS anywhere instead of telling her what happened.
///
/// A refusal is prose. The moment it carries a link, a label, a control or an
/// attribute that targets one (`href`, `for`, `aria-controls`), it has stopped
/// naming the cause and started sending her somewhere — which for this refusal
/// is the failure K16 exists to end, because the place it would send her is a
/// list that may hold nothing she can use.
struct RenderedRefusal {
    message: String,
    /// The POINTING elements the refusal element contains (self excluded):
    /// links, labels and form controls. Prose markup (`strong`, `em`, `br`,
    /// `span`, …) is not collected — emphasis does not send her anywhere.
    inner_elements: Vec<String>,
    /// Every attribute by which the refusal, or anything inside it, targets a
    /// control: `(attribute, value)`.
    pointers: Vec<(String, String)>,
}

fn rendered_refusal(body: &str) -> Option<RenderedRefusal> {
    let doc = Html::parse_document(body);
    let error = Selector::parse(".error").expect("valid selector");
    doc.select(&error).find_map(|element| {
        let message = element.text().collect::<String>().trim().to_string();
        if message.is_empty() {
            return None;
        }
        let mut inner_elements = Vec::new();
        let mut pointers = Vec::new();
        for (index, node) in element.descendants().enumerate() {
            let Some(inner) = node.value().as_element() else {
                continue;
            };
            // index 0 is the refusal element itself: it is not something the
            // refusal contains, but its own attributes can still point.
            if index > 0
                && matches!(
                    inner.name(),
                    "a" | "label" | "button" | "select" | "input" | "textarea" | "form"
                )
            {
                inner_elements.push(inner.name().to_string());
            }
            for (name, value) in inner.attrs() {
                if matches!(name, "href" | "for" | "aria-controls") {
                    pointers.push((name.to_string(), value.to_string()));
                }
            }
        }
        Some(RenderedRefusal {
            message,
            inner_elements,
            pointers,
        })
    })
}

/// The label the picker CONTROL carries on this very page, in its own words and
/// its own capitalisation ("Move to") — its label element's own text, without
/// the board names inside the select.
///
/// Read from the served document rather than spelt here, so the check follows
/// the control the product ships: a refusal that quotes this label verbatim is
/// referring the reader to that control, whatever the rest of the sentence says.
fn picker_control_label(body: &str) -> Option<String> {
    let doc = Html::parse_document(body);
    let label = Selector::parse("label.board-move__target").expect("valid selector");
    doc.select(&label)
        .next()
        .map(|element| {
            element
                .children()
                .filter_map(|node| node.value().as_text().map(|text| text.text.to_string()))
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<&str>>()
                .join(" ")
        })
        .filter(|label| !label.is_empty())
}

/// The board this page is a page OF, by the name it prints for itself — which is
/// what grounds a refusal that says "this board" in a board a reader can name.
fn board_heading(body: &str) -> Option<String> {
    let doc = Html::parse_document(body);
    let heading = Selector::parse("header.project-header h1").expect("valid selector");
    doc.select(&heading)
        .next()
        .map(|element| element.text().collect::<String>().trim().to_string())
        .filter(|heading| !heading.is_empty())
}

/// Does the refusal IDENTIFY the board the move was aimed at?
///
/// On this page a reader can resolve exactly two kinds of reference to it: the
/// board's OWN name as the page prints it elsewhere, or a demonstrative
/// reference to the board this very document is a page of. Either names it;
/// anything that names no board at all — the reported defect "Choose a
/// different board in the Move to list" names only a control — identifies
/// nothing, and leaves her to work the cause out from a board that looks
/// unchanged.
///
/// The wording is NOT pinned: no particular verb, adverb or sentence is
/// required, only that some reference resolves to the board.
fn names_the_board(message: &str, board_name: &str) -> bool {
    if message.contains(board_name) {
        return true;
    }
    let plain = message.to_ascii_lowercase();
    [
        "this board",
        "that board",
        "the same board",
        "this very board",
        "the board you are on",
        "the board she is on",
    ]
    .iter()
    .any(|reference| plain.contains(reference))
}

/// The issue numbers a spoken selection submits: none at all, the numbers of
/// the named cards, or a count larger than one move accepts.
fn selection_numbers(selection: &str) -> Vec<i32> {
    if selection == "nothing" {
        return Vec::new();
    }
    if let Some(count) = selection
        .strip_suffix(" issues")
        .and_then(|count| count.parse::<i32>().ok())
    {
        return (1..=count).collect();
    }
    spoken_list(selection)
        .iter()
        .map(|key| number_of(key))
        .collect()
}

#[given(regex = r#"^"([^"]+)" belongs to team "([^"]+)" and not to team "([^"]+)"$"#)]
async fn other_member_belongs_to_team(
    world: &mut FoundryWorld,
    person: String,
    team: String,
    outside_team: String,
) {
    ensure_harness(world).await;
    let pool = pool(world);
    let email = format!("{}@acme.com", person.to_ascii_lowercase());
    assert_eq!(
        email, RAVI_EMAIL,
        "this feature knows one member outside Mei's team; name him in the \
         Background as the module names him"
    );
    let (workspace,): (uuid::Uuid,) = sqlx::query_as("SELECT id FROM workspaces WHERE name = $1")
        .bind(WORKSPACE_NAME)
        .fetch_one(&pool)
        .await
        .expect("the workspace Given must run first");
    let hash = foundry_auth::hash_password(&SecretString::new(RAVI_PASSWORD.to_string().into()))
        .await
        .expect("hash the other member's password");
    let user_id = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO users (id, email_lower, email_display, display_name, password_hash)
              VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(user_id)
    .bind(&email)
    .bind(&email)
    .bind(&person)
    .bind(&hash)
    .execute(&pool)
    .await
    .expect("insert the other member");
    sqlx::query(
        "INSERT INTO workspace_memberships (workspace_id, user_id, role) VALUES ($1, $2, 'member')",
    )
    .bind(workspace)
    .bind(user_id)
    .execute(&pool)
    .await
    .expect("insert the other member's workspace membership");
    let team_id = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO teams (id, workspace_id, name, slug) VALUES ($1, $2, $3, $4)")
        .bind(team_id)
        .bind(workspace)
        .bind(&team)
        .bind(slugify(&team))
        .execute(&pool)
        .await
        .expect("insert the other member's team");
    sqlx::query("INSERT INTO team_memberships (team_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(team_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("insert the other member's team membership");
    let (also_outside,): (bool,) = sqlx::query_as(
        "SELECT EXISTS (
             SELECT 1 FROM team_memberships tm
               JOIN teams t ON t.id = tm.team_id
              WHERE tm.user_id = $1 AND t.name = $2)",
    )
    .bind(user_id)
    .bind(&outside_team)
    .fetch_one(&pool)
    .await
    .expect("check the membership the fixture must NOT have");
    assert!(
        !also_outside,
        "the fixture must leave {person} off team {outside_team}, or nothing it \
         observes about boards he may not open means anything"
    );
}

#[when(
    regex = r#"^Mei posts a move of ([A-Z]+-\d+) to the "([^"]+)" board, which she was never offered$"#
)]
async fn post_unoffered_move(world: &mut FoundryWorld, key: String, target_board: String) {
    ensure_harness(world).await;
    let source_path = board_path_by_prefix(world, &prefix_of(&key)).await;
    let target = board_identity(world, &target_board).await.address;
    let fields = vec![("issue", number_of(&key).to_string()), ("target", target)];
    post_move_form(world, &source_path, &fields).await;
}

#[when(
    regex = r#"^Mei submits the "([^"]+)" board's move form with (.+) ticked, naming the "([^"]+)" board$"#
)]
async fn submit_move_form(
    world: &mut FoundryWorld,
    source_board: String,
    selection: String,
    target_board: String,
) {
    ensure_harness(world).await;
    let source_path = board_path_by_name(world, &source_board).await;
    let target = board_identity(world, &target_board).await.address;
    let mut fields: Vec<(&str, String)> = vec![("target", target)];
    for number in selection_numbers(&selection) {
        fields.push(("issue", number.to_string()));
    }
    post_move_form(world, &source_path, &fields).await;
}

#[then(regex = r#"^the Move to picker offers the "([^"]+)" board$"#)]
async fn picker_offers_board(world: &mut FoundryWorld, board: String) {
    let identity = board_identity(world, &board).await;
    let body = served_body(world);
    let offered = picker_value(&body, &board);
    assert_eq!(
        offered,
        identity.address,
        "WHAT: the {board:?} option submits {offered:?} instead of that board's \
         own address {address:?}. \
         WHY: the move goes to the board the option names; an address built from \
         anything but the board's stored address moves issues to the wrong board \
         or to none. \
         HOW: build each option value from the board's own stored address.",
        address = identity.address
    );
}

#[then(regex = r#"^it does not offer the "([^"]+)" board$"#)]
async fn picker_omits_board(world: &mut FoundryWorld, board: String) {
    let identity = board_identity(world, &board).await;
    let body = served_body(world);
    let offered = picker_options(&body).unwrap_or_default();
    let named: Vec<&(String, String)> = offered
        .iter()
        .filter(|(text, value)| value == &identity.address || text.contains(&identity.name))
        .collect();
    assert!(
        named.is_empty(),
        "WHAT: the picker offers {named:?} for the {board:?} board. \
         WHY: a board she is already on, or a board she is on no team of, must be \
         absent from the offer — offering it and refusing afterwards both wastes \
         her move and tells her the board exists. \
         HOW: offer only the other boards she is a member of. Offered: {offered:?}"
    );
}

#[then(regex = r#"^no Move to picker is offered at all$"#)]
async fn no_picker_offered(world: &mut FoundryWorld) {
    let body = served_body(world);
    let offered = picker_options(&body);
    let offers_nothing = match &offered {
        None => true,
        Some(options) => options.is_empty(),
    };
    assert!(
        offers_nothing,
        "WHAT: the page offers a picker holding {offered:?} to a member whose \
         only board is the one he is looking at. \
         WHY: there is nowhere he could move an issue to, so an offer can only \
         name a board he may not open. \
         HOW: leave the picker out and say in words that there is no other board."
    );
}

#[then(regex = r#"^the page names the "([^"]+)" board nowhere$"#)]
async fn page_names_board_nowhere(world: &mut FoundryWorld, board: String) {
    let identity = board_identity(world, &board).await;
    let body = served_body(world);
    for (what, needle) in [
        ("its name", identity.name.as_str()),
        ("its address", identity.address.as_str()),
        ("its card keys", identity.card_prefix.as_str()),
    ] {
        assert!(
            !body.contains(needle),
            "WHAT: the page carries {needle:?} — {what} of a board this member \
             may not open. \
             WHY: a page that names a board she has no part in tells her it \
             exists, which is the one thing the uniform refusal is there to \
             withhold. \
             HOW: build every board the page names from the member-scoped list \
             alone."
        );
    }
}

#[then(
    regex = r#"^the "([^"]+)" board answers her exactly as it answers a move to a board that never existed$"#
)]
async fn refusal_reads_like_nothing_there(world: &mut FoundryWorld, source_board: String) {
    let refused_status = world
        .last_status
        .expect("the refused move must have answered");
    let refused_body = served_body(world);
    assert_eq!(
        refused_status,
        reqwest::StatusCode::NOT_FOUND,
        "WHAT: the move to a board she may not open answered {refused_status}. \
         WHY: the one uniform not-found answer is what keeps a board she has no \
         part in indistinguishable from one that was never there. \
         HOW: answer every addressing refusal with that one page. Body was: \
         {refused_body}"
    );
    // The control: the same form, same board, same selection — only the target
    // names a board that never existed.
    let source_path = board_path_by_name(world, &source_board).await;
    let control_fields = vec![
        ("issue", "1".to_string()),
        ("target", "nowhere-team/nowhere".to_string()),
    ];
    post_move_form(world, &source_path, &control_fields).await;
    let control_status = world.last_status.expect("the control move answered");
    let control_body = served_body(world);
    assert_eq!(
        refused_status, control_status,
        "WHAT: the refusal answered {refused_status} where a board that never \
         existed answers {control_status}. \
         WHY: two different answers let anybody sort real boards from absent \
         ones by trying them. \
         HOW: answer both with the same status."
    );
    assert_eq!(
        refused_body, control_body,
        "WHAT: the two refusals differ byte for byte. \
         WHY: any difference — a named target, a different heading, a different \
         page — is an answer to the question of which boards exist. \
         HOW: answer both with the one uniform page, naming neither target."
    );
}

#[then(regex = r#"^the answer gives her a reason instead of silence$"#)]
async fn answer_gives_a_reason(world: &mut FoundryWorld) {
    let status = world.last_status.expect("the move must have answered");
    let body = served_body(world);
    assert!(
        !status.is_redirection(),
        "WHAT: the refused move answered {status}, sending her on as though it \
         had worked. \
         WHY: a move that did nothing must say so; being forwarded to a board is \
         what a member reads as success. \
         HOW: answer a refused move with her own board and the reason on it. \
         Body was: {body}"
    );
    let reason = error_text(&body);
    assert!(
        reason.is_some(),
        "WHAT: the answer carries no message at all. \
         WHY: silence is not a refusal — she is left to work out for herself that \
         nothing moved. \
         HOW: render the house error element with a message saying that nothing \
         was moved and why. Body was: {body}"
    );
}

#[then(regex = r#"^she is still looking at her own board$"#)]
async fn still_looking_at_her_board(world: &mut FoundryWorld) {
    let body = served_body(world);
    let lists = board_lists(&body);
    assert!(
        !lists.is_empty(),
        "WHAT: the refusal answered something that is not her board. \
         WHY: she was in the middle of her work; a refusal that strands her on a \
         bare page costs her the board she was reading. \
         HOW: re-render her board with the reason on it. Body was: {body}"
    );
}

#[then(regex = r#"^the "([^"]+)" board still holds (.+) in (\w+) top to bottom$"#)]
async fn board_still_holds(
    world: &mut FoundryWorld,
    board: String,
    expected: String,
    list: String,
) {
    let path = board_path_by_name(world, &board).await;
    open_board_page(world, &board, &path).await;
    let body = served_body(world);
    assert_list_reads(&body, &list, &expected);
}

#[then(regex = r#"^the "([^"]+)" board still holds no cards$"#)]
async fn board_still_holds_no_cards(world: &mut FoundryWorld, board: String) {
    let path = board_path_by_name(world, &board).await;
    open_board_page(world, &board, &path).await;
    let body = served_body(world);
    let shown = board_keys(&body);
    assert!(
        shown.is_empty(),
        "WHAT: the {board:?} board now shows {shown:?}. \
         WHY: a refused move writes nothing anywhere; a card appearing on the \
         board she aimed at means part of the move ran. \
         HOW: decide the refusal before anything is written."
    );
}

#[then(regex = r#"^no change is written down on the "([^"]+)" board$"#)]
async fn no_change_written_down(world: &mut FoundryWorld, board: String) {
    let path = format!("{}/report", board_path_by_name(world, &board).await);
    open_board_page(world, &board, &path).await;
    let body = served_body(world);
    let rows = report_rows(&body);
    let written: Vec<(String, String)> = rows
        .iter()
        .map(|row| (row.key.clone(), row.field.clone()))
        .collect();
    assert!(
        written.is_empty(),
        "WHAT: the {board:?} change report holds {written:?} after a refused \
         move. \
         WHY: a refusal that still writes history tells a reader an issue moved \
         when it did not. \
         HOW: write nothing at all unless the move commits."
    );
}

// ===========================================================================
// Coming back to an issue with the key it used to carry — search, the history
// of the board it left, and the old address
// ===========================================================================

/// A number no issue on the fixture's boards ever held, and no issue ever left
/// behind: the control every "found it" observation is weighed against.
const NEVER_USED_NUMBER: i32 = 99;

/// The rows a served search answers with, as `(key, row markup)` in rendered
/// order. An answer that renders no result list at all is not an empty result:
/// it is a page that does not answer searches, and says so here.
fn search_rows(body: &str) -> Vec<(String, String)> {
    let doc = Html::parse_document(body);
    let list = Selector::parse("ul.search-results").expect("valid selector");
    assert!(
        doc.select(&list).next().is_some(),
        "WHAT: the answer carries no search result list. \
         WHY: every search observation reads the rows a search answers with, so \
         a page with no result list proves nothing either way. \
         HOW: answer the board's search with its result list. Body was: {body}"
    );
    let row = Selector::parse("ul.search-results li.search-result").expect("valid selector");
    doc.select(&row)
        .map(|r| {
            (
                r.value()
                    .attr("data-issue-key")
                    .unwrap_or_default()
                    .to_string(),
                r.html(),
            )
        })
        .collect()
}

/// GET the named board's search for `query`, as the member who may read that
/// board, and keep the answer.
async fn search_board_as_reader(world: &mut FoundryWorld, board: &str, query: &str) {
    ensure_harness(world).await;
    let path = format!(
        "{board_path}/search?q={query}",
        board_path = board_path_by_name(world, board).await
    );
    open_board_page(world, board, &path).await;
}

#[given(regex = r#"^"([^"]+)" is a member of team "([^"]+)" only$"#)]
async fn member_of_one_team_only(world: &mut FoundryWorld, person: String, team: String) {
    ensure_harness(world).await;
    let pool = pool(world);
    let email = format!("{}@acme.com", person.to_ascii_lowercase());
    assert_eq!(
        email, RAVI_EMAIL,
        "this feature knows one member besides Mei; name him in the scenario as \
         the module names him"
    );
    let (workspace,): (uuid::Uuid,) = sqlx::query_as("SELECT id FROM workspaces WHERE name = $1")
        .bind(WORKSPACE_NAME)
        .fetch_one(&pool)
        .await
        .expect("the workspace Given must run first");
    let (team_id,): (uuid::Uuid,) =
        sqlx::query_as("SELECT id FROM teams WHERE workspace_id = $1 AND name = $2")
            .bind(workspace)
            .bind(&team)
            .fetch_one(&pool)
            .await
            .unwrap_or_else(|e| panic!("team {team:?} must already exist: {e}"));
    let hash = foundry_auth::hash_password(&SecretString::new(RAVI_PASSWORD.to_string().into()))
        .await
        .expect("hash the other member's password");
    let user_id = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO users (id, email_lower, email_display, display_name, password_hash)
              VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(user_id)
    .bind(&email)
    .bind(&email)
    .bind(&person)
    .bind(&hash)
    .execute(&pool)
    .await
    .expect("insert the other member");
    sqlx::query(
        "INSERT INTO workspace_memberships (workspace_id, user_id, role) VALUES ($1, $2, 'member')",
    )
    .bind(workspace)
    .bind(user_id)
    .execute(&pool)
    .await
    .expect("insert the other member's workspace membership");
    sqlx::query("INSERT INTO team_memberships (team_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(team_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("insert the other member's team membership");
    let (teams,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM team_memberships WHERE user_id = $1")
            .bind(user_id)
            .fetch_one(&pool)
            .await
            .expect("count the other member's teams");
    assert_eq!(
        teams, 1,
        "the fixture must leave {person} on team {team} alone, or nothing it \
         observes about a reader who cannot open the other board means anything"
    );
}

#[given(regex = r#"^Mei has renamed ([A-Z]+-\d+) to "([^"]+)" before the move$"#)]
async fn renamed_before_the_move(world: &mut FoundryWorld, key: String, title: String) {
    ensure_harness(world).await;
    let board_path = board_path_by_prefix(world, &prefix_of(&key)).await;
    let (cookie, csrf) = mei_cookies(world).await;
    let base = harness(world).base_url();
    let url = format!(
        "{base}{board_path}/issues/{number}/edit",
        number = number_of(&key)
    );
    let form: Vec<(&str, String)> = vec![
        ("title", title),
        ("description", String::new()),
        ("_csrf", csrf),
    ];
    let response = http(world)
        .post(url)
        .header(reqwest::header::COOKIE, cookie)
        .header("HX-Request", "true")
        .form(&form)
        .send()
        .await
        .expect("post the issue edit form");
    let status = response.status();
    assert!(
        status.is_success() || status.is_redirection(),
        "renaming {key} through the shipped edit form must succeed before the \
         move; it answered {status}"
    );
}

#[when(regex = r#"^Mei searches the "([^"]+)" board for "([^"]+)"$"#)]
async fn mei_searches_board(world: &mut FoundryWorld, board: String, query: String) {
    search_board_as_reader(world, &board, &query).await;
}

#[when(regex = r#"^Mei opens the old address of ([A-Z]+-\d+) on the "([^"]+)" board$"#)]
async fn mei_opens_old_address(world: &mut FoundryWorld, key: String, board: String) {
    ensure_harness(world).await;
    let path = format!(
        "{board_path}/issues/{number}",
        board_path = board_path_by_name(world, &board).await,
        number = number_of(&key)
    );
    open_as(world, MEI_EMAIL, MEMBER_PASSWORD, &path).await;
}

#[then(regex = r#"^the search shows one pointer row at ([A-Z]+-\d+) naming ([A-Z]+-\d+)$"#)]
async fn search_shows_pointer_row(world: &mut FoundryWorld, current: String, former: String) {
    let home = format!(
        "{board_path}/issues/{number}",
        board_path = board_path_by_prefix(world, &prefix_of(&current)).await,
        number = number_of(&current)
    );
    let body = served_body(world);
    let rows = search_rows(&body);
    assert_eq!(
        rows.len(),
        1,
        "WHAT: searching for the key the issue used to carry answered {count} \
         rows, not one: {keys:?}. \
         WHY: somebody holding the old key is looking for the one issue that \
         left it behind; nothing found means the key is a dead end, and several \
         rows mean she cannot tell which issue it became. \
         HOW: answer one pointer row for a key exactly one issue left behind.",
        count = rows.len(),
        keys = rows.iter().map(|(key, _)| key).collect::<Vec<_>>()
    );
    let (key, markup) = &rows[0];
    assert_eq!(
        key, &current,
        "WHAT: the row answers under {key} instead of {current}, the key the \
         issue carries now. \
         WHY: she searched for a key that no longer names anything; the row is \
         only useful if it tells her the key the issue answers to today. \
         HOW: render the pointer row under the issue's current key."
    );
    assert!(
        markup.contains(&former),
        "WHAT: the row never mentions {former}, the key she searched for. \
         WHY: a row that does not say which old key it answers leaves her \
         guessing whether this is her issue at all; the product says it reads as \
         formerly plus that old key. \
         HOW: name the former key in the row. Row was: {markup}"
    );
    assert!(
        markup.contains(&home),
        "WHAT: the row carries no way to reach the issue at {home}. \
         WHY: the whole point of finding it is getting to it. \
         HOW: carry the issue's current address in the pointer row. Row was: \
         {markup}"
    );
}

#[then(regex = r#"^searching the "([^"]+)" board for "([^"]+)" shows nothing instead$"#)]
async fn search_shows_nothing(world: &mut FoundryWorld, board: String, query: String) {
    search_board_as_reader(world, &board, &query).await;
    let body = served_body(world);
    let rows = search_rows(&body);
    assert!(
        rows.is_empty(),
        "WHAT: searching for {query:?}, a key no issue ever carried, answered \
         {rows:?}. \
         WHY: a search that answers something for every key tells her nothing \
         when it answers something for a real old key — the two answers have to \
         differ. \
         HOW: answer the same empty result any unmatched query gets."
    );
}

/// Each renaming is found by the title she typed, never by the key under which
/// it renders, so the step can say which key that row OUGHT to read under
/// without asking the report to tell it.
#[then(regex = r#"^the renaming to "([^"]+)" still reads under ([A-Z]+-\d+)$"#)]
async fn earlier_history_keeps_its_key(world: &mut FoundryWorld, title: String, key: String) {
    let body = served_body(world);
    let rows = report_rows(&body);
    let renames: Vec<&ReportRow> = rows
        .iter()
        .filter(|row| row.field == "title" && row.new.contains(&title))
        .collect();
    assert_eq!(
        renames.len(),
        1,
        "WHAT: the report of the board holds {count} rows about the renaming to \
         {title:?}, not the one it recorded. \
         WHY: this board's history is the record of what happened here, and a \
         move neither adds to it nor takes from it. \
         HOW: leave the rows written before the move exactly as they were. Rows \
         were: {all:?}",
        count = renames.len(),
        all = rows
            .iter()
            .map(|row| (row.key.clone(), row.field.clone(), row.new.clone()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        renames[0].key,
        key,
        "WHAT: the renaming to {title:?} now reads under {shown} instead of \
         {key}, the key its issue carried on this board when it happened. \
         WHY: a reader of this board's history is reading what was done here, to \
         an issue that was called {key} at the time; renaming that row to a key \
         of another board rewrites the past and loses the only name she knew, \
         and an issue that never left this board must never be renamed at all. \
         HOW: record and render each history row under the key its issue held \
         when the row was written.",
        shown = renames[0].key
    );
}

#[then(regex = r#"^she is pointed at ([A-Z]+-\d+) on the "([^"]+)" board$"#)]
async fn pointed_at_new_home(world: &mut FoundryWorld, key: String, board: String) {
    let expected = format!(
        "{board_path}/issues/{number}",
        board_path = board_path_by_name(world, &board).await,
        number = number_of(&key)
    );
    let status = world
        .last_status
        .expect("the old address must have answered");
    assert_eq!(
        status,
        reqwest::StatusCode::SEE_OTHER,
        "WHAT: the address the issue used to live at answered {status}. \
         WHY: a reader following an old link, bookmark or mention can open the \
         board the issue is on now, so the old address can take her there \
         instead of dead-ending. \
         HOW: answer the old address with a pointer to the issue's new address. \
         Body was: {body:?}",
        body = world.last_body
    );
    let location = world
        .last_headers
        .as_ref()
        .and_then(|headers| headers.get(reqwest::header::LOCATION))
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    assert!(
        location.ends_with(&expected),
        "WHAT: the old address sent her to {location:?} instead of {expected:?}. \
         WHY: she is looking for this issue, not for a board page she has to \
         search again. \
         HOW: point the old address at the issue's own new address."
    );
}

#[then(
    regex = r#"^Ravi asking for the old address of ([A-Z]+-\d+) on the "([^"]+)" board gets what a never-used number gets$"#
)]
async fn old_address_tells_others_nothing(world: &mut FoundryWorld, key: String, board: String) {
    let board_path = board_path_by_name(world, &board).await;
    let old_address = format!("{board_path}/issues/{number}", number = number_of(&key));
    let never_used = format!("{board_path}/issues/{NEVER_USED_NUMBER}");

    let pointed = open_as(world, RAVI_EMAIL, RAVI_PASSWORD, &old_address).await;
    let control = open_as(world, RAVI_EMAIL, RAVI_PASSWORD, &never_used).await;
    assert_eq!(
        pointed.status,
        reqwest::StatusCode::NOT_FOUND,
        "WHAT: the old address answered {status} to a reader who is on no team \
         of the board the issue moved to. \
         WHY: the pointer is a convenience for people who can open the issue; to \
         everybody else it must stay the one uniform not-found, or it becomes a \
         way of asking which boards hold which issues. \
         HOW: answer that reader exactly as a number nobody ever used is \
         answered. Body was: {body}",
        status = pointed.status,
        body = pointed.body
    );
    assert_eq!(
        pointed.status,
        control.status,
        "WHAT: the old address answered {status} where a never-used number \
         answers {control_status}. \
         WHY: two different answers sort the keys that once existed from the \
         keys that never did. \
         HOW: answer both the same way.",
        status = pointed.status,
        control_status = control.status
    );
    assert_eq!(
        pointed.body, control.body,
        "WHAT: the two answers differ byte for byte. \
         WHY: any difference between an old key and a key nobody ever used is an \
         answer to a question this reader may not ask. \
         HOW: answer both with the one uniform page."
    );
}

#[then(
    regex = r#"^the refusal names the board she is already on and never points her at the list$"#
)]
async fn refusal_names_the_same_board(world: &mut FoundryWorld) {
    let body = served_body(world);
    let refusal = rendered_refusal(&body).unwrap_or_else(|| {
        panic!(
            "WHAT: the answer carries no message at all. \
             WHY: she needs to read why nothing moved. \
             HOW: render the house error element with the reason. Body was: {body}"
        )
    });
    let message = &refusal.message;

    // The board she picked is the board she is already on (the When step named
    // the same board twice), so this page IS that board's page. Grounding it
    // first is what lets a demonstrative reference below count as naming it:
    // "this board" on a page headed Web names the Web board.
    let board = board_identity(world, SAME_BOARD).await;
    let heading = board_heading(&body).unwrap_or_else(|| {
        panic!(
            "WHAT: the refusal was answered on a page that names no board at all. \
             WHY: the destination she picked is the board she is reading; a page \
             that does not name itself cannot carry a refusal about it. \
             HOW: re-render her board, headed by its name, with the reason on it. \
             Body was: {body}"
        )
    });
    assert_eq!(
        heading,
        board.name,
        "WHAT: the refusal came back on the {heading:?} board, not the \
         {expected:?} board she posted from and named as the destination. \
         WHY: every assertion below reads the refusal as being about THAT board; \
         on another board's page they would be about nothing. \
         HOW: re-render the board the move was submitted from.",
        expected = board.name
    );

    // THE CAUSE. The refusal has to identify the board the issues are already
    // on — by its own word, or by a reference to the board this page is of. No
    // verb, adverb or sentence is required of it.
    assert!(
        names_the_board(message, &board.name),
        "WHAT: the refusal reads {message:?}, which identifies no board at all — \
         neither the {board_name:?} board by name nor the board this page is of. \
         WHY: that board IS what went wrong: she aimed the move at the one place \
         the issues already are, and a board that looks unchanged tells her \
         nothing. \
         HOW: name the destination she picked in the refusal.",
        board_name = board.name
    );

    // NEVER THE LIST. Two ways a refusal can send her to the picker instead of
    // telling her the cause, and both are refused: pointing AT the control, and
    // quoting the control's own label.
    assert!(
        refusal.inner_elements.is_empty() && refusal.pointers.is_empty(),
        "WHAT: the refusal {message:?} points somewhere — it holds the pointing \
         elements {inner:?} and targets {pointers:?}. \
         WHY: a refusal that carries a link, a label or a control points her at \
         something; here the only thing to point at is the Move to picker, and \
         that list may hold nothing she can use. \
         HOW: render the cause as text in the house error element and point \
         nowhere.",
        inner = refusal.inner_elements,
        pointers = refusal.pointers
    );
    // The control's label is read from THIS page, so the check follows the
    // product's own wording. It is required, not optional: Mei can move onto the
    // Ops board, so her refused re-render carries the picker — and without it
    // this half would pass by reading nothing at all.
    let label = picker_control_label(&body).unwrap_or_else(|| {
        panic!(
            "WHAT: the refused re-render carries no Move to picker, so the label \
             this check compares against could not be read from the page. \
             WHY: a half that reads nothing passes everything — the refusal could \
             point straight at the control with the gate still green. \
             HOW: render the picker on the refusal as the board renders it \
             otherwise (she is a member of a second board), or move this \
             assertion to a scenario whose member has one. Body was: {body}"
        )
    });
    assert!(
        !message.contains(&label),
        "WHAT: the refusal reads {message:?}, quoting {label:?} — the label the \
         picker control carries on this very page — so it refers her to that \
         control. \
         WHY: the list is not the problem and may hold nothing she can use; \
         picking the board the issues are already on is the problem. \
         HOW: name the real cause and leave the control out of it. Prose about \
         moving issues to another board is fine; the control's own label is not."
    );
}

#[cfg(test)]
mod refusal_reading_tests {
    //! The same-board refusal's two readings, over the two sentences that
    //! settled them. Both are LITERALS here, never read from the product: the
    //! defect copy a reader of the product reported, and the copy that replaced
    //! it. The scenario itself reads the served page; these cases pin that the
    //! step's reading discriminates the two at all, which no served page can
    //! show once the defect is gone.

    use super::{board_heading, names_the_board, picker_control_label, rendered_refusal};

    /// What the refusal said when the failure was reported: advice pointing at
    /// the picker control, naming no board.
    const DEFECT_COPY: &str = "Choose a different board in the Move to list";
    /// What it says now: the cause, and a destination instead of a control.
    /// A literal, deliberately NOT read from the product: these unit tests
    /// check the READING, so a future copy change leaves them green — the
    /// `@bulk-move-02` scenario, which reads the served page, is the binding
    /// observation of the shipped words.
    const SHIPPED_COPY: &str = "Nothing was moved: those issues are already on this board. \
                                Pick a different board as their destination, or leave them \
                                where they are.";

    /// A board page carrying one refusal, with the picker control the board
    /// renders for a member who has another board to move to.
    fn board_page(refusal: &str) -> String {
        format!(
            r#"<html><body>
<header class="project-header"><h1>Web</h1></header>
<form class="board-move"><p class="error" data-move-error>{refusal}</p>
<label class="board-move__target">Move to <select name="target"><option value="backend/ops">Ops</option></select></label>
</form></body></html>"#
        )
    }

    /// The page facts the step reads: the board names itself, the picker
    /// control carries its own label, and the refusal is the sentence in the
    /// house error element.
    #[test]
    fn the_page_yields_the_board_the_label_and_the_refusal() {
        let page = board_page(SHIPPED_COPY);
        assert_eq!(board_heading(&page).as_deref(), Some("Web"));
        assert_eq!(picker_control_label(&page).as_deref(), Some("Move to"));
        let refusal = rendered_refusal(&page).expect("the page carries a refusal");
        assert_eq!(refusal.message, SHIPPED_COPY);
        assert!(refusal.inner_elements.is_empty());
        assert!(refusal.pointers.is_empty());
    }

    /// The shipped copy passes BOTH halves: it identifies the destination board
    /// ("this board", on a page headed Web) and it quotes the picker control's
    /// label nowhere.
    #[test]
    fn the_shipped_copy_names_the_board_and_quotes_no_control() {
        let page = board_page(SHIPPED_COPY);
        let label = picker_control_label(&page).expect("the picker label");
        assert!(
            names_the_board(SHIPPED_COPY, "Web"),
            "the shipped copy must identify the board the issues are already on"
        );
        assert!(
            !SHIPPED_COPY.contains(&label),
            "the shipped copy must quote the picker control nowhere"
        );
    }

    /// The reported defect fails both halves, so the step is a falsifier for the
    /// failure it exists for: the copy names no board, and it quotes the
    /// picker control's own label.
    #[test]
    fn the_reported_defect_copy_fails_both_halves() {
        let page = board_page(DEFECT_COPY);
        let label = picker_control_label(&page).expect("the picker label");
        assert!(
            !names_the_board(DEFECT_COPY, "Web"),
            "the defect copy names no board, so the cause half must refuse it"
        );
        assert!(
            DEFECT_COPY.contains(&label),
            "the defect copy quotes {label:?}, so the control half must refuse it"
        );
    }

    /// A refusal that POINTS is refused whatever it says: a link or a label
    /// inside the error element is the other way back to the list, and it
    /// survives any rewording of the sentence.
    #[test]
    fn a_refusal_that_points_at_the_control_is_read_as_pointing() {
        let page = board_page(
            r##"Those issues are already on this board. <a href="#target">Pick another</a>"##,
        );
        let refusal = rendered_refusal(&page).expect("the page carries a refusal");
        assert_eq!(refusal.inner_elements, vec!["a".to_string()]);
        assert_eq!(
            refusal.pointers,
            vec![("href".to_string(), "#target".to_string())]
        );
    }

    /// Emphasis is prose: a `<strong>` or a line break inside the refusal
    /// points nowhere, so it is not read as pointing.
    #[test]
    fn emphasis_inside_the_refusal_is_still_prose() {
        let page = board_page(
            "Nothing was moved: those issues are <strong>already</strong> on this board.<br>",
        );
        let refusal = rendered_refusal(&page).expect("the page carries a refusal");
        assert!(refusal.inner_elements.is_empty());
        assert!(refusal.pointers.is_empty());
    }

    /// Prose about moving issues is NOT a reference to the control: the check is
    /// the control's own label as the page capitalises it, not the words "move
    /// to" wherever they fall.
    #[test]
    fn lowercase_prose_about_moving_is_not_a_reference_to_the_control() {
        let copy = "Nothing was moved: those issues are already on this board. To move to \
                    another board, choose one as their destination.";
        let page = board_page(copy);
        let label = picker_control_label(&page).expect("the picker label");
        assert!(names_the_board(copy, "Web"));
        assert!(
            !copy.contains(&label),
            "{copy:?} refers to no control; only {label:?} does"
        );
    }
}
