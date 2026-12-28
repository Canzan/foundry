//! discord-integration step definitions, slices S1-S4, and the Test connection
//! door of discord-test-connection
//! (`tests/features/discord-integration-0{1..6}-*.feature`, DISTILL
//! 2026-12-22; ADR-EIP-008, docs/feature/discord-integration/architecture.md).
//!
//! The steps reuse the external-integration-plugins driver
//! ([`crate::support::external_integration_plugins`], `eip`) for everything the
//! new kind does not change — the workspace, its people, projects and issues,
//! the board doors that produce events, the page readers, the instance
//! settings, the route history and the delivery counters — and own only what is
//! Discord's: the connect and disconnect doors, the route form's channel
//! picker, the message shape, and what the Discord double was asked
//! ([`crate::support::discord_api`]).
//!
//! Phrases are global across the suite (cucumber-rs has one registry), so every
//! regex here is anchored and names Discord or a Discord-only noun: no phrase
//! of this file can match an `eip` phrase, and none of its phrases is
//! redefined here. Where an `eip` phrase already says what a scenario means
//! ("Priya reads …", "Sam files … in Identity Platform", "<person> gets the
//! same not-found page any unknown address gets", "Priya receives one email …",
//! "1 minute passes", "the instance has no secrets key"), the feature files use
//! it unchanged.
//!
//! Settings requirement (ADR-EIP-008 d7, amended 2026-12-22):
//! `FOUNDRY_DISCORD_API_BASE_URL` is read through
//! `IntegrationSettings::from_lookup`, exactly as `SLACK_API_BASE_URL` is, so a
//! scenario can hand it to the in-process app through the instance lookup. The
//! Givens below supply it (with `FOUNDRY_OUTBOUND_ALLOW`) through
//! `world.eip.spec.extra_env`, which is that lookup; a Discord adapter that
//! read the process environment directly would leave every scenario pointing
//! at api.discord.com.
//!
//! Driving ports, and nothing else (ADR-EIP-008 d2, d3, and the brief's Ports
//! and boundaries): `POST /workspace/integrations/discord`,
//! `GET|POST /workspace/integrations/discord/disconnect`, the project's route
//! form, save, test and lifecycle doors, the route history,
//! `/admin/instance/integrations`, `/metrics`, the `foundry integrations`
//! command, and — as the outside world — what the Discord double received.
//! No step reaches into `foundry-integrations` or `foundry-app`: the Discord
//! code those crates will hold does not exist yet, and these scenarios must
//! fail on a public observation, never on a missing symbol.

use crate::support::discord_api::{self as dc, DiscordApi, Mood, PostedMessage};
use crate::support::external_integration_plugins as eip;
use crate::support::html_assertions::{parse, select_all, text_of};
use crate::support::team_membership as tm;
use crate::world::FoundryWorld;
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use serde_json::Value;
use std::sync::Arc;
use std::time::{Duration, Instant};

// =========================================================================== doors

/// The workspace admin's Discord doors (ADR-EIP-008 d2).
const CONNECT: &str = "/workspace/integrations/discord";
const DISCONNECT: &str = "/workspace/integrations/discord/disconnect";
/// The kind's wire name (ADR-EIP-008 d1).
const KIND: &str = "discord";

/// The markdown control characters user text is escaped with, and the word
/// joiner every `@` is followed by (ADR-EIP-008 d5).
const MARKDOWN_CONTROLS: [char; 15] = [
    '\\', '*', '_', '~', '`', '|', '>', '#', '-', '[', ']', '(', ')', '<', ':',
];
const WORD_JOINER: char = '\u{2060}';
/// A Discord message's content holds at most this many characters (d5).
const CONTENT_LIMIT: usize = 2000;

// =========================================================================== S1: connect

#[given(regex = r#"^the Discord server "([^"]+)" is reachable with the bot's token$"#)]
async fn given_server(world: &mut FoundryWorld, name: String) {
    assert_eq!(
        name,
        dc::SERVER_NAME,
        "the double serves the server the scenarios name"
    );
    given_discord_server(world).await;
}

#[given(regex = r"^the Discord server answers$")]
async fn given_answers(world: &mut FoundryWorld) {
    api(world).set_standing(Mood::Answers);
}

#[given(regex = r"^the Foundry bot is not in that Discord server$")]
async fn given_not_in_server(world: &mut FoundryWorld) {
    api(world).set_standing(Mood::BotNotInServer);
}

#[given(regex = r"^the bot's token has been revoked in Discord$")]
async fn given_token_revoked(world: &mut FoundryWorld) {
    api(world).set_standing(Mood::TokenRejected);
}

#[given(regex = r"^the Foundry bot has been removed from the Discord server$")]
async fn given_bot_removed(world: &mut FoundryWorld) {
    api(world).set_standing(Mood::BotRemoved);
}

#[given(regex = r"^the Discord server accepts the bot's token again$")]
async fn given_token_accepted_again(world: &mut FoundryWorld) {
    api(world).set_standing(Mood::Answers);
}

#[given(regex = r"^the bot's token is no longer valid in Discord$")]
async fn given_token_invalid(world: &mut FoundryWorld) {
    api(world).set_standing(Mood::TokenInvalid);
}

#[given(regex = r"^the Discord server answers with something Foundry has no rule for$")]
async fn given_unexpected(world: &mut FoundryWorld) {
    api(world).set_standing(Mood::Unexpected);
}

/// Discord still says who the bot is, and answers nothing usable about the
/// saved server: the cause is that the server could not be read, never that the
/// bot left it.
#[given(
    regex = r"^Discord answers Foundry's question about the saved Discord server with something Foundry has no rule for$"
)]
async fn given_server_unreadable(world: &mut FoundryWorld) {
    api(world).set_standing(Mood::ServerUnreadable);
}

#[given(regex = r"^the Discord server will answer Foundry's next send with (.+)$")]
async fn given_next_answer(world: &mut FoundryWorld, answer: String) {
    api(world).answer_next_with(Mood::parse(&answer));
}

#[when(regex = r"^(Priya|Tomás) connects Discord with the server ID and (.+)$")]
async fn when_connect(world: &mut FoundryWorld, who: String, token: String) {
    eip::capture_before(world).await;
    let answer = connect(world, &who, dc::SERVER_ID, &token_value(&token)).await;
    world.eip.when_answer = Some(answer);
}

/// The workspace owner, through the public door the workspace-owner feature
/// delivered (WO d6): the operator's `foundry doctor set-owner`. No row is
/// written behind the product's back.
#[given(regex = r"^(Priya Raman) is the owner of the Canzan Labs workspace$")]
async fn given_workspace_owner(world: &mut FoundryWorld, who: String) {
    let addr = tm::resolve_person(world, &who).email;
    let (code, out, err) = run_cli(
        world,
        &["doctor", "set-owner"],
        &[("--workspace", tm::HOME), ("--email", &addr)],
        None,
    )
    .await;
    assert_eq!(
        code,
        0,
        "WHAT: `foundry doctor set-owner` did not make {who} the owner of {}. \
         WHY: it answered {code}. HOW: read its words below and fix the Given. \
         stdout: {out} stderr: {err}",
        tm::HOME
    );
}

#[given(regex = r"^Priya has connected Canzan Labs to Discord with the bot's token$")]
async fn given_connected(world: &mut FoundryWorld) {
    given_discord_connected(world).await;
}

#[then(regex = r"^the bot's token appears nowhere on the workspace integrations page$")]
async fn then_token_hidden(world: &mut FoundryWorld) {
    let page = eip::get(world, "Priya", eip::WORKSPACE_INTEGRATIONS).await;
    assert!(
        !page.body.contains(dc::BOT_TOKEN),
        "WHAT: the workspace integrations page carries the bot's token. \
         WHY: a saved credential is never shown again (ADR-EIP-004). \
         HOW: show the saved-token stamp, never the token; {}",
        tm::describe(&page)
    );
}

#[then(regex = r"^Canzan Labs has no Discord connection$")]
async fn then_no_connection(world: &mut FoundryWorld) {
    let page = eip::get(world, "Priya", eip::WORKSPACE_INTEGRATIONS).await;
    let section = discord_section(&page.body);
    // The connection line is the pinned seam, not its words (the words
    // name the workspace owner, ratified 2026-12-22).
    let lines = select_all(&parse(&page.body), "[data-connection=\"discord\"]").len();
    assert!(
        lines == 0,
        "WHAT: Canzan Labs has a Discord connection. \
         WHY: a connection Foundry could not check is never saved (ADR-EIP-008 d2). \
         HOW: refuse before storing anything; the Discord section reads {section:?}"
    );
    let stored = stored_connections(world).await;
    assert_eq!(
        stored, 0,
        "WHAT: Foundry stored {stored} Discord connection(s) for Canzan Labs. \
         WHY: the page hiding a connection is not the same as storing none; a refused \
         connect writes NOTHING (ADR-EIP-008 d2, the K-D1/K-D2/K-D3 rule). \
         HOW: check the token, the bot and the server before the first write"
    );
}

/// The marker an admin looks for on a block that needs looking at: K-9's own
/// word for a thing that needs attention.
const ATTENTION: &str = "Needs attention";
/// K-10 for this workspace's Discord connection, with the reason Discord gave
/// (the shipped `ConnectionLostNotice` wording; no new copy).
const DISCORD_LOST: &str =
    "Foundry lost its Discord connection for Canzan Labs: Foundry's access was revoked. \
     Routes are paused.";

#[given(regex = r"^the Discord connection block needs no attention$")]
async fn given_block_needs_no_attention(world: &mut FoundryWorld) {
    let page = eip::get(world, "Priya", eip::WORKSPACE_INTEGRATIONS).await;
    let block = connection_block(&page.body);
    assert!(
        !block.is_empty(),
        "WHAT: the workspace integrations page carries no Discord connection block. \
         WHY: the scenario starts from a connection the admin can read. \
         HOW: connect Discord first; {}",
        tm::describe(&page)
    );
    assert!(
        !block.contains(ATTENTION) && !block.contains("Foundry lost its Discord connection"),
        "WHAT: a healthy Discord connection block already reads {block:?}. \
         WHY: a healthy connection is unchanged by this card: the marker means the \
         connection is gone, so it must not be there while it works. \
         HOW: show the marker only for a lost connection"
    );
}

#[then(
    regex = r"^the Discord connection block needs attention and says Foundry lost the connection$"
)]
async fn then_block_needs_attention(world: &mut FoundryWorld) {
    let page = world
        .eip
        .when_answer
        .clone()
        .expect("the When opened the workspace integrations page");
    let block = connection_block(&page.body);
    assert!(
        block.contains(ATTENTION),
        "WHAT: the Discord connection block reads {block:?}, with no attention marker. \
         WHY: an admin who reads only that block takes the connection for healthy, \
         because the loss shows only as a dated Activity line (card t-1227, EXAMINE E19). \
         HOW: mark the block of a lost connection, as Slack's lost arm marks its own; {}",
        tm::describe(&page)
    );
    assert_block_says(world, DISCORD_LOST);
}

/// The whole sentence the block says, read as the admin reads it: the words
/// name the product the admin can act on (card t-1228).
#[then(regex = r#"^the Discord connection block reads "(.+)"$"#)]
async fn then_block_reads(world: &mut FoundryWorld, words: String) {
    assert_block_says(world, &words);
}

/// What the Discord connection block says, read as the admin reads it: one
/// place owns the reading, so a step that names the whole sentence and a step
/// that names only the lost words assert the same thing (card t-1228).
fn assert_block_says(world: &FoundryWorld, words: &str) {
    let block = connection_block(
        &world
            .eip
            .when_answer
            .as_ref()
            .expect("the When opened the workspace integrations page")
            .body,
    );
    assert!(
        block.contains(words),
        "WHAT: the Discord connection block does not say {words:?}; it reads {block:?}. \
         WHY: an admin of a Discord connection must read what happened on Discord in Foundry's \
         own words (K-10) and the fix they can make; another vendor's words name a product they \
         never touched (card t-1227, EXAMINE E19; card t-1228). \
         HOW: give the answer Discord gave its own reason, and read a stored reason as the kind \
         of connection it belongs to"
    );
}

