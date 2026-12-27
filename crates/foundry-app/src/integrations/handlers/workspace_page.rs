//! The workspace integrations page's template (K-1, K-10, K-18, K-19, K-20,
//! R-4, US-EIP-07, workspace-owner WO d6).

use crate::integrations::no_connection::ConnectionWords;
use askama::Template;
use foundry_services::integrations::{DiscordLine, MatrixLine};

#[derive(Template)]
#[template(path = "integrations/workspace.html")]
pub(super) struct WorkspacePage {
    pub(super) nav: crate::nav::NavContext,
    pub(super) notice: Option<String>,
    /// workspace-owner WO d6: the owner's display name, beside the way in to
    /// the owner page. `None` for a workspace nobody owns, which shows nothing
    /// in the owner's place (WO d5).
    pub(super) owner: Option<String>,
    pub(super) slack_line: Option<String>,
    /// K-10: the connection was lost; offer to reconnect it.
    pub(super) reconnect: bool,
    /// W-2 or W-3 for Slack, and the ways on it offers, as every door words
    /// them: the one source for the sentence and its links (ADR-IW-001).
    pub(super) slack_no_connection: Option<ConnectionWords>,
    /// K-19: the saved connection cannot be read by this Foundry (DD-2);
    /// Disconnect is offered beside it, as a repair.
    pub(super) unavailable: bool,
    /// K-19 for Slack and for Matrix, as every door words it.
    pub(super) slack_unavailable_words: String,
    pub(super) matrix_unavailable_words: String,
    /// The Matrix connection line and its token field, when connected.
    pub(super) matrix: Option<MatrixLine>,
    /// Matrix's connect form (Connect Matrix, or Replace token): the secrets
    /// key is set, so a token can be sealed.
    pub(super) matrix_offered: bool,
    /// K-18 / W-2 Matrix: no secrets key, so no bot token can be sealed; the
    /// same sentence and offers the route form shows.
    pub(super) matrix_no_connection: Option<ConnectionWords>,
    /// K-19 for Matrix: the saved connection cannot be read by this Foundry
    /// (DD-2); Disconnect and, with a key, Replace token beside it.
    pub(super) matrix_unavailable: bool,
    pub(super) matrix_connect_path: &'static str,
    pub(super) matrix_test_path: &'static str,
    pub(super) matrix_disconnect_path: &'static str,
    /// The Discord connection line, when connected: "<server name> by
    /// <workspace owner>" (ADR-EIP-008 d2's ratified Copy), with the saved
    /// stamp for its token field. `None` when nothing is connected, and then
    /// the page carries no `[data-connection="discord"]` at all.
    pub(super) discord: Option<DiscordConnected>,
    /// Discord's connect form (Connect Discord, or Replace token): a bot
    /// token can be sealed here (ADR-EIP-008 d2).
    pub(super) discord_offered: bool,
    /// W-2 Discord: no secrets key, so no bot token can be sealed; the
    /// sentence stands in the connect form's place (ADR-EIP-008 d2, the
    /// Matrix shape). It offers no link: in that state Matrix's own W-2 is
    /// on the page with I-19 beside it (US-IIS-04).
    pub(super) discord_no_connection: Option<ConnectionWords>,
    /// K-19 for Discord: the saved connection cannot be read by this Foundry
    /// (DD-2); Disconnect stays beside it as the repair.
    pub(super) discord_unavailable: bool,
    pub(super) discord_unavailable_words: String,
    pub(super) discord_connect_path: &'static str,
    /// Test connection's door, posted to from the connected arm alone
    /// (discord-test-connection D11).
    pub(super) discord_test_path: &'static str,
    pub(super) discord_disconnect_path: &'static str,
    /// K-D3's add-bot link, under the refusal that named it.
    pub(super) add_bot: Option<String>,
    pub(super) add_the_bot: &'static str,
    pub(super) csrf: String,
    pub(super) activity: Vec<String>,
}

/// The workspace's Discord connection as its page reads it.
pub(super) struct DiscordConnected {
    /// "<Discord server name> by <workspace owner>", or the server's name
    /// alone for a workspace nobody owns (workspace-owner WO d5).
    pub(super) connected: String,
    /// "saved {date}", never the token.
    pub(super) token_saved: String,
    /// K-10 when Discord has taken the connection away: what the block says
    /// under its attention marker. `None` while it works (card t-1227).
    pub(super) lost: Option<String>,
}

impl DiscordConnected {
    /// The ratified line: the server Foundry stored at connect, joined to the
    /// workspace's `owner` (ADR-EIP-008, Copy, 2026-12-22).
    pub(super) fn of(line: &DiscordLine, owner: Option<&str>, lost: Option<String>) -> Self {
        Self {
            connected: match owner {
                Some(owner) => format!("{} by {owner}", line.server_name),
                None => line.server_name.clone(),
            },
            token_saved: line.token_saved.clone(),
            lost,
        }
    }
}
