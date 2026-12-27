//! The integration doors (DESIGN [REF] Driving Ports; ADR-EIP-005 decisions
//! 2 and 4). Every door answers the uniform 404 to a caller without the right
//! (SC-6), decided by the use-case before anything else.
//!
//! - `GET /admin/instance/integrations`: the instance integrations page
//!   (instance admins, US-IIS-01): where the instance key comes from (I-25),
//!   the secrets key's state with Generate or Move, Slack's manifest and
//!   addresses with a secrets key (I-5, I-29), Matrix's line and the activity.
//! - `POST /admin/instance/integrations/secrets-key`: Generate (US-IIS-02),
//!   where it applies; anywhere else it changes nothing and answers the page.
//! - `GET`/`POST /admin/instance/integrations/secrets-key/replace`: I-23 over
//!   the credentials a replacement seals again, and the replacement itself
//!   (US-IIS-07); the `GET` only reads, and the `POST` seals every stored
//!   credential again under a new key or changes nothing at all.
//! - `GET /admin/instance/integrations/secrets-key/start-over`: I-28 over the
//!   credentials this Foundry cannot open, with the I-28a Confirmation it asks
//!   her to type (US-IIS-07); answered only where the stored key cannot be
//!   opened and no running Foundry server still opens it, and it only reads.
//! - `GET`/`POST /admin/instance/integrations/slack/confirm`: I-14 for the app
//!   an instance admin submitted while workspaces are still connected through
//!   the app in effect, with the count it costs them and the one control that
//!   saves it (US-IIS-05); the `GET` only reads, and the `POST` applies it
//!   only for the admin who submitted it and only inside the ten minutes it
//!   is held.
//! - `GET /workspace/integrations`: the Slack connection (K-1), what is
//!   missing (K-2, K-20) or Add to Slack, and the activity list (R-4).
//! - `POST /workspace/integrations/matrix`: connects Matrix (admins,
//!   ADR-EIP-006 decision 1): the homeserver's address must be `https` and
//!   pass the outbound address policy before anything is contacted, and
//!   `whoami` must accept the bot's token; only then is the token sealed for
//!   its connection row and saved. Anything else saves nothing and says why.
//! - `GET /workspace/integrations/slack/setup`: the manifest page (DD-9).
//! - `GET /workspace/integrations/slack/install`: keeps a fresh state in the
//!   session and sends the admin to Slack's approval screen.
//! - `GET /workspace/integrations/slack/return`: takes the state back out
//!   (single use), and only for a matching, fresh state exchanges the code,
//!   seals the bot token for its connection row and saves the connection.
//!   Anything else shows K-3 and stores nothing.
//! - `GET /team/{t}/project/{p}/integrations`: the project's routes with their
//!   K-9 status (Manage).
//! - `GET …/integrations/routes/new?kind=slack`: the route form, its channel
//!   picker listing the channels Foundry can post to, or K-4 without a
//!   connection (Manage).
//! - `POST …/integrations/routes/preview`: the form again with the message the
//!   route would send for the project's newest issue, from the one `compose`
//!   the worker sends with; asks Slack nothing, writes nothing (DDR-25).
//! - `POST …/integrations/routes/test`: exactly one K-7 message to the entered
//!   channel, no row written, six a minute per person (DDR-25, R-5); only to
//!   a channel Slack lists among those Foundry can post to, as Save checks,
//!   else Save's answer and nothing posted.
//! - `POST …/integrations/routes`: checks the channel with Slack, then saves
//!   the route and its audit record; sends nothing (DDR-25). A channel shared
//!   with another organisation is saved only with the K-6 tick. A Matrix
//!   route first brings the bot into the room (`DestinationEnrolment`) and
//!   reads it: a room the bot cannot join, or an encrypted one (which the
//!   bot leaves again), is explained and no route is saved (ADR-EIP-006
//!   decision 2).
//! - `POST …/integrations/routes/test` with a saved Matrix route's
//!   `route_id`: the K-7 message to its room, as a fresh transaction.
//! - `GET …/integrations/routes/{route_id}/history`: every delivery of the
//!   route, newest first, in Foundry's words (US-EIP-05, Manage).
//! - `POST …/integrations/routes/{route_id}/pause` and `…/resume`: pause
//!   (its waiting deliveries skipped, DD-8) or resume (receives what happens
//!   from now, DDR-27; a refusal's stop cleared) the route, audited; asking
//!   for what is already so changes nothing (Manage).
//! - `GET`/`POST …/integrations/routes/{route_id}/edit`: the route form for
//!   the route, and its save: events, content level and lanes (Manage).
//! - `GET …/integrations/routes/{route_id}/delete`: the delete question; its
//!   `POST` deletes the route and what it was waiting to send, never a
//!   message already posted (Manage). A deleted Matrix route's bot leaves its
//!   room when no other route of the workspace uses it; a leave the
//!   homeserver refuses goes to the log and never undoes the delete.
//! - `GET /workspace/integrations/slack/disconnect`: the disconnect question,
//!   counting the routes that stop (admins); its `POST` disconnects: the
//!   connection's credential is forgotten and what its routes waited to send
//!   is skipped, in one transaction, and only then is Slack asked to withdraw
//!   Foundry's access (`apps.uninstall`), so a Slack failure never leaves the
//!   credential stored. Works without scripting; CSRF-protected.
//! - `GET`/`POST /workspace/integrations/matrix/disconnect`: the same door
//!   for Matrix (user decision 2026-10-25): the bot's access token is
//!   forgotten and the routes pause; the bot stays in its rooms.
//! - `POST /workspace/integrations/discord/test`: Test connection for the
//!   workspace's saved Discord bot (admins, discord-test-connection D1): it
//!   asks Discord who the bot is and whether it is still in the stored
//!   server, answers the integrations page with the words of what came back,
//!   and posts and writes nothing.
//! - `POST /integrations/slack/events`: Slack's Events API (DDR-11,
//!   ADR-EIP-005 decision 6), a machine post with no session, believed only
//!   when Slack signed it (401 otherwise): it answers Slack's address check
//!   with its challenge, and the Foundry app's removal from a connected Slack
//!   workspace (`app_uninstalled`, `tokens_revoked`) turns that connection
//!   lost and tells its admins once. Anything else is acknowledged and
//!   changes nothing.
//!
//! On a connection this Foundry cannot read (DD-2, judged per connection),
//! every route write and Send test answers K-19 for its kind and writes
//! nothing; Disconnect and Matrix's Replace token stay open as repairs, and
//! the Slack disconnect question carries R-13 in place of its last sentence.