#[then(regex = r"^the page still offers Priya a new bot token$")]
async fn then_page_offers_new_token(world: &mut FoundryWorld) {
    let page = world
        .eip
        .when_answer
        .clone()
        .expect("the When opened the workspace integrations page");
    let section = discord_section(&page.body);
    assert!(
        section.contains("Replace token"),
        "WHAT: the Discord section offers no way to replace the bot token; it reads {section:?}. \
         WHY: a lost connection is told together with the way back: a new bot token is what \
         reconnects Discord (the new-token scenario of this feature). \
         HOW: keep the connect form, reading Replace token, beside the lost words"
    );
}

/// The workspace's Discord connection block, as the admin reads it.
fn connection_block(body: &str) -> String {
    select_all(&parse(body), "[data-connection=\"discord\"]")
        .iter()
        .map(text_of)
        .collect::<Vec<_>>()
        .join(" ")
}

#[then(regex = r"^Canzan Labs' Discord stays connected$")]
async fn then_still_connected(world: &mut FoundryWorld) {
    let page = eip::get(world, "Priya", eip::WORKSPACE_INTEGRATIONS).await;
    let section = discord_section(&page.body);
    assert!(
        section.contains(dc::SERVER_NAME),
        "WHAT: the Discord connection to {} is gone. \
         WHY: a refused request from someone who may not make it changes nothing. \
         HOW: answer the not-found page and leave the connection alone; the Discord section reads {section:?}",
        dc::SERVER_NAME
    );
}

#[then(
    regex = r"^Priya is offered an add-bot link for Foundry's Discord application asking only for View Channel and Send Messages$"
)]
async fn then_add_bot_link(world: &mut FoundryWorld) {
    let answer = world
        .eip
        .when_answer
        .clone()
        .expect("the When connected Discord");
    let links = add_bot_links(&answer.body);
    assert!(
        !links.is_empty(),
        "WHAT: the refusal offers no add-bot link. \
         WHY: K-D3 tells the admin to add the bot with the link below (ADR-EIP-008 d2). \
         HOW: build the authorize URL from the application id; {}",
        tm::describe(&answer)
    );
    assert_add_bot_link(&links);
}

/// Every add-bot link a page offers, in the order a person reads them.
fn add_bot_links(body: &str) -> Vec<String> {
    hrefs(body)
        .into_iter()
        .filter(|href| href.contains("discord.com/oauth2/authorize"))
        .collect()
}

/// The rule every add-bot link obeys, at whichever Discord door offers it: it
/// installs THIS Foundry's application and asks for exactly View Channel and
/// Send Messages (ADR-EIP-008 d2's K-D3).
fn assert_add_bot_link(links: &[String]) {
    let only_what_it_needs = (dc::VIEW_CHANNEL | dc::SEND_MESSAGES).to_string();
    for link in links {
        assert!(
            link.contains(&format!("client_id={}", dc::APP_ID)),
            "WHAT: the add-bot link names no application id. \
             WHY: the link must install THIS Foundry's bot. \
             HOW: build it from the bot's application id; it reads {link}"
        );
        let permissions = query_of(link, "permissions");
        assert_eq!(
            permissions.as_deref(),
            Some(only_what_it_needs.as_str()),
            "WHAT: the add-bot link asks for {permissions:?}, not exactly {only_what_it_needs}. \
             WHY: {only_what_it_needs} is View Channel plus Send Messages and nothing else — the \
             bits discord_can_post reads (ADR-EIP-008 d2); a link that asks for more makes the \
             admin grant more than Foundry needs. \
             HOW: ask for permissions={only_what_it_needs}; the link reads {link}"
        );
        assert!(
            link.contains("scope=bot"),
            "WHAT: the add-bot link asks for no bot scope. \
             WHY: the link adds a bot to a server. \
             HOW: ask for scope=bot; it reads {link}"
        );
    }
}

#[given(regex = r"^Priya has opened the Discord disconnect question$")]
async fn given_disconnect_question(world: &mut FoundryWorld) {
    let dialog = eip::get(world, "Priya", DISCONNECT).await;
    eip::went_through(&dialog, "Priya's Disconnect Discord question");
    world.eip.in_front = Some(dialog);
}

#[when(regex = r"^(Lena|Marco) opens the Discord disconnect question$")]
async fn when_other_opens_disconnect(world: &mut FoundryWorld, who: String) {
    eip::capture_before(world).await;
    let answer = eip::get(world, &who, DISCONNECT).await;
    world.eip.when_answer = Some(answer);
}

#[when(regex = r"^(Lena|Marco) submits a Discord connection for Canzan Labs$")]
async fn when_other_connects(world: &mut FoundryWorld, who: String) {
    eip::capture_before(world).await;
    let answer = connect(world, &who, dc::SERVER_ID, dc::BOT_TOKEN).await;
    world.eip.when_answer = Some(answer);
}

#[when(regex = r"^Priya confirms the disconnect of Discord$")]
async fn when_confirm_disconnect(world: &mut FoundryWorld) {
    eip::capture_before(world).await;
    let dialog = world
        .eip
        .in_front
        .clone()
        .expect("a Given opened the disconnect question");
    let fields = tm::forms(&dialog.body)
        .into_iter()
        .find(|f| f.action.ends_with(DISCONNECT))
        .map(|f| f.fields)
        .unwrap_or_default();
    let answer = eip::post(world, "Priya", DISCONNECT, &fields, true).await;
    let answer = eip::follow(world, "Priya", answer).await;
    world.eip.when_answer = Some(answer);
}

#[then(regex = r"^Priya is offered Connect Discord on the workspace integrations page$")]
async fn then_connect_offered(world: &mut FoundryWorld) {
    let page = eip::get(world, "Priya", eip::WORKSPACE_INTEGRATIONS).await;
    let has_form = tm::forms(&page.body)
        .into_iter()
        .any(|f| f.action == CONNECT || f.action.ends_with(CONNECT));
    let seen = eip::text(&page);
    assert!(
        has_form && seen.contains("Connect Discord"),
        "WHAT: the workspace integrations page offers no Connect Discord. \
         WHY: a disconnected workspace can connect again (US-EIP-07 for Discord). \
         HOW: offer the Discord connect form afresh; {}",
        tm::describe(&page)
    );
}

/// The words of the Discord connect form's steps, one line per step.
async fn discord_steps(world: &mut FoundryWorld) -> (String, String) {
    let page = eip::get(world, "Priya", eip::WORKSPACE_INTEGRATIONS).await;
    let seen = eip::text(&page);
    (seen, tm::describe(&page))
}

fn assert_discord_steps_name(seen: &str, page: &str, words: &[&str], why: &str) {
    let missing: Vec<&str> = words
        .iter()
        .copied()
        .filter(|w| !seen.contains(w))
        .collect();
    assert!(
        missing.is_empty(),
        "WHAT: the Discord connect steps do not name {missing:?}. WHY: {why} \
         HOW: name each Discord menu as Discord labels it; {page}"
    );
}

#[then(
    regex = r"^the Discord steps tell Priya to turn on Developer Mode in User Settings, Advanced$"
)]
async fn then_steps_name_developer_mode(world: &mut FoundryWorld) {
    let (seen, page) = discord_steps(world).await;
    assert_discord_steps_name(
        &seen,
        &page,
        &["User Settings", "Advanced", "Developer Mode"],
        "Developer Mode sits under User Settings > Advanced, and an admin who has never \
         opened it cannot copy the server ID.",
    );
}

#[then(
    regex = r"^the Discord steps tell Priya to right-click the server name and choose Copy Server Info, then Copy Server ID$"
)]
async fn then_steps_name_copy_server_id(world: &mut FoundryWorld) {
    let (seen, page) = discord_steps(world).await;
    assert_discord_steps_name(
        &seen,
        &page,
        &[
            "Right-click your server's name",
            "Copy Server Info",
            "Copy Server ID",
        ],
        "Discord hides Copy Server ID inside the Copy Server Info submenu of the server's \
         right-click menu.",
    );
}

#[then(regex = r"^Priya is offered (no|a) Discord connect form$")]
async fn then_connect_form(world: &mut FoundryWorld, offer: String) {
    let page = eip::get(world, "Priya", eip::WORKSPACE_INTEGRATIONS).await;
    let has_form = tm::forms(&page.body)
        .into_iter()
        .any(|f| f.action == CONNECT || f.action.ends_with(CONNECT));
    let wanted = offer == "a";
    assert_eq!(
        has_form,
        wanted,
        "WHAT: the workspace integrations page {} a Discord connect form. \
         WHY: the kind is offered where Foundry can seal a bot token and nowhere else \
         (ADR-EIP-008 d2: key mode Direct or Sealed); a page that offers it in neither \
         case says nothing about the rule. \
         HOW: {}; {}",
        if has_form { "carries" } else { "carries no" },
        if wanted {
            "offer the Discord form where a credential can be sealed"
        } else {
            "hide it where none can"
        },
        tm::describe(&page)
    );
}

#[then(regex = r"^Foundry no longer holds the bot's token$")]
async fn then_token_forgotten(world: &mut FoundryWorld) {
    let page = eip::get(world, "Priya", eip::WORKSPACE_INTEGRATIONS).await;
    let stamps = select_all(
        &parse(&discord_section_html(&page.body)),
        "[data-token-saved]",
    )
    .len();
    assert_eq!(
        stamps,
        0,
        "WHAT: the Discord form still shows a saved token. \
         WHY: a disconnect forgets the bot's token (ADR-EIP-004, DDR-9). \
         HOW: clear the sealed credential on disconnect; {}",
        tm::describe(&page)
    );
    let (held,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM integration_connections \
         WHERE kind = 'discord' AND sealed_credential IS NOT NULL",
    )
    .fetch_one(&tm::pool(world))
    .await
    .expect("the Discord connection's credential (operator view)");
    assert_eq!(
        held, 0,
        "WHAT: Foundry still holds a sealed Discord credential. \
         WHY: a disconnected connection holds none (DDR-9). \
         HOW: clear it when the admin confirms the disconnect"
    );
}

// =========================================================================== S2: route and deliver

#[when(regex = r"^(Priya|Lena) opens a new Discord route for (Identity Platform)$")]
async fn when_open_route_form(world: &mut FoundryWorld, who: String, project: String) {
    eip::capture_before(world).await;
    let path = format!(
        "{}/routes/new?kind={KIND}",
        eip::integrations_path(world, &project)
    );
    let answer = eip::get(world, &who, &path).await;
    world.eip.when_answer = Some(answer);
}

#[then(regex = r"^the Discord channel picker offers these channels: (.+)$")]
async fn then_picker_offers(world: &mut FoundryWorld, channels: String) {
    for channel in list(&channels) {
        assert!(
            picker_holds(world, &channel),
            "WHAT: the Discord route form does not offer {channel}. \
             WHY: the catalogue lists every text and announcement channel the bot can post in \
             (ADR-EIP-008 d3). \
             HOW: list it; the picker offers {:?}",
            picker_entries(world)
        );
    }
}

#[then(regex = r"^the Discord channel picker offers none of (.+)$")]
async fn then_picker_offers_none(world: &mut FoundryWorld, channels: String) {
    for channel in list(&channels) {
        assert!(
            !picker_holds(world, &channel),
            "WHAT: the Discord route form offers {channel}. \
             WHY: only text and announcement channels the bot can post in are offered \
             (ADR-EIP-008 d3: a denied Send or View, a voice channel, a forum). \
             HOW: leave it out; the picker offers {:?}",
            picker_entries(world)
        );
    }
}

#[given(
    regex = r"^(Lena|Priya) is creating a Discord route from (Identity Platform) to (#[\w-]+)$"
)]
async fn given_creating(world: &mut FoundryWorld, who: String, project: String, channel: String) {
    let path = format!(
        "{}/routes/new?kind={KIND}",
        eip::integrations_path(world, &project)
    );
    let page = eip::get(world, &who, &path).await;
    eip::went_through(&page, &format!("{who} opening a new Discord route"));
    world.discord.draft = Some((project, channel));
}

