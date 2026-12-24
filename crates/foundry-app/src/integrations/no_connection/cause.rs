//! Why a route door of one kind has no connection to use, and what it says
//! about it (ADR-IW-001, ADR-EIP-008 d1 for Discord).

use super::super::handlers::{unavailable_words, SETUP_PATH, WORKSPACE_PATH};
use super::{
    ConnectionWords, FixLink, Viewer, CONNECT_KIND, DISCORD_NOT_SET_UP, HOW_TO_SET_UP_SLACK,
    MATRIX_NOT_SET_UP, NO_CHAT_CONNECTION, NO_KIND_CONNECTION, SLACK_NOT_SET_UP,
    SLACK_NO_SECRETS_KEY,
};
use crate::integrations::{DiscordOffer, MatrixOffer, SlackOffer};
use foundry_integrations::ChannelKind;

/// Why there is no connection of a kind to make a route through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoConnectionCause {
    /// W-2: the instance does not offer the kind at all.
    NotSetUp(ChannelKind),
    /// W-3: the instance has the app but no secrets key.
    NoSecretsKey(ChannelKind),
    /// K-19: the workspace's saved connection does not open here.
    Unreadable(ChannelKind),
    /// W-4 (admin) or K-4 (lead): the workspace has not connected the kind.
    NotConnected(ChannelKind),
}

impl NoConnectionCause {
    /// The cause for a Slack route under `offer`, `None` when the workspace
    /// has a `connected` Slack connection (a lost one included).
    pub fn of_slack(offer: SlackOffer, connected: bool) -> Option<Self> {
        let kind = ChannelKind::Slack;
        match offer {
            SlackOffer::NotSetUp => Some(Self::NotSetUp(kind)),
            SlackOffer::Unavailable => Some(Self::Unreadable(kind)),
            SlackOffer::NoSecretsKey => Some(Self::NoSecretsKey(kind)),
            SlackOffer::Ready => (!connected).then_some(Self::NotConnected(kind)),
        }
    }

    /// The cause for a Matrix route under `offer`, `None` when the workspace
    /// has a `connected` Matrix connection. Without a secrets key Matrix is
    /// not set up: nothing else of it needs an operator.
    pub fn of_matrix(offer: MatrixOffer, connected: bool) -> Option<Self> {
        let kind = ChannelKind::Matrix;
        match offer {
            MatrixOffer::Unavailable => Some(Self::Unreadable(kind)),
            MatrixOffer::NoSecretsKey => Some(Self::NotSetUp(kind)),
            MatrixOffer::Ready => (!connected).then_some(Self::NotConnected(kind)),
        }
    }

    /// The cause for a Discord route under `offer`, `None` when the
    /// workspace has a `connected` Discord connection. Discord needs no
    /// instance app, only a secrets key to seal the bot token with, so a
    /// missing key is "not set up" (ADR-EIP-008 d2, the Matrix shape).
    pub fn of_discord(offer: DiscordOffer, connected: bool) -> Option<Self> {
        let kind = ChannelKind::Discord;
        match offer {
            DiscordOffer::Unavailable => Some(Self::Unreadable(kind)),
            DiscordOffer::NoSecretsKey => Some(Self::NotSetUp(kind)),
            DiscordOffer::Ready => (!connected).then_some(Self::NotConnected(kind)),
        }
    }

    /// Whether only this Foundry's own setup can clear this cause (W-2, W-3).
    /// The workspace integrations page shows those sentences and keeps its own
    /// arms for a connection the workspace can make, has lost, or this Foundry
    /// cannot read.
    pub fn awaits_this_foundry(self) -> bool {
        matches!(self, Self::NotSetUp(_) | Self::NoSecretsKey(_))
    }

    /// What this cause reads, and the workspace's own way out of it, for a
    /// viewer who `manages_the_workspace` or does not: the two parts nothing
    /// outside the workspace can change. A lead keeps K-4 for an unconnected
    /// workspace, since only an admin can connect it.
    fn in_the_workspace(self, manages_the_workspace: bool) -> (String, Option<FixLink>) {
        let manages = manages_the_workspace;
        match self {
            Self::NotSetUp(ChannelKind::Matrix) | Self::NoSecretsKey(ChannelKind::Matrix) => {
                (MATRIX_NOT_SET_UP.to_string(), None)
            }
            Self::NotSetUp(ChannelKind::Discord) | Self::NoSecretsKey(ChannelKind::Discord) => {
                (DISCORD_NOT_SET_UP.to_string(), None)
            }
            Self::NotSetUp(_) => (
                SLACK_NOT_SET_UP.to_string(),
                manages.then(|| FixLink::new(HOW_TO_SET_UP_SLACK, SETUP_PATH)),
            ),
            Self::NoSecretsKey(_) => (SLACK_NO_SECRETS_KEY.to_string(), None),
            Self::Unreadable(kind) => (unavailable_words(kind), None),
            Self::NotConnected(kind) if manages => (
                NO_KIND_CONNECTION.replace("{kind}", kind.display_name()),
                Some(FixLink::new(
                    CONNECT_KIND.replace("{kind}", kind.display_name()),
                    WORKSPACE_PATH,
                )),
            ),
            Self::NotConnected(_) => (NO_CHAT_CONNECTION.to_string(), None),
        }
    }

    /// The sentence alone, for a door that offers no way on: W-2, W-3, W-4,
    /// K-4 and K-19 read the same whether or not this Foundry's setup is the
    /// viewer's, since that fact only ever adds an offer. A page that shows no
    /// offer therefore needs no instance-admin read (the Send-test refusal).
    pub fn sentence(self, viewer_is_workspace_admin: bool) -> String {
        self.in_the_workspace(viewer_is_workspace_admin).0
    }

    /// What a `viewer` reads for this cause, and the ways out they are
    /// offered, in reading order: the workspace's own fix where one exists and
    /// is theirs, then I-19 for a cause only this Foundry's setup can clear.
    pub fn words(self, viewer: Viewer) -> ConnectionWords {
        let (words, workspace_fix) = self.in_the_workspace(viewer.manages_the_workspace());
        let mut fixes = Vec::from_iter(workspace_fix);
        if self.awaits_this_foundry() {
            // I-19 last, so the way out a viewer has today keeps its place.
            fixes.extend(viewer.setup_offer());
        }
        ConnectionWords { words, fixes }
    }
}
