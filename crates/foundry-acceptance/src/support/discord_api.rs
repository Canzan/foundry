//! discord-integration — the Discord REST double (ADR-EIP-008 d7 and the
//! brief's Test substrate: an in-process axum fake, because Discord ships no
//! self-hosted server).
//!
//! Extension Justification (quality-framework Mandate against Parallel
//! Implementations):
//!   WHY-NEW-FILE: crates/foundry-acceptance/src/support/discord_api.rs
//!   CLOSEST-EXISTING: support/slack_double.rs (an in-process vendor API double
//!     with a per-scenario fault script and a call ledger) and
//!     support/matrix_homeserver.rs (the Matrix contract, a pinned container).
//!   EXTENSION-COST: slack_double speaks Slack's Web API (`ok: false` codes, one
//!     flat method namespace, an OAuth approval screen); Discord speaks REST
//!     resources (`/users/@me`, `/guilds/{id}`, `/channels/{id}/messages`),
//!     numeric error codes, `nonce`/`enforce_nonce` idempotency and a float
//!     `retry_after`. Folding Discord into either would mix two vendors' failure
//!     tables in one module — the exact duplication ADR-EIP-001 forbids in
//!     production (`classify_*` per kind) and this file mirrors for the double.
//!   PARALLEL-RATIONALE: Discord is its own external system with its own fault
//!     script; it is reached only through `FOUNDRY_DISCORD_API_BASE_URL`
//!     (ADR-EIP-008 d7), a setting, never a code path.
//!
//! What it serves, under `/fake-discord/v10` (Foundry reaches it through
//! FOUNDRY_DISCORD_API_BASE_URL, so the path prefix is the double's own; it is not
//! `/api/...`, which check-arch's api-openapi-operations law keeps for foundry-api).
//! The calls it serves (the six calls v1 needs, ADR-EIP-008 d2, d3,
//! d5): `GET /users/@me`, `GET /guilds/{server}`,
//! `GET /guilds/{server}/members/{user}`, `GET /guilds/{server}/channels`,
//! `GET /channels/{id}` and `POST /channels/{id}/messages`.
//!
//! It serves FACTS, never verdicts: roles, overwrites and channel types are
//! data; whether the bot can post is `discord_can_post`'s answer in production
//! and the scenario's own expectation in the feature file. The double computes
//! no permission.
//!
//! Idempotency: a `POST …/messages` carrying a `nonce` with
//! `enforce_nonce: true` whose nonce was already accepted in that channel
//! returns the FIRST message again and appends nothing (ADR-EIP-008 d5; the
//! window Discord leaves unstated is residue R-D2, so the double never forgets
//! a nonce within a scenario).
//!
//! Every refusal body carries [`RAW_DISCORD_TEXT`] in its `message`: a sentinel
//! for the "no vendor raw text on any page" oracle (ADR-EIP-001 d1).
//!
//! How Foundry reaches it (DISTILL decision, 2026-12-22, with a question for
//! the design owner in the handoff): the outbound address policy refuses
//! loopback outright and admits a private address only when
//! `FOUNDRY_OUTBOUND_ALLOW` names it (`foundry_integrations::judge`), and the
//! `outbound_seam` admission is a `OnceLock` that already belongs to
//! `matrix.canzan.dev` in the `all` lane (and no TLS leaf exists for a second
//! test host: the test CA's key was discarded, tests/fixtures/tls/README.md).
//! So the double binds on this machine's own private address and the scenario
//! hands Foundry `FOUNDRY_DISCORD_API_BASE_URL` plus
//! `FOUNDRY_OUTBOUND_ALLOW=<that address>/32` — public settings only, exactly
//! the shape the brief gives the examine probe ("it is also how an operator
//! would use a proxy in front of Discord"), and the shape
//! `tests/eip_kpi4_bench.rs` already uses for its Matrix hole.

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// The bot token the admin pastes (a sentinel: finding it in a page, a header
/// or a log is a leak).
pub const BOT_TOKEN: &str = "discord-sentinel-bot-token-7f3a9c";
/// A token that belongs to a person, not a bot (`GET /users/@me` answers
/// `bot: false`) — ADR-EIP-008 d2, K-D2.
pub const USER_TOKEN: &str = "discord-sentinel-user-token-2b8e41";
/// A token Discord does not accept (401 / code 40001) — K-D1.
pub const REFUSED_TOKEN: &str = "discord-sentinel-refused-token-9d4c";
/// A fresh bot token, for the reconnect-after-revocation scenario.
pub const REPLACEMENT_TOKEN: &str = "discord-sentinel-new-bot-token-5a1b";

