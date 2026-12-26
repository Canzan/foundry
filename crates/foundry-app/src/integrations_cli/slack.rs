//! `foundry integrations slack app save` and Slack routes: the instance's
//! Slack app and a route to a channel, as the Slack pages do.

use super::{boot, fail, ProjectScope};
use crate::integrations::handlers::instance::{app_in_effect_of, SubmissionDoor};
use crate::integrations::slack_app::{plan_hold_pending, plan_replace, SlackSubmission};
use crate::integrations::store_capabilities::{InstanceKeyWrites, StoreCapabilities};
use foundry_services::integrations::{DestinationCatalogs, RouteDraft, SLACK};
use foundry_services::{Principal, Services};
use foundry_store::integrations::{SlackSaveOutcome, SlackSubmissionPlan, SubmissionStored};
use foundry_store::Store;
use std::sync::Arc;
use time::OffsetDateTime;
use uuid::Uuid;

/// Exit 2 unless `actor` is an instance administrator.
async fn require_instance_admin(store: &Store, actor: Uuid, name: &str) -> Result<(), i32> {
    match store.is_instance_admin(actor).await {
        Ok(true) => Ok(()),
        Ok(false) => {
            eprintln!("{name}: only an instance administrator can change this");
            Err(2)
        }
        Err(err) => {
            eprintln!("{name}: could not check instance administrator status: {err}");
            Err(3)
        }
    }
}

/// The Slack app's two secrets, one per line on standard input. A blank line
/// keeps the saved secret (the judge decides that).
pub(super) fn read_slack_secrets() -> Result<(String, String), i32> {
    let mut raw = String::new();
    if std::io::Read::read_to_string(&mut std::io::stdin(), &mut raw).is_err() {
        eprintln!(
            "foundry integrations slack app save: could not read the secrets from standard input"
        );
        return Err(2);
    }
    let mut lines = raw.lines();
    let client_secret = lines.next().unwrap_or("").to_string();
    let signing_secret = lines.next().unwrap_or("").to_string();
    Ok((client_secret, signing_secret))
}

/// Save the instance's Slack app as the instance page does: judged against
/// the app in effect and the saved secrets, sealed under the secrets key, then
/// saved at once or held for an administrator's confirm. A key that changed
/// under the save is reloaded once.
pub(super) async fn slack_app_save(
    store: &Arc<Store>,
    actor: Uuid,
    client_id: String,
    (client_secret, signing_secret): (String, String),
    name: &str,
) -> i32 {
    if let Err(code) = require_instance_admin(store, actor, name).await {
        return code;
    }
    let fields = vec![
        ("client_id".to_string(), client_id),
        ("client_secret".to_string(), client_secret),
        ("signing_secret".to_string(), signing_secret),
    ];
    let mut integrations = match boot(store.clone()).await {
        Ok(integrations) => integrations,
        Err(code) => return code,
    };
    for attempt in 0..2 {
        let submission = SlackSubmission::from_fields(&fields);
        let change = match submission.judge(
            integrations.client_id_in_effect(),
            integrations.saved_secrets(),
        ) {
            Ok(change) => change,
            Err(refusal) => {
                eprintln!("{name}: the Slack app was not saved: {refusal:?}");
                return 2;
            }
        };
        let Some(sealing) = integrations.sealing_box() else {
            eprintln!(
                "{name}: no secrets key is set; run foundry integrations secrets-key create first"
            );
            return 4;
        };
        let mode = integrations.key_mode();
        let now = OffsetDateTime::now_utc();
        let (Some(saved), Some(held)) = (
            plan_replace(sealing, mode, &change, actor, now),
            plan_hold_pending(sealing, mode, &change, actor, now),
        ) else {
            eprintln!("{name}: could not seal the Slack app");
            return 3;
        };
        let in_effect = app_in_effect_of(&integrations);
        let gate = |connected: i64| match SubmissionDoor::of(
            change.kind(),
            u32::try_from(connected).unwrap_or(u32::MAX),
            in_effect,
        ) {
            SubmissionDoor::SaveAtOnce => SlackSubmissionPlan::SaveAtOnce(&saved),
            SubmissionDoor::WaitForConfirm => SlackSubmissionPlan::WaitForConfirm(&held),
        };
        let writes = StoreCapabilities::new(store.clone());
        match writes.store_slack_submission(&gate).await {
            Ok(SubmissionStored::Saved(SlackSaveOutcome::Saved { .. })) => {
                println!("slack-app: saved");
                println!("status: OK");
                return 0;
            }
            Ok(SubmissionStored::Held(SlackSaveOutcome::Saved { .. })) => {
                println!("slack-app: held until an instance administrator confirms it on the instance integrations page");
                println!("status: waiting-for-confirm");
                return 0;
            }
            Ok(SubmissionStored::Saved(SlackSaveOutcome::StaleKey))
            | Ok(SubmissionStored::Held(SlackSaveOutcome::StaleKey))
                if attempt == 0 =>
            {
                integrations = match boot(store.clone()).await {
                    Ok(integrations) => integrations,
                    Err(code) => return code,
                };
            }
            Ok(_) => {
                eprintln!("{name}: nothing was saved; run the command again");
                return 4;
            }
            Err(err) => {
                eprintln!("{name}: {err}");
                return 3;
            }
        }
    }
    eprintln!("{name}: the instance key changed during the save; run the command again");
    3
}

