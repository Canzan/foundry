//! `foundry integrations matrix …` and Matrix routes: connect, test, and a
//! route to a room, as the Matrix pages do.

use super::{boot, fail, ProjectScope};
use crate::integrations::handlers::matrix_test_refusal_words;
use crate::integrations::matrix::{ConnectRefusal, RoomRefusal};
use foundry_integrations::{DestinationEnrolment, DestinationRef, ReasonCode};
use foundry_services::integrations::{RouteDraft, MATRIX};
use foundry_services::{Principal, Services};
use foundry_store::Store;
use std::sync::Arc;
use time::OffsetDateTime;

/// What a refused Matrix check means, in the words the web page uses.
fn refusal_words(refusal: ConnectRefusal, homeserver: &str) -> String {
    match refusal {
        ConnectRefusal::Address => {
            format!("Foundry will not contact {homeserver}: the address is not allowed.")
        }
        ConnectRefusal::TokenRefused => {
            "the homeserver did not accept this access token. Nothing was saved.".to_string()
        }
        ConnectRefusal::Unreachable => {
            format!("Foundry could not reach {homeserver}. Nothing was saved.")
        }
    }
}

/// Check the bot token at the homeserver, seal it, and save the workspace's
/// Matrix connection, as the web page does. A sealing key that changed under
/// the save is reloaded once.
pub(super) async fn matrix_connect(
    services: &Services,
    store: &Arc<Store>,
    principal: Principal,
    homeserver: &str,
    token: String,
    name: &str,
) -> i32 {
    let mut integrations = match boot(store.clone()).await {
        Ok(integrations) => integrations,
        Err(code) => return code,
    };
    for attempt in 0..2 {
        let Some(sealing) = integrations.sealing_box() else {
            eprintln!(
                "{name}: no secrets key is set; set one on the instance integrations page first"
            );
            return 4;
        };
        let Some((address, host)) = crate::integrations::matrix::homeserver_address(homeserver)
        else {
            eprintln!("{name}: {homeserver:?} is not a homeserver address Foundry will contact");
            return 2;
        };
        let secret = secrecy::SecretString::from(token.clone());
        let bot = crate::integrations::matrix::MatrixBot::new(
            integrations.outbound().clone(),
            &address,
            secret.clone(),
        );
        let bot_user_id = match bot.whoami().await {
            Ok(user) => user,
            Err(refusal) => {
                eprintln!("{name}: {}", refusal_words(refusal, &address));
                return 4;
            }
        };
        let connection_id = match services.matrix_connection_id(&principal).await {
            Ok(id) => id,
            Err(err) => return fail(name, err),
        };
        let sealed = match sealing.seal(
            &secret,
            &crate::integrations::credential_slot(connection_id),
        ) {
            Ok(sealed) => sealed,
            Err(_) => {
                eprintln!("{name}: could not seal the bot token");
                return 3;
            }
        };
        let login = foundry_services::integrations::MatrixLogin {
            homeserver: address,
            host,
            bot_user_id,
        };
        let outcome = services
            .connect_matrix(
                &principal,
                login,
                connection_id,
                sealed,
                integrations.sealed_under(),
                OffsetDateTime::now_utc(),
            )
            .await;
        match outcome {
            Ok(
                foundry_store::integrations::ConnectionWriteOutcome::Connected
                | foundry_store::integrations::ConnectionWriteOutcome::Reconnected,
            ) => {
                println!("matrix: connected");
                println!("status: OK");
                return 0;
            }
            Ok(foundry_store::integrations::ConnectionWriteOutcome::StaleKey) if attempt == 0 => {
                integrations = match boot(store.clone()).await {
                    Ok(integrations) => integrations,
                    Err(code) => return code,
                };
            }
            Ok(other) => {
                eprintln!("{name}: nothing was saved ({other:?})");
                return 4;
            }
            Err(err) => return fail(name, err),
        }
    }
    eprintln!("{name}: the instance key changed during the save; run the command again");
    3
}