mod discord_setup;
mod discord_test;
pub mod instance;
pub mod instance_page_state;
mod matrix_setup;
mod route_door;
mod route_form;
mod route_form_page;
mod route_line;
mod routes;
pub mod secrets_key;
mod slack_setup;
mod workspace;
mod workspace_page;

pub use discord_setup::connect_discord;
/// K-D1 to K-D3 in the words the connect page gives them: the operator
/// command answers a refusal with the same sentence (ADR-EIP-008 Copy).
pub(crate) use discord_setup::refusal_words as discord_refusal_words;
pub(crate) use discord_test::cli_refusal_words as discord_test_refusal_words;
pub use discord_test::test_discord;
pub use instance::{
    confirm_slack_app, generate_secrets_key, move_to_secrets_key, remove_slack_app, save_slack_app,
    show_instance, show_slack_confirm, show_slack_remove, INSTANCE_PATH, MOVE_PATH, REPLACE_PATH,
    SECRETS_KEY_PATH, SLACK_APP_PATH, SLACK_CONFIRM_PATH, SLACK_REMOVE_PATH, START_OVER_PATH,
};
pub(crate) use matrix_setup::test_refusal_words as matrix_test_refusal_words;
pub use matrix_setup::{connect_matrix, test_matrix};
pub use routes::{
    create_route, delete_route, edit_route, pause_route, preview_route, resume_route, send_test,
    show_delete_route, show_edit_route, show_new_route, show_project, show_route_history,
    NewRouteQuery,
};
pub use secrets_key::{
    replace_secrets_key, show_secrets_key_replace, show_secrets_key_start_over,
    start_over_secrets_key,
};
pub use slack_setup::{
    finish_slack_install, show_slack_setup, slack_events, start_slack_install, SlackReturn,
};
pub(crate) use workspace::lost_words;
pub use workspace::{
    disconnect_discord, disconnect_matrix, disconnect_slack, show_discord_disconnect,
    show_matrix_disconnect, show_slack_disconnect, show_workspace,
};

use crate::bootstrap::{resource_not_found_page, SessionUser};
use crate::csrf::response_with_optional_cookie;
use crate::integrations::slack;
use crate::AppState;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use foundry_integrations::ChannelKind;
use foundry_services::integrations::{IntegrationError, UnreadableConnections};
use foundry_services::{Principal, Services};
use tower_sessions::Session;

/// The target of the doors' log events: this module's path, which the events
/// carried before the doors moved into submodules, so log filters and
/// searches on it keep matching.
const LOG_TARGET: &str = "foundry_app::integrations::handlers";

