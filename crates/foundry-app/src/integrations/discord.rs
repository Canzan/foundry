//! The Discord adapter (ADR-EIP-008): a thin client for Discord's REST API,
//! sent only through [`OutboundHttp`], so every address it reaches has passed
//! the outbound address policy (d7). No gateway connection is opened (d9).
//!
//! Extension Justification (quality-framework Mandate against Parallel
//! Implementations):
//!   WHY-NEW-FILE: crates/foundry-app/src/integrations/discord.rs
//!   CLOSEST-EXISTING: integrations/matrix.rs (a bot token on an HTTP API
//!     reached through the judging client).
//!   EXTENSION-COST: Matrix speaks the client-server API with a bearer token,
//!     room aliases and room state; Discord speaks REST resources with
//!     `Authorization: Bot …`, numeric error codes, guilds, role and overwrite
//!     permission bits and an install link. One adapter holding both would
//!     merge two vendors' failure tables, which ADR-EIP-001 forbids.
//!   PARALLEL-RATIONALE: one adapter set per channel kind is the plugin
//!     contract (DDR-1, ADR-EIP-001); both implement the same core ports.
//!
//! - [`DiscordBot::whoami`] checks the bot token (d2), [`DiscordBot::server`]
//!   checks the bot is in the server (d2) and [`authorize_url`] builds the
//!   add-bot link;
//! - the [`DestinationCatalog`] port reads the server's channels and decides
//!   each with the pure `discord_can_post` (d3), so the route form offers only
//!   the channels the bot can post in and Resume re-checks one;
//! - [`DeliveryChannel::deliver`] sends one `content` message with the
//!   delivery id as its `nonce` (d5), and `classify_discord` reads the
//!   answer; a catalogue read asks the same table through
//!   [`discord_read_reason`] (d6).
//!
//! The token stays inside the bot; no log line carries it.

use super::outbound::{OutboundError, OutboundHttp};
use async_trait::async_trait;
use foundry_integrations::{
    classify_discord, discord_can_post, discord_read_reason, ChannelKind, ChannelOutcome,
    DeliveryChannel, DeliveryKey, Destination, DestinationCatalog, DestinationCheck,
    DestinationEnrolment, DestinationRef, DiscordAnswer, DiscordChannelType, EncodedMessage,
    Overwrite, PermissionFacts, ReasonCode,
};
use secrecy::{ExposeSecret, SecretString};
use serde_json::{json, Value};
use std::time::Duration;

/// Discord's own install address: the one page an admin adds the bot from
/// (d2). It is Discord's, not this instance's, so it is not a setting.
const AUTHORIZE_URL: &str = "https://discord.com/oauth2/authorize";

/// `VIEW_CHANNEL | SEND_MESSAGES` — exactly the bits `discord_can_post` reads
/// (ADR-EIP-008 d2). The add-bot link asks for these and nothing else, so an
/// admin never grants Foundry more than it uses.
pub const REQUIRED_PERMISSIONS: u64 = (1 << 10) | (1 << 11);

/// Discord's answer: its status and its body (`None` when not JSON).
type Answer = (u16, Option<Value>);

/// Why a bot token and server were not saved (ADR-EIP-008 d2: K-D1 to K-D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectRefusal {
    /// K-D1: Discord answered and did not accept the token.
    TokenRefused,
    /// K-D2: the token belongs to a person, not a bot.
    NotABot,
    /// K-D3: the bot is not in that server.
    NotInServer,
    /// The outbound address policy refuses the configured API address.
    Address,
    /// No usable answer: unreachable, a redirect, or not Discord.
    Unreachable,
}

/// What Discord said of an accepted bot token (never the token).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotIdentity {
    /// The bot user's id (`GET /users/@me`).
    pub user_id: String,
    /// The bot's name as Discord answers it on this call (`username`): the
    /// name a Test connection reads back to the admin
    /// (discord-test-connection D3).
    pub username: String,
    /// The application the bot belongs to: the add-bot link is built from it.
    pub application_id: String,
}

/// What the server (guild) shows: the name Foundry stores as the connection's
/// label (d2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerFacts {
    pub id: String,
    pub name: String,
}

/// The add-bot link for the application `app_id`, asking for exactly View
/// Channel and Send Messages (ADR-EIP-008 d2).
pub fn authorize_url(app_id: &str) -> String {
    format!(
        "{AUTHORIZE_URL}?client_id={}&scope=bot&permissions={REQUIRED_PERMISSIONS}",
        urlencoding::encode(app_id)
    )
}