/// Discord's own words in a refusal: no page may show any of it.
pub const RAW_DISCORD_TEXT: &str = "discord-raw-leak-sentinel";

/// The server (guild) the workspace admin names.
pub const SERVER_ID: &str = "4100000000111222333";
pub const SERVER_NAME: &str = "Canzan Labs HQ";
/// The bot's own name, as `GET /users/@me` answers it for the bot's token:
/// the name a connection test reads back to the admin.
pub const BOT_NAME: &str = "Foundry";
/// The application id the add-bot link is built from (ADR-EIP-008 d2).
pub const APP_ID: &str = "4100000000444555666";
pub const BOT_USER_ID: &str = "4100000000999888777";
/// Somebody else owns the server, so the owner rule never answers for the bot.
pub const OWNER_ID: &str = "4100000000777666555";
/// The role the admin gave the Foundry bot.
pub const BOT_ROLE_ID: &str = "4100000000333222111";

/// Discord permission bits the check reads (ADR-EIP-008 d2: `permissions=3072`).
pub const VIEW_CHANNEL: u64 = 1 << 10;
pub const SEND_MESSAGES: u64 = 1 << 11;
/// The bypass bit: a role carrying it may post wherever, whatever every
/// overwrite denies (ADR-EIP-008 d3; Quint law F1, unit property P-D2).
pub const ADMINISTRATOR: u64 = 1 << 3;

/// Discord channel types v1 knows about (ADR-EIP-008 d3, OD-D2).
pub const TEXT: u8 = 0;
pub const VOICE: u8 = 2;
pub const ANNOUNCEMENT: u8 = 5;
pub const FORUM: u8 = 15;

/// The per-scenario Discord state (`FoundryWorld::discord`).
#[derive(Debug, Default)]
pub struct DiscordState {
    /// The scenario's double, once its Background made the server reachable.
    pub api: Option<Arc<DiscordApi>>,
    /// `(project, "#channel")` of the route a Given saved.
    pub route: Option<(String, String)>,
    /// `(project, "#channel")` of the route a lead is part-way through creating.
    pub draft: Option<(String, String)>,
    /// The message the last Then read, for the Thens that read it again.
    pub message: Option<PostedMessage>,
    /// The last `foundry` command's `(exit, stdout, stderr)`.
    pub cli: Option<(i32, String, String)>,
    /// How many times Foundry had read the route's channel before the When
    /// (so a Then can see it read it AGAIN).
    pub probes_before: usize,
    /// How many calls the double had been sent before the When (so a Then
    /// reads only the calls the When itself caused).
    pub calls_before: usize,
    /// The long comment a When wrote, for the cut-to-fit observation.
    pub long_comment: Option<String>,
}

/// One channel of the server, with the facts the catalogue reads.
#[derive(Debug, Clone)]
pub struct Channel {
    pub id: String,
    /// Without the `#` the scenarios write.
    pub name: String,
    pub kind: u8,
    /// `(id, type, allow, deny)` — type 0 is a role, type 1 a member, as
    /// Discord's `permission_overwrites` spell them.
    pub overwrites: Vec<(String, u8, u64, u64)>,
}

impl Channel {
    fn as_json(&self, guild: &str) -> Value {
        json!({
            "id": self.id,
            "type": self.kind,
            "name": self.name,
            "guild_id": guild,
            "permission_overwrites": self.overwrites.iter().map(|(id, kind, allow, deny)| json!({
                "id": id,
                "type": kind,
                "allow": allow.to_string(),
                "deny": deny.to_string(),
            })).collect::<Vec<_>>(),
        })
    }
}

