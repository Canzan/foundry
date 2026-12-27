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
//! (D5). Every outcome reads the sentence the user ratified on 2026-12-25,
//! and the add-bot link rides on the bot-not-in-server outcome alone, because
//! that is the only outcome adding the bot repairs (D7).

use super::discord_setup::DiscordNotice;
use super::workspace::workspace_page;
use super::{refusal, Caller, DISCORD_NOT_IN_SERVER, LOG_TARGET};
use crate::integrations::discord::{authorize_url, ConnectRefusal};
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
/// P2's words, ratified on 2026-12-25: Discord refused the saved token, or
/// answered a person and not a bot (K9 (3)). A test saves nothing, so the
/// sentence ends in nothing was POSTED, never the connect form's words.
const DISCORD_TEST_TOKEN_REFUSED: &str =
    "Discord did not accept the saved bot token. Replace the token to fix it. Nothing was posted.";
/// P2's words for the one outcome adding the bot repairs, naming the server
/// `{server}` Foundry stored at connect (D4). The link the sentence promises
/// rides with these words and with no others (C1).
const DISCORD_TEST_NOT_IN_SERVER: &str =
    "The bot is not in {server}. Add it with the link below. Nothing was posted.";
/// P2's words for an answer Foundry has no rule for, a rate-limited Discord
/// included (K9 (2)): it blames neither the token nor the bot's membership.
const DISCORD_TEST_UNREACHABLE: &str = "Foundry could not reach Discord. Nothing was posted.";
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
    /// The bot is no longer in the stored server. The only outcome that
    /// carries the add-bot link, so no other words can show it (D5, C1).
    NotInServer {
        /// The server's name as Foundry stored it at connect (D4), the only
        /// name there is when Discord refuses to answer for that server.
        server_name: String,
        /// The add-bot link for the application Discord just named on this
        /// check, asking for exactly View Channel and Send Messages.
        add_bot: String,
    },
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
        Err(cause) => return Ok(bot_did_not_answer(cause)),
    };
    match bot.server(&connection.external_id).await {
        Ok(_) => Ok(DiscordTestOutcome::Works {
            bot_name: identity.username,
            server_name: connection.label,
        }),
        Err(cause) => Ok(server_did_not_answer(
            cause,
            connection.label,
            &identity.application_id,
        )),
    }
}

/// Why the bot itself did not answer (D9's table). A token that answers a
/// person carries no words of its own: the repair is the same, so it reads
/// with the refused token (K9 (3)). `GET /users/@me` names no server, so it
/// never answers not-in-server; that refusal cannot arrive here, and an answer
/// Foundry has no rule for reads that Discord could not be reached.
fn bot_did_not_answer(cause: ConnectRefusal) -> DiscordTestOutcome {
    tracing::warn!(target: LOG_TARGET, reason = ?cause, "discord test: the bot did not answer");
    match cause {
        ConnectRefusal::TokenRefused | ConnectRefusal::NotABot => DiscordTestOutcome::TokenRefused,
        ConnectRefusal::NotInServer | ConnectRefusal::Address | ConnectRefusal::Unreachable => {
            DiscordTestOutcome::Unreachable
        }
    }
}

/// Why the stored server did not answer for a bot Discord has just named
/// (D9's table). This is the only place the add-bot link is built, and only
/// for the one refusal adding the bot repairs: the application comes from the
/// identity of this same check, never from the stored row (D2).
fn server_did_not_answer(
    cause: ConnectRefusal,
    server_name: String,
    application_id: &str,
) -> DiscordTestOutcome {
    tracing::warn!(target: LOG_TARGET, reason = ?cause, "discord test: the server did not answer for the bot");
    match cause {
        ConnectRefusal::TokenRefused | ConnectRefusal::NotABot => DiscordTestOutcome::TokenRefused,
        ConnectRefusal::NotInServer => DiscordTestOutcome::NotInServer {
            server_name,
            add_bot: authorize_url(application_id),
        },
        ConnectRefusal::Address | ConnectRefusal::Unreachable => DiscordTestOutcome::Unreachable,
    }
}

/// The words `foundry integrations discord test` prints for a refused check:
/// the Test connection button's sentences, except that the bot's absence keeps
/// the connect command's words (K-D3), whose add-bot link the command prints on
/// its own line, and so it names no server. A test saves nothing, so every one
/// ends in nothing was posted.
pub(crate) fn cli_refusal_words(cause: ConnectRefusal) -> String {
    match cause {
        ConnectRefusal::TokenRefused | ConnectRefusal::NotABot => {
            DISCORD_TEST_TOKEN_REFUSED.to_string()
        }
        ConnectRefusal::NotInServer => format!("{DISCORD_NOT_IN_SERVER}. Nothing was posted."),
        ConnectRefusal::Address | ConnectRefusal::Unreachable => {
            DISCORD_TEST_UNREACHABLE.to_string()
        }
    }
}