#[when(regex = r"^(Lena|Priya) saves the Discord route$")]
async fn when_save_route(world: &mut FoundryWorld, who: String) {
    eip::capture_before(world).await;
    let (project, channel) = world
        .discord
        .draft
        .clone()
        .expect("a Given began creating a Discord route");
    let answer = save_route(world, &who, &project, &channel, &["issue.created"]).await;
    world.eip.when_answer = Some(answer);
}

#[given(
    regex = r"^(Lena|Priya) has routed (every chat event|New issue) on (Identity Platform) to the Discord channel (#[\w-]+)$"
)]
async fn given_routed(
    world: &mut FoundryWorld,
    who: String,
    events: String,
    project: String,
    channel: String,
) {
    let events: Vec<&str> = if events == "every chat event" {
        vec![
            "issue.created",
            "issue.moved",
            "comment.added",
            "issue.deleted",
        ]
    } else {
        vec!["issue.created"]
    };
    let answer = save_route(world, &who, &project, &channel, &events).await;
    eip::went_through(&answer, &format!("{who}'s Discord route to {channel}"));
    assert!(
        route_row(world, &project, &channel).await.is_some(),
        "WHAT: {project}'s integrations page does not list the Discord route to {channel}. \
         WHY: a saved route is listed with its status (K-9). \
         HOW: save the route and list it; {}",
        tm::describe(&answer)
    );
    world.discord.route = Some((project, channel));
}

#[when(regex = r"^Lena chooses Send test on the Discord route to (#[\w-]+)$")]
async fn when_send_test(world: &mut FoundryWorld, channel: String) {
    eip::capture_before(world).await;
    let (project, _) = route_of(world, &channel);
    let path = format!("{}/routes/test", eip::integrations_path(world, &project));
    let fields = route_fields(world, &channel, &["issue.created"]);
    let answer = eip::post(world, "Lena", &path, &fields, true).await;
    world.eip.when_answer = Some(answer);
}

/// "no further Discord message reaches #X within 10 seconds": an absence is
/// observed over the whole delivery window, never by reading the count once
/// (the shape of `eip::then_nothing_posted`).
#[then(regex = r"^no further Discord message reaches (#[\w-]+) within 10 seconds$")]
async fn then_nothing_further(world: &mut FoundryWorld, channel: String) {
    let id = api(world).channel_id(&channel);
    let api = api(world);
    let before = api.held(&id).len();
    tokio::time::sleep(eip::DELIVERY_BUDGET).await;
    let after = api.held(&id);
    assert_eq!(
        after.len(),
        before,
        "WHAT: {channel} gained {} Discord message(s) in the delivery window. \
         WHY: the events a route carries are the inherited closed set; an edited comment \
         is not one of them (D-2, announced_to). \
         HOW: announce only the declared events; the channel gained {:?}",
        after.len() - before,
        after[before.min(after.len())..]
            .iter()
            .map(PostedMessage::content)
            .collect::<Vec<_>>()
    );
}

#[then(regex = r"^(#[\w-]+) holds exactly (\d+) Discord messages?$")]
async fn then_holds_exactly(world: &mut FoundryWorld, channel: String, n: usize) {
    let id = api(world).channel_id(&channel);
    let api = api(world);
    let deadline = Instant::now() + eip::DELIVERY_BUDGET;
    let mut held = api.held(&id).len();
    while held < n && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(200)).await;
        held = api.held(&id).len();
    }
    assert_eq!(
        held,
        n,
        "WHAT: {channel} holds {held} Discord message(s), not {n}. \
         WHY: one event is one message, and a retry carrying the same nonce adds none \
         (ADR-EIP-008 d5). \
         HOW: send once per delivery and keep the nonce; the double was asked to send {:?}",
        api.attempts(&id)
            .iter()
            .map(PostedMessage::content)
            .collect::<Vec<_>>()
    );
}

#[then(regex = r#"^(#[\w-]+) shows a Discord message reading "([^"]+)"$"#)]
async fn then_shows_reading(world: &mut FoundryWorld, channel: String, wanted: String) {
    let message = wait_for_message(world, &channel, &wanted).await;
    world.discord.message = Some(message);
}

#[then(regex = r"^(#[\w-]+) shows (?:within 10 seconds )?a Discord message about (AUTH-\d+)$")]
async fn then_shows_about(world: &mut FoundryWorld, channel: String, key: String) {
    let message = wait_for_message(world, &channel, &key).await;
    world.discord.message = Some(message);
}

#[then(
    regex = r#"^that message reads "([^"]+)" in bold, then "([^"]+)", then "Open in Foundry:" with the issue's address in angle brackets$"#
)]
async fn then_message_lines(world: &mut FoundryWorld, headline: String, detail: String) {
    let content = last_message(world).content();
    // The encoder escapes every line it is given, the key included
    // (ADR-EIP-008 d5): the scenario writes what Discord shows.
    let bold = format!("**{}**", defused(&headline));
    let detail = defused(&detail);
    assert!(
        content.contains(&bold),
        "WHAT: the message does not carry {bold:?}. \
         WHY: the headline is bold, then the detail, then the link (ADR-EIP-008 d5). \
         HOW: encode the headline in bold; the message reads {content:?}"
    );
    assert!(
        content.contains(&detail),
        "WHAT: the message does not carry {detail:?}. \
         WHY: the detail line says what happened and who did it (D-3). \
         HOW: encode it after the headline; the message reads {content:?}"
    );
    let link = content
        .split("Open in Foundry: ")
        .nth(1)
        .unwrap_or_default()
        .trim()
        .to_string();
    assert!(
        link.starts_with('<') && link.ends_with('>'),
        "WHAT: the Open in Foundry address is not in angle brackets. \
         WHY: angle brackets stop Discord's link preview (ADR-EIP-008 d5). \
         HOW: write <url>; the message reads {content:?}"
    );
    assert!(
        link.contains("https://foundry.canzan.dev/"),
        "WHAT: the Open in Foundry address does not point at this Foundry. \
         WHY: the reader opens the issue from the message. \
         HOW: build it from FOUNDRY_PUBLIC_URL; it reads {link:?}"
    );
}

#[then(
    regex = r"^that message carries no embed, suppresses link previews, mentions nobody, and carries the delivery's nonce once$"
)]
async fn then_message_shape(world: &mut FoundryWorld) {
    let message = last_message(world);
    let body = message.body.clone();
    let embeds = body.get("embeds");
    let carries_embed = match embeds {
        None | Some(Value::Null) => false,
        Some(Value::Array(items)) => !items.is_empty(),
        Some(_) => true,
    };
    assert!(
        !carries_embed,
        "WHAT: the message carries an embed ({embeds:?}). \
         WHY: d5 sends content only, so the bot never needs EMBED_LINKS and no reader sees \
         a card where a sentence belongs (ADR-EIP-008, message shape (a) rejected). An \
         absent, null or empty embeds field all mean the same thing and are all fine. \
         HOW: send no embed; the body is {body}"
    );
    assert_eq!(
        body.get("flags").and_then(Value::as_u64),
        Some(4),
        "WHAT: the message does not suppress embeds. \
         WHY: flags 4 (SUPPRESS_EMBEDS) is part of the shape d5 fixes. \
         HOW: send flags: 4; the body is {body}"
    );
    assert_no_mentions(&body);
    let nonce = body
        .get("nonce")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    assert!(
        !nonce.is_empty() && nonce.len() <= 25,
        "WHAT: the message carries no nonce of at most 25 characters. \
         WHY: the nonce is the delivery id, so a retry cannot post twice (ADR-EIP-008 d5). \
         HOW: send nonce = the delivery id in decimal; the body is {body}"
    );
    assert_eq!(
        body.get("enforce_nonce").and_then(Value::as_bool),
        Some(true),
        "WHAT: the message does not enforce its nonce. \
         WHY: without enforce_nonce Discord accepts the repeat as a second message. \
         HOW: send enforce_nonce: true; the body is {body}"
    );
}

#[then(regex = r"^that message mentions nobody$")]
async fn then_mentions_nobody(world: &mut FoundryWorld) {
    let body = last_message(world).body.clone();
    assert_no_mentions(&body);
}

#[then(
    regex = r"^(#[\w-]+)'s Discord message carries that title with every @ defused and every markdown control escaped, within (\d+) characters$"
)]
async fn then_defused(world: &mut FoundryWorld, channel: String, limit: usize) {
    assert_eq!(limit, CONTENT_LIMIT, "d5 fixes the limit at 2000");
    let title = world
        .eip
        .last_title
        .clone()
        .expect("the When filed an issue with a title");
    let key = world.eip.last_key.clone().expect("the When filed an issue");
    let message = wait_for_message(world, &channel, &key).await;
    world.discord.message = Some(message.clone());
    let content = message.content();
    let wanted = defused(&title);
    assert!(
        content.contains(&wanted),
        "WHAT: the message does not carry the title defused. \
         WHY: every @ is joined apart with U+2060 and every markdown control is escaped, \
         so no text a person writes can mention, mask a link or fake a format \
         (ADR-EIP-008 d5, P-D1). \
         HOW: encode the title as {wanted:?}; the message reads {content:?}"
    );
    let mut chars = content.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '@' {
            assert_eq!(
                chars.peek(),
                Some(&WORD_JOINER),
                "WHAT: an @ in the message is not followed by U+2060. \
                 WHY: a live @ can ping a whole server. \
                 HOW: join every @ apart; the message reads {content:?}"
            );
        }
    }
    assert!(
        content.chars().count() <= CONTENT_LIMIT,
        "WHAT: the message is longer than {CONTENT_LIMIT} characters. \
         WHY: Discord holds 2000 characters of content (ADR-EIP-008 d5). \
         HOW: cut the excerpt first; it is {} characters",
        content.chars().count()
    );
}

#[given(
    regex = r#"^Lena has commented "([^"]+)" on (AUTH-\d+) and the Discord channel (#[\w-]+) has shown it$"#
)]
async fn given_commented_and_shown(
    world: &mut FoundryWorld,
    body: String,
    key: String,
    channel: String,
) {
    eip::comment(world, "Lena", &key, &body).await;
    let message = wait_for_message(world, &channel, &key).await;
    world.discord.message = Some(message);
}

