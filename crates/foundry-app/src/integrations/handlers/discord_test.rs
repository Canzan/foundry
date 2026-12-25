//! Discord's Test connection door (discord-test-connection D1, D5): an admin
//! checks the saved bot from the workspace integrations page.
//!
//! The door reads the workspace's saved connection, opens the stored token,
//! asks Discord who the bot is (`GET /users/@me`) and whether it is still in
//! the stored server (`GET /guilds/{server}`), in that order (D2), and
//! answers the page with the words of what came back. It posts nothing and
//! writes nothing — no message, no connection row, no audit record, no
//! activity line (K3) — and the two GET calls above are the only calls it
//! makes.
//!
//! The answer is a closed sum of six outcomes, so the door is total at every
//! point, and one pure function turns it into the notice the page shows
//! (D5). The working outcome reads the sentence the user ratified on
//! 2026-12-25; the three that cannot confirm the bot read the connect door's
//! own refusal words until the ratified test sentences and the add-bot link
//! arrive with the second value of this feature (D7).

use super::discord_setup::{refusal_words, DiscordNotice};
use super::workspace::workspace_page;
use super::{refusal, Caller, LOG_TARGET};
use crate::integrations::discord::ConnectRefusal;
use crate::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use tower_sessions::Session;

/// The working outcome's words, ratified by the user on 2026-12-25, for the
/// bot `{bot}` Discord answered for the saved token and the server `{server}`
/// Foundry stored at connect (D3, D4).
const DISCORD_TEST_WORKS: &str =
    "Connection works. Foundry reached Discord and the bot answered as {bot} in {server}. Nothing was posted.";
/// D6, in the Matrix test door's words: the workspace has no live connection.
const DISCORD_TEST_NOT_CONNECTED: &str =
    "Discord is not connected on this workspace. Nothing was posted.";
/// D6, in the Matrix test door's words: the stored token cannot be opened.
const DISCORD_TEST_CANNOT_OPEN: &str =
    "This Foundry cannot open the saved Discord bot token, so the test did not run. Nothing was posted.";

/// Everything one Test connection can answer (D5). The set is closed: every
/// arm reads its own words, and no outcome is ever unhandled.
enum DiscordTestOutcome {
    /// Discord accepted the saved token, answered a bot, and that bot is
    /// still in the stored server.
    Works {
        /// The bot's name as Discord answered it on this check (D3).
        bot_name: String,
        /// The server's name as Foundry stored it at connect (D4).
        server_name: String,
    },
    /// Discord refused the saved token, or answered a person and not a bot:
    /// the repair is the same, so the words are (the owner, 2026-12-25).
    TokenRefused,
    /// The bot is no longer in the stored server.
    NotInServer,
    /// Discord gave no usable answer: unreachable, a status with no rule, a
    /// body that is not JSON, or an address the outbound policy refuses. A
    /// rate-limited Discord reads here too (the owner, 2026-12-25).
    Unreachable,
    /// The workspace had no live Discord connection when the test arrived.
    NotConnected,
    /// This Foundry cannot open the stored bot token (the sealing key
    /// changed between the page render and this test).
    CannotOpenToken,
}

/// `POST /workspace/integrations/discord/test` (workspace admins; anyone else
/// gets the uniform not-found page): the saved bot is asked who it is and
/// whether it is still in the server, and the page says what came back.
/// Nothing is posted and nothing is saved.
pub async fn test_discord(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
) -> Response {
    let caller = match Caller::admin(&state, &session).await {
        Ok(caller) => caller,
        Err(response) => return response,
    };
    let outcome = match checked(&state, &caller).await {
        Ok(outcome) => outcome,
        Err(response) => return response,
    };
    let DiscordNotice { words, add_bot } = notice(outcome);
    workspace_page(&state, &caller, &headers, Some(&words), add_bot).await
}

/// What the saved bot answers now (D2's order). A store read that fails is
/// not an outcome of the check: it is the shipped internal answer, as at
/// every other door (B6).
async fn checked(state: &AppState, caller: &Caller) -> Result<DiscordTestOutcome, Response> {
    let connection = match caller
        .services
        .workspace_discord_connection(&caller.principal())
        .await
    {
        Ok(Some(connection)) => connection,
        Ok(None) => return Ok(DiscordTestOutcome::NotConnected),
        Err(err) => return Err(refusal(err)),
    };
    let Some(bot) = state.integrations.current().discord_bot(&connection) else {
        return Ok(DiscordTestOutcome::CannotOpenToken);
    };
    // Who the bot is comes first: the words say the bot ANSWERED, and the
    // check never trusts the stored names for that (D2).
    let identity = match bot.whoami().await {
        Ok(identity) => identity,
        Err(cause) => {
            return Ok(cannot_confirm(
                cause,
                "discord test: the bot did not answer",
            ))
        }
    };
    match bot.server(&connection.external_id).await {
        Ok(_) => Ok(DiscordTestOutcome::Works {
            bot_name: identity.username,
            server_name: connection.label,
        }),
        Err(cause) => Ok(cannot_confirm(
            cause,
            "discord test: the server did not answer for the bot",
        )),
    }
}

/// A refusal of either call as an outcome of the check (D9's table). A token
/// that answers a person and an address the outbound policy refuses carry no
/// words of their own: each reads with the outcome whose repair is the same.
fn cannot_confirm(cause: ConnectRefusal, what: &'static str) -> DiscordTestOutcome {
    tracing::warn!(target: LOG_TARGET, reason = ?cause, "{what}");
    match cause {
        ConnectRefusal::TokenRefused | ConnectRefusal::NotABot => DiscordTestOutcome::TokenRefused,
        ConnectRefusal::NotInServer => DiscordTestOutcome::NotInServer,
        ConnectRefusal::Address | ConnectRefusal::Unreachable => DiscordTestOutcome::Unreachable,
    }
}

/// The words of one outcome, and nothing else: a total function over the
/// closed sum, asking nothing and writing nothing (D5). No outcome of this
/// value carries the add-bot link; the link arrives with the ratified test
/// sentences of the second value, on the bot-not-in-server outcome alone.
fn notice(outcome: DiscordTestOutcome) -> DiscordNotice {
    let plain = |words: &str| DiscordNotice {
        words: words.to_string(),
        add_bot: None,
    };
    match outcome {
        DiscordTestOutcome::Works {
            bot_name,
            server_name,
        } => DiscordNotice {
            words: DISCORD_TEST_WORKS
                .replace("{bot}", &bot_name)
                .replace("{server}", &server_name),
            add_bot: None,
        },
        DiscordTestOutcome::TokenRefused => plain(refusal_words(ConnectRefusal::TokenRefused)),
        DiscordTestOutcome::NotInServer => plain(refusal_words(ConnectRefusal::NotInServer)),
        DiscordTestOutcome::Unreachable => plain(refusal_words(ConnectRefusal::Unreachable)),
        DiscordTestOutcome::NotConnected => plain(DISCORD_TEST_NOT_CONNECTED),
        DiscordTestOutcome::CannotOpenToken => plain(DISCORD_TEST_CANNOT_OPEN),
    }
}
