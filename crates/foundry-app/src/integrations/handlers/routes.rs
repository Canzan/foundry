//! A project's route doors: the project page, the route form's preview, test
//! and save, pause, resume, edit, delete and history (K-9, DDR-25, DD-8,
//! US-EIP-05).

use super::matrix_setup::{create_matrix_route, leave_unrouted_room, send_matrix_test};
use super::route_door::RouteDoor;
use super::route_form::{FormAnswer, RouteForm};
use super::route_line::{route_line, RouteLine};
use super::slack::SlackBot;
use super::{
    refusal, render, render_with, unavailable_words, Caller, DELETE_QUESTION,
    DISCORD_WRONG_CHANNEL_TYPE, TEST_SENT, TOO_MANY_TESTS,
};
use crate::bootstrap::resource_not_found_page;
use crate::csrf::ensure_csrf_cookie;
use crate::integrations::chat_kind;
use crate::integrations::discord::ChannelRefusal;
use crate::integrations::no_connection::{
    project_lines, ConnectionWords, SharedConnection, Viewer,
};
use crate::AppState;
use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use axum::Form;
use foundry_integrations::{
    compose, encode_discord, encode_slack, issue_url, test_message, ChannelKind, ChannelOutcome,
    ContentLevel, DeliveryChannel, DeliveryKey, DeliveryRecord, Destination, DestinationCatalog,
    DestinationRef, EventKind, EventView,
};
use foundry_services::integrations::{
    IntegrationError, ManagedRoute, ProjectIntegrations, RouteAction, RouteDraft, RouteEditDraft,
    RouteHistory, RoutePreview,
};
use foundry_store::integrations::{DeliveryHistoryRow, RouteChangeOutcome};
use serde::Deserialize;
use tower_sessions::Session;

#[derive(Template)]
#[template(path = "integrations/project.html")]
struct ProjectPage {
    nav: crate::nav::NavContext,
    csrf: String,
    notice: Option<String>,
    project_name: String,
    /// One line per connected kind, or what to do when none is (W-6, W-7).
    connection_lines: Vec<ConnectionWords>,
    new_route_path: String,
    /// The same form for a Matrix route.
    new_matrix_route_path: String,
    /// The same form for a Discord route (ADR-EIP-008 d1).
    new_discord_route_path: String,
    /// Send test for a saved Matrix route.
    test_path: String,
    routes: Vec<RouteLine>,
}

#[derive(Template)]
#[template(path = "integrations/route_delete.html")]
struct RouteDeletePage {
    nav: crate::nav::NavContext,
    csrf: String,
    destination_label: String,
    question: String,
    delete_path: String,
    routes_path: String,
}

