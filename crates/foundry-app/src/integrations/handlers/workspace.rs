//! The workspace integrations page and the disconnect doors, Slack's and
//! Matrix's (K-1, K-2, K-20, R-4, US-EIP-07).

use super::workspace_page::{DiscordConnected, WorkspacePage};
use super::{
    internal_error, refusal, render, unavailable_words, Caller, ADD_THE_BOT, CANNOT_REMOVE_ACCESS,
    DISCONNECT_PATH, DISCORD_CONNECT_PATH, DISCORD_DISCONNECT_PATH, DISCORD_TEST_PATH, LOG_TARGET,
    MATRIX_CONNECT_PATH, MATRIX_DISCONNECT_PATH, MATRIX_TEST_PATH, WORKSPACE_PATH,
};
use crate::csrf::ensure_csrf_cookie;
use crate::integrations::no_connection::{ConnectionWords, NoConnectionCause, Viewer};
use crate::integrations::{DiscordOffer, MatrixOffer, SlackOffer};
use crate::AppState;
use askama::Template;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Redirect, Response};
use foundry_integrations::{ChannelKind, ConnectionLostNotice, ReasonCode};
use foundry_services::integrations::{LostConnection, WorkspaceIntegrations};
use foundry_store::integrations::{DisconnectOutcome, DisconnectPreview};
use tower_sessions::Session;

#[derive(Template)]
#[template(path = "integrations/slack_disconnect.html")]
struct DisconnectPage {
    nav: crate::nav::NavContext,
    csrf: String,
    /// "Slack" or "Matrix".
    kind: &'static str,
    question: String,
    disconnect_path: &'static str,
    workspace_path: &'static str,
}

pub async fn show_workspace(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
) -> Response {
    let caller = match Caller::of(&state, &session).await {
        Ok(caller) => caller,
        Err(refusal) => return refusal,
    };
    workspace_page(&state, &caller, &headers, None, None).await
}

pub async fn show_slack_disconnect(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
) -> Response {
    show_disconnect(&state, &session, &headers, ChannelKind::Slack).await
}

pub async fn show_matrix_disconnect(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
) -> Response {
    show_disconnect(&state, &session, &headers, ChannelKind::Matrix).await
}

pub async fn show_discord_disconnect(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
) -> Response {
    show_disconnect(&state, &session, &headers, ChannelKind::Discord).await
}

/// The disconnect question for the workspace's connection of `kind`
/// (admins; anyone else gets the uniform not-found page).
async fn show_disconnect(
    state: &AppState,
    session: &Session,
    headers: &HeaderMap,
    kind: ChannelKind,
) -> Response {
    let caller = match Caller::of(state, session).await {
        Ok(caller) => caller,
        Err(refusal) => return refusal,
    };
    let preview = match caller
        .services
        .disconnect_preview(&caller.principal(), kind.wire_name())
        .await
    {
        Ok(Some(preview)) => preview,
        Ok(None) => return Redirect::to(WORKSPACE_PATH).into_response(),
        Err(err) => return refusal(err),
    };
    let unreadable = match caller.unreadable_connections(state).await {
        Ok(unreadable) => unreadable,
        Err(err) => return refusal(err),
    };
    let (csrf, set_cookie) = ensure_csrf_cookie(state, headers);
    let page = DisconnectPage {
        nav: caller.nav(state, csrf.clone()).await,
        csrf,
        kind: kind.display_name(),
        question: disconnect_question(kind, &preview, unreadable.slack),
        disconnect_path: disconnect_path(kind),
        workspace_path: WORKSPACE_PATH,
    };
    render(page.render(), set_cookie)
}

fn disconnect_path(kind: ChannelKind) -> &'static str {
    match kind {
        ChannelKind::Matrix => MATRIX_DISCONNECT_PATH,
        ChannelKind::Discord => DISCORD_DISCONNECT_PATH,
        _ => DISCONNECT_PATH,
    }
}

/// The workspace's connection of `kind` disconnected (admins; anyone else
/// gets the uniform not-found page): its credential forgotten and its routes
/// paused, in one transaction.
async fn disconnect(
    state: &AppState,
    session: &Session,
    kind: ChannelKind,
) -> Result<DisconnectOutcome, Response> {
    let caller = Caller::of(state, session).await?;
    caller
        .services
        .disconnect(&caller.principal(), kind.wire_name(), state.clock.now())
        .await
        .map_err(refusal)
}