pub const WORKSPACE_PATH: &str = "/workspace/integrations";
pub const SETUP_PATH: &str = "/workspace/integrations/slack/setup";
pub const INSTALL_PATH: &str = "/workspace/integrations/slack/install";
pub const RETURN_PATH: &str = slack::RETURN_PATH;
pub const DISCONNECT_PATH: &str = "/workspace/integrations/slack/disconnect";
pub const MATRIX_DISCONNECT_PATH: &str = "/workspace/integrations/matrix/disconnect";
pub const MATRIX_CONNECT_PATH: &str = "/workspace/integrations/matrix";
/// Test connection: the saved bot is checked at its homeserver; nothing is posted.
pub const MATRIX_TEST_PATH: &str = "/workspace/integrations/matrix/test";
/// Discord's three workspace-admin doors (ADR-EIP-008 d2;
/// discord-test-connection D1).
pub const DISCORD_CONNECT_PATH: &str = "/workspace/integrations/discord";
pub const DISCORD_DISCONNECT_PATH: &str = "/workspace/integrations/discord/disconnect";
/// Test connection: the saved bot is checked at Discord; nothing is posted.
pub const DISCORD_TEST_PATH: &str = "/workspace/integrations/discord/test";

/// K-D1 (ADR-EIP-008 d2, ratified by the user on 2026-12-22): the same words
/// on the web page and in the CLI.
pub const DISCORD_TOKEN_REFUSED: &str = "Discord did not accept this token";
/// K-D2 (ratified 2026-12-22).
pub const DISCORD_TOKEN_IS_A_PERSON: &str = "That token belongs to a person, not a bot. Create a bot in your Discord application and use its token.";
/// K-D3 (ratified 2026-12-22); the add-bot link goes below it.
pub const DISCORD_NOT_IN_SERVER: &str = "The bot is not in that server. Add it with the link below";
/// The words of the add-bot link K-D3 names.
pub const ADD_THE_BOT: &str = "Add the Foundry bot to your server";
/// Discord answered nothing usable, or the outbound address policy refused the
/// API address: nothing is saved, as for an unreachable homeserver.
pub const DISCORD_UNREACHABLE: &str = "Foundry could not reach Discord. Nothing was saved.";
/// The Discord connection could not be saved (another server is connected).
pub const DISCORD_NOT_CONNECTED: &str = "Discord was not connected. Nothing changed.";

/// US-EIP-08: the homeserver answered and refused the bot's token.
pub const MATRIX_TOKEN_REFUSED: &str =
    "The homeserver did not accept this access token. Nothing was saved.";
/// US-EIP-08, for the entered `{homeserver}`.
pub const MATRIX_UNREACHABLE: &str = "Foundry could not reach {homeserver}. Nothing was saved.";
/// UI-6 (R-1): the outbound address policy refused the address.
pub const ADDRESS_REFUSED: &str =
    "Foundry will not send to this address. An instance operator can allow it.";
/// The Matrix connection could not be saved (another homeserver is connected).
pub const MATRIX_NOT_CONNECTED: &str = "Matrix was not connected. Nothing changed.";
/// K-14, for the bot `{bot}` and the room `{room}`.
pub const INVITE_THE_BOT: &str =
    "Invite {bot} to {room} in your Matrix client first, then try again.";
/// K-15, for the room `{room}`.
pub const ROOM_ENCRYPTED: &str = "{room} is end-to-end encrypted. Foundry's bot cannot post to encrypted rooms yet. Choose an unencrypted room.";
/// US-EIP-09: the saved route's room, its name and its members.
pub const BOT_IN_ROOM: &str = "Foundry is in {room} (room \"{name}\", {members} members)";

/// K-3.
pub const NOT_CONNECTED: &str = "Slack was not connected. Nothing changed.";
/// US-EIP-06 example 5, for the `{approved}` Slack workspace when the
/// connection is to `{connected}`.
pub const OTHER_SLACK_WORKSPACE: &str =
    "This is a different Slack workspace ({approved}). Routes stay paused. Reconnect to {connected}, or disconnect.";
/// K-4.
pub const NO_CHAT_CONNECTION: &str =
    "This workspace has no chat connection yet. Ask a workspace admin to connect Slack, Matrix or Discord.";
/// K-19, for the connection's `{kind}` (DD-2; R-2).
pub const UNAVAILABLE: &str = "{kind} is unavailable: this Foundry cannot read its saved connection. An instance operator needs to check the secrets key.";
/// R-13, for the Slack workspace's name in the possessive, `{owner}`: the
/// disconnect question's last sentence on a connection this Foundry cannot
/// read (DD-2 amended 2026-10-27).
pub const CANNOT_REMOVE_ACCESS: &str =
    "Foundry cannot remove its access to {owner} Slack: remove the Foundry app in Slack by hand.";
/// R-5.
pub const TOO_MANY_TESTS: &str = "Too many test messages. Try again in a minute.";
/// The channel picker's note on private channels (US-EIP-02 example 2).
pub const PRIVATE_CHANNELS: &str =
    "Private channels appear here after someone runs /invite @Foundry in them.";
