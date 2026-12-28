//! The stored names of the closed domain enums, and the words a reason reads
//! as (UI-7). One table per enum.

use crate::{ChannelKind, ConnectionState, ContentLevel, ReasonCode};

const CHANNEL_KINDS: [(ChannelKind, &str); 5] = [
    (ChannelKind::Slack, "slack"),
    (ChannelKind::Matrix, "matrix"),
    (ChannelKind::Discord, "discord"),
    (ChannelKind::Email, "email"),
    (ChannelKind::Webhook, "webhook"),
];

const CONNECTION_STATES: [(ConnectionState, &str); 3] = [
    (ConnectionState::Connected, "connected"),
    (ConnectionState::Lost, "lost"),
    (ConnectionState::Disconnected, "disconnected"),
];

const CONTENT_LEVELS: [(ContentLevel, &str); 3] = [
    (ContentLevel::LinkOnly, "link_only"),
    (ContentLevel::Summary, "summary"),
    (ContentLevel::SummaryWithComment, "summary_with_comment"),
];

/// `(code, stored name, words)`. `{destination}` stands for the route's
/// destination label.
const REASONS: [(ReasonCode, &str, &str); 26] = [
    (
        ReasonCode::SlackNoAnswer,
        "slack_no_answer",
        "Slack did not answer",
    ),
    (
        ReasonCode::SlackSlowDown,
        "slack_slow_down",
        "Slack asked Foundry to slow down",
    ),
    (
        ReasonCode::ChannelArchived,
        "channel_archived",
        "{destination} was archived",
    ),
    (
        ReasonCode::NotInChannel,
        "not_in_channel",
        "Foundry is no longer in {destination}. Invite @Foundry back, then Resume.",
    ),
    (
        ReasonCode::ChannelNotFound,
        "channel_not_found",
        "{destination} was not found",
    ),
    (
        ReasonCode::AppRemoved,
        "app_removed",
        "the Foundry app was removed from Slack",
    ),
    (
        ReasonCode::TokenRevoked,
        "token_revoked",
        "Foundry's access was revoked",
    ),
    (
        ReasonCode::BotNotInRoom,
        "bot_not_in_room",
        "Foundry's bot is not in {destination}",
    ),
    (
        ReasonCode::RoomEncrypted,
        "room_encrypted",
        "{destination} is now end-to-end encrypted. Foundry's bot cannot post to encrypted rooms yet.",
    ),
    (
        ReasonCode::HomeserverNoAnswer,
        "homeserver_no_answer",
        "the homeserver did not answer",
    ),
    (
        ReasonCode::DiscordNoAnswer,
        "discord_no_answer",
        "Discord did not answer",
    ),
    (
        ReasonCode::DiscordSlowDown,
        "discord_slow_down",
        "Discord asked Foundry to slow down",
    ),
    (
        ReasonCode::DiscordBotRemoved,
        "discord_bot_removed",
        "the Foundry bot was removed from the Discord server",
    ),
    (
        ReasonCode::BotMissingPermission,
        "bot_missing_permission",
        "The Foundry bot cannot post in this channel. Give it View Channel and Send Messages",
    ),
    (
        ReasonCode::LaneMissing,
        "lane_missing",
        "a filter lane no longer exists",
    ),
    (
        ReasonCode::GaveUp24h,
        "gave_up_24h",
        "it could not be delivered within 24 hours",
    ),
    (ReasonCode::IssueGone, "issue_gone", "the issue is gone"),
    (
        ReasonCode::ProjectDeleted,
        "project_deleted",
        "the project was deleted",
    ),
    (ReasonCode::RoutePaused, "route_paused", "the route was paused"),
    (ReasonCode::NoAccess, "no_access", "no access to the project"),
    (ReasonCode::Muted, "muted", "muted"),
    (
        ReasonCode::ChoiceGone,
        "choice_gone",
        "the email choice was removed",
    ),
    (
        ReasonCode::NotInvolved,
        "not_involved",
        "not an issue the member created or commented on",
    ),
    (
        ReasonCode::EmailNoAnswer,
        "email_no_answer",
        "the email relay did not answer",
    ),
    (
        ReasonCode::EmailRefused,
        "email_refused",
        "the email relay refused the message",
    ),
    (
        ReasonCode::SecretUnavailable,
        "secret_unavailable",
        "this Foundry cannot read its saved connection",
    ),
];

