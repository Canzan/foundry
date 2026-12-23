//! Steps for `workspace-members-page.feature`: the workspace members page
//! `GET /workspace/members` and its Remove buttons, which post to the shipped
//! removal door `POST /workspace/members/remove`.
//!
//! The roster, sign-in, form reading and the "nothing else changed" checks are
//! the team-membership and external-integration-plugins supports'; this file
//! adds only the page's own words.

use crate::support::external_integration_plugins as eip;
use crate::support::team_membership as tm;
use crate::world::FoundryWorld;
use cucumber::{then, when};
use scraper::{Html, Selector};

const MEMBERS_PAGE: &str = "/workspace/members";
const REMOVE_DOOR: &str = "/workspace/members/remove";

/// The addresses of the rows the page lists (`tr[data-member]`).
fn listed(body: &str) -> Vec<String> {
    let doc = Html::parse_document(body);
    let rows = Selector::parse("tr[data-member]").expect("selector");
    doc.select(&rows)
        .filter_map(|row| row.value().attr("data-member").map(str::to_string))
        .collect()
}

/// The addresses the page offers a Remove button for: each form that posts to
/// the removal door with a hidden `email` and a button that reads "Remove".
fn offered(body: &str) -> Vec<String> {
    tm::forms(body)
        .into_iter()
        .filter(|form| form.action == REMOVE_DOOR)
        .filter_map(|form| {
            form.fields
                .iter()
                .find(|(name, _)| name == "email")
                .map(|(_, value)| value.clone())
        })
        .collect()
}

fn answer(world: &FoundryWorld) -> tm::Answer {
    tm::last(world).clone()
}

#[when(regex = r"^(Priya|Tomás|Lena|a signed-out visitor) opens the workspace members page$")]
async fn opens_members_page(world: &mut FoundryWorld, who: String) {
    eip::get(world, &who, MEMBERS_PAGE).await;
}

/// Read the page, then post what the Remove button on that person's row
/// carries (the page's own `_csrf` is sent by the support).
#[when(regex = r"^(Priya|Tomás) presses Remove on ([A-Z]\w* [A-Z]\w*)'s row$")]
async fn presses_remove(world: &mut FoundryWorld, who: String, target: String) {
    let email = tm::resolve_person(world, &target).email;
    let page = eip::get(world, &who, MEMBERS_PAGE).await;
    let buttons = offered(&page.body);
    assert!(
        buttons.contains(&email),
        "WHAT: {who} finds no Remove button on {target}'s row. \
         WHY: an admin removes a member with the button the members page offers. \
         HOW: render a form to {REMOVE_DOOR} with the hidden email {email}; the \
         page offers {buttons:?}; {}",
        tm::describe(&page)
    );
    tm::capture_before(world).await;
    let fields = vec![("email".to_string(), email)];
    eip::post(world, &who, REMOVE_DOOR, &fields, true).await;
}

#[then(
    regex = r"^the members page lists Priya Raman, Lena Park, Sam Okafor, Marco and Tomás Rivera$"
)]
async fn lists_everyone(world: &mut FoundryWorld) {
    let page = answer(world);
    assert_eq!(page.status.as_u16(), 200, "{}", tm::describe(&page));
    let mut got = listed(&page.body);
    got.sort();
    let mut wanted: Vec<String> = [
        "Priya Raman",
        "Lena Park",
        "Sam Okafor",
        "Marco",
        "Tomás Rivera",
    ]
    .iter()
    .map(|who| tm::resolve_person(world, who).email)
    .collect();
    wanted.sort();
    assert_eq!(
        got,
        wanted,
        "the members page lists every member once; {}",
        tm::describe(&page)
    );
}

#[then(regex = r"^the members page offers Remove on everyone but ([A-Z]\w* [A-Z]\w*)$")]
async fn remove_offered_but_one(world: &mut FoundryWorld, who: String) {
    remove_offered(world, &[who]);
}

