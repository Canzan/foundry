//! Can the Foundry bot post in one Discord channel? (ADR-EIP-008 d3.)
//!
//! Discord has no endpoint that answers it, so Foundry computes it from facts
//! it reads through the read-only catalogue, following Discord's documented
//! `compute_permissions`: the base role permissions, then the `@everyone`
//! overwrite, then the bot's role overwrites combined, then the member
//! overwrite. ADMINISTRATOR and the server owner pass everything, and no VIEW
//! means no posting.
//!
//! The law is `docs/feature/discord-integration/design/discord_permissions.qnt`
//! (model-checked, F1); [`discord_can_post`] refines it, and proptest P-D2
//! re-states L1 to L5 over random bit sets.

/// The three permission bits this rule reads (ADR-EIP-008 d2: the add-bot
/// link asks for `VIEW_CHANNEL | SEND_MESSAGES` and nothing more).
pub const VIEW_CHANNEL: u64 = 1 << 10;
pub const SEND_MESSAGES: u64 = 1 << 11;
pub const ADMINISTRATOR: u64 = 1 << 3;

/// One channel overwrite, allow and deny as Discord sends them. Several role
/// overwrites combine by union, so one pair covers any number of roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Overwrite {
    pub allow: u64,
    pub deny: u64,
}

impl Overwrite {
    /// Discord's rule for one overwrite: deny first, then allow.
    fn applied_to(self, permissions: u64) -> u64 {
        (permissions & !self.deny) | self.allow
    }
}

/// What the catalogue read about one channel: the bot's base permissions
/// (`@everyone` and its own roles), whether it owns the server, and the three
/// overwrite layers in Discord's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PermissionFacts {
    pub base: u64,
    pub is_owner: bool,
    pub everyone_overwrite: Overwrite,
    pub roles_overwrite: Overwrite,
    pub member_overwrite: Overwrite,
}

impl PermissionFacts {
    /// The permissions the bot has in the channel. The owner and
    /// ADMINISTRATOR hold every bit, whatever an overwrite says: Discord
    /// ignores overwrites for them.
    pub fn effective(&self) -> u64 {
        if self.is_owner || self.base & ADMINISTRATOR != 0 {
            return u64::MAX;
        }
        self.member_overwrite.applied_to(
            self.roles_overwrite
                .applied_to(self.everyone_overwrite.applied_to(self.base)),
        )
    }
}

/// Whether the Foundry bot may post in the channel these facts describe: it
/// can see the channel and send messages in it (ADR-EIP-008 d3).
pub fn discord_can_post(facts: &PermissionFacts) -> bool {
    let effective = facts.effective();
    effective & VIEW_CHANNEL != 0 && effective & SEND_MESSAGES != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOTH: u64 = VIEW_CHANNEL | SEND_MESSAGES;

    fn facts(base: u64) -> PermissionFacts {
        PermissionFacts {
            base,
            ..PermissionFacts::default()
        }
    }

    /// The four overwrite cases the acceptance server serves (d3).
    #[test]
    fn the_overwrites_decide_in_discords_order() {
        // #dev-log: nothing overwritten.
        assert!(discord_can_post(&facts(BOTH)));
        // #releases: @everyone denies Send, the bot's role allows it.
        assert!(discord_can_post(&PermissionFacts {
            everyone_overwrite: Overwrite {
                allow: 0,
                deny: SEND_MESSAGES
            },
            roles_overwrite: Overwrite {
                allow: SEND_MESSAGES,
                deny: 0
            },
            ..facts(BOTH)
        }));
        // #locked: a member overwrite denies the bot Send.
        assert!(!discord_can_post(&PermissionFacts {
            member_overwrite: Overwrite {
                allow: 0,
                deny: SEND_MESSAGES
            },
            ..facts(BOTH)
        }));
        // #hidden: @everyone denies View.
        assert!(!discord_can_post(&PermissionFacts {
            everyone_overwrite: Overwrite {
                allow: 0,
                deny: VIEW_CHANNEL
            },
            ..facts(BOTH)
        }));
    }

    /// L1: the bypass. Both forms of it pass every denial.
    #[test]
    fn the_owner_and_an_administrator_pass_every_denial() {
        let denied = Overwrite {
            allow: 0,
            deny: VIEW_CHANNEL | SEND_MESSAGES,
        };
        for bypass in [
            PermissionFacts {
                base: ADMINISTRATOR,
                ..PermissionFacts::default()
            },
            PermissionFacts {
                is_owner: true,
                ..PermissionFacts::default()
            },
        ] {
            assert!(discord_can_post(&PermissionFacts {
                everyone_overwrite: denied,
                roles_overwrite: denied,
                member_overwrite: denied,
                ..bypass
            }));
        }
    }
}