#[derive(Template)]
#[template(path = "integrations/route_history.html")]
struct RouteHistoryPage {
    nav: crate::nav::NavContext,
    project_name: String,
    destination_label: String,
    routes_path: String,
    deliveries: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct NewRouteQuery {
    kind: Option<String>,
    destination: Option<String>,
}

pub async fn show_project(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Path((team_slug, project_slug)): Path<(String, String)>,
) -> Response {
    let caller = match Caller::of(&state, &session).await {
        Ok(caller) => caller,
        Err(refusal) => return refusal,
    };
    project_page(&state, &caller, &headers, &team_slug, &project_slug, None).await
}

pub async fn show_route_history(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Path((team_slug, project_slug, route_id)): Path<(String, String, String)>,
) -> Response {
    let caller = match Caller::of(&state, &session).await {
        Ok(caller) => caller,
        Err(refusal) => return refusal,
    };
    let Ok(route_id) = uuid::Uuid::parse_str(&route_id) else {
        return resource_not_found_page();
    };
    let history = caller
        .services
        .route_history(&caller.principal(), &team_slug, &project_slug, route_id)
        .await;
    let RouteHistory {
        project_name,
        kind,
        destination_label,
        deliveries,
    } = match history {
        Ok(history) => history,
        Err(err) => return refusal(err),
    };
    // A kind this replica does not know has no history line of its own to
    // write: the uniform answer, never another kind's words (ADR-EIP-008 d1).
    let Some(channel) = stored_kind(&kind) else {
        return resource_not_found_page();
    };
    let now = state.clock.now();
    let (csrf, set_cookie) = ensure_csrf_cookie(&state, &headers);
    let page = RouteHistoryPage {
        nav: caller.nav(&state, csrf).await,
        deliveries: deliveries
            .iter()
            .map(|row| history_line(row, channel, &destination_label, now))
            .collect(),
        project_name,
        destination_label,
        routes_path: base_path(&team_slug, &project_slug),
    };
    render(page.render(), set_cookie)
}

pub async fn show_new_route(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Path((team_slug, project_slug)): Path<(String, String)>,
    Query(query): Query<NewRouteQuery>,
) -> Response {
    let caller = match Caller::of(&state, &session).await {
        Ok(caller) => caller,
        Err(refusal) => return refusal,
    };
    let door = match RouteDoor::open(&state, &caller, &team_slug, &project_slug).await {
        Ok(door) => door,
        Err(response) => return response,
    };
    // A kind this Foundry does not know gets the uniform answer, never
    // another kind's form (ADR-EIP-008 d1).
    let Some(kind) = chat_kind(query.kind.as_deref().unwrap_or_default()) else {
        return resource_not_found_page();
    };
    door.of_kind(kind)
        .form(
            &state,
            &caller,
            &headers,
            &RouteForm::new(query.destination),
            FormAnswer::plain(),
        )
        .await
}

pub async fn preview_route(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Path((team_slug, project_slug)): Path<(String, String)>,
    Form(fields): Form<Vec<(String, String)>>,
) -> Response {
    let caller = match Caller::of(&state, &session).await {
        Ok(caller) => caller,
        Err(refusal) => return refusal,
    };
    let preview = caller
        .services
        .route_preview(&caller.principal(), &team_slug, &project_slug)
        .await;
    let RoutePreview {
        target,
        latest_issue,
    } = match preview {
        Ok(preview) => preview,
        Err(err) => return refusal(err),
    };
    let form = RouteForm::read(&fields);
    let level = ContentLevel::from_wire_name(&form.content_level).unwrap_or(ContentLevel::Summary);
    let public_url = state.integrations.current().settings().public_url.clone();
    let lines = latest_issue.map(|issue| {
        let view = EventView {
            kind: EventKind::IssueCreated,
            issue_key: format!("{}-{}", target.key_prefix, issue.number),
            title: issue.title,
            project_name: target.project_name.clone(),
            actor_name: issue.author_name.unwrap_or_default(),
            lane_label: issue.lane_label,
            from_lane_label: String::new(),
            issue_url: issue_url(&public_url, &team_slug, &project_slug, issue.number),
            issue_count: 1,
            comment_text: String::new(),
        };
        compose(&view, level)
    });
    let Some(kind) = chat_kind(&form.kind) else {
        return resource_not_found_page();
    };
    let door = RouteDoor::at(&state, target, &team_slug, &project_slug).of_kind(kind);
    door.form(&state, &caller, &headers, &form, FormAnswer::preview(lines))
        .await
}

pub async fn send_test(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Path((team_slug, project_slug)): Path<(String, String)>,
    Form(fields): Form<Vec<(String, String)>>,
) -> Response {
    let caller = match Caller::of(&state, &session).await {
        Ok(caller) => caller,
        Err(refusal) => return refusal,
    };
    let door = match RouteDoor::open(&state, &caller, &team_slug, &project_slug).await {
        Ok(door) => door,
        Err(response) => return response,
    };
    let form = RouteForm::read(&fields);
    let Some(kind) = chat_kind(&form.kind) else {
        return resource_not_found_page();
    };
    let door = door.of_kind(kind);
    let allowed = state
        .integrations
        .test_messages()
        .consume(caller.user.user_id, state.clock.now())
        .is_allowed();
    if !allowed {
        return door
            .form(
                &state,
                &caller,
                &headers,
                &form,
                FormAnswer::with(Some(TOO_MANY_TESTS), StatusCode::TOO_MANY_REQUESTS),
            )
            .await;
    }
    if let Some((_, route_id)) = fields.iter().find(|(name, _)| name == "route_id") {
        // Only a saved Matrix route posts its id: its door is Matrix's.
        let door = door.of_kind(ChannelKind::Matrix);
        return send_matrix_test(&state, &caller, &headers, &door, route_id).await;
    }
    if kind == ChannelKind::Discord {
        return send_discord_test(&state, &caller, &headers, &door, &form).await;
    }
    // Without a usable connection of the route's kind the form names why in
    // its place, and nothing is sent (ADR-IW-001).
    let (None, ChannelKind::Slack, Some(bot)) = (door.cause(), kind, door.bot.as_ref()) else {
        return door
            .form(&state, &caller, &headers, &form, FormAnswer::refused())
            .await;
    };
    // The destination check Save makes, with Save's answer: Send test posts
    // only to a channel the picker offers (never a direct message).
    if postable_destination(bot, &form.destination).await.is_none() {
        return door
            .form(&state, &caller, &headers, &form, FormAnswer::cannot_post())
            .await;
    }
    let message = encode_slack(&test_message(
        &door.target.project_name,
        &door.target.key_prefix,
    ));
    // A test is no delivery: its key is recorded nowhere (DDR-25).
    let outcome = bot
        .deliver(
            &DestinationRef(form.destination.clone()),
            &message,
            DeliveryKey(0),
        )
        .await;
    let status = match outcome {
        ChannelOutcome::Delivered => StatusCode::OK,
        _ => StatusCode::UNPROCESSABLE_ENTITY,
    };
    let notice = test_notice(outcome, &form.destination_label());
    door.form(
        &state,
        &caller,
        &headers,
        &form,
        FormAnswer::with(Some(&notice), status),
    )
    .await
}

pub async fn create_route(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Path((team_slug, project_slug)): Path<(String, String)>,
    Form(fields): Form<Vec<(String, String)>>,
) -> Response {
    let caller = match Caller::of(&state, &session).await {
        Ok(caller) => caller,
        Err(refusal) => return refusal,
    };
    let door = match RouteDoor::open(&state, &caller, &team_slug, &project_slug).await {
        Ok(door) => door,
        Err(response) => return response,
    };
    let form = RouteForm::read(&fields);
    let Some(kind) = chat_kind(&form.kind) else {
        return resource_not_found_page();
    };
    let door = door.of_kind(kind);
    match (door.cause(), kind, door.bot.as_ref(), door.matrix.as_ref()) {
        (None, ChannelKind::Matrix, _, Some(bot)) => {
            create_matrix_route(&state, &caller, &headers, &door, bot, &form).await
        }
        (None, ChannelKind::Slack, Some(bot), _) => {
            create_slack_route(&state, &caller, &headers, &door, bot, form).await
        }
        (None, ChannelKind::Discord, _, _) if door.discord.is_some() => {
            create_discord_route(&state, &caller, &headers, &door, form).await
        }
        // Without a usable connection of the route's kind the form names why
        // in its place, and nothing is saved (ADR-IW-001).
        _ => {
            door.form(&state, &caller, &headers, &form, FormAnswer::refused())
                .await
        }
    }
}

/// Save a Slack route to a channel the bot can post to; K-6 first for a
/// channel shared with another organisation.
async fn create_slack_route(
    state: &AppState,
    caller: &Caller,
    headers: &HeaderMap,
    door: &RouteDoor,
    bot: &SlackBot,
    form: RouteForm,
) -> Response {
    let Some(destination) = postable_destination(bot, &form.destination).await else {
        return door
            .form(state, caller, headers, &form, FormAnswer::cannot_post())
            .await;
    };
    if destination.shared_with_another_organisation && !form.shared_confirmed {
        // K-6 shows on the form for the chosen channel; nothing is saved.
        return door
            .form(
                state,
                caller,
                headers,
                &form,
                FormAnswer::with(None, StatusCode::UNPROCESSABLE_ENTITY),
            )
            .await;
    }
    let draft = RouteDraft {
        kind: foundry_services::integrations::SLACK.to_string(),
        destination_ref: destination.reference.0,
        destination_label: destination.label,
        events: form.events,
        content_level: form.content_level,
        lanes: form.lanes,
        shared_confirmed: form.shared_confirmed,
    };
    match caller
        .services
        .create_route(
            &caller.principal(),
            &door.team_slug,
            &door.project_slug,
            draft,
            state.clock.now(),
        )
        .await
    {
        Ok(_) => Redirect::to(&base_path(&door.team_slug, &door.project_slug)).into_response(),
        Err(err) => refusal(err),
    }
}

/// Save a Discord route to a channel the bot can post in (ADR-EIP-008 d3):
/// a channel of another type is refused with K-D4, one the permission rule
/// refuses with the same words Send test gives, and nothing is written.
async fn create_discord_route(
    state: &AppState,
    caller: &Caller,
    headers: &HeaderMap,
    door: &RouteDoor,
    form: RouteForm,
) -> Response {
    let destination = match discord_destination(door, &form).await {
        Ok(destination) => destination,
        Err(answer) => return door.form(state, caller, headers, &form, answer).await,
    };
    let draft = RouteDraft {
        kind: foundry_services::integrations::DISCORD.to_string(),
        destination_ref: destination.reference.0,
        destination_label: destination.label,
        events: form.events,
        content_level: form.content_level,
        lanes: form.lanes,
        shared_confirmed: false,
    };
    match caller
        .services
        .create_route(
            &caller.principal(),
            &door.team_slug,
            &door.project_slug,
            draft,
            state.clock.now(),
        )
        .await
    {
        Ok(_) => Redirect::to(&base_path(&door.team_slug, &door.project_slug)).into_response(),
        Err(err) => refusal(err),
    }
}

/// K-7 for a Discord route: one message to the channel the form names, with a
/// fresh nonce recorded in no row (ADR-EIP-008 d5). The same destination
/// check Save makes runs first, so a test never posts where a route may not.
async fn send_discord_test(
    state: &AppState,
    caller: &Caller,
    headers: &HeaderMap,
    door: &RouteDoor,
    form: &RouteForm,
) -> Response {
    let destination = match discord_destination(door, form).await {
        Ok(destination) => destination,
        Err(answer) => return door.form(state, caller, headers, form, answer).await,
    };
    let Some(bot) = door.discord.as_ref() else {
        return door
            .form(state, caller, headers, form, FormAnswer::refused())
            .await;
    };
    let message = encode_discord(&test_message(
        &door.target.project_name,
        &door.target.key_prefix,
    ));
    let outcome = bot.send_test(&destination.reference, &message).await;
    let status = match outcome {
        ChannelOutcome::Delivered => StatusCode::OK,
        _ => StatusCode::UNPROCESSABLE_ENTITY,
    };
    let notice = test_notice(outcome, &destination.label);
    door.form(
        state,
        caller,
        headers,
        form,
        FormAnswer::with(Some(&notice), status),
    )
    .await
}

/// The Discord channel the form names, as a route may use it, or the answer
/// the form shows instead (ADR-EIP-008 d3: K-D4, the permission rule, and an
/// answer Discord did not give).
async fn discord_destination(
    door: &RouteDoor,
    form: &RouteForm,
) -> Result<Destination, FormAnswer> {
    let Some(bot) = door.discord.as_ref() else {
        return Err(FormAnswer::refused());
    };
    if door.cause().is_some() {
        return Err(FormAnswer::refused());
    }
    match bot.postable_channel(&form.destination).await {
        Ok(destination) => Ok(destination),
        Err(ChannelRefusal::WrongType) => Err(FormAnswer::with(
            Some(DISCORD_WRONG_CHANNEL_TYPE),
            StatusCode::UNPROCESSABLE_ENTITY,
        )),
        Err(ChannelRefusal::CannotPost) => Err(FormAnswer::cannot_post()),
        Err(ChannelRefusal::NoAnswer(reason)) => Err(FormAnswer::with(
            Some(&format!(
                "The Discord channel could not be checked: {}.",
                reason.words(&form.destination_label())
            )),
            StatusCode::UNPROCESSABLE_ENTITY,
        )),
    }
}

pub async fn pause_route(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Path((team_slug, project_slug, route_id)): Path<(String, String, String)>,
) -> Response {
    change_route(
        &state,
        &session,
        &headers,
        &team_slug,
        &project_slug,
        &route_id,
        RouteAction::Pause,
    )
    .await
}

pub async fn resume_route(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Path((team_slug, project_slug, route_id)): Path<(String, String, String)>,
) -> Response {
    change_route(
        &state,
        &session,
        &headers,
        &team_slug,
        &project_slug,
        &route_id,
        RouteAction::Resume,
    )
    .await
}

pub async fn edit_route(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Path((team_slug, project_slug, route_id)): Path<(String, String, String)>,
    Form(fields): Form<Vec<(String, String)>>,
) -> Response {
    let form = RouteForm::read(&fields);
    let draft = RouteEditDraft {
        events: form.events,
        content_level: form.content_level,
        lanes: form.lanes,
    };
    let action = RouteAction::Edit(draft);
    change_route(
        &state,
        &session,
        &headers,
        &team_slug,
        &project_slug,
        &route_id,
        action,
    )
    .await
}

pub async fn delete_route(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Path((team_slug, project_slug, route_id)): Path<(String, String, String)>,
) -> Response {
    let caller = match Caller::of(&state, &session).await {
        Ok(caller) => caller,
        Err(refusal) => return refusal,
    };
    // Without the route's settings there is no room to leave: nothing is
    // deleted, so no bot is left in a room no route uses.
    let managed = match managed_route(&caller, &team_slug, &project_slug, &route_id).await {
        Ok(managed) => managed,
        Err(response) => return response,
    };
    let deleted = caller
        .services
        .change_route(
            &caller.principal(),
            &team_slug,
            &project_slug,
            managed.route.id,
            RouteAction::Delete,
            &*state.integrations.current(),
            state.clock.now(),
        )
        .await;
    match deleted {
        Ok(outcome) => {
            if matches!(outcome, RouteChangeOutcome::Changed { .. }) {
                leave_unrouted_room(&state, &caller, &managed).await;
            }
            Redirect::to(&base_path(&team_slug, &project_slug)).into_response()
        }
        Err(err) => change_refused(&state, &caller, &headers, &team_slug, &project_slug, err).await,
    }
}

/// One route change, then back to the project's integrations page (also
/// when the route already was so).
async fn change_route(
    state: &AppState,
    session: &Session,
    headers: &HeaderMap,
    team_slug: &str,
    project_slug: &str,
    route_id: &str,
    action: RouteAction,
) -> Response {
    let caller = match Caller::of(state, session).await {
        Ok(caller) => caller,
        Err(refusal) => return refusal,
    };
    let Ok(route_id) = uuid::Uuid::parse_str(route_id) else {
        return resource_not_found_page();
    };
    let changed = caller
        .services
        .change_route(
            &caller.principal(),
            team_slug,
            project_slug,
            route_id,
            action,
            &*state.integrations.current(),
            state.clock.now(),
        )
        .await;
    match changed {
        Ok(_) => Redirect::to(&base_path(team_slug, project_slug)).into_response(),
        Err(err) => change_refused(state, &caller, headers, team_slug, project_slug, err).await,
    }
}

/// A refused route change: K-19 above the project's routes when the route's
/// connection cannot be read here (DD-2), else the uniform answers.
async fn change_refused(
    state: &AppState,
    caller: &Caller,
    headers: &HeaderMap,
    team_slug: &str,
    project_slug: &str,
    err: IntegrationError,
) -> Response {
    let IntegrationError::Unavailable(kind) = err else {
        return refusal(err);
    };
    let Some(kind) = chat_kind(&kind) else {
        return resource_not_found_page();
    };
    refused_page(
        state,
        caller,
        headers,
        team_slug,
        project_slug,
        unavailable_words(kind),
    )
    .await
}

/// The project's integrations page with `words` above its routes, answering
/// a refused write or test: K-19 (DD-2), or why there is no connection
/// (ADR-IW-001).
pub(super) async fn refused_page(
    state: &AppState,
    caller: &Caller,
    headers: &HeaderMap,
    team_slug: &str,
    project_slug: &str,
    words: String,
) -> Response {
    project_answer(
        state,
        caller,
        headers,
        team_slug,
        project_slug,
        Some(words),
        StatusCode::UNPROCESSABLE_ENTITY,
    )
    .await
}

/// The project's route `route_id` for its edit form or delete dialog.
pub(super) async fn managed_route(
    caller: &Caller,
    team_slug: &str,
    project_slug: &str,
    route_id: &str,
) -> Result<ManagedRoute, Response> {
    let route_id = uuid::Uuid::parse_str(route_id).map_err(|_| resource_not_found_page())?;
    caller
        .services
        .managed_route(&caller.principal(), team_slug, project_slug, route_id)
        .await
        .map_err(refusal)
}

pub async fn show_edit_route(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Path((team_slug, project_slug, route_id)): Path<(String, String, String)>,
) -> Response {
    let caller = match Caller::of(&state, &session).await {
        Ok(caller) => caller,
        Err(refusal) => return refusal,
    };
    let ManagedRoute { target, route } =
        match managed_route(&caller, &team_slug, &project_slug, &route_id).await {
            Ok(managed) => managed,
            Err(response) => return response,
        };
    let Some(door) = RouteDoor::at(&state, target, &team_slug, &project_slug).editing(&route)
    else {
        return resource_not_found_page();
    };
    let form = RouteForm {
        destination: route.destination_ref,
        events: route.events,
        content_level: route.content_level,
        lanes: route.lanes,
        ..RouteForm::default()
    };
    door.form(&state, &caller, &headers, &form, FormAnswer::plain())
        .await
}

pub async fn show_delete_route(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Path((team_slug, project_slug, route_id)): Path<(String, String, String)>,
) -> Response {
    let caller = match Caller::of(&state, &session).await {
        Ok(caller) => caller,
        Err(refusal) => return refusal,
    };
    let ManagedRoute { target, route } =
        match managed_route(&caller, &team_slug, &project_slug, &route_id).await {
            Ok(managed) => managed,
            Err(response) => return response,
        };
    let Some(kind) = stored_kind(&route.kind) else {
        return resource_not_found_page();
    };
    let base = base_path(&team_slug, &project_slug);
    let (csrf, set_cookie) = ensure_csrf_cookie(&state, &headers);
    let page = RouteDeletePage {
        nav: caller.nav(&state, csrf.clone()).await,
        csrf,
        question: DELETE_QUESTION
            .replace("{destination}", &route.destination_label)
            .replace("{project}", &target.project_name)
            .replace("{kind}", kind.display_name()),
        destination_label: route.destination_label,
        delete_path: format!("{base}/routes/{}/delete", route.id),
        routes_path: base,
    };
    render(page.render(), set_cookie)
}

/// The channel the form names, when Slack lists it among those Foundry can
/// post to (the destination check before any write).
async fn postable_destination(
    catalog: &dyn DestinationCatalog,
    reference: &str,
) -> Option<Destination> {
    catalog
        .list_destinations()
        .await
        .ok()?
        .into_iter()
        .find(|destination| destination.reference.0 == reference)
}

/// What Send test says of `outcome` for the route to `destination` (K-7).
pub(super) fn test_notice(outcome: ChannelOutcome, destination: &str) -> String {
    match outcome {
        ChannelOutcome::Delivered => TEST_SENT.to_string(),
        ChannelOutcome::Transient { reason, .. }
        | ChannelOutcome::RouteRefused { reason }
        | ChannelOutcome::ConnectionRefused { reason } => format!(
            "The test message was not delivered: {}.",
            reason.words(destination)
        ),
    }
}

/// The project's integrations page, with `notice` above its routes.
pub(super) async fn project_page(
    state: &AppState,
    caller: &Caller,
    headers: &HeaderMap,
    team_slug: &str,
    project_slug: &str,
    notice: Option<String>,
) -> Response {
    project_answer(
        state,
        caller,
        headers,
        team_slug,
        project_slug,
        notice,
        StatusCode::OK,
    )
    .await
}

/// [`project_page`], answered with `status`.
async fn project_answer(
    state: &AppState,
    caller: &Caller,
    headers: &HeaderMap,
    team_slug: &str,
    project_slug: &str,
    notice: Option<String>,
    status: StatusCode,
) -> Response {
    let view = caller
        .services
        .project_integrations(&caller.principal(), team_slug, project_slug)
        .await;
    let ProjectIntegrations {
        project_name,
        routes,
        connections,
        slack_connection,
        matrix_connection,
        discord_connection,
        viewer_is_workspace_admin,
    } = match view {
        Ok(view) => view,
        Err(err) => return refusal(err),
    };
    let integrations = state.integrations.current();
    let shared: Vec<_> = connections
        .iter()
        .filter_map(|row| {
            let kind = chat_kind(&row.kind)?;
            let sealed = match kind {
                ChannelKind::Matrix => matrix_connection.as_ref(),
                ChannelKind::Slack => slack_connection.as_ref(),
                ChannelKind::Discord => discord_connection.as_ref(),
                _ => None,
            };
            let opens = sealed.map(|sealed| integrations.opens(sealed));
            Some((kind, SharedConnection::of(row, opens)?))
        })
        .collect();
    // A Matrix route's Send test needs the connection the page calls
    // connected; without it the test would only be refused.
    let matrix_testable = shared.iter().any(|(kind, connection)| {
        *kind == ChannelKind::Matrix && matches!(connection, SharedConnection::Connected { .. })
    });
    let base = base_path(team_slug, project_slug);
    let (csrf, set_cookie) = ensure_csrf_cookie(state, headers);
    let nav = caller.nav(state, csrf.clone()).await;
    let viewer = Viewer::new(viewer_is_workspace_admin, nav.is_instance_admin);
    let page = ProjectPage {
        nav,
        csrf,
        notice,
        project_name,
        connection_lines: project_lines(&shared, viewer),
        new_route_path: format!("{base}/routes/new?kind=slack"),
        new_matrix_route_path: format!("{base}/routes/new?kind=matrix"),
        new_discord_route_path: format!("{base}/routes/new?kind=discord"),
        test_path: format!("{base}/routes/test"),
        routes: routes
            .iter()
            .map(|route| route_line(route, &base, matrix_testable))
            .collect(),
    };
    render_with(status, page.render(), set_cookie)
}

/// `/team/{t}/project/{p}/integrations`.
pub(super) fn base_path(team_slug: &str, project_slug: &str) -> String {
    format!("/team/{team_slug}/project/{project_slug}/integrations")
}

/// A stored route's kind, `None` for a wire name this Foundry does not know
/// (a newer release wrote it, R-D7). It is NEVER read as another kind:
/// a Discord route handled as Slack would post through the wrong vendor
/// (ADR-EIP-008 d1).
pub(super) fn stored_kind(wire: &str) -> Option<ChannelKind> {
    ChannelKind::from_wire_name(wire)
}

/// A stored delivery's history line as of `now`, worded by the core (UI-7).
fn history_line(
    row: &DeliveryHistoryRow,
    channel: ChannelKind,
    destination: &str,
    now: time::OffsetDateTime,
) -> String {
    DeliveryRecord {
        channel,
        occurred_at: row.occurred_at,
        event_kind: &row.event_kind,
        issue_key: row.issue_key.as_deref(),
        status: &row.status,
        attempts: row.attempts,
        first_attempt_at: row.first_attempt_at,
        finished_at: row.finished_at,
        give_up_at: row.give_up_at,
        lease_until: row.lease_until,
        next_attempt_at: row.next_attempt_at,
        last_vendor_reason: row.last_vendor_reason.as_deref(),
        final_reason: row.final_reason.as_deref(),
        slowed_down: row.slowed_down,
    }
    .line(destination, now)
}