/// How the double answers next (one standing mood, plus one-shot answers).
#[derive(Debug, Clone, PartialEq)]
pub enum Mood {
    Answers,
    /// 401 with code 40001 on every call: the token is not accepted (K-D1),
    /// and, once a connection is saved, revoked (`ConnectionRefused`).
    TokenRejected,
    /// `GET /users/@me` answers a person, not a bot (K-D2).
    NotABot,
    /// `GET /guilds/{server}` answers 404 / code 10004 (K-D3, and
    /// `DiscordBotRemoved` once a connection is saved).
    BotNotInServer,
    /// `GET /guilds/{server}` alone answers 500 with a body that is not JSON:
    /// who the bot is still answers, so nothing is known about the saved
    /// server and the cause is "could not be reached", never "not in it".
    ServerUnreadable,
    /// A send is refused 403 with code 50001 (Missing Access) or 50013
    /// (Missing Permissions) — `RouteRefused(BotMissingPermission)`.
    MissingPermission(u32),
    /// A send is refused 404 with code 10003 — `RouteRefused(ChannelNotFound)`.
    ChannelGone,
    /// A send is refused 404 with code 10004 — `ConnectionRefused(DiscordBotRemoved)`.
    BotRemoved,
    /// A send is refused 401 with code 50014 (Invalid Bot Token) —
    /// `ConnectionRefused`, the second way a token stops working.
    TokenInvalid,
    /// An answer the classifier's table does not name: 500 with a body that is
    /// not JSON at all. Nothing is known about the destination or the
    /// credential, so it is transient and retried (ADR-EIP-008 d6's default).
    Unexpected,
    /// 429 with a float `retry_after` in seconds.
    SlowDown(f64),
}

impl Mood {
    /// The words the feature files use for a scripted answer.
    pub fn parse(words: &str) -> Self {
        match words.trim() {
            "the token is not accepted" => Self::TokenRejected,
            "the bot is missing access" => Self::MissingPermission(50001),
            "the bot is missing permissions" => Self::MissingPermission(50013),
            "the channel is gone" => Self::ChannelGone,
            "the bot was removed from the server" => Self::BotRemoved,
            "the bot token is no longer valid" => Self::TokenInvalid,
            "something Foundry has no rule for" => Self::Unexpected,
            other => {
                if let Some(rest) = other.strip_prefix("a request to slow down for ") {
                    let secs: f64 = rest
                        .trim_end_matches(" seconds")
                        .parse()
                        .expect("the seconds of a slow-down");
                    return Self::SlowDown(secs);
                }
                panic!("the Discord double cannot answer {other:?}")
            }
        }
    }
}

/// One message the double accepted (or was asked to accept).
#[derive(Debug, Clone)]
pub struct PostedMessage {
    pub channel: String,
    pub body: Value,
    pub nonce: Option<String>,
    pub at: Instant,
    /// Whether the double accepted it (a refusal or a 429 is recorded too).
    pub accepted: bool,
}

impl PostedMessage {
    /// The message's `content` (the only field ADR-EIP-008 d5 fills).
    pub fn content(&self) -> String {
        self.body
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    }
}

/// One request the double received, with the token redacted.
#[derive(Debug, Clone)]
pub struct Recorded {
    pub method: String,
    pub path: String,
    pub body: Option<Value>,
    pub nonce: Option<String>,
    /// Always `Bot <redacted>` or `<none>`: the token itself is never kept.
    pub authorization: String,
}

#[derive(Debug, Default)]
struct Script {
    standing: Option<Mood>,
    one_shot: VecDeque<Mood>,
    /// Faults the double actually gave (the fail-closed check of a scenario
    /// that armed one).
    given: usize,
}