/// The Matrix disconnect: nothing is asked of the homeserver (the bot stays
/// in its rooms).
pub async fn disconnect_matrix(State(state): State<AppState>, session: Session) -> Response {
    match disconnect(&state, &session, ChannelKind::Matrix).await {
        Ok(_) => Redirect::to(WORKSPACE_PATH).into_response(),
        Err(response) => response,
    }
}

/// The Discord disconnect (ADR-EIP-008 d2): Foundry forgets the bot's token.
/// Discord is asked nothing — the bot stays in the server until an admin
/// removes it there, and no gateway connection exists to close (d9).
pub async fn disconnect_discord(State(state): State<AppState>, session: Session) -> Response {
    match disconnect(&state, &session, ChannelKind::Discord).await {
        Ok(_) => Redirect::to(WORKSPACE_PATH).into_response(),
        Err(response) => response,
    }
}

/// The Slack disconnect: Foundry forgets the credential first, then asks
/// Slack to withdraw the access it granted, so a Slack failure only goes to
/// the log.
pub async fn disconnect_slack(State(state): State<AppState>, session: Session) -> Response {
    let outcome = match disconnect(&state, &session, ChannelKind::Slack).await {
        Ok(outcome) => outcome,
        Err(response) => return response,
    };
    if let DisconnectOutcome::Disconnected {
        connection_id,
        sealed_credential,
        ..
    } = outcome
    {
        let withdrawn = state
            .integrations
            .current()
            .withdraw_slack_access(connection_id, sealed_credential)
            .await;
        if !withdrawn {
            tracing::warn!(
                target: LOG_TARGET,
                reason = "apps_uninstall",
                "slack disconnect: Slack did not withdraw Foundry's access; the credential is forgotten"
            );
        }
    }
    Redirect::to(WORKSPACE_PATH).into_response()
}

/// US-EIP-07's disconnect question: "Disconnect Slack? 3 routes in 2
/// projects stop posting. Foundry's access to Canzan Labs' Slack is removed."
/// For Matrix (DIST-25): "… Foundry forgets the bot's access token." For a
/// Slack connection this Foundry cannot read (`slack_unreadable`), R-13 in
/// place of the last sentence: without the token Slack cannot be asked.
fn disconnect_question(
    kind: ChannelKind,
    preview: &DisconnectPreview,
    slack_unreadable: bool,
) -> String {
    let count = |n: i64, noun: &str| {
        if n == 1 {
            format!("1 {noun}")
        } else {
            format!("{n} {noun}s")
        }
    };
    let verb = if preview.routes == 1 { "stops" } else { "stop" };
    let consequence = match kind {
        ChannelKind::Matrix => "Foundry forgets the bot's access token.".to_string(),
        // ADR-EIP-008's ratified Copy, 2026-12-22.
        ChannelKind::Discord => "Foundry forgets the bot's token.".to_string(),
        _ => {
            let owner = if preview.label.ends_with('s') {
                format!("{}'", preview.label)
            } else {
                format!("{}'s", preview.label)
            };
            if slack_unreadable {
                CANNOT_REMOVE_ACCESS.replace("{owner}", &owner)
            } else {
                format!("Foundry's access to {owner} Slack is removed.")
            }
        }
    };
    format!(
        "Disconnect {}? {} in {} {verb} posting. {consequence}",
        kind.display_name(),
        count(preview.routes, "route"),
        count(preview.projects, "project"),
    )
}