/// The saved bot asks its homeserver who it is. Nothing is posted and nothing
/// is saved, as the web page's test does.
pub(super) async fn matrix_test(
    services: &Services,
    store: &Arc<Store>,
    principal: &Principal,
    name: &str,
) -> i32 {
    let connection = match services.workspace_matrix_connection(principal).await {
        Ok(Some(connection)) => connection,
        Ok(None) => {
            println!("matrix: not connected");
            println!("status: not-connected");
            return 2;
        }
        Err(err) => return fail(name, err),
    };
    let integrations = match boot(store.clone()).await {
        Ok(integrations) => integrations,
        Err(code) => return code,
    };
    let Some(bot) = integrations.matrix_bot(&connection) else {
        eprintln!(
            "{name}: this Foundry cannot open the saved Matrix bot token; check the secrets key"
        );
        return 4;
    };
    match bot.whoami().await {
        Ok(user) => {
            println!("homeserver: {}", connection.external_id);
            println!("bot: {user}");
            println!("posted: nothing");
            println!("status: OK");
            0
        }
        Err(refusal) => {
            eprintln!(
                "{name}: {}",
                matrix_test_refusal_words(refusal, &connection.external_id)
            );
            4
        }
    }
}

/// Save a Matrix route as the project page does: the bot joins the room and
/// reads it, the room must be unencrypted, the route is saved, and the bot
/// leaves a room that no route uses any more when the save fails.
pub(super) async fn route_create_matrix(
    services: &Services,
    store: &Arc<Store>,
    principal: &Principal,
    scope: &ProjectScope,
    room: &str,
    (events, content_level, lanes): (Vec<String>, String, Vec<String>),
    name: &str,
) -> i32 {
    let view = match services
        .project_integrations(principal, &scope.team, &scope.project)
        .await
    {
        Ok(view) => view,
        Err(err) => return fail(name, err),
    };
    let Some(connection) = view.matrix_connection else {
        eprintln!("{name}: Matrix is not connected on this workspace");
        return 4;
    };
    let integrations = match boot(store.clone()).await {
        Ok(integrations) => integrations,
        Err(code) => return code,
    };
    let Some(bot) = integrations.matrix_bot(&connection) else {
        eprintln!(
            "{name}: this Foundry cannot open the saved Matrix bot token; check the secrets key"
        );
        return 4;
    };
    let room_id = match bot.room_id(room).await {
        Ok(id) => DestinationRef(id),
        Err(refusal) => {
            eprintln!("{name}: {}", room_words(refusal, room));
            return 4;
        }
    };
    let joined = match bot.enrol(&room_id).await {
        Ok(()) => bot.room(&room_id.0).await,
        Err(ReasonCode::BotNotInRoom) => Err(RoomRefusal::NotInvited),
        Err(_) => Err(RoomRefusal::Unreachable),
    };
    let facts = match joined {
        Ok(facts) if !facts.encrypted => facts,
        other => {
            let refusal = other.map_or_else(|refusal| refusal, |_| RoomRefusal::Encrypted);
            if refusal != RoomRefusal::NotInvited {
                withdraw_unless_routed(services, principal, &bot, &room_id).await;
            }
            eprintln!("{name}: {}", room_words(refusal, room));
            return 4;
        }
    };
    let draft = RouteDraft {
        kind: MATRIX.to_string(),
        destination_ref: room_id.0.clone(),
        destination_label: room.to_string(),
        events,
        content_level,
        lanes,
        shared_confirmed: false,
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
            println!("room: {room} · {} · {} members", facts.name, facts.members);
            println!("status: OK");
            0
        }
        Err(err) => {
            withdraw_unless_routed(services, principal, &bot, &room_id).await;
            fail(name, err)
        }
    }
}

/// The bot leaves `room_id` only when no route of the workspace still uses it.
/// When that cannot be read, it stays.
async fn withdraw_unless_routed(
    services: &Services,
    principal: &Principal,
    bot: &crate::integrations::matrix::MatrixBot,
    room_id: &DestinationRef,
) {
    if let Ok(false) = services
        .room_still_routed(principal, MATRIX, &room_id.0)
        .await
    {
        let _ = bot.withdraw(room_id).await;
    }
}

/// What a refused room means, in the words the project page uses.
fn room_words(refusal: RoomRefusal, room: &str) -> String {
    match refusal {
        RoomRefusal::NotInvited => {
            format!(
                "the bot is not invited to {room}, or the room does not exist. Nothing was saved."
            )
        }
        RoomRefusal::Encrypted => {
            format!("{room} is encrypted, so Foundry cannot post to it. Nothing was saved.")
        }
        RoomRefusal::Unreachable => {
            "Foundry could not reach the homeserver. Nothing was saved.".to_string()
        }
    }
}