#[then(regex = r#"^the history of the Discord route to (#[\w-]+) reads "([^"]+)"$"#)]
async fn then_history_reads(world: &mut FoundryWorld, channel: String, line: String) {
    let (project, _) = route_of(world, &channel);
    let deadline = Instant::now() + eip::STATUS_BUDGET;
    let mut entries;
    loop {
        entries = history_entries(world, &project, &channel).await;
        if entries.iter().any(|e| e.contains(&line)) {
            return;
        }
        if Instant::now() >= deadline {
            break;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    panic!(
        "WHAT: the history of the Discord route to {channel} does not read {line:?}. \
         WHY: every delivery is in the route's history with its outcome (K-11). \
         HOW: record the delivery; the history reads {entries:?}"
    );
}

// =========================================================================== S3: refusals

#[then(regex = r#"^Lena's Discord route to (#[\w-]+) reads "([^"]+)"$"#)]
async fn then_route_reads(world: &mut FoundryWorld, channel: String, status: String) {
    wait_for_route_status(world, &channel, &status).await;
}

#[given(regex = r#"^Lena's Discord route to (#[\w-]+) reads "([^"]+)"$"#)]
async fn given_route_reads(world: &mut FoundryWorld, channel: String, status: String) {
    wait_for_route_status(world, &channel, &status).await;
}

#[then(regex = r"^Lena's Discord route to (#[\w-]+) is neither paused nor connection lost$")]
async fn then_route_not_paused(world: &mut FoundryWorld, channel: String) {
    let (project, _) = route_of(world, &channel);
    let row = route_row(world, &project, &channel)
        .await
        .unwrap_or_else(|| panic!("a Given saved the Discord route to {channel}"));
    for word in ["Paused", "connection lost", "Needs attention"] {
        assert!(
            !row.contains(word),
            "WHAT: the Discord route to {channel} reads {row:?}. \
             WHY: an answer the classifier's table does not name says nothing about the \
             destination or the credential, so it is transient: the delivery retries and \
             neither the route nor the connection is touched (ADR-EIP-008 d6's default). \
             HOW: classify an unknown answer as transient, not as a refusal ({word:?} \
             belongs to a named answer)"
        );
    }
}

#[when(regex = r"^Lena resumes the Discord route to (#[\w-]+)$")]
async fn when_resume(world: &mut FoundryWorld, channel: String) {
    eip::capture_before(world).await;
    let id = api(world).channel_id(&channel);
    let path = format!("/channels/{id}");
    world.discord.probes_before = api(world)
        .requests()
        .iter()
        .filter(|r| r.method == "GET" && r.path == path)
        .count();
    let answer = route_action(world, "Lena", &channel, "resume").await;
    world.eip.when_answer = Some(answer);
}

#[then(regex = r"^no page a person reads carries Discord's own words$")]
async fn then_no_raw_text(world: &mut FoundryWorld) {
    let (project, channel) = world
        .discord
        .route
        .clone()
        .expect("a Given saved a Discord route");
    let mut pages = vec![
        eip::get(world, "Priya", eip::WORKSPACE_INTEGRATIONS).await,
        eip::get(world, "Priya", &eip::integrations_path(world, &project)).await,
    ];
    if let Some(id) = route_id(world, &project, &channel).await {
        let path = format!(
            "{}/routes/{id}/history",
            eip::integrations_path(world, &project)
        );
        pages.push(eip::get(world, "Lena", &path).await);
    }
    for page in pages {
        assert!(
            !page.body.contains(dc::RAW_DISCORD_TEXT),
            "WHAT: {} carries Discord's own words. \
             WHY: a page shows Foundry's reason, never the vendor's raw text (ADR-EIP-001 d1). \
             HOW: map the answer to a ReasonCode and show its words; {}",
            page.path,
            tm::describe(&page)
        );
    }
}

#[then(regex = r"^the Discord server gave the answer it was set to give$")]
async fn then_fault_given(world: &mut FoundryWorld) {
    let given = api(world).faults_given();
    assert!(
        given >= 1,
        "WHAT: the Discord double never gave the answer the scenario armed. \
         WHY: without it the scenario proves nothing about the classifier. \
         HOW: make the send reach Discord first; {given} scripted answers were given"
    );
}

#[then(
    regex = r"^the Discord server was asked twice to post (AUTH-\d+)'s message, both times with the same nonce$"
)]
async fn then_asked_twice_same_nonce(world: &mut FoundryWorld, key: String) {
    let (_, channel) = world
        .discord
        .route
        .clone()
        .expect("a Given saved a Discord route");
    let id = api(world).channel_id(&channel);
    let attempts: Vec<PostedMessage> = api(world)
        .attempts(&id)
        .into_iter()
        .filter(|m| shows(&m.content(), &key))
        .collect();
    assert_eq!(
        attempts.len(),
        2,
        "WHAT: Discord was asked {} time(s) to post {key}'s message, not twice. \
         WHY: a 429 is retried after the seconds its body names (ADR-EIP-008 d6). \
         HOW: retry once the wait is over",
        attempts.len()
    );
    let nonces: Vec<Option<String>> = attempts.iter().map(|m| m.nonce.clone()).collect();
    assert!(
        nonces[0].is_some() && nonces[0] == nonces[1],
        "WHAT: the two attempts carry different nonces ({nonces:?}). \
         WHY: the same delivery keeps its nonce, so Discord returns the first message \
         instead of posting a second (ADR-EIP-008 d5). \
         HOW: use the delivery id as the nonce on every attempt"
    );
}

// =========================================================================== S4: operator parity

#[when(regex = r"^the operator connects Discord from the command line$")]
async fn when_cli_connect(world: &mut FoundryWorld) {
    eip::capture_before(world).await;
    cli_connect(world).await;
}

#[given(regex = r"^the operator has connected Discord from the command line$")]
async fn given_cli_connected(world: &mut FoundryWorld) {
    cli_connect(world).await;
    let (code, out, err) = cli_result(world);
    assert_eq!(
        code, 0,
        "WHAT: `foundry integrations discord connect` answered {code}. \
         WHY: the CLI connects the kind the pages connect (the brief's S4). \
         HOW: add the subcommand; it printed {out:?} / {err:?}"
    );
}

#[when(regex = r"^the operator tests the Discord connection from the command line$")]
async fn when_cli_test(world: &mut FoundryWorld) {
    eip::capture_before(world).await;
    world.discord.calls_before = api(world).requests().len();
    let result = run_cli(
        world,
        &["integrations", "discord", "test"],
        &[("--workspace", tm::HOME), ("--as", "priya@canzan.dev")],
        None,
    )
    .await;
    world.discord.cli = Some(result);
}

#[when(regex = r"^the operator sends a Discord test message to (#[\w-]+) from the command line$")]
async fn when_cli_test_message(world: &mut FoundryWorld, channel: String) {
    eip::capture_before(world).await;
    let destination = api(world).channel_id(&channel);
    let result = run_cli(
        world,
        &["integrations", "discord", "test"],
        &[
            ("--workspace", tm::HOME),
            ("--as", "priya@canzan.dev"),
            ("--channel", &destination),
        ],
        None,
    )
    .await;
    world.discord.cli = Some(result);
}

#[when(
    regex = r"^the operator creates a Discord route from (Identity Platform) to (#[\w-]+) from the command line$"
)]
async fn when_cli_route(world: &mut FoundryWorld, project: String, channel: String) {
    eip::capture_before(world).await;
    let destination = api(world).channel_id(&channel);
    let reference = tm::project_ref(world, &project);
    let result = run_cli(
        world,
        &["integrations", "route", "create"],
        &[
            ("--workspace", tm::HOME),
            ("--team", &reference.team_slug),
            ("--project", &reference.slug),
            ("--kind", KIND),
            ("--destination", &destination),
            ("--events", "issue.created"),
            ("--content-level", "summary"),
            ("--as", "lena.park@canzan.dev"),
        ],
        None,
    )
    .await;
    world.discord.cli = Some(result);
    world.discord.route = Some((project, channel));
}

#[then(regex = r#"^the command succeeds and reports the server "([^"]+)"$"#)]
async fn then_cli_reports_server(world: &mut FoundryWorld, name: String) {
    let (code, out, err) = cli_result(world);
    assert_eq!(
        code, 0,
        "WHAT: the command answered {code}. \
         WHY: `foundry integrations discord connect` saves the connection (the brief's S4). \
         HOW: add the subcommand; it printed {out:?} / {err:?}"
    );
    assert!(
        out.contains(&name) && out.contains("status: OK"),
        "WHAT: the command does not report the server {name:?} with status: OK. \
         WHY: the command contract is `key: value` lines and a trailing status \
         (integrations_cli/mod.rs). \
         HOW: print the server it connected; it printed {out:?}"
    );
}

#[then(regex = r"^the command's output carries no token$")]
async fn then_cli_no_token(world: &mut FoundryWorld) {
    let (_, out, err) = cli_result(world);
    for sentinel in [dc::BOT_TOKEN, eip::SECRETS_KEY] {
        assert!(
            !out.contains(sentinel) && !err.contains(sentinel),
            "WHAT: the command printed a credential. \
             WHY: no credential appears in anything Foundry writes (EIP-KPI-5). \
             HOW: read the token from standard input and never echo it; it printed {out:?} / {err:?}"
        );
    }
}

/// The line the check without a channel prints in the place of a posted
/// channel: nothing was posted, and why (card t-1227, EXAMINE E24's owner
/// decision — this form only checks the bot).
const POSTED_NOTHING: &str = "posted: nothing (no --channel given; bot and server checked)";

#[then(
    regex = r"^the command succeeds and reports that nothing was posted because no channel was given$"
)]
async fn then_cli_test_reports(world: &mut FoundryWorld) {
    let (code, out, err) = cli_result(world);
    assert_eq!(
        code, 0,
        "WHAT: the command answered {code}. \
         WHY: `foundry integrations discord test` checks the saved bot (the brief's S4). \
         HOW: add the subcommand; it printed {out:?} / {err:?}"
    );
    assert!(
        out.contains("status: OK") && out.contains(POSTED_NOTHING),
        "WHAT: the command does not print the line `{POSTED_NOTHING}`. \
         WHY: the command contract is `key: value` lines and a trailing status; beside \
         `status: OK` a bare `posted: nothing` reads like a failed post, so the line says \
         why nothing was posted (card t-1227). \
         HOW: print `{POSTED_NOTHING}` and `status: OK`; it printed {out:?}"
    );
}

#[when(regex = r"^the operator reads the workspace integrations status from the command line$")]
async fn when_cli_status(world: &mut FoundryWorld) {
    let result = workspace_status(world).await;
    world.discord.cli = Some(result);
}

#[given(regex = r"^Canzan Labs has no Discord connection yet$")]
async fn given_no_connection_yet(world: &mut FoundryWorld) {
    let stored = stored_connections(world).await;
    assert_eq!(
        stored, 0,
        "WHAT: Canzan Labs already has {stored} Discord connection(s). \
         WHY: this scenario starts before Discord is connected at all. \
         HOW: connect nothing before this step"
    );
}

#[then(regex = r"^the status says the Discord connection is not lost$")]
async fn then_cli_status_not_lost(world: &mut FoundryWorld) {
    let (code, out, err) = cli_result(world);
    assert_eq!(
        code, 0,
        "WHAT: the status command answered {code}. \
         WHY: the status is read before anything is connected too, and no connection is not a \
         failure of the command. \
         HOW: answer the status; it printed {out:?} / {err:?}"
    );
    assert_lost_line(&out, "no");
}

#[then(regex = r"^the status says the Discord connection is lost$")]
async fn then_cli_status_lost(world: &mut FoundryWorld) {
    let (code, out, err) = cli_result(world);
    assert_eq!(
        code, 0,
        "WHAT: the status command answered {code}. \
         WHY: a lost connection is a fact the status reports, not a failure of the command. \
         HOW: answer the status; it printed {out:?} / {err:?}"
    );
    assert_lost_line(&out, "yes");
}

#[then(
    regex = r#"^the status names the Discord server "([^"]+)" and says the connection is not lost$"#
)]
async fn then_cli_status_healthy(world: &mut FoundryWorld, server: String) {
    let (code, out, err) = cli_result(world);
    assert_eq!(
        code, 0,
        "WHAT: the status command answered {code}. \
         WHY: the operator reads the workspace's connections from the command line. \
         HOW: answer the status; it printed {out:?} / {err:?}"
    );
    assert!(
        out.contains(&format!("discord: {server}")),
        "WHAT: the status does not name the Discord server {server:?}. \
         WHY: the operator reads which server this workspace posts to. \
         HOW: print `discord: <server name>`; it printed {out:?}"
    );
    assert_lost_line(&out, "no");
}

/// `foundry integrations workspace status`, as Priya's operator runs it.
async fn workspace_status(world: &FoundryWorld) -> (i32, String, String) {
    run_cli(
        world,
        &["integrations", "workspace", "status"],
        &[("--workspace", tm::HOME), ("--as", "priya@canzan.dev")],
        None,
    )
    .await
}

/// Exactly one `discord-lost:` line, and it reads `want`: the operator cannot
/// read two answers to one question, and the line is there in every state (as
/// `slack-lost` is).
fn assert_lost_line(out: &str, want: &str) {
    let lines: Vec<&str> = out
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("discord-lost:"))
        .collect();
    let wanted = format!("discord-lost: {want}");
    assert_eq!(
        lines,
        vec![wanted.as_str()],
        "WHAT: the status's Discord lost lines are {lines:?}, not one line reading \
         `discord-lost: {want}`. \
         WHY: an operator cannot see a lost Discord connection from the command line \
         unless the status says so, in one answer, in every state — as `slack-lost` \
         already does (card t-1227). \
         HOW: print one `discord-lost: yes|no` after the Discord lines; it printed {out:?}"
    );
}