pub(super) async fn workspace_page(
    state: &AppState,
    caller: &Caller,
    headers: &HeaderMap,
    notice: Option<&str>,
    add_bot: Option<String>,
) -> Response {
    let WorkspaceIntegrations {
        slack,
        slack_lost,
        matrix,
        discord,
        discord_lost,
        activity,
    } = match caller
        .services
        .workspace_integrations(&caller.principal())
        .await
    {
        Ok(view) => view,
        Err(err) => return refusal(err),
    };
    let unreadable = match caller.unreadable_connections(state).await {
        Ok(unreadable) => unreadable,
        Err(err) => return refusal(err),
    };
    let integrations = state.integrations.current();
    let offer = integrations.slack_offer(unreadable);
    let matrix_offer = integrations.matrix_offer(unreadable);
    let discord_offer = integrations.discord_offer(unreadable);
    let reconnect = slack_lost.is_some();
    let slack = slack.or_else(|| slack_lost.map(|lost| lost_words(ChannelKind::Slack, &lost)));
    // WO d6: who owns this workspace, read for the owner line and its Change
    // link. The acting workspace is the session's, as every read here is.
    let owner = match state.store.workspace_owner(caller.user.workspace_id).await {
        Ok(owner) => owner,
        Err(err) => {
            tracing::error!(%err, "workspace_owner read failed for the integrations page");
            return internal_error();
        }
    };
    let owner = owner.map(|person| person.display_name);
    // ADR-EIP-008's Copy joins the stored server name to that owner.
    let discord_lost = discord_lost.map(|lost| lost_words(ChannelKind::Discord, &lost));
    let discord = discord
        .as_ref()
        .map(|line| DiscordConnected::of(line, owner.as_deref(), discord_lost));
    let (csrf, set_cookie) = ensure_csrf_cookie(state, headers);
    let nav = caller.nav(state, csrf.clone()).await;
    // The services view above answers only a workspace admin, so the
    // workspace's own links are this viewer's; whether this Foundry's setup
    // is too is the nav's fact, fail-closed (US-IIS-04).
    let viewer = Viewer::new(true, nav.is_instance_admin);
    // W-2 and W-3 only: a connection the workspace can make, has lost, or
    // this Foundry cannot read keeps the page's own arms below.
    let no_connection = |cause: Option<NoConnectionCause>| {
        cause
            .filter(|cause| cause.awaits_this_foundry())
            .map(|cause| cause.words(viewer))
    };
    let slack_no_connection = no_connection(NoConnectionCause::of_slack(offer, slack.is_some()));
    let matrix_no_connection =
        no_connection(NoConnectionCause::of_matrix(matrix_offer, matrix.is_some()));
    // E7: Discord explains its absence in Matrix's words. I-19 is not offered
    // a third time beside it: Discord's W-2 shows only without a secrets key,
    // where Matrix's W-2 shows too and carries that link already, and
    // US-IIS-04's oracle pins this page's links.
    let discord_no_connection = NoConnectionCause::of_discord(discord_offer, discord.is_some())
        .filter(|cause| cause.awaits_this_foundry())
        .map(|cause| ConnectionWords {
            words: cause.sentence(true),
            fixes: Vec::new(),
        });
    let page = WorkspacePage {
        nav,
        csrf,
        owner,
        discord,
        discord_offered: integrations.sealing_box().is_some(),
        discord_no_connection,
        discord_unavailable: discord_offer == DiscordOffer::Unavailable,
        discord_unavailable_words: unavailable_words(ChannelKind::Discord),
        discord_connect_path: DISCORD_CONNECT_PATH,
        discord_test_path: DISCORD_TEST_PATH,
        discord_disconnect_path: DISCORD_DISCONNECT_PATH,
        add_bot,
        add_the_bot: ADD_THE_BOT,
        matrix_offered: integrations.sealing_box().is_some(),
        matrix_no_connection,
        matrix_unavailable: matrix_offer == MatrixOffer::Unavailable,
        matrix,
        matrix_connect_path: MATRIX_CONNECT_PATH,
        matrix_test_path: MATRIX_TEST_PATH,
        matrix_disconnect_path: MATRIX_DISCONNECT_PATH,
        notice: notice.map(str::to_string),
        slack_no_connection,
        unavailable: offer == SlackOffer::Unavailable,
        slack_unavailable_words: unavailable_words(ChannelKind::Slack),
        matrix_unavailable_words: unavailable_words(ChannelKind::Matrix),
        slack_line: slack,
        reconnect,
        activity,
    };
    render(page.render(), set_cookie)
}

/// K-10 for the workspace's lost connection of `kind`, up to its Reconnect
/// action: the workspace page's words, and the project page's.
pub(crate) fn lost_words(kind: ChannelKind, lost: &LostConnection) -> String {
    ConnectionLostNotice {
        kind,
        workspace: lost.workspace_name.clone(),
        reason: lost.reason.as_deref().and_then(ReasonCode::from_wire_name),
    }
    .words()
}
