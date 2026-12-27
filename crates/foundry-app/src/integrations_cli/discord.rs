//! `foundry integrations discord …` and Discord routes: connect, test, and a
//! route to a channel, as the Discord pages do.

use super::{boot, fail, ProjectScope};
use crate::integrations::discord::{
    authorize_url, ChannelRefusal, ConnectRefusal as DiscordRefusal,
};
use crate::integrations::handlers::{
    discord_refusal_words, discord_test_refusal_words, CANNOT_POST, DISCORD_WRONG_CHANNEL_TYPE,
};
use foundry_integrations::{connection_test_message, encode_discord, ChannelOutcome};
use foundry_services::integrations::{DiscordLogin, RouteDraft, DISCORD};
use foundry_services::{Principal, Services};
use foundry_store::Store;
use std::sync::Arc;
use time::OffsetDateTime;

/// Check the bot token and the server at Discord, seal the token for its row
/// and save the workspace's Discord connection, as the connect page does
/// (ADR-EIP-008 d2). Every refusal answers in the page's own words (K-D1 to
/// K-D3) and saves nothing. A sealing key that changed under the save is
/// reloaded once.
pub(super) async fn discord_connect(
    services: &Services,
    store: &Arc<Store>,
    principal: Principal,
    server_id: &str,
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
                "{name}: no secrets key is set; run foundry integrations secrets-key create first"
            );
            return 4;
        };
        let secret = secrecy::SecretString::from(token.clone());
        let bot = integrations.discord_bot_with(secret.clone());
        let identity = match bot.whoami().await {
            Ok(identity) => identity,
            Err(refusal) => {
                eprintln!("{name}: {}", discord_refusal_words(refusal));
                return 4;
            }
        };
        let server = match bot.server(server_id).await {
            Ok(server) => server,
            Err(refusal) => {
                eprintln!("{name}: {}", discord_refusal_words(refusal));
                if refusal == DiscordRefusal::NotInServer {
                    eprintln!(
                        "{name}: add the bot with {}",
                        authorize_url(&identity.application_id)
                    );
                }
                return 4;
            }
        };
        let connection_id = match services.discord_connection_id(&principal).await {
            Ok(id) => id,
            Err(err) => return fail(name, err),
        };
        let Ok(sealed) = sealing.seal(
            &secret,
            &crate::integrations::credential_slot(connection_id),
        ) else {
            eprintln!("{name}: could not seal the bot token");
            return 3;
        };
        let login = DiscordLogin {
            server_id: server.id.clone(),
            server_name: server.name.clone(),
            bot_user_id: identity.user_id,
            app_id: identity.application_id,
        };
        let outcome = services
            .connect_discord(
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
                println!("discord: connected");
                println!("server: {} · {}", server.name, server.id);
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

/// The saved bot asks Discord who it is and whether it is still in the saved
/// server, as the connect command and the workspace page's Test connection do:
/// a connection the bot has left answers in the connect command's own words and
/// offers the add-bot link, and every other refusal keeps its own words and
/// offers no link. Every refusal is in the test's words, which end in nothing
/// was posted (the Test connection button's). Without `channel` nothing is posted,
/// as the Matrix test does; with it, the channel check a route makes runs and
/// one test message goes there, as the route form's Send test does (K-7). A
/// test is no delivery: nothing is saved.
pub(super) async fn discord_test(
    services: &Services,
    store: &Arc<Store>,
    principal: &Principal,
    channel: Option<&str>,
    name: &str,
) -> i32 {
    let connection = match services.workspace_discord_connection(principal).await {
        Ok(Some(connection)) => connection,
        Ok(None) => {
            println!("discord: not connected");
            println!("status: not-connected");
            return 2;
        }
        Err(err) => return fail(name, err),
    };
    let integrations = match boot(store.clone()).await {
        Ok(integrations) => integrations,
        Err(code) => return code,
    };
    let Some(bot) = integrations.discord_bot(&connection) else {
        eprintln!(
            "{name}: this Foundry cannot open the saved Discord bot token; check the secrets key"
        );
        return 4;
    };
    match bot.whoami().await {
        Ok(identity) => {
            if let Err(refusal) = bot.server(&connection.external_id).await {
                eprintln!("{name}: {}", discord_test_refusal_words(refusal));
                if refusal == DiscordRefusal::NotInServer {
                    eprintln!(
                        "{name}: add the bot with {}",
                        authorize_url(&identity.application_id)
                    );
                }
                return 4;
            }
            println!("server: {}", connection.external_id);
            println!("bot: {}", identity.user_id);
            let Some(channel) = channel else {
                // Beside `status: OK` a bare "nothing" reads like a failed
                // post; this form only checks the bot (EXAMINE E24's owner
                // decision), so the line says so (card t-1227).
                println!("posted: nothing (no --channel given; bot and server checked)");
                println!("status: OK");
                return 0;
            };
            let destination = match bot.postable_channel(channel).await {
                Ok(destination) => destination,
                Err(refusal) => {
                    eprintln!("{name}: {}", channel_words(refusal, channel));
                    return 4;
                }
            };
            let message = encode_discord(&connection_test_message());
            match bot.send_test(&destination.reference, &message).await {
                ChannelOutcome::Delivered => {
                    println!("posted: {}", destination.label);
                    println!("status: OK");
                    0
                }
                ChannelOutcome::Transient { reason, .. }
                | ChannelOutcome::RouteRefused { reason }
                | ChannelOutcome::ConnectionRefused { reason } => {
                    eprintln!(
                        "{name}: the test message was not delivered: {}",
                        reason.words(&destination.label)
                    );
                    4
                }
            }
        }
        Err(refusal) => {
            eprintln!("{name}: {}", discord_test_refusal_words(refusal));
            4
        }
    }
}

/// Save a Discord route to a channel the bot can post in, as the project page
/// does: the same channel check decides it (ADR-EIP-008 d3), so a channel of
/// another type and one the permission rule refuses answer in the page's words
/// and nothing is written.
pub(super) async fn route_create_discord(
    services: &Services,
    store: &Arc<Store>,
    principal: &Principal,
    scope: &ProjectScope,
    channel: &str,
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
    let Some(connection) = view.discord_connection else {
        eprintln!("{name}: Discord is not connected on this workspace");
        return 4;
    };
    let integrations = match boot(store.clone()).await {
        Ok(integrations) => integrations,
        Err(code) => return code,
    };
    let Some(bot) = integrations.discord_bot(&connection) else {
        eprintln!(
            "{name}: this Foundry cannot open the saved Discord bot token; check the secrets key"
        );
        return 4;
    };
    let destination = match bot.postable_channel(channel).await {
        Ok(destination) => destination,
        Err(refusal) => {
            eprintln!("{name}: {}", channel_words(refusal, channel));
            return 4;
        }
    };
    let label = destination.label.clone();
    let draft = RouteDraft {
        kind: DISCORD.to_string(),
        destination_ref: destination.reference.0,
        destination_label: destination.label,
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
            println!("channel: {label}");
            println!("status: OK");
            0
        }
        Err(err) => fail(name, err),
    }
}

/// What a refused Discord channel means, in the words the route form uses.
fn channel_words(refusal: ChannelRefusal, channel: &str) -> String {
    match refusal {
        ChannelRefusal::WrongType => DISCORD_WRONG_CHANNEL_TYPE.to_string(),
        ChannelRefusal::CannotPost => CANNOT_POST.to_string(),
        ChannelRefusal::NoAnswer(reason) => format!(
            "the Discord channel could not be checked: {}",
            reason.words(channel)
        ),
    }
}