#[then(regex = r"^the command succeeds and reports that it posted to (#[\w-]+)$")]
async fn then_cli_test_posted(world: &mut FoundryWorld, channel: String) {
    let (code, out, err) = cli_result(world);
    assert_eq!(
        code, 0,
        "WHAT: the command answered {code}. \
         WHY: `foundry integrations discord test --channel` posts one test message \
         (owner decision, EXAMINE E24). \
         HOW: accept --channel; it printed {out:?} / {err:?}"
    );
    assert!(
        out.contains(&format!("posted: {channel}")) && out.contains("status: OK"),
        "WHAT: the command does not print `posted: {channel}`. \
         WHY: the operator must read where the test message went. \
         HOW: print the channel's name; it printed {out:?}"
    );
}

#[then(regex = r"^no Discord channel holds a message$")]
async fn then_no_message_anywhere(world: &mut FoundryWorld) {
    let api = api(world);
    let accepted = api.accepted_anywhere();
    let held: Vec<String> = accepted
        .iter()
        .map(|m| {
            let channel = api
                .channel_name(&m.channel)
                .unwrap_or_else(|| m.channel.clone());
            format!("{channel}: {}", m.content())
        })
        .collect();
    assert!(
        held.is_empty(),
        "WHAT: the Discord server accepted {} message(s): {held:?}. \
         WHY: a connection test checks the bot and posts nothing, in every outcome. \
         HOW: read who the bot is and whether it is still in the server; send nothing",
        held.len()
    );
}

#[then(regex = r"^the command succeeds and reports the route to (#[\w-]+)$")]
async fn then_cli_reports_route(world: &mut FoundryWorld, channel: String) {
    let destination = api(world).channel_id(&channel);
    let (code, out, err) = cli_result(world);
    assert_eq!(
        code, 0,
        "WHAT: the command answered {code}. \
         WHY: `foundry integrations route create --kind discord` saves a Discord route \
         (the brief's S4). \
         HOW: accept the kind; it printed {out:?} / {err:?}"
    );
    assert!(
        out.contains(&destination) || out.contains(&channel),
        "WHAT: the command does not report the route's destination. \
         WHY: the operator must see which route was created. \
         HOW: print it; it printed {out:?}"
    );
}

#[then(regex = r"^Identity Platform's integrations page lists the Discord route to (#[\w-]+)$")]
async fn then_page_lists_route(world: &mut FoundryWorld, channel: String) {
    let project = "Identity Platform".to_string();
    let row = route_row(world, &project, &channel).await;
    assert!(
        row.is_some(),
        "WHAT: {project}'s integrations page does not list the Discord route to {channel}. \
         WHY: a route the CLI created is the same route the page shows (one store, one view). \
         HOW: save it through the same use-case the page calls"
    );
}

// "Priya opens the instance integrations page" is the instance-integration-setup
// feature's step (one registry, one definition): it opens the same door and
// leaves the page in `world.eip.when_answer`, which the Then below reads.

#[then(regex = r"^the instance integrations page names Slack, Matrix and Discord$")]
async fn then_instance_page_names_discord(world: &mut FoundryWorld) {
    let page = world
        .eip
        .when_answer
        .clone()
        .expect("the When opened the instance integrations page");
    let seen = eip::text(&page);
    for kind in ["Slack", "Matrix", "Discord"] {
        assert!(
            seen.contains(kind),
            "WHAT: the instance integrations page does not name {kind}. \
             WHY: an instance admin sees every kind this Foundry offers (wayfinding, S4). \
             HOW: name it beside the others; {}",
            tm::describe(&page)
        );
    }
}

