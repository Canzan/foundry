//! The kinds of destination a route can deliver to (ADR-EIP-001 decision 1).

/// The kinds of destination a route can deliver to. `Webhook` is defined now
/// and implemented by deliverable C; a webhook route has no connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChannelKind {
    Slack,
    Matrix,
    Discord,
    Email,
    Webhook,
}
