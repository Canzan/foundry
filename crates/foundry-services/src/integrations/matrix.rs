//! What the Matrix connect use-case takes and what its workspace's page shows
//! (ADR-EIP-006 decision 1, US-EIP-08). The vendor facts only: never a token.

/// A Matrix connection as its workspace's page tells it (US-EIP-08).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixLine {
    /// "Connected as {bot} on {homeserver host} · by {admin} · {date}".
    pub connected: String,
    /// The access token field: "saved {date}" (never the token).
    pub token_saved: String,
}

/// What the homeserver said of an accepted bot token (never the token).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixLogin {
    /// The homeserver's address, as Foundry reaches it.
    pub homeserver: String,
    /// Its host, as the page and the activity list name it.
    pub host: String,
    /// The bot's user id, from `whoami`.
    pub bot_user_id: String,
}