pub const TEST_SENT: &str = "Test message sent.";
/// K-D4 (ADR-EIP-008 d3): Discord's other channel types are refused on save.
pub const DISCORD_WRONG_CHANNEL_TYPE: &str = "Foundry posts to text and announcement channels only";
pub const CANNOT_POST: &str = "Foundry cannot post to that channel. Choose another.";
/// K-5, for the chosen `{destination}`.
pub const AUDIENCE: &str =
    "Everyone who can read {destination} will see what this route sends. Foundry cannot check who that is.";
/// US-EIP-07's delete question, for the route to `{destination}`.
pub const DELETE_QUESTION: &str =
    "Delete the route to {destination}? {project} stops posting there. Messages already in {kind} stay.";
/// K-6, for the chosen `{destination}`.
pub const SHARED_CHANNEL: &str =
    "{destination} is shared with another organisation. Tick to confirm that is intended.";

/// The signed-in caller as the use-cases see them.
pub(super) struct Caller {
    user: SessionUser,
    services: Services,
}

impl Caller {
    /// The signed-in caller, or the answer to give instead: a signed-out
    /// visitor is sent to sign in; a session store error is the uniform 404
    /// (ADR-002 as amended 2026-12-22).
    async fn of(state: &AppState, session: &Session) -> Result<Self, Response> {
        let user = crate::session::require_signed_in(session).await?;
        Ok(Self {
            user,
            services: Services::new(state.store.clone()),
        })
    }

    /// The caller when they are an admin of their workspace; else signing in,
    /// or the uniform not-found page.
    async fn admin(state: &AppState, session: &Session) -> Result<Self, Response> {
        let caller = Self::of(state, session).await?;
        caller
            .services
            .require_workspace_admin(&caller.principal())
            .await
            .map_err(refusal)?;
        Ok(caller)
    }

    fn principal(&self) -> Principal {
        Principal::Human {
            user_id: self.user.user_id,
            workspace_id: self.user.workspace_id,
        }
    }

    /// Which of the caller's workspace's saved connections this Foundry
    /// cannot read (DD-2, judged per connection). None, and nothing read,
    /// when the boot probe proved every stored credential's key.
    async fn unreadable_connections(
        &self,
        state: &AppState,
    ) -> Result<UnreadableConnections, IntegrationError> {
        let integrations = state.integrations.current();
        if integrations.every_credential_opens() {
            return Ok(UnreadableConnections::default());
        }
        self.services
            .unreadable_connections(&self.principal(), &*integrations)
            .await
    }

    async fn nav(&self, state: &AppState, csrf: String) -> crate::nav::NavContext {
        let is_instance_admin =
            crate::nav::resolve_is_instance_admin(state, self.user.user_id).await;
        crate::nav::NavContext::home_for(
            state,
            self.user.user_id,
            self.user.workspace_id,
            is_instance_admin,
            csrf,
        )
        .await
    }
}

/// A signed-out visitor goes to sign in, as from any page that needs a
/// session (the shipped `redirect_to("/sign-in")`: 303, `Location: /sign-in`).
/// The uniform not-found (SC-6) is for signed-in people without the right.
/// A connection write the seal fence refused is sealed and tried once more,
/// after a reload (ADR-IIS-004 rule 2).
const CONNECT_ATTEMPTS: usize = 2;

/// This server's integrations rebuilt from `integrations` over the stored
/// rows as they are now, and installed: the serving server's rebuild after
/// its own instance write, or after the seal fence found a newer key.
async fn reinstall(state: &AppState, integrations: &crate::integrations::Integrations) {
    let store =
        crate::integrations::store_capabilities::StoreCapabilities::new(state.store.clone());
    state
        .integrations
        .install(integrations.reboot(&*store).await);
}

pub(super) fn refusal(err: IntegrationError) -> Response {
    if let IntegrationError::Store(err) = err {
        tracing::error!(error = %err, "integrations: store read failed");
        return internal_error();
    }
    resource_not_found_page()
}

/// K-19 for a connection of `kind`.
pub(super) fn unavailable_words(kind: ChannelKind) -> String {
    UNAVAILABLE.replace("{kind}", kind.display_name())
}

pub(super) fn internal_error() -> Response {
    (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response()
}

pub(super) fn render(
    rendered: Result<String, askama::Error>,
    set_cookie: Option<String>,
) -> Response {
    render_with(StatusCode::OK, rendered, set_cookie)
}

pub(super) fn render_with(
    status: StatusCode,
    rendered: Result<String, askama::Error>,
    set_cookie: Option<String>,
) -> Response {
    match rendered {
        Ok(html) => response_with_optional_cookie(status, Html(html).into_response(), set_cookie),
        Err(err) => {
            tracing::error!(error = %err, "integrations: render failed");
            internal_error()
        }
    }
}
