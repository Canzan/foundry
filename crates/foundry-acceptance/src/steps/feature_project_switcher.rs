//! project-switcher — step definitions for the destinations a board page offers
//! for leaving it (`tests/features/project-switcher.feature`).
//!
//! Every stimulus is a real HTTP GET on the running application through the
//! in-process harness (`support::harness::InProcHarness`) with a real session
//! cookie and a real per-scenario Postgres (`@real-io`). Every observation is
//! read off the served page — the one named region of links, the word and the
//! address of each destination in document order, the heading of the page a
//! pressed destination opens, and that page's columns. Nothing below reaches a
//! template, a handler, a view model or a store read of its own; the fixture
//! Givens seed rows and the assertions read HTML.
//!
//! Laws read here (the design's own ids): L1 every other openable board offered
//! exactly once, L2 nothing offered that the member-scoped read did not answer,
//! L3 the current board never offered, L4 every address the board's own stored
//! slug pair rather than one derived from its display name, L5 second case (the
//! read answers only the current row — no destination, the board still answers
//! with its columns), L6 the offered order is the answered name order. L5's
//! failed-read case has no public construction seam and stays with the pure
//! rule's own finite cases.
//!
//! Reused unchanged, per the globally-unique-phrase rule (cucumber-rs) — DO NOT
//! redefine here:
//!   - `a workspace "…" exists with admin "…" and display name "…"` (feature_dashboard_enhancements)
//!   - `a member "…" who is not an instance admin is signed in`     (feature_dashboard_enhancements)
//!
//! NEW here: the board fixture table (a board, and the address it keeps), which
//! teams a viewer's boards place her on, opening a board by its name, pressing a
//! destination inside the switcher, and what the switcher offers.

use crate::support::harness::{establish_session, get_with_cookie, seed_lanes_for_project};
use crate::support::html_assertions as html;
use crate::world::FoundryWorld;
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use reqwest::StatusCode;

/// The region the design declares for the destinations: one
/// `nav.board-actions.project-switcher` element on the board page. Selected by
/// the switcher class alone, so the shipped styled row it reuses is not pinned.
const SWITCHER_REGION: &str = "nav.project-switcher";
/// Each destination inside that region: a link, never a script-driven control.
const SWITCHER_DESTINATION: &str = "nav.project-switcher a[href]";
/// The board page's own heading — how the page names where the viewer is.
const BOARD_HEADING: &str = "header.project-header h1";
/// One of the board's columns.
const BOARD_COLUMN: &str = "#board-columns section.column";

// ---------------------------------------------------------------- page reading

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn body_of(world: &FoundryWorld) -> String {
    world.last_body.clone().unwrap_or_default()
}

fn pool(world: &FoundryWorld) -> &sqlx::PgPool {
    world
        .harness
        .as_ref()
        .expect("the Background spawned the in-process harness")
        .app
        .state
        .store
        .pool()
}

/// Every destination the board switcher offers on the served page, in the order
/// the viewer meets them: its whole word and the address it carries.
fn offered_destinations(body: &str) -> Vec<(String, String)> {
    let doc = html::parse(body);
    html::select_all(&doc, SWITCHER_DESTINATION)
        .into_iter()
        .map(|el| {
            (
                one_line(&el.text().collect::<String>()),
                el.value().attr("href").unwrap_or_default().to_string(),
            )
        })
        .collect()
}

/// Whether some text reads as a name at all: at least one word of two or more
/// letters. A separator glyph, a bullet, a pipe or a bare count is not a name a
/// viewer can read, so it does not answer "what is this row of words for?".
fn reads_as_a_name(text: &str) -> bool {
    one_line(text)
        .split_whitespace()
        .any(|word| word.chars().filter(|c| c.is_alphabetic()).count() >= 2)
}