/// Why the configured `FOUNDRY_DISCORD_API_BASE_URL` cannot be used
/// (ADR-EIP-008 d8: the boot probe reads the setting's shape, not Discord).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseUrlFault {
    /// Not a URL at all.
    Malformed,
    /// A scheme Foundry does not speak. The setting is operator-set, so both
    /// `http` and `https` are admitted (d7).
    Scheme,
}

impl BaseUrlFault {
    /// WHAT failed, WHY and HOW to fix it, for the one log line the boot probe
    /// writes. It names no value of the setting but the setting itself.
    pub fn words(self) -> &'static str {
        match self {
            Self::Malformed => "FOUNDRY_DISCORD_API_BASE_URL is not a web address, so no Discord call can be built from it. Set it to an http(s) address such as https://discord.com/api/v10, or unset it for that default.",
            Self::Scheme => "FOUNDRY_DISCORD_API_BASE_URL names a scheme Foundry does not speak. Set it to an http or https address, or unset it for https://discord.com/api/v10.",
        }
    }
}

/// ADR-EIP-008 d8: the base URL's shape, read at boot. `None` when it is
/// usable. It asks Discord nothing: an unreachable address is a send-time
/// outcome, never a boot refusal. A parsed `http(s)` URL always carries a
/// host — `http://` alone does not parse — so the two faults below are the
/// whole refusal set.
pub fn base_url_fault(base_url: &str) -> Option<BaseUrlFault> {
    let Ok(url) = reqwest::Url::parse(base_url.trim()) else {
        return Some(BaseUrlFault::Malformed);
    };
    (!matches!(url.scheme(), "http" | "https")).then_some(BaseUrlFault::Scheme)
}

/// Why a Discord channel cannot take a route (ADR-EIP-008 d3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelRefusal {
    /// K-D4: not a text or announcement channel.
    WrongType,
    /// The permission rule says the bot cannot post there.
    CannotPost,
    /// Discord said nothing Foundry can use.
    NoAnswer(ReasonCode),
}

/// What the catalogue read about the bot before any channel: the permissions
/// its roles carry, whether it owns the server, and which roles it holds
/// (ADR-EIP-008 d3).
#[derive(Debug, Clone, PartialEq, Eq)]
struct BotStanding {
    guild_id: String,
    base: u64,
    is_owner: bool,
    role_ids: Vec<String>,
}

/// One connection's bot on Discord's REST API.
#[derive(Clone)]
pub struct DiscordBot {
    http: OutboundHttp,
    base_url: String,
    token: SecretString,
    /// The server (guild) the connection names; empty before one is saved,
    /// when only `whoami` and `server` are asked.
    server_id: String,
    /// The bot user the token belongs to, as the connection stored it.
    bot_user_id: String,
}