#[then(regex = r"^the operator's delivery counters show one Discord New issue delivered$")]
async fn then_counters_show_discord(world: &mut FoundryWorld) {
    let deadline = Instant::now() + eip::DELIVERY_BUDGET;
    let mut last: f64;
    loop {
        let scrape = eip::scrape(world).await;
        last = scrape
            .samples_for("foundry_integration_deliveries_total")
            .iter()
            .filter(|m| {
                m.labels.get("kind").map(String::as_str) == Some(KIND)
                    && m.labels.get("event").map(String::as_str) == Some("issue.created")
                    && m.labels.get("outcome").map(String::as_str) == Some("delivered")
            })
            .map(|m| m.value)
            .sum();
        if (last - 1.0).abs() < f64::EPSILON {
            return;
        }
        if Instant::now() >= deadline {
            break;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    panic!(
        "WHAT: the delivery counters show {last} Discord New issue delivered, not 1. \
         WHY: the metered kinds carry the same series with kind=\"discord\" (ADR-EIP-008 d1). \
         HOW: add Discord to METERED_KINDS and count the delivery"
    );
}

// =========================================================================== added by review

/// "the Foundry bot's role carries ADMINISTRATOR in that Discord server": the
/// bypass law (Quint F1, unit property P-D2) seen once at the public port.
#[given(regex = r"^the Foundry bot's role carries ADMINISTRATOR in that Discord server$")]
async fn given_administrator(world: &mut FoundryWorld) {
    api(world).make_administrator();
}

/// "the Foundry bot may not post in #X" / "may post in #X again" as FACTS of
/// the server (an overwrite an admin changed), so a re-check reads the change.
#[given(regex = r"^the Discord server denies the Foundry bot Send in (#[\w-]+)$")]
async fn given_denies_send(world: &mut FoundryWorld, channel: String) {
    api(world).deny_send(&channel, true);
}

#[given(regex = r"^the Discord server gives the Foundry bot Send in (#[\w-]+) back$")]
async fn given_restores_send(world: &mut FoundryWorld, channel: String) {
    api(world).deny_send(&channel, false);
}

/// Fail-closed before a When that moves the clock: the send must have reached
/// Discord and been refused once, or "1 minute passes" proves nothing
/// (the shape of `eip::given_rate_limited_comment`).
#[given(regex = r"^the Discord server has refused one send to (#[\w-]+)$")]
async fn given_refused_once(world: &mut FoundryWorld, channel: String) {
    let id = api(world).channel_id(&channel);
    let api = api(world);
    let deadline = Instant::now() + eip::DELIVERY_BUDGET;
    loop {
        if api.attempts(&id).iter().any(|m| !m.accepted) {
            return;
        }
        if Instant::now() >= deadline {
            panic!(
                "WHAT: Discord was never asked to post to {channel}, or never refused. \
                 WHY: the retry law is about an answer Foundry received; without the first \
                 refusal a clock move proves nothing. \
                 HOW: dispatch the delivery; the double was asked for {:?}",
                api.requests()
                    .iter()
                    .map(|r| format!("{} {}", r.method, r.path))
                    .collect::<Vec<_>>()
            );
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// After a Resume: Foundry read the channel again (DestinationCheck::clears),
/// instead of clearing the problem from stored state alone.
#[then(regex = r"^Foundry read the Discord channel (#[\w-]+) again$")]
async fn then_rechecked(world: &mut FoundryWorld, channel: String) {
    let id = api(world).channel_id(&channel);
    let before = world.discord.probes_before;
    let path = format!("/channels/{id}");
    let api = api(world);
    let deadline = Instant::now() + eip::STATUS_BUDGET;
    loop {
        let reads = api
            .requests()
            .iter()
            .filter(|r| r.method == "GET" && r.path == path)
            .count();
        if reads > before {
            return;
        }
        if Instant::now() >= deadline {
            panic!(
                "WHAT: Foundry read {channel} {reads} time(s), {before} of them before the \
                 Resume. \
                 WHY: Resume re-checks the destination; clearing the problem without asking \
                 Discord again would clear a problem that is still there (ADR-EIP-008 d6). \
                 HOW: run the destination check on resume"
            );
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// A comment longer than one Discord message, so the excerpt must be cut.
#[when(regex = r"^Lena comments (\d+) characters of detail on (AUTH-\d+)$")]
async fn when_long_comment(world: &mut FoundryWorld, size: usize, key: String) {
    eip::capture_before(world).await;
    let body = "Keycloak realm notes. ".repeat(size / 22 + 1);
    let body: String = body.chars().take(size).collect();
    world.discord.long_comment = Some(body.clone());
    eip::comment(world, "Lena", &key, &body).await;
}

/// The cut: within the limit, the headline whole, and less than what was
/// written (the excerpt lost its tail, not the headline).
#[then(
    regex = r"^that message is within 2000 characters with the headline whole and the detail cut$"
)]
async fn then_cut_to_fit(world: &mut FoundryWorld) {
    let message = last_message(world);
    let content = message.content();
    let written = world
        .discord
        .long_comment
        .clone()
        .expect("the When wrote a long comment");
    assert!(
        content.chars().count() <= CONTENT_LIMIT,
        "WHAT: the message is {} characters, over Discord's {CONTENT_LIMIT}. \
         WHY: Discord refuses a longer content outright, so the delivery would fail for \
         something a person typed (ADR-EIP-008 d5). \
         HOW: cut the excerpt to fit; it reads {content:?}",
        content.chars().count()
    );
    assert!(
        content.contains(&format!(
            "**{}**",
            defused("AUTH-7 Move Grafana sign-in to Keycloak")
        )),
        "WHAT: the message does not carry the whole AUTH-7 headline in bold. \
         WHY: what is cut is the excerpt, never the headline that says which issue it is. \
         HOW: cut the excerpt only; it reads {content:?}"
    );
    assert!(
        !shows(&content, &written),
        "WHAT: the message carries the whole comment. \
         WHY: a comment over the limit must have been cut; carrying it whole means the \
         limit was not applied. \
         HOW: cut the excerpt; it reads {} characters of the comment's {}",
        content.chars().count(),
        written.chars().count()
    );
}

/// The CLI refuses a token Discord does not accept, and says nothing about it.
#[when(
    regex = r"^the operator connects Discord from the command line with a token Discord does not accept$"
)]
async fn when_cli_connect_refused(world: &mut FoundryWorld) {
    eip::capture_before(world).await;
    let result = run_cli(
        world,
        &["integrations", "discord", "connect"],
        &[
            ("--workspace", tm::HOME),
            ("--server", dc::SERVER_ID),
            ("--as", "priya@canzan.dev"),
        ],
        Some(dc::REFUSED_TOKEN),
    )
    .await;
    world.discord.cli = Some(result);
}

#[then(regex = r"^the command fails and says the token was not accepted$")]
async fn then_cli_refused(world: &mut FoundryWorld) {
    let (code, out, err) = cli_result(world);
    assert_ne!(
        code, 0,
        "WHAT: the command answered 0 for a token Discord refused. \
         WHY: an operator script must be able to tell a refusal from a connection \
         (the command contract: a non-zero exit). \
         HOW: exit non-zero; it printed {out:?} / {err:?}"
    );
    let said = format!("{out}{err}");
    assert!(
        said.contains("Discord did not accept this token"),
        "WHAT: the command does not say the token was not accepted. \
         WHY: K-D1 is the same answer at every door (ADR-EIP-008 d2). \
         HOW: print K-D1's words; it printed {said:?}"
    );
    for sentinel in [dc::REFUSED_TOKEN, dc::BOT_TOKEN] {
        assert!(
            !said.contains(sentinel),
            "WHAT: the refusal printed the token. \
             WHY: no credential appears in anything Foundry writes, refusals included \
             (EIP-KPI-5). \
             HOW: never echo the token; it printed {said:?}"
        );
    }
}

/// The words every Discord door answers when the bot is not in the server it
/// was asked about: the connect command prints them, so the check prints them
/// too (ADR-EIP-008 d2's K-D3).
const NOT_IN_SERVER_WORDS: &str = "The bot is not in that server. Add it with the link below";

#[then(regex = r"^the command fails and says the Foundry bot is not in the saved Discord server$")]
async fn then_cli_test_not_in_server(world: &mut FoundryWorld) {
    let (code, out, err) = cli_result(world);
    assert_eq!(
        code, 4,
        "WHAT: the command answered {code} for a saved server the bot is not in. \
         WHY: an operator script reads the exit code, and a check of a connection that \
         cannot post must fail as the connect command fails. \
         HOW: ask Discord for the saved server and exit 4 when it refuses; it printed \
         {out:?} / {err:?}"
    );
    let said = format!("{out}{err}");
    assert!(
        !said.contains("status: OK"),
        "WHAT: the command printed `status: OK` for a saved server the bot is not in. \
         WHY: an OK answer for a connection that cannot post hides the fault from the \
         operator, who then reads nothing wrong until a delivery is lost. \
         HOW: print the OK line only when the bot answered and is still in the saved \
         server; it printed {said:?}"
    );
    assert!(
        err.contains(NOT_IN_SERVER_WORDS),
        "WHAT: the command does not say the bot is not in that server; it printed {err:?}. \
         WHY: one cause has one answer at every Discord door, so the operator reads the \
         words the connect command and the workspace page read. \
         HOW: answer this refusal in the connect command's own words"
    );
}

#[then(regex = r"^the command prints the add-bot link for the saved Discord bot's application$")]
async fn then_cli_test_add_bot_link(world: &mut FoundryWorld) {
    let (_, out, err) = cli_result(world);
    let links = printed_add_bot_links(&err);
    assert!(
        !links.is_empty(),
        "WHAT: the command printed no add-bot link; it printed {out:?} / {err:?}. \
         WHY: the words send the operator to the link below, so the link must be there \
         to follow. \
         HOW: print the authorize link for the saved bot's application after the refusal"
    );
    let words = err.find(NOT_IN_SERVER_WORDS);
    let link = err.find(links[0].as_str());
    assert!(
        matches!((words, link), (Some(words), Some(link)) if words < link),
        "WHAT: the add-bot link does not follow the words that send the operator to it; \
         the command printed {err:?}. \
         WHY: the operator reads the cause first, then what repairs it. \
         HOW: print the refusal, then the add-bot line"
    );
    assert_add_bot_link(&links);
}

#[then(regex = r"^the command asked Discord about the saved server$")]
async fn then_cli_test_asked_server(world: &mut FoundryWorld) {
    let before = world.discord.calls_before;
    let asked: Vec<String> = api(world)
        .requests()
        .iter()
        .skip(before)
        .map(|r| format!("{} {}", r.method, r.path))
        .collect();
    let wanted = format!("GET /guilds/{}", dc::SERVER_ID);
    assert!(
        asked.contains(&wanted),
        "WHAT: the check never asked Discord `{wanted}`; it asked {asked:?}. \
         WHY: asking only who the bot is cannot tell a working connection from one whose \
         server the bot has left, so the answer would be OK either way. \
         HOW: ask Discord for the saved server on every check"
    );
}

/// The test door's words for a refused saved token: the page's sentence, which
/// names the saved token and its repair (ratified 2026-12-25), never the connect
/// form's "this token", which names a token the operator just typed.
const CLI_TEST_TOKEN_REFUSED: &str =
    "Discord did not accept the saved bot token. Replace the token to fix it. Nothing was posted.";

#[then(
    regex = r"^the command fails and says the saved bot token was not accepted and how to replace it$"
)]
async fn then_cli_test_token_refused(world: &mut FoundryWorld) {
    let (code, out, err) = cli_result(world);
    assert_ne!(
        code, 0,
        "WHAT: the command answered 0 for a saved token Discord refused. \
         WHY: an operator script must be able to tell a dead token from a working one. \
         HOW: exit non-zero; it printed {out:?} / {err:?}"
    );
    assert!(
        err.contains(CLI_TEST_TOKEN_REFUSED),
        "WHAT: the command does not name the saved token and its repair; it printed {err:?}. \
         WHY: the operator gave this command no token, so `this token` points at nothing, \
         and a cause without its repair leaves the operator to guess the fix; the Test \
         connection button already answers in these words. \
         HOW: print {CLI_TEST_TOKEN_REFUSED:?}"
    );
    assert!(
        !err.contains("Discord did not accept this token"),
        "WHAT: the command printed the connect form's words for a token it was not given. \
         HOW: answer in the test's own words; it printed {err:?}"
    );
}

#[then(regex = r"^the command says that nothing was posted$")]
async fn then_cli_test_nothing_posted(world: &mut FoundryWorld) {
    let (_, out, err) = cli_result(world);
    let said = format!("{out}{err}");
    assert!(
        err.contains("Nothing was posted."),
        "WHAT: the failed check does not say that nothing was posted; it printed {said:?}. \
         WHY: every other answer of the test says what it posted, so a refusal that says \
         nothing leaves the operator to ask whether a channel got a message. \
         HOW: end the refusal with `Nothing was posted.`"
    );
    assert!(
        !said.contains("Nothing was saved."),
        "WHAT: the check says nothing was saved; it printed {said:?}. \
         WHY: a test saves nothing on any answer, so the words describe a save that never \
         could have happened. \
         HOW: say `Nothing was posted.`, as the Test connection button does"
    );
}

#[when(regex = r"^the operator asks the command line for help with the Discord test$")]
async fn when_cli_test_help(world: &mut FoundryWorld) {
    let result = run_cli(
        world,
        &["integrations", "discord", "test", "--help"],
        &[],
        None,
    )
    .await;
    world.discord.cli = Some(result);
}

#[then(regex = r"^the command succeeds and shows how to test the Discord connection$")]
async fn then_cli_test_help(world: &mut FoundryWorld) {
    let (code, out, err) = cli_result(world);
    assert_eq!(
        code, 0,
        "WHAT: `foundry integrations discord test --help` answered {code}. \
         WHY: asking for help is no mistake, and a script reads non-zero as one. \
         HOW: print the usage and exit 0; it printed {out:?} / {err:?}"
    );
    assert!(
        out.contains("foundry integrations discord test --workspace"),
        "WHAT: the help does not show the Discord test command; it printed {out:?} / {err:?}. \
         HOW: print the usage on standard output"
    );
}

#[then(regex = r"^the command asks for nothing it does not need to show help$")]
async fn then_cli_help_asks_nothing(world: &mut FoundryWorld) {
    let (_, out, err) = cli_result(world);
    let said = format!("{out}{err}");
    assert!(
        !said.contains("is required"),
        "WHAT: the help answered that an option is required; it printed {said:?}. \
         WHY: an operator asks for help because they do not know the options yet. \
         HOW: show the help before checking the options"
    );
}

#[then(regex = r"^the command fails and says Foundry could not reach Discord$")]
async fn then_cli_test_unreachable(world: &mut FoundryWorld) {
    let (code, out, err) = cli_result(world);
    assert_ne!(
        code, 0,
        "WHAT: the command answered 0 for a saved server Discord said nothing usable about. \
         WHY: a check that cannot read the saved server knows nothing about the connection, \
         so it cannot answer the operator that all is well. \
         HOW: fail when the saved server cannot be read; it printed {out:?} / {err:?}"
    );
    let said = format!("{out}{err}");
    assert!(
        !said.contains("status: OK"),
        "WHAT: the command printed `status: OK` for a saved server it could not read. \
         WHY: an OK answer no answer from Discord supports hides the fault from the operator. \
         HOW: print the OK line only when the bot answered and is still in the saved server; \
         it printed {said:?}"
    );
    assert!(
        err.contains("Foundry could not reach Discord"),
        "WHAT: the command does not say Foundry could not reach Discord; it printed {err:?}. \
         WHY: the operator must read this cause as itself, so that a passing network is not \
         repaired as a missing bot or a dead token. \
         HOW: answer an unusable answer about the saved server in its own words"
    );
    assert!(
        !said.contains(dc::RAW_DISCORD_TEXT),
        "WHAT: the command printed Discord's own words. \
         WHY: an operator reads Foundry's sentence, never the vendor's raw text \
         (ADR-EIP-001 d1). \
         HOW: map the answer to a cause and print its words; it printed {said:?}"
    );
}

/// The cause the operator must NOT be sent to when something else is wrong: a
/// check that answers every Discord refusal with the missing-bot words sends an
/// operator whose token died, or whose Discord went quiet, after the wrong
/// repair.
#[then(regex = r"^the command says nothing about the bot being missing from the Discord server$")]
async fn then_cli_test_not_blamed_on_membership(world: &mut FoundryWorld) {
    let (_, out, err) = cli_result(world);
    let said = format!("{out}{err}");
    assert!(
        !said.contains(NOT_IN_SERVER_WORDS),
        "WHAT: the command blamed this cause on the bot being missing from the server; \
         it printed {said:?}. \
         WHY: one cause has one answer, and adding the bot again repairs nothing here. \
         HOW: answer each cause in its own words"
    );
    let links = printed_add_bot_links(&said);
    assert!(
        links.is_empty(),
        "WHAT: the command offered {} add-bot link(s) for this cause: {links:?}. \
         WHY: a link that invites the operator to install the bot again sends him after a \
         repair that changes nothing. \
         HOW: print the add-bot link with the missing-bot cause alone",
        links.len()
    );
}

/// Every add-bot link the command printed: the command writes the bare URL in a
/// line of its own words, so the link is read from the text a person sees and
/// not from a page's markup.
fn printed_add_bot_links(said: &str) -> Vec<String> {
    said.split_whitespace()
        .filter(|word| word.contains("discord.com/oauth2/authorize"))
        .map(|word| word.trim_end_matches(['.', ',']).to_string())
        .collect()
}

// ====================================================== S1: the Test connection door

/// The admin's Test connection door
/// (`docs/feature/discord-test-connection/architecture.md`, D1).
const TEST: &str = "/workspace/integrations/discord/test";

/// "Priya chooses Test connection in the Discord section": the page's own
/// control, submitted as a browser would with the page's `_csrf` token. When
/// the control is not there yet, the declared door is posted anyway, so the
/// scenario fails on the notice a person reads and not on a missing form.
#[when(regex = r"^Priya chooses Test connection in the Discord section$")]
async fn when_test_connection(world: &mut FoundryWorld) {
    eip::capture_before(world).await;
    world.discord.calls_before = api(world).requests().len();
    let page = eip::get(world, "Priya", eip::WORKSPACE_INTEGRATIONS).await;
    let action = discord_controls(&page.body)
        .into_iter()
        .find(|(label, _)| label == "Test connection")
        .map(|(_, target)| target)
        .filter(|target| !target.is_empty())
        .unwrap_or_else(|| TEST.to_string());
    let answer = eip::post(world, "Priya", &action, &[], true).await;
    let answer = eip::follow(world, "Priya", answer).await;
    world.eip.when_answer = Some(answer);
}

/// A member who may not test the connection, at the same door Priya uses.
#[when(regex = r"^(Lena|Marco) submits a Discord connection test for Canzan Labs$")]
async fn when_other_tests(world: &mut FoundryWorld, who: String) {
    eip::capture_before(world).await;
    let answer = eip::post(world, &who, TEST, &[], true).await;
    let answer = eip::follow(world, &who, answer).await;
    world.eip.when_answer = Some(answer);
}

#[then(regex = r"^the Discord section offers Priya no Test connection control$")]
async fn then_test_not_offered(world: &mut FoundryWorld) {
    let page = eip::get(world, "Priya", eip::WORKSPACE_INTEGRATIONS).await;
    let controls = discord_controls(&page.body);
    let labels: Vec<String> = controls.iter().map(|(label, _)| label.clone()).collect();
    let offered = controls
        .iter()
        .any(|(label, target)| label == "Test connection" || target == TEST);
    assert!(
        !offered,
        "WHAT: the Discord section offers a Test connection control with no Discord connected; \
         it offers {labels:?}. \
         WHY: there is no saved bot to check, so the control shows only while Discord is \
         connected (the user's ratified rule). \
         HOW: render the control inside the connected arm of the section only"
    );
}

#[then(
    regex = r"^Priya is offered Test connection beside Disconnect Discord in the Discord section$"
)]
async fn then_test_offered(world: &mut FoundryWorld) {
    let page = eip::get(world, "Priya", eip::WORKSPACE_INTEGRATIONS).await;
    let controls = discord_controls(&page.body);
    let labels: Vec<String> = controls.iter().map(|(label, _)| label.clone()).collect();
    let test = controls
        .iter()
        .position(|(label, target)| label == "Test connection" && target == TEST);
    let Some(test) = test else {
        panic!(
            "WHAT: the Discord section offers Priya no Test connection control posting to {TEST}. \
             WHY: a connected Discord lets an admin check the saved bot from the same place she \
             would disconnect it (the user's ratified placement). \
             HOW: put the Test connection form in the connected arm of the Discord section; the \
             section offers {labels:?}"
        );
    };
    let disconnect = controls
        .iter()
        .position(|(label, _)| label == "Disconnect Discord")
        .unwrap_or_else(|| {
            panic!(
                "WHAT: the Discord section offers no Disconnect Discord control. \
                 WHY: Test connection sits beside it, so the scenario cannot read the placement \
                 without it. \
                 HOW: keep the disconnect control in the connected arm; the section offers \
                 {labels:?}"
            )
        });
    assert!(
        test.abs_diff(disconnect) == 1,
        "WHAT: Test connection is not beside Disconnect Discord; the Discord section offers \
         {labels:?}. \
         WHY: the admin starts the check from the same place she would disconnect (the ratified \
         placement). \
         HOW: put the Test connection control next to Disconnect Discord, with nothing between them"
    );
}