/// The name the served page gives the switcher region, read the way a viewer
/// meets it: a name written on the region itself, a name the region points at,
/// or a word inside the region that is not one of the destinations. Any of the
/// three answers "is this row of words named?", so none of them is pinned as THE
/// mechanism; each must still read as a name.
fn region_name(body: &str) -> String {
    let doc = html::parse(body);
    let Some(region) = html::select_all(&doc, SWITCHER_REGION).into_iter().next() else {
        return String::new();
    };
    if let Some(written) = region.value().attr("aria-label") {
        if reads_as_a_name(written) {
            return one_line(written);
        }
    }
    if let Some(points_at) = region.value().attr("aria-labelledby") {
        let named: String = points_at
            .split_whitespace()
            .map(|id| {
                html::select_all(&doc, &format!("[id=\"{id}\"]"))
                    .into_iter()
                    .map(|el| one_line(&el.text().collect::<String>()))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join(" ");
        if reads_as_a_name(&named) {
            return one_line(&named);
        }
    }
    // A word the viewer reads inside the region that is not a destination.
    let mut visible = one_line(&region.text().collect::<String>());
    for (word, _) in offered_destinations(body) {
        visible = visible.replacen(word.as_str(), " ", 1);
    }
    let visible = one_line(&visible);
    if reads_as_a_name(&visible) {
        visible
    } else {
        String::new()
    }
}

fn board_heading(body: &str) -> Option<String> {
    let doc = html::parse(body);
    html::select_all(&doc, BOARD_HEADING)
        .into_iter()
        .next()
        .map(|el| one_line(&el.text().collect::<String>()))
}

fn column_count(body: &str) -> usize {
    let doc = html::parse(body);
    html::select_all(&doc, BOARD_COLUMN).len()
}

fn assert_board_answered(world: &FoundryWorld) {
    let status = world
        .last_status
        .expect("a board page was requested before this observation");
    assert_eq!(
        status,
        StatusCode::OK,
        "WHAT: the board page answered {status}, not 200, so there is no served page to read \
         destinations from. WHY: the viewer must keep the board she is on whatever the \
         destinations resolve to — a board that refuses or fails has taken her work away, not \
         given her a way out of it. FIX: serve the board page, and offer destinations only as \
         part of it. Body was:\n{body}",
        body = body_of(world)
    );
}

// ---------------------------------------------------------------- the fixture

/// `A B` → `AB`, uppercased and cut to three letters: a per-board key prefix
/// that satisfies the shipped shape and stays distinct inside one workspace.
/// The prefix is deliberately NOT observed by any assertion here.
fn key_prefix_for(board: &str) -> String {
    board
        .chars()
        .filter(|c| c.is_ascii_alphabetic())
        .map(|c| c.to_ascii_uppercase())
        .take(3)
        .collect()
}

/// Split `/team/{team}/project/{project}` into its two stored words — the only
/// two segments a board address carries.
fn address_words(address: &str) -> (String, String) {
    let parts: Vec<&str> = address.trim().trim_matches('/').split('/').collect();
    assert!(
        parts.len() == 4 && parts[0] == "team" && parts[2] == "project",
        "WHAT: {address:?} is not a board address. WHY: a board is addressed by its team's word \
         and its own word, and the fixture must state the address the viewer would be given. \
         FIX: write the address as /team/<team>/project/<board>."
    );
    (parts[1].to_string(), parts[3].to_string())
}

fn quoted_words(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(|word| word.trim().to_string())
        .filter(|word| !word.is_empty())
        .collect()
}

/// Seed one board per table row: its team (shared where two boards name the same
/// one), the board itself at the address the row states, and the board's
/// columns. The address is stored as written, so a board whose address no longer
/// matches its name — a board renamed after it was created — is part of the
/// fixture rather than an edge case bolted on later.
#[given(regex = r#"^the "([^"]+)" workspace has these project boards$"#)]
async fn workspace_has_these_project_boards(
    world: &mut FoundryWorld,
    ws_name: String,
    step: &Step,
) {
    let table = step
        .table
        .as_ref()
        .expect("this step is written with its board table");
    let ws_id: (uuid::Uuid,) = sqlx::query_as("SELECT id FROM workspaces WHERE name = $1")
        .bind(&ws_name)
        .fetch_one(pool(world))
        .await
        .unwrap_or_else(|_| panic!("the workspace {ws_name:?} of the Background"));

    for row in table.rows.iter().skip(1) {
        let board = row[0].trim().to_string();
        let (team_slug, project_slug) = address_words(&row[1]);

        sqlx::query(
            "INSERT INTO teams (id, workspace_id, name, slug) VALUES ($1, $2, $3, $3)
                  ON CONFLICT (workspace_id, slug) DO NOTHING",
        )
        .bind(uuid::Uuid::now_v7())
        .bind(ws_id.0)
        .bind(&team_slug)
        .execute(pool(world))
        .await
        .unwrap_or_else(|_| panic!("seed the team that owns {board:?}"));
        let team: (uuid::Uuid,) =
            sqlx::query_as("SELECT id FROM teams WHERE workspace_id = $1 AND slug = $2")
                .bind(ws_id.0)
                .bind(&team_slug)
                .fetch_one(pool(world))
                .await
                .unwrap_or_else(|_| panic!("the team that owns {board:?}"));

        let project_id = uuid::Uuid::now_v7();
        sqlx::query(
            "INSERT INTO projects (id, team_id, workspace_id, name, slug, key_prefix)
                  VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(project_id)
        .bind(team.0)
        .bind(ws_id.0)
        .bind(&board)
        .bind(&project_slug)
        .bind(key_prefix_for(&board))
        .execute(pool(world))
        .await
        .unwrap_or_else(|_| panic!("seed the board {board:?}"));
        seed_lanes_for_project(pool(world), project_id).await;
    }
}

/// Place the signed-in viewer on the team that owns each named board, which is
/// what makes those boards hers to open. Additive and idempotent, exactly as the
/// shipped persona Givens grant a membership.
#[given(regex = r#"^(\w+) can open the project boards? (.+)$"#)]
async fn can_open_project_boards(world: &mut FoundryWorld, who: String, boards: String) {
    let names = quoted_words(&boards);
    assert!(
        !names.is_empty(),
        "WHAT: this Given names no board for {who}. WHY: a viewer with no board of her own has \
         nothing to switch between, so a scenario built on her observes nothing. FIX: name at \
         least one board in quotes."
    );
    let email = world
        .us_07_signed_in_email
        .clone()
        .unwrap_or_else(|| panic!("{who} is signed in before this Given places her on her teams"));
    let viewer: (uuid::Uuid,) = sqlx::query_as("SELECT id FROM users WHERE email_lower = $1")
        .bind(&email)
        .fetch_one(pool(world))
        .await
        .unwrap_or_else(|_| panic!("{who} has a row of her own to place on a team"));

    for board in names {
        let team: (uuid::Uuid,) = sqlx::query_as(
            "SELECT t.id FROM projects p JOIN teams t ON t.id = p.team_id WHERE p.name = $1",
        )
        .bind(&board)
        .fetch_one(pool(world))
        .await
        .unwrap_or_else(|_| panic!("the Background seeded the board {board:?}"));
        sqlx::query(
            "INSERT INTO team_memberships (team_id, user_id, role) VALUES ($1, $2, 'member')
                  ON CONFLICT DO NOTHING",
        )
        .bind(team.0)
        .bind(viewer.0)
        .execute(pool(world))
        .await
        .unwrap_or_else(|_| panic!("{who} joins the team that owns {board:?}"));
    }
}

// ---------------------------------------------------------------- the stimulus

async fn board_address(world: &FoundryWorld, board: &str) -> String {
    let row: (String, String) = sqlx::query_as(
        "SELECT t.slug, p.slug FROM projects p JOIN teams t ON t.id = p.team_id \
         WHERE p.name = $1",
    )
    .bind(board)
    .fetch_one(pool(world))
    .await
    .unwrap_or_else(|_| panic!("the Background seeded the board {board:?}"));
    format!("/team/{}/project/{}", row.0, row.1)
}

/// GET `address` as the signed-in viewer, holding the session so a later press
/// is made by the same person on the same page.
async fn visit_as_viewer(world: &mut FoundryWorld, address: &str) {
    let email = world
        .us_07_signed_in_email
        .clone()
        .expect("a viewer is signed in");
    let password = world
        .us_07_signed_in_password
        .clone()
        .expect("the signed-in viewer's password is recorded");
    let harness = world
        .harness
        .as_ref()
        .expect("the Background spawned the in-process harness");
    let http = world
        .http
        .as_ref()
        .expect("the Background built the http client");
    let session = establish_session(harness, http, &email, &password).await;
    let outcome = get_with_cookie(harness, http, address, &session).await;
    world.dash_session_cookie = Some(session);
    world.last_status = Some(outcome.status);
    world.last_headers = Some(outcome.headers);
    world.last_body = Some(outcome.body);
}

async fn open_named_board(world: &mut FoundryWorld, board: &str) {
    let address = board_address(world, board).await;
    visit_as_viewer(world, &address).await;
}

#[when(regex = r#"^(\w+) opens the "([^"]+)" project board$"#)]
async fn opens_project_board(world: &mut FoundryWorld, _who: String, board: String) {
    open_named_board(world, &board).await;
}

/// The chained Given: the viewer is already looking at the page the previous
/// scenario's When left her on.
#[given(regex = r#"^(\w+) is looking at the "([^"]+)" project board$"#)]
async fn is_looking_at_project_board(world: &mut FoundryWorld, _who: String, board: String) {
    open_named_board(world, &board).await;
}

/// Reach a board by its own address without being offered it — the viewer types
/// it, or follows it from somewhere else.
#[when(regex = r#"^(\w+) reaches the "([^"]+)" project board by its own address$"#)]
async fn reaches_board_by_address(world: &mut FoundryWorld, _who: String, board: String) {
    open_named_board(world, &board).await;
}

/// Press a destination the served page actually offers: the address pressed is
/// the one the page carries, never one the oracle built.
#[when(regex = r#"^(\w+) presses the "([^"]+)" destination in the board switcher$"#)]
async fn presses_destination(world: &mut FoundryWorld, who: String, board: String) {
    let body = body_of(world);
    let offered = offered_destinations(&body);
    let Some(address) = offered
        .iter()
        .find(|(word, _)| word == &board)
        .map(|(_, address)| address.clone())
    else {
        panic!(
            "WHAT: the board {who} is looking at offers no destination named {board:?}; it \
             offers {offered:?}. WHY: with nothing to press she cannot leave this board for \
             that one — she is left to type its address or go back through the landing page, \
             which is the detour this feature removes. FIX: offer every other board she can \
             open as a destination on the board page, each named by its own word."
        );
    };
    let session = world
        .dash_session_cookie
        .clone()
        .expect("the page she is looking at was opened with her session");
    let harness = world
        .harness
        .as_ref()
        .expect("the Background spawned the in-process harness");
    let http = world
        .http
        .as_ref()
        .expect("the Background built the http client");
    let outcome = get_with_cookie(harness, http, &address, &session).await;
    world.last_status = Some(outcome.status);
    world.last_headers = Some(outcome.headers);
    world.last_body = Some(outcome.body);
}

// -------------------------------------------------------------- the observation

#[then(regex = r"^the board switcher is one named group of links$")]
async fn switcher_is_one_named_group_of_links(world: &mut FoundryWorld) {
    assert_board_answered(world);
    let body = body_of(world);
    let doc = html::parse(&body);

    let regions = html::select_all(&doc, SWITCHER_REGION);
    assert_eq!(
        regions.len(),
        1,
        "WHAT: the board page carries {found} regions for changing project, not one. \
         WHY: with none the viewer has nowhere to look for a way off this board, and with two \
         she must decide which of them is the real one. FIX: render exactly one such region on \
         the board page. Body was:\n{body}",
        found = regions.len()
    );
    let name = region_name(&body);
    assert!(
        !name.is_empty(),
        "WHAT: the region of destinations carries nothing that reads as a name — a separator, a \
         bullet or a count is not one. \
         WHY: a viewer who hears the page read out, or who scans it for the thing that changes \
         project, meets an unnamed row of words and cannot tell what they are for. \
         FIX: name the region in words — written on it, pointed at by it, or read inside it \
         beside the destinations. Region was:\n{region}",
        region = regions[0].html()
    );

    let destinations = offered_destinations(&body);
    assert!(
        !destinations.is_empty(),
        "WHAT: the named region offers no destination at all on this board. \
         WHY: a named region with nothing in it is a promise the page does not keep — the \
         viewer reads that she can change project here and then cannot. \
         FIX: offer every other board this viewer can open. Region was:\n{region}",
        region = regions[0].html()
    );
    for (word, address) in &destinations {
        assert!(
            !word.is_empty() && !address.is_empty(),
            "WHAT: a destination reads {word:?} and opens {address:?}. \
             WHY: a destination with no word is unreadable and one with no address is a dead \
             press — the one affordance for leaving the board must do both. \
             FIX: give every destination its board's own word and its board's own address."
        );
    }
    for inert in ["script", "form", "button"] {
        let inside = html::select_all(&doc, &format!("{SWITCHER_REGION} {inert}"));
        assert!(
            inside.is_empty(),
            "WHAT: the region of destinations holds a <{inert}>. \
             WHY: the viewer leaves a board by following a link — she can open it in a new tab, \
             bookmark it, and reach it with scripts off; a submitted or scripted control takes \
             all three away. FIX: render each destination as a link and nothing else."
        );
    }
}

#[then(regex = r"^the board switcher offers these destinations in this order$")]
async fn switcher_offers_these_destinations(world: &mut FoundryWorld, step: &Step) {
    assert_board_answered(world);
    let table = step
        .table
        .as_ref()
        .expect("this step is written with its destination table");
    let wanted: Vec<(String, String)> = table
        .rows
        .iter()
        .skip(1)
        .map(|row| (one_line(&row[0]), one_line(&row[1])))
        .collect();
    let body = body_of(world);
    let found = offered_destinations(&body);
    assert_eq!(
        found, wanted,
        "WHAT: the board must offer {wanted:?}, in that order; it offers {found:?}. \
         WHY: a board left out is a board the viewer cannot reach from here at all; the board \
         she is already on, offered back to her, spends her press on the page she is reading; a \
         board she may not open sends her to a refusal; an address that is not that board's own \
         address opens nothing; and an order that is not the order she reads the names in makes \
         her hunt for the one she wants. FIX: offer every other board this viewer can open, \
         each named by its own word, addressed at its own board, in the order the names come \
         back. Body was:\n{body}"
    );
    // The empty-state words and offered destinations are mutually exclusive: a
    // line printed whatever the viewer can open would tell her there is nowhere
    // else to go beside the boards it is offering her.
    let doc = html::parse(&body);
    let reads: String = html::select_all(&doc, SWITCHER_REGION)
        .into_iter()
        .map(|region| one_line(&region.text().collect::<String>()))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        !reads.contains("No other boards"),
        "WHAT: the region offers {found:?} and still reads {reads:?}. \
         WHY: it tells her there are no other boards next to the boards it is offering her, so \
         she cannot believe either of them. FIX: say there are no other boards only in place of \
         the destinations, never beside them."
    );
}

/// The empty case must read differently from a board page that never got a
/// switcher at all: the region is there, named, and says in words that there is
/// nowhere else to go, instead of holding links.
#[then(regex = r"^the board switcher is there and says there are no other boards$")]
async fn switcher_says_there_are_no_other_boards(world: &mut FoundryWorld) {
    assert_board_answered(world);
    let body = body_of(world);
    let doc = html::parse(&body);

    let regions = html::select_all(&doc, SWITCHER_REGION);
    assert_eq!(
        regions.len(),
        1,
        "WHAT: the board page carries {found} regions for changing project, not one. \
         WHY: a viewer with one board must still find the place where boards are changed; a \
         page that leaves the region out makes a switcher with nothing to offer and a switcher \
         nobody built the same page, and she cannot tell which she is looking at. \
         FIX: render the one region on every board page, whatever it has to offer. \
         Body was:\n{body}",
        found = regions.len()
    );
    let found = offered_destinations(&body);
    assert!(
        found.is_empty(),
        "WHAT: a viewer whose only board is the one she is on is offered {found:?}. \
         WHY: every one of those is either the board she is already reading or a board she may \
         not open, so each press either wastes her time or lands her on a refusal. \
         FIX: offer only boards other than this one that this viewer can open — for her, none. \
         Body was:\n{body}"
    );
    let reads = one_line(&regions[0].text().collect::<String>());
    assert!(
        reads.contains("No other boards"),
        "WHAT: with nothing to offer, the region reads {reads:?}. \
         WHY: an empty strip tells her nothing — she cannot tell whether this workspace holds \
         no other board she can open or whether the page simply forgot to offer them. \
         FIX: have the region say that there are no other boards, in place of its links. \
         Region was:\n{region}",
        region = regions[0].html()
    );
}

#[then(regex = r#"^she lands on the project board headed "([^"]+)"$"#)]
async fn lands_on_board_headed(world: &mut FoundryWorld, board: String) {
    let status = world
        .last_status
        .expect("a destination was pressed before this observation");
    let body = body_of(world);
    assert_eq!(
        status,
        StatusCode::OK,
        "WHAT: pressing the destination answered {status}, not 200. \
         WHY: the destination the board offered her must open — an address that refuses or \
         fails is worse than no destination, because she trusted it. \
         FIX: address each destination at the board it names. Body was:\n{body}"
    );
    let heading = board_heading(&body);
    assert_eq!(
        heading.as_deref(),
        Some(board.as_str()),
        "WHAT: the page she landed on is headed {heading:?}, not {board:?}. \
         WHY: she pressed {board:?} and must arrive on that board, and the page must tell her \
         which board she is now on — otherwise she cannot tell whether the press worked. \
         FIX: open the board the destination names, and head that page with its own name. \
         Body was:\n{body}"
    );
}

#[then(regex = r"^the board shows its own columns$")]
async fn board_shows_its_own_columns(world: &mut FoundryWorld) {
    assert_board_answered(world);
    let body = body_of(world);
    let columns = column_count(&body);
    assert!(
        columns > 0,
        "WHAT: the board page shows no columns. \
         WHY: the columns are the work the viewer came for; a page that names the board but \
         holds none of its work has not taken her to that board. \
         FIX: keep the board's own columns on the page. Body was:\n{body}"
    );
}

#[then(regex = r#"^the "([^"]+)" board is refused and its contents are not shown$"#)]
async fn board_is_refused(world: &mut FoundryWorld, board: String) {
    let status = world
        .last_status
        .expect("a board address was reached before this observation");
    let body = body_of(world);
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "WHAT: reaching the {board:?} board at its own address answered {status}. \
         WHY: that board belongs to a team this viewer is not on, so reaching it directly must \
         be refused — a switcher that never offers it would otherwise be the only thing \
         keeping her out. FIX: keep the shipped refusal for a board the viewer may not open. \
         Body was:\n{body}"
    );
    assert_ne!(
        board_heading(&body).as_deref(),
        Some(board.as_str()),
        "WHAT: the refusal still heads the page with {board:?}. \
         WHY: a refusal that names the board it is refusing hands out what it is hiding. \
         FIX: answer the refusal that names nothing. Body was:\n{body}"
    );
    assert_eq!(
        column_count(&body),
        0,
        "WHAT: the refused page still shows board columns. \
         WHY: the viewer is refused precisely so she does not read that board's work. \
         FIX: answer the refusal and nothing of the board. Body was:\n{body}"
    );
}