impl DiscordBot {
    pub fn new(http: OutboundHttp, base_url: &str, token: SecretString) -> Self {
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
            token,
            server_id: String::new(),
            bot_user_id: String::new(),
        }
    }

    /// The same bot, reading the catalogue of one saved connection: its
    /// server and the bot user that server knows it as.
    pub fn in_server(self, server_id: &str, bot_user_id: &str) -> Self {
        Self {
            server_id: server_id.trim().to_string(),
            bot_user_id: bot_user_id.trim().to_string(),
            ..self
        }
    }

    /// One REST call, with the bot token in `Authorization: Bot …`.
    async fn call(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Answer, OutboundError> {
        let (status, _, body) = self.call_with_wait(method, path, body).await?;
        Ok((status, body))
    }

    /// One call, with the answer's `Retry-After` header as well: the
    /// classifier's fallback when a 429's body names no wait (d6).
    async fn call_with_wait(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<(u16, Option<Duration>, Option<Value>), OutboundError> {
        let url = format!("{}{path}", self.base_url);
        let mut request = self.http.request(method, &url).header(
            reqwest::header::AUTHORIZATION,
            format!("Bot {}", self.token.expose_secret()),
        );
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = self.http.send(request).await?;
        let status = response.status().as_u16();
        let retry_after = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse::<f64>().ok())
            .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
            .map(Duration::from_secs_f64);
        let body = response.json::<Value>().await.ok();
        Ok((status, retry_after, body))
    }

    async fn get(&self, path: &str) -> Result<Answer, OutboundError> {
        self.call(reqwest::Method::GET, path, None).await
    }

    /// `GET /users/@me`: the bot's identity, when Discord accepts the token
    /// AND it belongs to a bot (ADR-EIP-008 d2: K-D1, K-D2).
    pub async fn whoami(&self) -> Result<BotIdentity, ConnectRefusal> {
        match self.get("/users/@me").await {
            Err(OutboundError::Refused) => Err(ConnectRefusal::Address),
            Err(_) => Err(ConnectRefusal::Unreachable),
            Ok((401 | 403, _)) => Err(ConnectRefusal::TokenRefused),
            Ok((200, Some(body))) => {
                if body["bot"].as_bool() != Some(true) {
                    return Err(ConnectRefusal::NotABot);
                }
                let user_id = body["id"]
                    .as_str()
                    .ok_or(ConnectRefusal::Unreachable)?
                    .to_string();
                // A bot user always carries a name; without it a Test
                // connection has no bot to name, so the answer is not usable
                // (discord-test-connection D3), as a missing application is.
                let username = body["username"]
                    .as_str()
                    .ok_or(ConnectRefusal::Unreachable)?
                    .to_string();
                // A bot user always carries its application; without it no
                // add-bot link can be built, so the answer is not usable.
                let application_id = body["application_id"]
                    .as_str()
                    .ok_or(ConnectRefusal::Unreachable)?
                    .to_string();
                Ok(BotIdentity {
                    user_id,
                    username,
                    application_id,
                })
            }
            Ok(_) => Err(ConnectRefusal::Unreachable),
        }
    }

    /// `GET /guilds/{server}`: the server's name, when the bot is in it
    /// (ADR-EIP-008 d2: 403 or 404 is K-D3).
    pub async fn server(&self, server_id: &str) -> Result<ServerFacts, ConnectRefusal> {
        let path = format!("/guilds/{}", urlencoding::encode(server_id.trim()));
        match self.get(&path).await {
            Err(OutboundError::Refused) => Err(ConnectRefusal::Address),
            Err(_) => Err(ConnectRefusal::Unreachable),
            Ok((401, _)) => Err(ConnectRefusal::TokenRefused),
            Ok((403 | 404, _)) => Err(ConnectRefusal::NotInServer),
            Ok((200, Some(body))) => Ok(ServerFacts {
                id: body["id"].as_str().unwrap_or(server_id.trim()).to_string(),
                name: body["name"]
                    .as_str()
                    .ok_or(ConnectRefusal::Unreachable)?
                    .to_string(),
            }),
            Ok(_) => Err(ConnectRefusal::Unreachable),
        }
    }
}

/// One permission bit set as Discord writes it: a decimal string.
fn bits(value: &Value) -> u64 {
    value
        .as_str()
        .and_then(|text| text.parse().ok())
        .or_else(|| value.as_u64())
        .unwrap_or(0)
}

impl DiscordBot {
    /// A read that must answer 200 with a JSON body, else why not: the reason
    /// comes from d6's one table in the pure core ([`discord_read_reason`]).
    async fn read(&self, path: &str) -> Result<Value, ReasonCode> {
        match self.get(path).await {
            Err(_) => Err(ReasonCode::DiscordNoAnswer),
            Ok((200, Some(body))) => Ok(body),
            Ok((status, body)) => Err(discord_read_reason(Some(DiscordAnswer {
                status,
                retry_after: None,
                body: body.as_ref(),
            }))),
        }
    }