/// The words of one outcome, and nothing else: a total function over the
/// closed sum, asking nothing and writing nothing (D5). The add-bot link
/// reaches the page from the bot-not-in-server outcome alone, because that
/// variant is the only one that holds it (C1).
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
        DiscordTestOutcome::TokenRefused => plain(DISCORD_TEST_TOKEN_REFUSED),
        DiscordTestOutcome::NotInServer {
            server_name,
            add_bot,
        } => DiscordNotice {
            words: DISCORD_TEST_NOT_IN_SERVER.replace("{server}", &server_name),
            add_bot: Some(add_bot),
        },
        DiscordTestOutcome::Unreachable => plain(DISCORD_TEST_UNREACHABLE),
        DiscordTestOutcome::NotConnected => plain(DISCORD_TEST_NOT_CONNECTED),
        DiscordTestOutcome::CannotOpenToken => plain(DISCORD_TEST_CANNOT_OPEN),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bot name Discord answers for the saved token on the check.
    const BOT: &str = "Foundry";
    /// The server name Foundry stored at connect (D4).
    const SERVER: &str = "Canzan Labs HQ";
    /// The application the saved bot belongs to, as Discord answers it.
    const APP: &str = "4100000000444555666";

    /// D12: the six arms of the closed sum, each from the outcome to the words
    /// the page reads. Table-driven over the whole domain, because the sum is
    /// closed: every arm has exactly one sentence (L2) and nothing here asks
    /// Discord anything or writes anything (L1).
    #[test]
    fn every_outcome_of_the_test_reads_its_own_ratified_sentence() {
        let cases = [
            (
                DiscordTestOutcome::Works {
                    bot_name: BOT.to_string(),
                    server_name: SERVER.to_string(),
                },
                "Connection works. Foundry reached Discord and the bot answered as Foundry in \
                 Canzan Labs HQ. Nothing was posted.",
            ),
            (
                DiscordTestOutcome::TokenRefused,
                "Discord did not accept the saved bot token. Replace the token to fix it. \
                 Nothing was posted.",
            ),
            (
                DiscordTestOutcome::NotInServer {
                    server_name: SERVER.to_string(),
                    add_bot: authorize_url(APP),
                },
                "The bot is not in Canzan Labs HQ. Add it with the link below. \
                 Nothing was posted.",
            ),
            (
                DiscordTestOutcome::Unreachable,
                "Foundry could not reach Discord. Nothing was posted.",
            ),
            (
                DiscordTestOutcome::NotConnected,
                "Discord is not connected on this workspace. Nothing was posted.",
            ),
            (
                DiscordTestOutcome::CannotOpenToken,
                "This Foundry cannot open the saved Discord bot token, so the test did not run. \
                 Nothing was posted.",
            ),
        ];
        for (outcome, sentence) in cases {
            assert_eq!(notice(outcome).words, sentence);
        }
    }

    /// C1 and L2: the link rides with the one sentence that promises it, and
    /// with no other sentence this door can answer.
    #[test]
    fn the_add_bot_link_rides_with_the_bot_not_in_server_words_alone() {
        let offered = notice(DiscordTestOutcome::NotInServer {
            server_name: SERVER.to_string(),
            add_bot: authorize_url(APP),
        });
        assert_eq!(
            offered.add_bot.as_deref(),
            Some(authorize_url(APP).as_str())
        );
        let no_link = [
            DiscordTestOutcome::Works {
                bot_name: BOT.to_string(),
                server_name: SERVER.to_string(),
            },
            DiscordTestOutcome::TokenRefused,
            DiscordTestOutcome::Unreachable,
            DiscordTestOutcome::NotConnected,
            DiscordTestOutcome::CannotOpenToken,
        ];
        for outcome in no_link {
            assert_eq!(notice(outcome).add_bot, None);
        }
    }

    /// L1 for the two arms no page scenario can reach the bot through: each is
    /// built from nothing at all — no token, no bot, no server — so the check
    /// has made no Discord call and carries no destination a message could go
    /// to, and its words say the same.
    #[test]
    fn the_arms_built_before_any_bot_exists_carry_no_destination() {
        for outcome in [
            DiscordTestOutcome::NotConnected,
            DiscordTestOutcome::CannotOpenToken,
        ] {
            let DiscordNotice { words, add_bot } = notice(outcome);
            assert!(words.ends_with("Nothing was posted."), "{words}");
            assert_eq!(add_bot, None);
            // The two facts a Discord call would have brought back. The bot's
            // name is not read here: Discord answers this bot as Foundry, the
            // product's own name, which both sentences say of themselves.
            for from_discord in [SERVER, APP] {
                assert!(!words.contains(from_discord), "{words}");
            }
        }
    }

    /// The command line's refusals: every cause ends in nothing was posted and
    /// none says nothing was saved; the saved token's refusal names its repair;
    /// the bot's absence keeps the connect command's words.
    #[test]
    fn cli_refusals_say_nothing_was_posted() {
        let causes = [
            ConnectRefusal::TokenRefused,
            ConnectRefusal::NotABot,
            ConnectRefusal::NotInServer,
            ConnectRefusal::Address,
            ConnectRefusal::Unreachable,
        ];
        for cause in causes {
            let words = cli_refusal_words(cause);
            assert!(words.ends_with("Nothing was posted."), "{cause:?}: {words}");
            assert!(!words.contains("Nothing was saved."), "{cause:?}: {words}");
        }
        assert_eq!(
            cli_refusal_words(ConnectRefusal::TokenRefused),
            DISCORD_TEST_TOKEN_REFUSED
        );
        assert_eq!(
            cli_refusal_words(ConnectRefusal::NotABot),
            DISCORD_TEST_TOKEN_REFUSED
        );
        assert!(cli_refusal_words(ConnectRefusal::NotInServer).starts_with(DISCORD_NOT_IN_SERVER));
        assert_eq!(
            cli_refusal_words(ConnectRefusal::Unreachable),
            DISCORD_TEST_UNREACHABLE
        );
    }
}