#[derive(Debug, Default)]
struct Ledger {
    requests: Vec<Recorded>,
    messages: Vec<PostedMessage>,
    /// `(channel, nonce)` → the index in `messages` of the first accepted one.
    nonces: HashMap<(String, String), usize>,
}

/// The Discord REST double: one per scenario, bound on this machine's own
/// private address (see the module docs).
pub struct DiscordApi {
    addr: SocketAddr,
    channels: Mutex<Vec<Channel>>,
    script: Mutex<Script>,
    ledger: Mutex<Ledger>,
    /// Whether the bot's role carries ADMINISTRATOR (a server fact, so it
    /// holds for every channel at once, as Discord's does).
    administrator: Mutex<bool>,
}

impl std::fmt::Debug for DiscordApi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiscordApi")
            .field("addr", &self.addr)
            .finish_non_exhaustive()
    }
}

/// This machine's private address. The outbound policy refuses loopback
/// outright, so the double must sit where `FOUNDRY_OUTBOUND_ALLOW` can admit
/// it (`tests/eip_kpi4_bench.rs` reaches the same conclusion for its Matrix
/// hole). A UDP `connect` only picks the route; nothing is sent.
pub fn lan_address() -> IpAddr {
    let socket = std::net::UdpSocket::bind(("0.0.0.0", 0)).expect("bind a UDP socket");
    socket
        .connect(("10.255.255.255", 9))
        .expect("this machine has a route to a private address (the double cannot sit on loopback: the outbound policy refuses it)");
    let ip = socket.local_addr().expect("the route's address").ip();
    assert!(
        !ip.is_loopback(),
        "WHAT: this machine's route to a private address is loopback ({ip}). \
         WHY: the outbound judge refuses 127.0.0.0/8 outright, whatever \
         FOUNDRY_OUTBOUND_ALLOW says, so Foundry could never reach a double bound \
         there and every Discord scenario would fail for the wrong reason. \
         HOW: run the lane where the machine has a private address (the Lima VM \
         has one; a container with only loopback does not)"
    );
    ip
}

impl DiscordApi {
    /// Bind and serve. The server holds the channels the scenarios name:
    ///
    /// | channel | type | facts |
    /// |---|---|---|
    /// | `#dev-log` | text (0) | nothing overwritten |
    /// | `#announcements` | announcement (5) | nothing overwritten |
    /// | `#releases` | text (0) | `@everyone` denies Send, the bot's role allows it |
    /// | `#locked` | text (0) | a member overwrite denies the bot Send |
    /// | `#hidden` | text (0) | `@everyone` denies View |
    /// | `#stand-up` | voice (2) | nothing overwritten |
    /// | `#ideas` | forum (15) | nothing overwritten |
    ///
    /// `#locked` and `#hidden` also carry the ADMINISTRATOR law: with
    /// [`DiscordApi::make_administrator`] the bot's role bypasses every one of
    /// their denials, and both become postable.
    pub async fn spawn() -> Arc<Self> {
        let listener = tokio::net::TcpListener::bind((lan_address(), 0))
            .await
            .expect("bind the Discord double on this machine's private address");
        let addr = listener.local_addr().expect("the Discord double's address");
        let plain = |id: &str, name: &str, kind: u8| Channel {
            id: id.into(),
            name: name.into(),
            kind,
            overwrites: Vec::new(),
        };
        let double = Arc::new(Self {
            addr,
            channels: Mutex::new(vec![
                plain("C0DEVLOG00000000001", "dev-log", TEXT),
                plain("C0ANNOUNCE000000002", "announcements", ANNOUNCEMENT),
                Channel {
                    overwrites: vec![
                        (SERVER_ID.into(), 0, 0, SEND_MESSAGES),
                        (BOT_ROLE_ID.into(), 0, SEND_MESSAGES, 0),
                    ],
                    ..plain("C0RELEASES000000003", "releases", TEXT)
                },
                Channel {
                    overwrites: vec![(BOT_USER_ID.into(), 1, 0, SEND_MESSAGES)],
                    ..plain("C0LOCKED00000000004", "locked", TEXT)
                },
                Channel {
                    overwrites: vec![(SERVER_ID.into(), 0, 0, VIEW_CHANNEL)],
                    ..plain("C0HIDDEN00000000005", "hidden", TEXT)
                },
                plain("C0STANDUP00000000006", "stand-up", VOICE),
                plain("C0IDEAS000000000007", "ideas", FORUM),
            ]),
            script: Mutex::new(Script::default()),
            ledger: Mutex::new(Ledger::default()),
            administrator: Mutex::new(false),
        });
        let app = Router::new()
            .route("/fake-discord/v10/users/@me", get(users_me))
            .route("/fake-discord/v10/guilds/{guild}", get(guild))
            .route(
                "/fake-discord/v10/guilds/{guild}/members/{user}",
                get(member),
            )
            .route("/fake-discord/v10/guilds/{guild}/channels", get(channels))
            .route("/fake-discord/v10/channels/{channel}", get(channel))
            .route(
                "/fake-discord/v10/channels/{channel}/messages",
                post(create_message),
            )
            .fallback(unknown)
            .with_state(double.clone());
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        double
    }

