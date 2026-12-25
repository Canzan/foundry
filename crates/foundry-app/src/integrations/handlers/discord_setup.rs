//! Discord's setup: connecting the bot to one server (ADR-EIP-008 d2).
//!
//! The door checks both facts before it writes anything: Discord must accept
//! the token AND answer a bot (`GET /users/@me`), and the bot must be in the
//! server the admin named (`GET /guilds/{server}`). Only then is the token
//! sealed for its connection row and the connection saved. Every refusal
//! leaves the workspace exactly as it was.

use super::workspace::workspace_page;
use super::{
    reinstall, Caller, CONNECT_ATTEMPTS, DISCORD_NOT_CONNECTED, DISCORD_NOT_IN_SERVER,
    DISCORD_TOKEN_IS_A_PERSON, DISCORD_TOKEN_REFUSED, DISCORD_UNREACHABLE, LOG_TARGET,
    WORKSPACE_PATH,
};
use crate::integrations::credential_slot;
use crate::integrations::discord::{authorize_url, ConnectRefusal};
use crate::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Redirect, Response};
use axum::Form;
use foundry_services::integrations::DiscordLogin;
use foundry_store::integrations::ConnectionWriteOutcome;
use tower_sessions::Session;

/// What a Discord door tells the admin: the words, and the add-bot link to
/// put under them when Foundry knows which application to install (K-D3).
/// One carrier for both doors — connect and Test connection — so the pair is
/// declared once (discord-test-connection D8).
pub(super) struct DiscordNotice {
    pub(super) words: String,
    pub(super) add_bot: Option<String>,
}

/// `POST /workspace/integrations/discord` (workspace admins; anyone else gets
/// the uniform not-found page): bot token and server ID.
pub async fn connect_discord(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Form(fields): Form<Vec<(String, String)>>,
) -> Response {
    let caller = match Caller::admin(&state, &session).await {
        Ok(caller) => caller,
        Err(response) => return response,
    };
    let field = |name: &str| {
        fields
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.trim().to_string())
            .unwrap_or_default()
    };
    let (server_id, token) = (field("server_id"), field("bot_token"));
    let refused = match save_discord(&state, &caller, &server_id, token).await {
        Ok(()) => return Redirect::to(WORKSPACE_PATH).into_response(),
        Err(refused) => refused,
    };
    workspace_page(
        &state,
        &caller,
        &headers,
        Some(&refused.words),
        refused.add_bot,
    )
    .await
}

/// Check the token and the server at Discord, seal the token for its row and
/// save the connection; else the words that say why nothing was saved. When
/// the seal fence finds a newer sealing key, the integrations are rebuilt and
/// the token sealed and saved once more (ADR-IIS-004 rule 2).
async fn save_discord(
    state: &AppState,
    caller: &Caller,
    server_id: &str,
    token: String,
) -> Result<(), DiscordNotice> {
    let plain = |words: &str| DiscordNotice {
        words: words.to_string(),
        add_bot: None,
    };
    let integrations = state.integrations.current();
    if integrations.sealing_box().is_none() {
        return Err(plain(DISCORD_NOT_CONNECTED));
    }
    let token = secrecy::SecretString::from(token);
    let bot = integrations.discord_bot_with(token.clone());
    let identity = bot.whoami().await.map_err(|refusal| {
        tracing::warn!(target: LOG_TARGET, reason = ?refusal, "discord connect: not connected");
        plain(refusal_words(refusal))
    })?;
    // K-D3 only once the application is known: the link installs THIS
    // Foundry's bot (ADR-EIP-008 d2).
    let server = bot.server(server_id).await.map_err(|refusal| {
        tracing::warn!(target: LOG_TARGET, reason = ?refusal, "discord connect: server refused");
        DiscordNotice {
            words: refusal_words(refusal).to_string(),
            add_bot: (refusal == ConnectRefusal::NotInServer)
                .then(|| authorize_url(&identity.application_id)),
        }
    })?;
    let principal = caller.principal();
    let connection_id = caller
        .services
        .discord_connection_id(&principal)
        .await
        .map_err(|_| plain(DISCORD_NOT_CONNECTED))?;
    let login = DiscordLogin {
        server_id: server.id,
        server_name: server.name,
        bot_user_id: identity.user_id,
        app_id: identity.application_id,
    };
    for _ in 0..CONNECT_ATTEMPTS {
        let integrations = state.integrations.current();
        let secrets = integrations
            .sealing_box()
            .ok_or_else(|| plain(DISCORD_NOT_CONNECTED))?;
        let sealed = secrets
            .seal(&token, &credential_slot(connection_id))
            .map_err(|_| plain(DISCORD_NOT_CONNECTED))?;
        let sealed_under = integrations.sealed_under();
        match caller
            .services
            .connect_discord(
                &principal,
                login.clone(),
                connection_id,
                sealed,
                sealed_under,
                state.clock.now(),
            )
            .await
        {
            Ok(ConnectionWriteOutcome::Connected | ConnectionWriteOutcome::Reconnected) => {
                return Ok(())
            }
            Ok(ConnectionWriteOutcome::StaleKey) => reinstall(state, &integrations).await,
            _ => break,
        }
    }
    Err(plain(DISCORD_NOT_CONNECTED))
}

/// ADR-EIP-008 d2's refusals, in the words the user ratified on 2026-12-22:
/// one owner for the web door and the operator command alike (K-D1).
pub(crate) fn refusal_words(refusal: ConnectRefusal) -> &'static str {
    match refusal {
        ConnectRefusal::TokenRefused => DISCORD_TOKEN_REFUSED,
        ConnectRefusal::NotABot => DISCORD_TOKEN_IS_A_PERSON,
        ConnectRefusal::NotInServer => DISCORD_NOT_IN_SERVER,
        ConnectRefusal::Address | ConnectRefusal::Unreachable => DISCORD_UNREACHABLE,
    }
}
