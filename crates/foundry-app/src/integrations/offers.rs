//! What `/workspace/integrations` may offer for each connected kind
//! (K-2, K-18, K-19, K-20; DD-2, R-3, ADR-IW-001).

/// What `/workspace/integrations` may offer for Slack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlackOffer {
    /// K-2: no Foundry Slack app on this instance.
    NotSetUp,
    /// K-20: the app is set up, the secrets key is not (R-3, DD-2).
    NoSecretsKey,
    /// K-19: this Foundry cannot read the workspace's saved Slack connection
    /// (DD-2, judged per connection).
    Unavailable,
    Ready,
}

/// What `/workspace/integrations` may offer for Matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixOffer {
    /// K-18: no secrets key, so no bot token can be sealed (DD-6).
    NoSecretsKey,
    /// K-19: this Foundry cannot read the workspace's saved Matrix
    /// connection (DD-2, judged per connection), with a key or without.
    Unavailable,
    Ready,
}

/// What `/workspace/integrations` may offer for Discord (ADR-EIP-008 d2:
/// offered only where a bot token can be sealed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscordOffer {
    /// No secrets key, so no bot token can be sealed (DD-6, K-18's rule).
    NoSecretsKey,
    /// K-19: this Foundry cannot read the workspace's saved Discord
    /// connection (DD-2, judged per connection), with a key or without.
    Unavailable,
    Ready,
}