    /// `FOUNDRY_DISCORD_API_BASE_URL` for this scenario (ADR-EIP-008 d7).
    pub fn base_url(&self) -> String {
        format!("http://{}/fake-discord/v10", self.addr)
    }

    /// The `FOUNDRY_OUTBOUND_ALLOW` entry that admits exactly this double.
    pub fn allow_entry(&self) -> String {
        format!("{}/32", self.addr.ip())
    }

    pub fn address(&self) -> SocketAddr {
        self.addr
    }

    /// The id of the channel the scenarios call `#name` (or `name`).
    pub fn channel_id(&self, name: &str) -> String {
        let wanted = name.trim_start_matches('#');
        self.channels
            .lock()
            .expect("channels")
            .iter()
            .find(|c| c.name == wanted)
            .map(|c| c.id.clone())
            .unwrap_or_else(|| panic!("the Discord server has no channel {name:?}"))
    }

    /// `#name` of a channel id (for reading a page back in scenario words).
    pub fn channel_name(&self, id: &str) -> Option<String> {
        self.channels
            .lock()
            .expect("channels")
            .iter()
            .find(|c| c.id == id)
            .map(|c| format!("#{}", c.name))
    }

    /// Give or take away the Foundry bot's Send in `channel` as a FACT of the
    /// server (a member overwrite, what an admin changes in Discord), not as a
    /// scripted answer: the next permission read sees the change, which is
    /// what a Resume must re-check (ADR-EIP-008 d6, DestinationCheck).
    pub fn deny_send(&self, channel: &str, denied: bool) {
        let wanted = channel.trim_start_matches('#');
        let mut channels = self.channels.lock().expect("channels");
        let found = channels
            .iter_mut()
            .find(|c| c.name == wanted)
            .unwrap_or_else(|| panic!("the Discord server has no channel {channel:?}"));
        found
            .overwrites
            .retain(|(id, kind, _, _)| !(id == BOT_USER_ID && *kind == 1));
        if denied {
            found
                .overwrites
                .push((BOT_USER_ID.into(), 1, 0, SEND_MESSAGES));
        }
    }

    /// Give the bot's role ADMINISTRATOR: the bypass every overwrite loses to.
    pub fn make_administrator(&self) {
        *self.administrator.lock().expect("administrator") = true;
    }

    // ----------------------------------------------------------- the script

    /// Every call from now on gets this answer (`Answers` heals).
    pub fn set_standing(&self, mood: Mood) {
        let mut script = self.script.lock().expect("script");
        script.standing = if mood == Mood::Answers {
            None
        } else {
            Some(mood)
        };
    }

    /// The next send gets this answer, then the standing one.
    pub fn answer_next_with(&self, mood: Mood) {
        self.script.lock().expect("script").one_shot.push_back(mood);
    }

    /// How many scripted refusals the double actually gave (fail-closed: a
    /// scenario that armed one checks it was used).
    pub fn faults_given(&self) -> usize {
        self.script.lock().expect("script").given
    }

