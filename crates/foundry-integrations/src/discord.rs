//! Discord's pure core (ADR-EIP-008): the permission rule the route form and
//! Resume predict with (d3), the message shape a send is given (d5) and the
//! table that reads Discord's answer (d6). No I/O: the adapter in foundry-app
//! supplies the facts and the answers.

mod channel_type;
mod classify;
mod encode;
mod permissions;

pub use channel_type::DiscordChannelType;
pub use classify::{classify_discord, discord_read_reason, DiscordAnswer};
pub use encode::{encode_discord, DISCORD_CONTENT_LIMIT, SUPPRESS_EMBEDS};
pub use permissions::{
    discord_can_post, Overwrite, PermissionFacts, ADMINISTRATOR, SEND_MESSAGES, VIEW_CHANNEL,
};