#[then(
    regex = r"^the bot and the server in that notice are the ones Discord answered for the saved token and Foundry stored at connect$"
)]
async fn then_notice_names_are_read(world: &mut FoundryWorld) {
    let seen = eip::text(&when_answer(world));
    for (what, name) in [
        (
            "the bot name Discord answers for the saved token",
            dc::BOT_NAME,
        ),
        ("the server name Foundry stored at connect", dc::SERVER_NAME),
    ] {
        assert!(
            seen.contains(name),
            "WHAT: the notice does not carry {what} ({name:?}). \
             WHY: the admin reads which bot answered and which server it is in, not a placeholder. \
             HOW: fill the words from the answer to who the bot is and from the stored server \
             name; the page reads {seen:?}"
        );
    }
    for id in [dc::SERVER_ID, dc::APP_ID, dc::BOT_USER_ID] {
        assert!(
            !seen.contains(id),
            "WHAT: the notice carries the identifier {id:?}. \
             WHY: a person reads names, never Discord's ids. \
             HOW: show the bot's name and the server's name; the page reads {seen:?}"
        );
    }
    let before = world.discord.calls_before;
    let asked: Vec<String> = api(world)
        .requests()
        .iter()
        .skip(before)
        .map(|r| format!("{} {}", r.method, r.path))
        .collect();
    for call in ["GET /users/@me", &format!("GET /guilds/{}", dc::SERVER_ID)] {
        assert!(
            asked.iter().any(|seen| seen == call),
            "WHAT: the test did not ask Discord `{call}`. \
             WHY: the words say the bot ANSWERED, so the check reads the bot and the server it is \
             in on this invocation, never the stored names alone. \
             HOW: ask who the bot is with the saved token, then ask for the stored server; the \
             test asked {asked:?}"
        );
    }
}

#[then(regex = r"^the Discord test answers Priya with the workspace integrations page$")]
async fn then_test_answers_with_page(world: &mut FoundryWorld) {
    let answer = when_answer(world);
    assert!(
        answer.status.is_success() && !discord_section_html(&answer.body).is_empty(),
        "WHAT: the test did not answer Priya with her workspace integrations page. \
         WHY: every outcome of the check answers on the page she chose it from, so she always \
         reads what happened. \
         HOW: answer the integrations page with the notice on every outcome; {}",
        tm::describe(&answer)
    );
}

#[then(regex = r"^no page Priya reads after the Discord test carries Discord's own words$")]
async fn then_test_no_raw_text(world: &mut FoundryWorld) {
    let answer = when_answer(world);
    let page = eip::get(world, "Priya", eip::WORKSPACE_INTEGRATIONS).await;
    for seen in [answer, page] {
        assert!(
            !seen.body.contains(dc::RAW_DISCORD_TEXT),
            "WHAT: {} carries Discord's own words. \
             WHY: a page shows Foundry's own sentence, never the vendor's raw text \
             (ADR-EIP-001 d1). \
             HOW: map the answer to an outcome and show its words; {}",
            seen.path,
            tm::describe(&seen)
        );
    }
}

// ========================================== S2: the words a failing check reads

/// Every sentence one Test connection can read, in the copy the user ratified
/// on 2026-12-25, with the bot the double answers for the saved token and the
/// server stored at connect filled in. The set is closed, so a scenario can
/// read one of these and hold the door to it: any other one on the page is the
/// door answering the wrong outcome.
fn test_sentences() -> Vec<String> {
    vec![
        format!(
            "Connection works. Foundry reached Discord and the bot answered as {} in {}. \
             Nothing was posted.",
            dc::BOT_NAME,
            dc::SERVER_NAME
        ),
        "Discord did not accept the saved bot token. Replace the token to fix it. \
         Nothing was posted."
            .to_string(),
        format!(
            "The bot is not in {}. Add it with the link below. Nothing was posted.",
            dc::SERVER_NAME
        ),
        "Foundry could not reach Discord. Nothing was posted.".to_string(),
        "Discord is not connected on this workspace. Nothing was posted.".to_string(),
        "This Foundry cannot open the saved Discord bot token, so the test did not run. \
         Nothing was posted."
            .to_string(),
    ]
}

/// The connect form's own words: a test saves nothing, so none of them belongs
/// on a page a test answers (ADR-EIP-008 d2's K-D1, K-D2, K-D3).
const CONNECT_WORDS: [&str; 5] = [
    "Nothing was saved.",
    "Discord did not accept this token",
    NOT_IN_SERVER_WORDS,
    "That token belongs to a person, not a bot.",
    "Discord was not connected. Nothing changed.",
];

/// The sentence Priya reads, and the proof that it is the only one of its kind
/// on the page: no other outcome's sentence, none of the connect form's words,
/// and no identifier of Discord's where a name belongs.
#[then(regex = r#"^Priya reads "([^"]+)" and no other sentence the Discord test can answer$"#)]
async fn then_reads_only_that_sentence(world: &mut FoundryWorld, wanted: String) {
    let every = test_sentences();
    assert!(
        every.contains(&wanted),
        "the scenario reads one of the ratified Test connection sentences, not {wanted:?}"
    );
    eip::then_reads(world, "Priya", &wanted);
    let seen = eip::text(&when_answer(world));
    for other in every.iter().filter(|sentence| **sentence != wanted) {
        assert!(
            !seen.contains(other.as_str()),
            "WHAT: the page reads {other:?} beside the sentence of this outcome. \
             WHY: one check has one outcome, and the admin must read which thing is wrong, \
             not two things at once. \
             HOW: answer with the words of the outcome the check reached and nothing else; \
             the page reads {seen:?}"
        );
    }
    for words in CONNECT_WORDS {
        assert!(
            !seen.contains(words),
            "WHAT: the page answers the test with the connect form's words {words:?}. \
             WHY: a test saves nothing, so it never says nothing was saved; it says nothing \
             was posted, in the words the user ratified for the test. \
             HOW: give the test door its own sentences; the page reads {seen:?}"
        );
    }
    for id in [dc::SERVER_ID, dc::APP_ID, dc::BOT_USER_ID] {
        assert!(
            !seen.contains(id),
            "WHAT: the page carries the identifier {id:?}. \
             WHY: a person reads the server's name, the one stored at connect, never Discord's \
             ids. \
             HOW: fill the sentence from the stored server name; the page reads {seen:?}"
        );
    }
}

/// The add-bot link belongs to one outcome only: the admin is offered it where
/// adding the bot again is the repair, and nowhere else.
#[then(regex = r"^Priya is offered (an|no) add-bot link under the Discord test notice$")]
async fn then_test_add_bot_link(world: &mut FoundryWorld, offer: String) {
    let answer = when_answer(world);
    let in_section = add_bot_links(&discord_section_html(&answer.body));
    let anywhere = add_bot_links(&answer.body);
    match offer.as_str() {
        "an" => {
            assert!(
                !in_section.is_empty(),
                "WHAT: the Discord section offers Priya no add-bot link. \
                 WHY: the sentence tells her to add the bot with the link below, so the link \
                 must be there to follow. \
                 HOW: carry the add-bot link for the saved bot's application with this \
                 outcome's words; {}",
                tm::describe(&answer)
            );
            assert_add_bot_link(&in_section);
        }
        _ => assert!(
            anywhere.is_empty(),
            "WHAT: the page offers {} add-bot link(s) under this outcome's sentence: \
             {anywhere:?}. \
             WHY: adding the bot repairs nothing here, and a link that invites the admin to \
             install the bot again sends her after the wrong repair. \
             HOW: carry the link with the bot-not-in-server outcome alone; {}",
            anywhere.len(),
            tm::describe(&answer)
        ),
    }
}

/// The answer the When read, as a page.
fn when_answer(world: &FoundryWorld) -> tm::Answer {
    world
        .eip
        .when_answer
        .clone()
        .expect("the When chose Test connection first")
}

/// The controls the Discord section offers Priya, in the order she reads them:
/// `(label, where it goes)` for every link and every form in the section.
fn discord_controls(body: &str) -> Vec<(String, String)> {
    let page = parse(body);
    let Some(section) = select_all(&page, "[data-integration=\"discord\"]")
        .into_iter()
        .next()
    else {
        return Vec::new();
    };
    let inner = parse(&section.html());
    select_all(&inner, "form, a[href]")
        .into_iter()
        .filter(|element| {
            element.value().name() == "form"
                || !element.ancestors().any(|node| {
                    node.value()
                        .as_element()
                        .is_some_and(|e| e.name() == "form")
                })
        })
        .map(|element| {
            if element.value().name() == "form" {
                let inner = parse(&element.html());
                let label = select_all(&inner, "button, input[type=\"submit\"]")
                    .into_iter()
                    .map(|b| {
                        let words = b.text().collect::<Vec<_>>().join(" ");
                        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
                        match words.is_empty() {
                            true => b.value().attr("value").unwrap_or_default().to_string(),
                            false => words,
                        }
                    })
                    .find(|words| !words.is_empty())
                    .unwrap_or_default();
                let action = element
                    .value()
                    .attr("action")
                    .unwrap_or_default()
                    .to_string();
                (label, action)
            } else {
                let label = element.text().collect::<Vec<_>>().join(" ");
                let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
                let href = element.value().attr("href").unwrap_or_default().to_string();
                (label, href)
            }
        })
        .collect()
}

// =========================================================================== the driver

