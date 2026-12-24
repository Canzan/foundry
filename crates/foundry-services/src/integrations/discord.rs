//! What the Discord connect use-case takes and what its workspace's page shows
//! (ADR-EIP-008 d2). The vendor facts only: never a token.

/// A Discord connection as its workspace's page tells it (ADR-EIP-008 d2 and
/// its ratified Copy). The page reads "<server name> by <workspace owner>";
/// the owner is the app's read (workspace-owner WO d6), so this carries the
/// server's name and the page joins the two.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscordLine {
    /// The server's name as Foundry stored it at connect.
    pub server_name: String,
    /// The bot-token field: "saved {date}" (never the token).
    pub token_saved: String,
}

/// What Discord said of an accepted bot token (never the token).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscordLogin {
    /// The server (guild) id the admin named.
    pub server_id: String,
    /// Its name, as the page and the activity list name it.
    pub server_name: String,
    /// The bot user's id, from `GET /users/@me`.
    pub bot_user_id: String,
    /// The bot's application id: what the add-bot link is built from.
    pub app_id: String,
}
