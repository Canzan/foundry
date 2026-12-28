//! Why a delivery was refused, retried, skipped or failed (UI-7).

/// Why a delivery was refused, retried, skipped or failed, in Foundry's words
/// (UI-7). Closed: a vendor's raw text never leaves its adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReasonCode {
    SlackNoAnswer,
    SlackSlowDown,
    ChannelArchived,
    NotInChannel,
    ChannelNotFound,
    AppRemoved,
    TokenRevoked,
    BotNotInRoom,
    RoomEncrypted,
    HomeserverNoAnswer,
    /// Discord did not answer, or answered something no rule names
    /// (ADR-EIP-008 d6: the kind's `no_answer`).
    DiscordNoAnswer,
    /// Discord asked Foundry to wait before it sends again (a 429): an answer,
    /// never silence (card t-1227, EXAMINE E21).
    DiscordSlowDown,
    /// The Foundry bot was taken out of the Discord server (404 with code
    /// 10004): the loss a removed Slack app is for Slack, in Discord's own
    /// words (card t-1228). A connection stored lost before this reason
    /// existed carries `app_removed`, which [`ReasonCode::on_channel`] reads
    /// as this one for a Discord connection.
    DiscordBotRemoved,
    /// The Foundry bot may not post in that Discord channel (ADR-EIP-008 d6).
    BotMissingPermission,
    LaneMissing,
    GaveUp24h,
    IssueGone,
    ProjectDeleted,
    RoutePaused,
    NoAccess,
    Muted,
    /// The member no longer has the email choice that queued it.
    ChoiceGone,
    /// "Issues I created or commented on": the member is neither.
    NotInvolved,
    /// The email relay did not answer, or this Foundry has none right now.
    EmailNoAnswer,
    /// The email relay refused the message.
    EmailRefused,
    /// A credential this replica cannot open (ADR-EIP-004): a local fault,
    /// never a lost connection.
    SecretUnavailable,
}
