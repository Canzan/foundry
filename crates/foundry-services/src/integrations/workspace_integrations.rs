//! The workspace integrations page's facts (K-1, K-10, R-4, US-EIP-08).

use super::discord::DiscordLine;
use super::matrix::MatrixLine;
use super::LostConnection;

/// The workspace integrations page's facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceIntegrations {
    /// K-1 for the workspace's Slack connection, when it has a connected one.
    pub slack: Option<String>,
    /// The workspace's Slack connection, when it is lost (K-10's facts).
    pub slack_lost: Option<LostConnection>,
    /// The workspace's Matrix connection, when it has a live one.
    pub matrix: Option<MatrixLine>,
    /// The workspace's Discord connection, when it has a live one.
    pub discord: Option<DiscordLine>,
    /// The same connection, when Discord has taken it away (K-10's facts).
    /// The line above stays: the server and the saved token are still there,
    /// and a new bot token is what reconnects it (card t-1227, EXAMINE E19).
    pub discord_lost: Option<LostConnection>,
    /// R-4 activity lines, newest first.
    pub activity: Vec<String>,
}