fn list(words: &str) -> Vec<String> {
    words
        .replace(" and ", ", ")
        .split(", ")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// The scenario's Discord double.
fn api(world: &FoundryWorld) -> Arc<DiscordApi> {
    world
        .discord
        .api
        .clone()
        .expect("the Background made the Discord server reachable")
}

/// "the Discord server … is reachable with the bot's token": the double, and
/// the two public settings that point Foundry at it (ADR-EIP-008 d7; the
/// outbound policy admits the double's own private address and nothing else).
async fn given_discord_server(world: &mut FoundryWorld) {
    let api = DiscordApi::spawn().await;
    world
        .eip
        .spec
        .extra_env
        .push(("FOUNDRY_DISCORD_API_BASE_URL", api.base_url()));
    world
        .eip
        .spec
        .extra_env
        .push(("FOUNDRY_OUTBOUND_ALLOW", api.allow_entry()));
    world.discord.api = Some(api);
    eip::rewire(world).await;
}

/// The token a scenario names.
fn token_value(words: &str) -> String {
    match words.trim() {
        "the bot's token" => dc::BOT_TOKEN.to_string(),
        "a new bot token" => dc::REPLACEMENT_TOKEN.to_string(),
        "a token Discord does not accept" => dc::REFUSED_TOKEN.to_string(),
        "a token that belongs to a person" => dc::USER_TOKEN.to_string(),
        other => panic!("the scenarios name the bot's token, a new bot token, a token Discord does not accept or a token that belongs to a person, not {other:?}"),
    }
}

/// `POST /workspace/integrations/discord`, followed as a browser would.
async fn connect(world: &mut FoundryWorld, who: &str, server: &str, token: &str) -> tm::Answer {
    let fields = vec![
        ("server_id".to_string(), server.to_string()),
        ("bot_token".to_string(), token.to_string()),
    ];
    let answer = eip::post(world, who, CONNECT, &fields, true).await;
    eip::follow(world, who, answer).await
}

async fn given_discord_connected(world: &mut FoundryWorld) {
    let answer = connect(world, "Priya", dc::SERVER_ID, dc::BOT_TOKEN).await;
    eip::went_through(&answer, "Priya's Connect Discord");
    let seen = eip::text(&answer);
    assert!(
        seen.contains(dc::SERVER_NAME),
        "WHAT: Priya does not read the Discord connection after connecting. \
         WHY: a connected workspace reads which server its bot joined (ADR-EIP-008 d2). \
         HOW: save the connection with the server's name as its label; the page reads {seen:?}"
    );
}

/// The Discord section of the workspace integrations page, as text.
fn discord_section(body: &str) -> String {
    let html = discord_section_html(body);
    if html.is_empty() {
        return String::new();
    }
    tm::page_text(&html)
}

fn discord_section_html(body: &str) -> String {
    let doc = parse(body);
    select_all(
        &doc,
        "[data-integration=\"discord\"], [data-connection=\"discord\"]",
    )
    .into_iter()
    .map(|e| e.html())
    .collect::<Vec<_>>()
    .join("\n")
}

/// One query parameter of a URL, undecoded (the add-bot link's own words).
fn query_of(url: &str, name: &str) -> Option<String> {
    url.split_once('?')?
        .1
        .split('&')
        .find_map(|pair| pair.split_once('=').filter(|(k, _)| *k == name))
        .map(|(_, v)| v.to_string())
}

/// How many Discord connections this Foundry holds for the workspace (the
/// operator's view of "nothing was saved").
async fn stored_connections(world: &FoundryWorld) -> i64 {
    let (count,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM integration_connections WHERE kind = 'discord'")
            .fetch_one(&tm::pool(world))
            .await
            .expect("the stored Discord connections (operator view)");
    count
}

fn hrefs(body: &str) -> Vec<String> {
    let doc = parse(body);
    select_all(&doc, "a[href]")
        .into_iter()
        .filter_map(|e| e.value().attr("href").map(str::to_string))
        .collect()
}

/// The route form's fields for a Discord route to `channel`.
fn route_fields(world: &FoundryWorld, channel: &str, events: &[&str]) -> Vec<(String, String)> {
    let mut fields = vec![
        ("kind".to_string(), KIND.to_string()),
        ("destination".to_string(), api(world).channel_id(channel)),
        ("content_level".to_string(), "summary".to_string()),
    ];
    for event in events {
        fields.push(("events".to_string(), (*event).to_string()));
    }
    fields
}

async fn save_route(
    world: &mut FoundryWorld,
    who: &str,
    project: &str,
    channel: &str,
    events: &[&str],
) -> tm::Answer {
    let path = format!("{}/routes", eip::integrations_path(world, project));
    let fields = route_fields(world, channel, events);
    let answer = eip::post(world, who, &path, &fields, true).await;
    eip::follow(world, who, answer).await
}

/// The project and channel of the scenario's Discord route.
fn route_of(world: &FoundryWorld, channel: &str) -> (String, String) {
    match world.discord.route.clone() {
        Some((project, saved)) if saved == channel => (project, saved),
        Some((project, _)) => (project, channel.to_string()),
        None => panic!("a Given saved a Discord route before the scenario acted on it"),
    }
}

/// The route row's text on the project's integrations page (Priya's view).
async fn route_row(world: &mut FoundryWorld, project: &str, channel: &str) -> Option<String> {
    let id = api(world).channel_id(channel);
    let page = eip::get(world, "Priya", &eip::integrations_path(world, project)).await;
    let doc = parse(&page.body);
    select_all(&doc, "[data-route-destination]")
        .into_iter()
        .find(|e| {
            let attr = e.value().attr("data-route-destination").unwrap_or_default();
            attr == id || attr == channel || attr == channel.trim_start_matches('#')
        })
        .map(|e| {
            e.text()
                .collect::<Vec<_>>()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
}

async fn route_id(world: &mut FoundryWorld, project: &str, channel: &str) -> Option<String> {
    let id = api(world).channel_id(channel);
    let page = eip::get(world, "Priya", &eip::integrations_path(world, project)).await;
    let doc = parse(&page.body);
    select_all(&doc, "[data-route-destination]")
        .into_iter()
        .find(|e| {
            let attr = e.value().attr("data-route-destination").unwrap_or_default();
            attr == id || attr == channel || attr == channel.trim_start_matches('#')
        })
        .and_then(|e| e.value().attr("data-route-id").map(str::to_string))
}

async fn route_action(
    world: &mut FoundryWorld,
    who: &str,
    channel: &str,
    action: &str,
) -> tm::Answer {
    let (project, _) = route_of(world, channel);
    let id = route_id(world, &project, channel).await.unwrap_or_else(|| {
        panic!(
            "WHAT: {project}'s integrations page lists no Discord route to {channel} to {action}. \
             WHY: a lead acts on a route from its row (K-9). \
             HOW: list the saved route with its id"
        )
    });
    let path = format!(
        "{}/routes/{id}/{action}",
        eip::integrations_path(world, &project)
    );
    let answer = eip::post(world, who, &path, &[], true).await;
    eip::follow(world, who, answer).await
}

async fn history_entries(world: &mut FoundryWorld, project: &str, channel: &str) -> Vec<String> {
    let Some(id) = route_id(world, project, channel).await else {
        return Vec::new();
    };
    let path = format!(
        "{}/routes/{id}/history",
        eip::integrations_path(world, project)
    );
    let page = eip::get(world, "Lena", &path).await;
    eip::texts_of(&page.body, "[data-delivery]")
}

async fn wait_for_route_status(world: &mut FoundryWorld, channel: &str, status: &str) {
    let (project, _) = route_of(world, channel);
    let deadline = Instant::now() + eip::STATUS_BUDGET;
    let mut seen;
    loop {
        seen = route_row(world, &project, channel)
            .await
            .unwrap_or_else(|| "(no row)".to_string());
        if seen.contains(status) {
            return;
        }
        if Instant::now() >= deadline {
            break;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    panic!(
        "WHAT: the Discord route to {channel} does not read {status:?}. \
         WHY: K-9 tells the lead what the route is doing and what to fix. \
         HOW: derive the status from what is stored; the row reads {seen:?}"
    );
}

/// The message `channel` holds carrying `needle`, waited for.
async fn wait_for_message(world: &mut FoundryWorld, channel: &str, needle: &str) -> PostedMessage {
    let id = api(world).channel_id(channel);
    let api = api(world);
    let deadline = Instant::now() + eip::DELIVERY_BUDGET;
    loop {
        let held = api.held(&id);
        // Escaped as the encoder sends it (`AUTH\-12`), or as written.
        if let Some(found) = held.iter().find(|m| shows(&m.content(), needle)) {
            return found.clone();
        }
        if Instant::now() >= deadline {
            panic!(
                "WHAT: {channel} shows no Discord message carrying {needle:?}. \
                 WHY: a routed event reaches the channel once, through one POST \
                 (ADR-EIP-008 d5, the brief's constructive chain). \
                 HOW: deliver it; the channel holds {:?}, and the double was asked for {:?}",
                held.iter().map(PostedMessage::content).collect::<Vec<_>>(),
                api.requests()
                    .iter()
                    .map(|r| format!("{} {}", r.method, r.path))
                    .collect::<Vec<_>>()
            );
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

fn last_message(world: &FoundryWorld) -> PostedMessage {
    world
        .discord
        .message
        .clone()
        .expect("a Then read the Discord message first")
}

/// `allowed_mentions: {"parse": []}` and nothing else that could notify (d5).
fn assert_no_mentions(body: &Value) {
    let allowed = body.get("allowed_mentions").cloned().unwrap_or(Value::Null);
    let parse_empty = allowed
        .get("parse")
        .and_then(Value::as_array)
        .map(Vec::is_empty)
        .unwrap_or(false);
    let no_lists = ["users", "roles"].iter().all(|k| {
        allowed
            .get(k)
            .and_then(Value::as_array)
            .is_none_or(Vec::is_empty)
    });
    assert!(
        parse_empty && no_lists,
        "WHAT: the message does not suppress every mention. \
         WHY: allowed_mentions {{\"parse\": []}} is what makes a message unable to ping \
         (ADR-EIP-008 d5, P-D1). \
         HOW: send it on every message; the body carries {allowed}"
    );
}

/// The title as the encoder must send it: every markdown control escaped with
/// a backslash, every `@` joined apart with U+2060 (ADR-EIP-008 d5). An
/// independent re-statement of the rule, never a read of the encoder.
fn defused(title: &str) -> String {
    let mut out = String::new();
    for ch in title.chars() {
        if MARKDOWN_CONTROLS.contains(&ch) {
            out.push('\\');
        }
        out.push(ch);
        if ch == '@' {
            out.push(WORD_JOINER);
        }
    }
    out
}

/// Whether `content` shows `text`: as the encoder escapes it, or as written
/// (text with no markdown control is the same either way).
fn shows(content: &str, text: &str) -> bool {
    content.contains(&defused(text)) || content.contains(text)
}

/// Whether the route form's destination picker offers `channel`.
fn picker_holds(world: &FoundryWorld, channel: &str) -> bool {
    let id = api(world).channel_id(channel);
    picker_entries(world)
        .iter()
        .any(|(text, value)| value == &id || text.contains(channel))
}

/// `(option text, option value)` of the picker on the page the When opened.
fn picker_entries(world: &FoundryWorld) -> Vec<(String, String)> {
    let Some(page) = world.eip.when_answer.clone() else {
        return Vec::new();
    };
    let doc = parse(&page.body);
    select_all(&doc, "select[name=destination] option")
        .into_iter()
        .map(|e| {
            (
                e.text().collect::<Vec<_>>().join("").trim().to_string(),
                e.value().attr("value").unwrap_or_default().to_string(),
            )
        })
        .collect()
}

// --------------------------------------------------------------------- the CLI

fn cli_result(world: &FoundryWorld) -> (i32, String, String) {
    world
        .discord
        .cli
        .clone()
        .expect("the scenario ran a foundry command")
}

async fn cli_connect(world: &mut FoundryWorld) {
    let result = run_cli(
        world,
        &["integrations", "discord", "connect"],
        &[
            ("--workspace", tm::HOME),
            ("--server", dc::SERVER_ID),
            ("--as", "priya@canzan.dev"),
        ],
        Some(dc::BOT_TOKEN),
    )
    .await;
    world.discord.cli = Some(result);
}

/// Run the real `foundry` binary against this scenario's database with this
/// scenario's settings (the `foundry doctor rotate-secrets` pattern), with the
/// bot token on standard input, never in an argument.
async fn run_cli(
    world: &FoundryWorld,
    words: &[&str],
    options: &[(&str, &str)],
    stdin: Option<&str>,
) -> (i32, String, String) {
    let (url, _) = eip::database_url(world).await;
    let env = eip::instance_env(world);
    let mut args: Vec<String> = words.iter().map(|w| (*w).to_string()).collect();
    for (name, value) in options {
        args.push((*name).to_string());
        args.push((*value).to_string());
    }
    let stdin = stdin.map(str::to_string);
    tokio::task::spawn_blocking(move || {
        use std::io::Write as _;
        use std::process::{Command, Stdio};
        let mut command = Command::new(assert_cmd::cargo::cargo_bin("foundry"));
        command
            .env("DATABASE_URL", url)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (name, value) in env {
            command.env(name, value);
        }
        let mut child = command.spawn().expect("run the foundry binary");
        if let Some(text) = stdin {
            child
                .stdin
                .as_mut()
                .expect("the command's standard input")
                .write_all(format!("{text}\n").as_bytes())
                .expect("write the token to standard input");
        }
        let out = child.wait_with_output().expect("the command's output");
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    })
    .await
    .expect("join the foundry command")
}

/// A Gherkin table's rows (the Background's people table is `eip`'s).
#[allow(dead_code)]
fn table_rows(step: &Step) -> Vec<Vec<String>> {
    step.table
        .as_ref()
        .map(|t| t.rows.clone())
        .unwrap_or_default()
}
