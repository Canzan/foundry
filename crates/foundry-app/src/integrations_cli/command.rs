//! One parsed `foundry integrations` command, ready to run against the live
//! database. Parsing lives beside the usage text in the module above; this
//! type is only what a parsed command *is*, and how it names itself.

use super::{perform, ChangeKind, ProjectScope};
use crate::admin_cli::run_with_store;
use foundry_integrations::{EmailScope, EventKind};
use uuid::Uuid;

/// A parsed command, ready to run against the live database.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Command {
    WorkspaceStatus {
        workspace: String,
        email: String,
    },
    /// The bot token is read from standard input, never from the arguments.
    MatrixConnect {
        workspace: String,
        email: String,
        homeserver: String,
    },
    MatrixTest {
        workspace: String,
        email: String,
    },
    /// The bot token is read from standard input, never from the arguments
    /// (ADR-EIP-008 d2: the server the bot is in is named, the token is not).
    DiscordConnect {
        workspace: String,
        email: String,
        server: String,
    },
    /// With `channel`, one test message goes to that channel.
    DiscordTest {
        workspace: String,
        email: String,
        channel: Option<String>,
    },
    /// The Slack app's client secret and signing secret are read from standard
    /// input, one per line; a blank line keeps the saved secret.
    SlackAppSave {
        email: String,
        client_id: String,
    },
    /// Generate the secrets key, or move stored credentials under it: whichever
    /// the instance's key mode needs. Changes nothing when a key is already stored.
    SecretsKeyCreate {
        email: String,
    },
    Disconnect {
        kind: String,
        workspace: String,
        email: String,
        confirmed: bool,
    },
    EmailList {
        email: String,
    },
    EmailSave {
        email: String,
        project: Uuid,
        event: EventKind,
        scope: EmailScope,
    },
    EmailStop {
        email: String,
        project: Uuid,
        event: String,
    },
    /// A Matrix route: the room is joined and read, and saved only when it is
    /// unencrypted. A Slack route needs a channel the bot can post to; a channel
    /// shared with another organisation needs `shared_confirmed`.
    RouteCreate {
        scope: ProjectScope,
        kind: String,
        destination: String,
        events: Vec<String>,
        content_level: String,
        lanes: Vec<String>,
        shared_confirmed: bool,
        email: String,
    },
    RouteList {
        scope: ProjectScope,
        email: String,
    },
    RouteHistory {
        scope: ProjectScope,
        route: Uuid,
        email: String,
    },
    RouteChange {
        scope: ProjectScope,
        route: Uuid,
        action: ChangeKind,
        email: String,
    },
}

impl Command {
    /// The command's name as its messages print it.
    pub(super) fn name(&self) -> &'static str {
        match self {
            Command::WorkspaceStatus { .. } => "foundry integrations workspace status",
            Command::MatrixConnect { .. } => "foundry integrations matrix connect",
            Command::MatrixTest { .. } => "foundry integrations matrix test",
            Command::DiscordConnect { .. } => "foundry integrations discord connect",
            Command::DiscordTest { .. } => "foundry integrations discord test",
            Command::SecretsKeyCreate { .. } => "foundry integrations secrets-key create",
            Command::SlackAppSave { .. } => "foundry integrations slack app save",
            Command::Disconnect { .. } => "foundry integrations disconnect",
            Command::EmailList { .. } => "foundry integrations email list",
            Command::EmailSave { .. } => "foundry integrations email save",
            Command::RouteCreate { .. } => "foundry integrations route create",
            Command::EmailStop { .. } => "foundry integrations email stop",
            Command::RouteList { .. } => "foundry integrations route list",
            Command::RouteHistory { .. } => "foundry integrations route history",
            Command::RouteChange { action, .. } => match action {
                ChangeKind::Pause => "foundry integrations route pause",
                ChangeKind::Resume => "foundry integrations route resume",
                ChangeKind::Delete => "foundry integrations route delete",
                ChangeKind::Edit { .. } => "foundry integrations route edit",
            },
        }
    }

    pub(super) fn execute(self) -> i32 {
        let name = self.name();
        run_with_store(name, move |store| async move { perform(self, store).await })
    }
}