#[then(
    regex = r"^the members page offers Remove on everyone but ([A-Z]\w* [A-Z]\w*) and ([A-Z]\w* [A-Z]\w*)$"
)]
async fn remove_offered_but_two(world: &mut FoundryWorld, first: String, second: String) {
    remove_offered(world, &[first, second]);
}

/// The owner, and the admin who reads the page, carry no Remove button; every
/// other listed member does.
fn remove_offered(world: &FoundryWorld, but: &[String]) {
    let page = answer(world);
    let excluded: Vec<String> = but
        .iter()
        .map(|who| tm::resolve_person(world, who).email)
        .collect();
    let mut got = offered(&page.body);
    got.sort();
    let mut wanted: Vec<String> = listed(&page.body)
        .into_iter()
        .filter(|email| !excluded.contains(email))
        .collect();
    wanted.sort();
    assert_eq!(
        got,
        wanted,
        "every member but the owner and the reader carries a Remove button (the \
         store refuses to remove the owner, ADR-WO-001 d3); {}",
        tm::describe(&page)
    );
}

#[then(regex = r"^the members page names (Priya Raman) the owner$")]
async fn names_owner(world: &mut FoundryWorld, owner: String) {
    let page = answer(world);
    let email = tm::resolve_person(world, &owner).email;
    let doc = Html::parse_document(&page.body);
    let row = Selector::parse(&format!(r#"tr[data-member="{email}"]"#)).expect("selector");
    let text: String = doc
        .select(&row)
        .flat_map(|r| r.text())
        .collect::<Vec<_>>()
        .join(" ");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        text.contains("Admin (owner)"),
        "the owner's row reads \"Admin (owner)\"; it reads {text:?}"
    );
}

#[then(
    regex = r"^the members page tells that ([A-Z]\w* [A-Z]\w*) is no longer a member of Canzan Labs$"
)]
async fn tells_removed(world: &mut FoundryWorld, who: String) {
    let page = answer(world);
    let email = tm::resolve_person(world, &who).email;
    assert_eq!(page.status.as_u16(), 200, "{}", tm::describe(&page));
    let copy = format!("{email} is no longer a member of Canzan Labs.");
    assert!(
        tm::says(&page, &copy),
        "the page says {copy:?}; {}",
        tm::describe(&page)
    );
    assert!(
        !listed(&page.body).contains(&email),
        "the page no longer lists {who}; {}",
        tm::describe(&page)
    );
}

#[then(regex = r"^Priya still finds the workspace members page$")]
async fn priya_still_finds(world: &mut FoundryWorld) {
    let page = eip::get(world, "Priya", MEMBERS_PAGE).await;
    assert_eq!(page.status.as_u16(), 200, "{}", tm::describe(&page));
    assert!(
        tm::page_text(&page.body).contains("Workspace members"),
        "the page is titled \"Workspace members\"; {}",
        tm::describe(&page)
    );
}

#[then(regex = r#"^the sidebar offers "Members" to Priya and not to Lena$"#)]
async fn sidebar_offers(world: &mut FoundryWorld) {
    let links = |body: &str| {
        let doc = Html::parse_document(body);
        let sel = Selector::parse(&format!(r#"a[href="{MEMBERS_PAGE}"]"#)).expect("selector");
        doc.select(&sel)
            .map(|a| a.text().collect::<String>().trim().to_string())
            .collect::<Vec<_>>()
    };
    let priya = answer(world);
    assert!(
        links(&priya.body).iter().any(|t| t == "Members"),
        "an admin's sidebar offers \"Members\"; {}",
        tm::describe(&priya)
    );
    let lena = eip::get(world, "Lena", "/teams").await;
    assert_eq!(lena.status.as_u16(), 200, "{}", tm::describe(&lena));
    assert!(
        links(&lena.body).is_empty(),
        "a member's sidebar does not offer the members page; {}",
        tm::describe(&lena)
    );
}
