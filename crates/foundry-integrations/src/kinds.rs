//! The closed domain enums of the delivery contract (ADR-EIP-001 decision 1).
//!
//! [`ChannelKind`] and [`ReasonCode`] each own their file; the enums below are
//! declared here.

mod channel_kind;
mod reason_code;

pub use channel_kind::ChannelKind;
pub use reason_code::ReasonCode;

use std::time::Duration;

/// How much of an event a message carries (D-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContentLevel {
    LinkOnly,
    Summary,
    SummaryWithComment,
}

/// A connection's state (`integration_connections.state`). A `Lost`
/// connection keeps receiving deliveries, which drain on reconnect; a
/// `Disconnected` one receives none (ADR-EIP-002 decision 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConnectionState {
    Connected,
    Lost,
    Disconnected,
}

/// What one delivery attempt came to, as a per-kind classifier reads the
/// vendor's answer. Every unknown answer is `Transient`, bounded by the
/// delivery's give-up time, so an unrecognised fault never parks a route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelOutcome {
    Delivered,
    Transient {
        reason: ReasonCode,
        retry_after: Option<Duration>,
    },
    RouteRefused {
        reason: ReasonCode,
    },
    ConnectionRefused {
        reason: ReasonCode,
    },
}