    // ----------------------------------------------------------- the ledger

    pub fn requests(&self) -> Vec<Recorded> {
        self.ledger.lock().expect("ledger").requests.clone()
    }

    /// Every send the double was ASKED to make for `channel` (refused ones
    /// and repeated nonces included).
    pub fn attempts(&self, channel: &str) -> Vec<PostedMessage> {
        self.ledger
            .lock()
            .expect("ledger")
            .messages
            .iter()
            .filter(|m| m.channel == channel)
            .cloned()
            .collect()
    }

    /// The messages `channel` HOLDS: accepted, and counted once per nonce.
    pub fn held(&self, channel: &str) -> Vec<PostedMessage> {
        let ledger = self.ledger.lock().expect("ledger");
        let mut kept: Vec<PostedMessage> = Vec::new();
        for (index, message) in ledger.messages.iter().enumerate() {
            if message.channel != channel || !message.accepted {
                continue;
            }
            let first = message
                .nonce
                .as_ref()
                .and_then(|n| ledger.nonces.get(&(channel.to_string(), n.clone())))
                .copied();
            if first.is_none_or(|f| f == index) {
                kept.push(message.clone());
            }
        }
        kept
    }

    /// Every message the double ACCEPTED, in any channel, counted once per
    /// nonce: the whole ledger behind "Discord has accepted no message".
    pub fn accepted_anywhere(&self) -> Vec<PostedMessage> {
        let ledger = self.ledger.lock().expect("ledger");
        let mut kept: Vec<PostedMessage> = Vec::new();
        for (index, message) in ledger.messages.iter().enumerate() {
            if !message.accepted {
                continue;
            }
            let first = message
                .nonce
                .as_ref()
                .and_then(|n| ledger.nonces.get(&(message.channel.clone(), n.clone())))
                .copied();
            if first.is_none_or(|f| f == index) {
                kept.push(message.clone());
            }
        }
        kept
    }

