//! Which of a workspace's saved connections this Foundry cannot read (DD-2).

/// Which of a workspace's saved connections this Foundry cannot read (DD-2,
/// judged per connection: another workspace's keys say nothing of these).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UnreadableConnections {
    pub slack: bool,
    pub matrix: bool,
    pub discord: bool,
}