/// Save a Slack route to a channel the bot can post to, as the project page
/// does: the channel must be listed for the bot, and a channel shared with
/// another organisation needs the admin's confirmation.
pub(super) async fn route_create_slack(
    services: &Services,
    store: &Arc<Store>,
    principal: &Principal,
    scope: &ProjectScope,
    channel: &str,
    (events, content_level, lanes, shared_confirmed): (Vec<String>, String, Vec<String>, bool),
    name: &str,
) -> i32 {
    let view = match services
        .project_integrations(principal, &scope.team, &scope.project)
        .await
    {
        Ok(view) => view,
        Err(err) => return fail(name, err),
    };
    let Some(connection) = view.slack_connection else {
        eprintln!("{name}: Slack is not connected on this workspace");
        return 4;
    };
    let integrations = match boot(store.clone()).await {
        Ok(integrations) => integrations,
        Err(code) => return code,
    };
    let Some(catalog) = integrations.catalogue(SLACK, &connection) else {
        eprintln!(
            "{name}: this Foundry cannot open the saved Slack bot token; check the secrets key"
        );
        return 4;
    };
    let listed = match catalog.list_destinations().await {
        Ok(listed) => listed,
        Err(reason) => {
            eprintln!("{name}: could not list the Slack channels ({reason:?})");
            return 4;
        }
    };
    let Some(destination) = listed
        .into_iter()
        .find(|destination| destination.reference.0 == channel)
    else {
        eprintln!("{name}: the Slack bot cannot post to {channel}; invite it to the channel first");
        return 4;
    };
    if destination.shared_with_another_organisation && !shared_confirmed {
        eprintln!(
            "{name}: {channel} is shared with another organisation; pass --shared-confirmed to route to it"
        );
        return 2;
    }
    let label = destination.label.clone();
    let draft = RouteDraft {
        kind: SLACK.to_string(),
        destination_ref: destination.reference.0,
        destination_label: destination.label,
        events,
        content_level,
        lanes,
        shared_confirmed,
    };
    match services
        .create_route(
            principal,
            &scope.team,
            &scope.project,
            draft,
            OffsetDateTime::now_utc(),
        )
        .await
    {
        Ok(route) => {
            println!("route: {route}");
            println!("channel: {label}");
            println!("status: OK");
            0
        }
        Err(err) => fail(name, err),
    }
}