    /// Everything the double was ever sent, as one searchable string (the
    /// "no credential anywhere" and "nothing leaked" oracles).
    pub fn everything_sent(&self) -> String {
        self.ledger
            .lock()
            .expect("ledger")
            .messages
            .iter()
            .map(|m| m.body.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

// =========================================================================== handlers

fn token_of(headers: &HeaderMap) -> Option<String> {
    headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bot "))
        .map(str::to_string)
}

fn record(
    double: &DiscordApi,
    method: &str,
    path: &str,
    headers: &HeaderMap,
    body: Option<&Value>,
) {
    let nonce = body
        .and_then(|b| b.get("nonce"))
        .and_then(Value::as_str)
        .map(str::to_string);
    double
        .ledger
        .lock()
        .expect("ledger")
        .requests
        .push(Recorded {
            method: method.to_string(),
            path: path.to_string(),
            body: body.cloned(),
            nonce,
            authorization: match token_of(headers) {
                Some(_) => "Bot <redacted>".to_string(),
                None => "<none>".to_string(),
            },
        });
}

/// A refusal shaped as Discord's: a numeric `code`, and raw vendor text in
/// `message` (the sentinel no page may show).
fn refusal(status: StatusCode, code: u32) -> Response {
    (
        status,
        axum::Json(json!({
            "code": code,
            "message": format!("{RAW_DISCORD_TEXT}: Discord refused this call ({code})"),
        })),
    )
        .into_response()
}

/// An answer Foundry can make nothing of: a 500 whose body is not JSON at all,
/// carrying the same raw-text sentinel every refusal carries.
fn unusable() -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        [(axum::http::header::CONTENT_TYPE, "text/html")],
        format!("<html>{RAW_DISCORD_TEXT}: 500 Internal Server Error</html>"),
    )
        .into_response()
}

fn standing(double: &DiscordApi) -> Option<Mood> {
    double.script.lock().expect("script").standing.clone()
}

fn took_fault(double: &DiscordApi) {
    double.script.lock().expect("script").given += 1;
}

async fn users_me(State(double): State<Arc<DiscordApi>>, headers: HeaderMap) -> Response {
    record(&double, "GET", "/users/@me", &headers, None);
    let token = token_of(&headers).unwrap_or_default();
    if token == REFUSED_TOKEN || standing(&double) == Some(Mood::TokenRejected) {
        took_fault(&double);
        return refusal(StatusCode::UNAUTHORIZED, 40001);
    }
    // An answer the classifier has no rule for reaches this call too: a
    // connection test asks who the bot is before anything else.
    if standing(&double) == Some(Mood::Unexpected) {
        took_fault(&double);
        return unusable();
    }
    let is_bot = token != USER_TOKEN && standing(&double) != Some(Mood::NotABot);
    axum::Json(json!({
        "id": if is_bot { BOT_USER_ID } else { OWNER_ID },
        "username": if is_bot { BOT_NAME } else { "priya" },
        "bot": is_bot,
        "application_id": APP_ID,
    }))
    .into_response()
}

async fn guild(
    State(double): State<Arc<DiscordApi>>,
    Path(guild): Path<String>,
    headers: HeaderMap,
) -> Response {
    record(&double, "GET", &format!("/guilds/{guild}"), &headers, None);
    if standing(&double) == Some(Mood::TokenRejected) {
        took_fault(&double);
        return refusal(StatusCode::UNAUTHORIZED, 40001);
    }
    if standing(&double) == Some(Mood::ServerUnreadable) {
        took_fault(&double);
        return unusable();
    }
    if guild != SERVER_ID || standing(&double) == Some(Mood::BotNotInServer) {
        took_fault(&double);
        return refusal(StatusCode::NOT_FOUND, 10004);
    }
    let bot_role = if *double.administrator.lock().expect("administrator") {
        ADMINISTRATOR.to_string()
    } else {
        "0".to_string()
    };
    axum::Json(json!({
        "id": SERVER_ID,
        "name": SERVER_NAME,
        "owner_id": OWNER_ID,
        "roles": [
            { "id": SERVER_ID, "name": "@everyone", "permissions": (VIEW_CHANNEL | SEND_MESSAGES).to_string() },
            { "id": BOT_ROLE_ID, "name": "foundry-bot", "permissions": bot_role },
        ],
    }))
    .into_response()
}

async fn member(
    State(double): State<Arc<DiscordApi>>,
    Path((guild, user)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    record(
        &double,
        "GET",
        &format!("/guilds/{guild}/members/{user}"),
        &headers,
        None,
    );
    if standing(&double) == Some(Mood::BotNotInServer) {
        took_fault(&double);
        return refusal(StatusCode::NOT_FOUND, 10004);
    }
    axum::Json(json!({
        "user": { "id": user, "bot": true },
        "roles": [BOT_ROLE_ID],
    }))
    .into_response()
}

async fn channels(
    State(double): State<Arc<DiscordApi>>,
    Path(guild): Path<String>,
    headers: HeaderMap,
) -> Response {
    record(
        &double,
        "GET",
        &format!("/guilds/{guild}/channels"),
        &headers,
        None,
    );
    if standing(&double) == Some(Mood::BotNotInServer) {
        took_fault(&double);
        return refusal(StatusCode::NOT_FOUND, 10004);
    }
    let list: Vec<Value> = double
        .channels
        .lock()
        .expect("channels")
        .iter()
        .map(|c| c.as_json(&guild))
        .collect();
    axum::Json(list).into_response()
}

async fn channel(
    State(double): State<Arc<DiscordApi>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    record(&double, "GET", &format!("/channels/{id}"), &headers, None);
    if standing(&double) == Some(Mood::ChannelGone) {
        took_fault(&double);
        return refusal(StatusCode::NOT_FOUND, 10003);
    }
    if let Some(Mood::MissingPermission(code)) = standing(&double) {
        took_fault(&double);
        return refusal(StatusCode::FORBIDDEN, code);
    }
    let found = double
        .channels
        .lock()
        .expect("channels")
        .iter()
        .find(|c| c.id == id)
        .map(|c| c.as_json(SERVER_ID));
    match found {
        Some(value) => axum::Json(value).into_response(),
        None => refusal(StatusCode::NOT_FOUND, 10003),
    }
}

async fn create_message(
    State(double): State<Arc<DiscordApi>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    raw: axum::body::Bytes,
) -> Response {
    let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
    record(
        &double,
        "POST",
        &format!("/channels/{id}/messages"),
        &headers,
        Some(&body),
    );
    let nonce = body
        .get("nonce")
        .and_then(Value::as_str)
        .map(str::to_string);
    let enforce = body.get("enforce_nonce").and_then(Value::as_bool) == Some(true);
    let keep = |accepted: bool| {
        double
            .ledger
            .lock()
            .expect("ledger")
            .messages
            .push(PostedMessage {
                channel: id.clone(),
                body: body.clone(),
                nonce: nonce.clone(),
                at: Instant::now(),
                accepted,
            });
    };

    let one_shot = double.script.lock().expect("script").one_shot.pop_front();
    let mood = one_shot.or_else(|| standing(&double));
    if let Some(mood) = mood {
        let answer = match mood {
            Mood::Answers | Mood::NotABot | Mood::BotNotInServer | Mood::ServerUnreadable => None,
            Mood::TokenRejected => Some(refusal(StatusCode::UNAUTHORIZED, 40001)),
            Mood::TokenInvalid => Some(refusal(StatusCode::UNAUTHORIZED, 50014)),
            Mood::Unexpected => Some(unusable()),
            Mood::MissingPermission(code) => Some(refusal(StatusCode::FORBIDDEN, code)),
            Mood::ChannelGone => Some(refusal(StatusCode::NOT_FOUND, 10003)),
            Mood::BotRemoved => Some(refusal(StatusCode::NOT_FOUND, 10004)),
            Mood::SlowDown(seconds) => Some(
                (
                    StatusCode::TOO_MANY_REQUESTS,
                    axum::Json(json!({
                        "message": format!("{RAW_DISCORD_TEXT}: You are being rate limited."),
                        "retry_after": seconds,
                        "global": false,
                        "code": 0,
                    })),
                )
                    .into_response(),
            ),
        };
        if let Some(answer) = answer {
            took_fault(&double);
            keep(false);
            return answer;
        }
    }

    // The nonce rule: a repeated nonce returns the first message, and the
    // channel gains no second copy (ADR-EIP-008 d5).
    if let (Some(nonce), true) = (nonce.clone(), enforce) {
        let first = {
            let ledger = double.ledger.lock().expect("ledger");
            ledger
                .nonces
                .get(&(id.clone(), nonce.clone()))
                .and_then(|index| ledger.messages.get(*index).cloned())
        };
        if let Some(first) = first {
            keep(true);
            return axum::Json(sent(&id, &first.body)).into_response();
        }
        keep(true);
        let mut ledger = double.ledger.lock().expect("ledger");
        let index = ledger.messages.len() - 1;
        ledger.nonces.insert((id.clone(), nonce), index);
        return axum::Json(sent(&id, &body)).into_response();
    }
    keep(true);
    axum::Json(sent(&id, &body)).into_response()
}

/// The message resource Discord answers a create with.
fn sent(channel: &str, body: &Value) -> Value {
    json!({
        "id": format!("M0{:019}", body.to_string().len()),
        "channel_id": channel,
        "content": body.get("content").cloned().unwrap_or(Value::Null),
        "author": { "id": BOT_USER_ID, "bot": true },
        "flags": body.get("flags").cloned().unwrap_or(json!(0)),
    })
}

async fn unknown(
    State(double): State<Arc<DiscordApi>>,
    method: axum::http::Method,
    uri: axum::http::Uri,
    headers: HeaderMap,
) -> Response {
    record(&double, method.as_str(), uri.path(), &headers, None);
    refusal(StatusCode::NOT_FOUND, 0)
}
