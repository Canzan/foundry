//! The Discord channel types Foundry posts to (ADR-EIP-008 d3, OD-D2).
//!
//! Discord's type list is open and grows; Foundry admits exactly two, so a
//! channel of any other type cannot be carried as a destination at all: the
//! catalogue never lists one and a route save refuses it with K-D4.

/// A channel type Foundry posts to. Any other type has no value here, so no
/// route can hold one (the admitted set is closed by construction).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscordChannelType {
    /// Discord type 0.
    Text,
    /// Discord type 5.
    Announcement,
}

impl DiscordChannelType {
    /// The type Discord sent, when Foundry posts to it; `None` for every
    /// other type, including one a later Discord adds.
    pub fn of(discord_type: u64) -> Option<Self> {
        match discord_type {
            0 => Some(Self::Text),
            5 => Some(Self::Announcement),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// OD-D2: text and announcement, and nothing else — voice (2) and forum
    /// (15) are the two the acceptance server serves as refused.
    #[test]
    fn only_text_and_announcement_channels_are_admitted() {
        assert_eq!(DiscordChannelType::of(0), Some(DiscordChannelType::Text));
        assert_eq!(
            DiscordChannelType::of(5),
            Some(DiscordChannelType::Announcement)
        );
        for refused in [1, 2, 3, 4, 10, 11, 12, 13, 14, 15, 16, 99] {
            assert_eq!(DiscordChannelType::of(refused), None, "type {refused}");
        }
    }
}