/// `(kind, stored reason, the reason it reads as on that kind)`. The words of
/// a few reasons name one vendor, and the same loss on another kind reads as
/// that kind's own reason (card t-1228). This is how a row stored before the
/// kind had its own reason still reads the right words: nothing stored is
/// migrated, and the stored name keeps its own entry in `REASONS`.
const KIND_REASONS: [(ChannelKind, ReasonCode, ReasonCode); 1] = [(
    ChannelKind::Discord,
    ReasonCode::AppRemoved,
    ReasonCode::DiscordBotRemoved,
)];

fn by_name<T: Copy>(table: &[(T, &str)], wire: &str) -> Option<T> {
    table
        .iter()
        .find(|(_, name)| *name == wire)
        .map(|(value, _)| *value)
}

fn name_of<T: Copy + PartialEq>(table: &[(T, &'static str)], value: T) -> &'static str {
    table
        .iter()
        .find(|(v, _)| *v == value)
        .map_or("", |(_, name)| name)
}

impl ChannelKind {
    pub fn from_wire_name(wire: &str) -> Option<ChannelKind> {
        by_name(&CHANNEL_KINDS, wire)
    }

    /// The stored name, e.g. `slack`.
    pub fn wire_name(self) -> &'static str {
        name_of(&CHANNEL_KINDS, self)
    }

    /// The reason an attempt that got no answer at all reads as: the
    /// vendor did not answer. A kind without a vendor to answer has none.
    pub fn no_answer(self) -> Option<ReasonCode> {
        match self {
            ChannelKind::Slack => Some(ReasonCode::SlackNoAnswer),
            ChannelKind::Matrix => Some(ReasonCode::HomeserverNoAnswer),
            ChannelKind::Discord => Some(ReasonCode::DiscordNoAnswer),
            ChannelKind::Email | ChannelKind::Webhook => None,
        }
    }

    /// "Slack", as K-9 names a kind.
    pub fn display_name(self) -> &'static str {
        match self {
            ChannelKind::Slack => "Slack",
            ChannelKind::Matrix => "Matrix",
            ChannelKind::Discord => "Discord",
            ChannelKind::Email => "Email",
            ChannelKind::Webhook => "Webhook",
        }
    }
}

impl ConnectionState {
    pub fn from_wire_name(wire: &str) -> Option<ConnectionState> {
        by_name(&CONNECTION_STATES, wire)
    }

    /// The stored name, e.g. `lost`.
    pub fn wire_name(self) -> &'static str {
        name_of(&CONNECTION_STATES, self)
    }
}

impl ContentLevel {
    pub fn from_wire_name(wire: &str) -> Option<ContentLevel> {
        by_name(&CONTENT_LEVELS, wire)
    }
}

impl ReasonCode {
    pub fn from_wire_name(wire: &str) -> Option<ReasonCode> {
        REASONS
            .iter()
            .find(|(_, name, _)| *name == wire)
            .map(|(code, _, _)| *code)
    }

    pub fn wire_name(self) -> &'static str {
        REASONS
            .iter()
            .find(|(code, _, _)| *code == self)
            .map_or("", |(_, name, _)| name)
    }

    /// This reason as the admin of a `kind` connection reads it: a reason
    /// whose words name one vendor reads, on another kind, that kind's own
    /// reason (card t-1228). Every other reason is itself.
    pub fn on_channel(self, kind: ChannelKind) -> ReasonCode {
        KIND_REASONS
            .iter()
            .find(|(on, stored, _)| *on == kind && *stored == self)
            .map_or(self, |(_, _, reads_as)| *reads_as)
    }

    /// The reason in Foundry's words, for the route named by `destination`.
    /// Ask [`ReasonCode::on_channel`] first wherever the kind of connection is
    /// known, so that a reason whose words name a vendor names the right one.
    pub fn words(self, destination: &str) -> String {
        REASONS
            .iter()
            .find(|(code, _, _)| *code == self)
            .map_or("", |(_, _, words)| words)
            .replace("{destination}", destination)
    }
}