    /// What the bot's roles and the server's owner say (ADR-EIP-008 d3:
    /// `GET /guilds/{server}` and `GET /guilds/{server}/members/{bot}`).
    async fn standing(&self) -> Result<BotStanding, ReasonCode> {
        let server = urlencoding::encode(&self.server_id).into_owned();
        let bot = urlencoding::encode(&self.bot_user_id).into_owned();
        let guild = self.read(&format!("/guilds/{server}")).await?;
        let member = self
            .read(&format!("/guilds/{server}/members/{bot}"))
            .await?;
        let role_ids: Vec<String> = member["roles"]
            .as_array()
            .map(|roles| {
                roles
                    .iter()
                    .filter_map(|r| r.as_str())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let guild_id = guild["id"]
            .as_str()
            .unwrap_or(self.server_id.as_str())
            .to_string();
        // The base: the `@everyone` role (its id is the server's) and every
        // role the bot holds.
        let mut base = 0;
        for role in guild["roles"].as_array().into_iter().flatten() {
            let id = role["id"].as_str().unwrap_or_default();
            if id == guild_id || role_ids.iter().any(|held| held == id) {
                base |= bits(&role["permissions"]);
            }
        }
        Ok(BotStanding {
            is_owner: guild["owner_id"].as_str() == Some(self.bot_user_id.as_str()),
            guild_id,
            base,
            role_ids,
        })
    }

    /// The facts `discord_can_post` reads for one channel: the three
    /// overwrite layers, in Discord's order (the Quint model's mapping).
    fn facts(&self, standing: &BotStanding, channel: &Value) -> PermissionFacts {
        let mut everyone = Overwrite::default();
        let mut roles = Overwrite::default();
        let mut member = Overwrite::default();
        for overwrite in channel["permission_overwrites"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let id = overwrite["id"].as_str().unwrap_or_default();
            let (allow, deny) = (bits(&overwrite["allow"]), bits(&overwrite["deny"]));
            let kind = overwrite["type"].as_u64().unwrap_or(0);
            let layer = match (kind, id) {
                (1, id) if id == self.bot_user_id => &mut member,
                (1, _) => continue,
                (_, id) if id == standing.guild_id => &mut everyone,
                (_, id) if standing.role_ids.iter().any(|held| held == id) => &mut roles,
                _ => continue,
            };
            layer.allow |= allow;
            layer.deny |= deny;
        }
        PermissionFacts {
            base: standing.base,
            is_owner: standing.is_owner,
            everyone_overwrite: everyone,
            roles_overwrite: roles,
            member_overwrite: member,
        }
    }

    /// One channel as a destination, when Foundry posts to its type and the
    /// bot can post in it; else why not (ADR-EIP-008 d3: K-D4 for the type).
    fn judged(
        &self,
        standing: &BotStanding,
        channel: &Value,
    ) -> Result<Destination, ChannelRefusal> {
        let channel_type = channel["type"].as_u64().unwrap_or(u64::MAX);
        if DiscordChannelType::of(channel_type).is_none() {
            return Err(ChannelRefusal::WrongType);
        }
        if !discord_can_post(&self.facts(standing, channel)) {
            return Err(ChannelRefusal::CannotPost);
        }
        Ok(Destination {
            reference: DestinationRef(channel["id"].as_str().unwrap_or_default().to_string()),
            label: format!("#{}", channel["name"].as_str().unwrap_or_default()),
            shared_with_another_organisation: false,
        })
    }

    /// The channel `reference` as a route may use it, or why it may not: the
    /// check the route form's Save and Send test make (ADR-EIP-008 d3).
    pub async fn postable_channel(&self, reference: &str) -> Result<Destination, ChannelRefusal> {
        let standing = self.standing().await.map_err(ChannelRefusal::NoAnswer)?;
        let path = format!("/channels/{}", urlencoding::encode(reference.trim()));
        let channel = self.read(&path).await.map_err(ChannelRefusal::NoAnswer)?;
        self.judged(&standing, &channel)
    }

    /// Send `message` to the channel `channel_id` with `nonce`, and read what
    /// Discord said (ADR-EIP-008 d5, d6).
    async fn post(
        &self,
        channel_id: &str,
        message: &EncodedMessage,
        nonce: &str,
    ) -> ChannelOutcome {
        let mut body = message.0.clone();
        if let Some(fields) = body.as_object_mut() {
            fields.insert("nonce".to_string(), json!(nonce));
            fields.insert("enforce_nonce".to_string(), json!(true));
        }
        let path = format!(
            "/channels/{}/messages",
            urlencoding::encode(channel_id.trim())
        );
        let sent = self
            .call_with_wait(reqwest::Method::POST, &path, Some(&body))
            .await
            .ok();
        classify_discord(
            sent.as_ref()
                .map(|(status, retry_after, body)| DiscordAnswer {
                    status: *status,
                    retry_after: *retry_after,
                    body: body.as_ref(),
                }),
        )
    }

    /// K-7's test message: a fresh nonce, recorded in no row, so a second
    /// test is a second message (ADR-EIP-008 d5).
    pub async fn send_test(
        &self,
        destination: &DestinationRef,
        message: &EncodedMessage,
    ) -> ChannelOutcome {
        let nonce = format!("{:016x}", uuid::Uuid::new_v4().as_u128() as u64);
        self.post(&destination.0, message, &nonce).await
    }
}

/// Write-only: one `POST /channels/{id}/messages`, the delivery id as its
/// `nonce`, so a retry inside Discord's window is one message (d5, R-D2).
#[async_trait]
impl DeliveryChannel for DiscordBot {
    fn kind(&self) -> ChannelKind {
        ChannelKind::Discord
    }

    async fn deliver(
        &self,
        destination: &DestinationRef,
        message: &EncodedMessage,
        key: DeliveryKey,
    ) -> ChannelOutcome {
        self.post(&destination.0, message, &key.0.to_string()).await
    }

    async fn probe(&self) -> ChannelOutcome {
        match self.whoami().await {
            Ok(_) => ChannelOutcome::Delivered,
            Err(ConnectRefusal::TokenRefused | ConnectRefusal::NotABot) => {
                ChannelOutcome::ConnectionRefused {
                    reason: ReasonCode::TokenRevoked,
                }
            }
            Err(_) => classify_discord(None),
        }
    }
}

/// Read-only: the saved bot token, the server's channels and one channel's
/// permissions, as the route form and Resume read them (ADR-EIP-008 d3).
#[async_trait]
impl DestinationCatalog for DiscordBot {
    async fn verify_connection(&self) -> Result<(), ReasonCode> {
        match self.whoami().await {
            Ok(_) => Ok(()),
            Err(ConnectRefusal::TokenRefused | ConnectRefusal::NotABot) => {
                Err(ReasonCode::TokenRevoked)
            }
            Err(_) => Err(ReasonCode::DiscordNoAnswer),
        }
    }

    /// The text and announcement channels the bot can post in, and no other.
    async fn list_destinations(&self) -> Result<Vec<Destination>, ReasonCode> {
        let standing = self.standing().await?;
        let server = urlencoding::encode(&self.server_id).into_owned();
        let channels = self.read(&format!("/guilds/{server}/channels")).await?;
        Ok(channels
            .as_array()
            .map(|channels| {
                channels
                    .iter()
                    .filter_map(|channel| self.judged(&standing, channel).ok())
                    .collect()
            })
            .unwrap_or_default())
    }

    /// One channel, re-read: what Resume clears a channel problem with (D-8).
    /// `member` is `can_post` (ADR-EIP-008 d3), and a Discord channel is
    /// neither shared with another organisation nor encrypted.
    async fn check_destination(
        &self,
        destination: &DestinationRef,
    ) -> Result<DestinationCheck, ReasonCode> {
        let can_post = match self.postable_channel(&destination.0).await {
            Ok(_) => true,
            Err(ChannelRefusal::WrongType | ChannelRefusal::CannotPost) => false,
            Err(ChannelRefusal::NoAnswer(reason)) => return Err(reason),
        };
        Ok(DestinationCheck {
            can_post,
            member: can_post,
            shared_with_another_organisation: false,
            encrypted: false,
        })
    }
}

/// Discord has no enrolment: the admin adds the bot to the server and channel
/// access comes from roles (ADR-EIP-008 d4, the Slack shape).
#[async_trait]
impl DestinationEnrolment for DiscordBot {
    async fn enrol(&self, _destination: &DestinationRef) -> Result<(), ReasonCode> {
        Ok(())
    }

    async fn withdraw(&self, _destination: &DestinationRef) -> Result<(), ReasonCode> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR-EIP-008 d2: the link names the application and asks for exactly
    /// View Channel plus Send Messages.
    #[test]
    fn the_add_bot_link_asks_for_exactly_view_channel_and_send_messages() {
        assert_eq!(REQUIRED_PERMISSIONS, 3072);
        let link = authorize_url("4100000000444555666");
        assert_eq!(
            link,
            "https://discord.com/oauth2/authorize?client_id=4100000000444555666&scope=bot&permissions=3072"
        );
    }

    /// d7: the setting is operator-set, so http is admitted; d8 reads its
    /// shape and nothing else.
    #[test]
    fn the_base_url_probe_admits_http_and_https_and_names_every_other_fault() {
        for good in [
            "https://discord.com/api/v10",
            "http://10.0.2.15:41234/fake-discord/v10",
        ] {
            assert_eq!(base_url_fault(good), None, "{good}");
        }
        for (bad, fault) in [
            ("discord.com/api/v10", BaseUrlFault::Malformed),
            ("", BaseUrlFault::Malformed),
            ("http://", BaseUrlFault::Malformed),
            ("ftp://discord.com/api", BaseUrlFault::Scheme),
            ("file:///etc/passwd", BaseUrlFault::Scheme),
        ] {
            assert_eq!(base_url_fault(bad), Some(fault), "{bad}");
            assert!(
                fault.words().contains("FOUNDRY_DISCORD_API_BASE_URL"),
                "the words name the setting"
            );
        }
    }
}
