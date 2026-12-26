//! `foundry integrations` operator subcommands, Slice 1.
//!
//! Configures what the web integrations pages configure through the same
//! services the pages call: workspace status and disconnect, each member's
//! email choices, and a project's routes (list, history, pause, resume,
//! edit, delete). The CLI acts as a named user (`--as <email>`), the same
//! identity the `set-role` command uses, and reads the same instance keys
//! and destination catalogues the server boots with.
//!
//! Not in this slice: creating a route and connecting Matrix (both need the
//! destination lookups the web handlers run), Slack install (browser login),
//! and the instance Slack app and secrets key.
//!
//! Output: `key: value` lines and a trailing `status: OK` on success. Exit
//! codes: 0 done; 2 usage or no match; 3 database or integration settings
//! unavailable; 4 a connection cannot be read (check the secrets key).

mod command;

use crate::admin_cli::resolve_workspace_selector;
use crate::integrations::config::IntegrationSettings;
use crate::integrations::discord::{
    authorize_url, ChannelRefusal, ConnectRefusal as DiscordRefusal,
};
use crate::integrations::handlers::instance::{app_in_effect_of, SubmissionDoor};
use crate::integrations::handlers::secrets_key::KeyOffer;
use crate::integrations::handlers::{
    discord_refusal_words, CANNOT_POST, DISCORD_WRONG_CHANNEL_TYPE,
};
use crate::integrations::key_file::InstanceKeyFile;
use crate::integrations::keys::plan_generate;
use crate::integrations::matrix::{ConnectRefusal, RoomRefusal};
use crate::integrations::sealed_slot;
use crate::integrations::slack_app::{plan_hold_pending, plan_replace, SlackSubmission};
use crate::integrations::store_capabilities::{
    InstanceKeyWrites, ResealRefused, StoreCapabilities,
};
use crate::integrations::Integrations;
use command::Command;
use foundry_integrations::{
    connection_test_message, encode_discord, ChannelKind, ChannelOutcome, DestinationEnrolment,
    DestinationRef, EmailScope, EventKind, ReasonCode,
};
use foundry_services::integrations::{
    DestinationCatalogs, DiscordLogin, EmailChoiceInput, IntegrationError, RouteAction, RouteDraft,
    RouteEditDraft, DISCORD, MATRIX, SLACK,
};
use foundry_services::{Principal, Services};
use foundry_store::integrations::{
    SecretsKeyOutcome, SlackSaveOutcome, SlackSubmissionPlan, SubmissionStored,
};
use foundry_store::Store;
use std::sync::Arc;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;
use uuid::Uuid;

const USAGE: &str = "usage:
  foundry integrations workspace status --workspace <id|name> --as <email>
  foundry integrations matrix connect --workspace <id|name> --homeserver <url> --as <email>   (token on stdin)
  foundry integrations matrix test --workspace <id|name> --as <email>
  foundry integrations discord connect --workspace <id|name> --server <id> --as <email>   (bot token on stdin)
  foundry integrations discord test --workspace <id|name> --as <email> [--channel <id>]   (with --channel: posts one test message)
  foundry integrations disconnect <slack|matrix|discord> --workspace <id|name> --as <email> [--yes]
  foundry integrations email list --as <email>
  foundry integrations email save --as <email> --project <uuid> --event <event> --scope <all|mine>
  foundry integrations email stop --as <email> --project <uuid> --event <event>
  foundry integrations route create --workspace <id|name> --team <slug> --project <slug> --kind <slack|matrix|discord> --destination <ref> --events <a,b> --content-level <level> [--lanes <a,b>] [--shared-confirmed] --as <email>
  foundry integrations route list --workspace <id|name> --team <slug> --project <slug> --as <email>
  foundry integrations route history --workspace <id|name> --team <slug> --project <slug> --route <uuid> --as <email>
  foundry integrations route <pause|resume|delete> --workspace <id|name> --team <slug> --project <slug> --route <uuid> --as <email>
  foundry integrations route edit --workspace <id|name> --team <slug> --project <slug> --route <uuid> --events <a,b> --content-level <level> [--lanes <a,b>] --as <email>";

/// Entry point for `foundry integrations …`. `args` are the words after
/// `integrations`.
pub fn run(args: &[String]) -> i32 {
    match plan(args) {
        Ok(command) => command.execute(),
        Err(message) => {
            eprintln!("foundry integrations: {message}\n{USAGE}");
            2
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ProjectScope {
    workspace: String,
    team: String,
    project: String,
}

#[derive(Debug, PartialEq, Eq)]
enum ChangeKind {
    Pause,
    Resume,
    Delete,
    Edit {
        events: Vec<String>,
        content_level: String,
        lanes: Vec<String>,
    },
}

/// Parse the words after `integrations` into a [`Command`].
fn plan(args: &[String]) -> Result<Command, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["workspace", "status", rest @ ..] => {
            let flags = Flags::parse(rest)?;
            Ok(Command::WorkspaceStatus {
                workspace: flags.required("--workspace")?,
                email: flags.required("--as")?,
            })
        }
        ["matrix", "connect", rest @ ..] => {
            let flags = Flags::parse(rest)?;
            Ok(Command::MatrixConnect {
                workspace: flags.required("--workspace")?,
                email: flags.required("--as")?,
                homeserver: flags.required("--homeserver")?,
            })
        }
        ["matrix", "test", rest @ ..] => {
            let flags = Flags::parse(rest)?;
            Ok(Command::MatrixTest {
                workspace: flags.required("--workspace")?,
                email: flags.required("--as")?,
            })
        }
        ["discord", "connect", rest @ ..] => {
            let flags = Flags::parse(rest)?;
            Ok(Command::DiscordConnect {
                workspace: flags.required("--workspace")?,
                email: flags.required("--as")?,
                server: flags.required("--server")?,
            })
        }
        ["discord", "test", rest @ ..] => {
            let flags = Flags::parse(rest)?;
            Ok(Command::DiscordTest {
                workspace: flags.required("--workspace")?,
                email: flags.required("--as")?,
                channel: flags.optional("--channel").map(str::to_string),
            })
        }
        ["secrets-key", "create", rest @ ..] => {
            let flags = Flags::parse(rest)?;
            Ok(Command::SecretsKeyCreate {
                email: flags.required("--as")?,
            })
        }
        ["slack", "app", "save", rest @ ..] => {
            let flags = Flags::parse(rest)?;
            Ok(Command::SlackAppSave {
                email: flags.required("--as")?,
                client_id: flags.required("--client-id")?,
            })
        }
        ["disconnect", kind, rest @ ..] => {
            if ![SLACK, MATRIX, DISCORD].contains(kind) {
                return Err(format!(
                    "disconnect takes slack, matrix or discord, not {kind:?}"
                ));
            }
            let flags = Flags::parse(rest)?;
            Ok(Command::Disconnect {
                kind: kind.to_string(),
                workspace: flags.required("--workspace")?,
                email: flags.required("--as")?,
                confirmed: flags.present("--yes"),
            })
        }
        ["email", "list", rest @ ..] => {
            let flags = Flags::parse(rest)?;
            Ok(Command::EmailList {
                email: flags.required("--as")?,
            })
        }
        ["email", "save", rest @ ..] => {
            let flags = Flags::parse(rest)?;
            let event = flags.required("--event")?;
            let scope = flags.required("--scope")?;
            Ok(Command::EmailSave {
                email: flags.required("--as")?,
                project: uuid_flag(&flags, "--project")?,
                event: EventKind::from_wire_name(&event)
                    .ok_or_else(|| format!("unknown event {event:?}"))?,
                scope: EmailScope::from_wire_name(&scope)
                    .ok_or_else(|| format!("scope must be all or mine, not {scope:?}"))?,
            })
        }
        ["email", "stop", rest @ ..] => {
            let flags = Flags::parse(rest)?;
            Ok(Command::EmailStop {
                email: flags.required("--as")?,
                project: uuid_flag(&flags, "--project")?,
                event: flags.required("--event")?,
            })
        }
        ["route", verb @ ("list" | "history" | "pause" | "resume" | "delete" | "edit" | "create"), rest @ ..] =>
        {
            let flags = Flags::parse(rest)?;
            let scope = ProjectScope {
                workspace: flags.required("--workspace")?,
                team: flags.required("--team")?,
                project: flags.required("--project")?,
            };
            let email = flags.required("--as")?;
            match *verb {
                "list" => Ok(Command::RouteList { scope, email }),
                "create" => Ok(Command::RouteCreate {
                    kind: flags.required("--kind")?,
                    destination: flags.required("--destination")?,
                    events: list_flag(&flags, "--events")?,
                    content_level: flags.required("--content-level")?,
                    shared_confirmed: flags.present("--shared-confirmed"),
                    lanes: flags
                        .optional("--lanes")
                        .map(split_list)
                        .unwrap_or_default(),
                    scope,
                    email,
                }),
                "history" => Ok(Command::RouteHistory {
                    route: uuid_flag(&flags, "--route")?,
                    scope,
                    email,
                }),
                "pause" | "resume" | "delete" => Ok(Command::RouteChange {
                    route: uuid_flag(&flags, "--route")?,
                    action: match *verb {
                        "pause" => ChangeKind::Pause,
                        "resume" => ChangeKind::Resume,
                        _ => ChangeKind::Delete,
                    },
                    scope,
                    email,
                }),
                _ => Ok(Command::RouteChange {
                    route: uuid_flag(&flags, "--route")?,
                    action: ChangeKind::Edit {
                        events: list_flag(&flags, "--events")?,
                        content_level: flags.required("--content-level")?,
                        lanes: flags
                            .optional("--lanes")
                            .map(split_list)
                            .unwrap_or_default(),
                    },
                    scope,
                    email,
                }),
            }
        }
        _ => Err("unknown command".to_string()),
    }
}

/// `--name value` pairs and bare `--name` switches, in any order.
struct Flags<'a> {
    pairs: Vec<(&'a str, Option<&'a str>)>,
}

impl<'a> Flags<'a> {
    fn parse(words: &[&'a str]) -> Result<Self, String> {
        let mut pairs = Vec::new();
        let mut index = 0;
        while index < words.len() {
            let word = words[index];
            if !word.starts_with("--") {
                return Err(format!("unexpected argument {word:?}"));
            }
            // A switch (`--yes`) takes no value; any other flag takes the next word.
            let value = match words.get(index + 1) {
                Some(next) if !next.starts_with("--") => {
                    index += 1;
                    Some(*next)
                }
                _ => None,
            };
            pairs.push((word, value));
            index += 1;
        }
        Ok(Flags { pairs })
    }

    fn optional(&self, name: &str) -> Option<&'a str> {
        self.pairs
            .iter()
            .find(|(flag, _)| *flag == name)
            .and_then(|(_, value)| *value)
    }

    fn required(&self, name: &str) -> Result<String, String> {
        self.optional(name)
            .map(str::to_string)
            .ok_or_else(|| format!("{name} is required"))
    }

    fn present(&self, name: &str) -> bool {
        self.pairs.iter().any(|(flag, _)| *flag == name)
    }
}

fn uuid_flag(flags: &Flags<'_>, name: &str) -> Result<Uuid, String> {
    let raw = flags.required(name)?;
    Uuid::parse_str(&raw).map_err(|_| format!("{name} must be a uuid, not {raw:?}"))
}

fn list_flag(flags: &Flags<'_>, name: &str) -> Result<Vec<String>, String> {
    let items = split_list(&flags.required(name)?);
    if items.is_empty() {
        return Err(format!("{name} needs at least one value"));
    }
    Ok(items)
}

fn split_list(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// Run one parsed command against the live store. Prints `key: value`
/// lines and the closing `status: OK`.
async fn perform(command: Command, store: Store) -> i32 {
    let name = command.name();
    let store = Arc::new(store);
    let services = Services::new(store.clone());
    match command {
        Command::EmailList { email } => match user_id(&store, &email).await {
            Ok(user) => email_list(&services, user, name).await,
            Err(code) => code,
        },
        Command::EmailSave {
            email,
            project,
            event,
            scope,
        } => match user_id(&store, &email).await {
            Ok(user) => {
                let input = [EmailChoiceInput {
                    project_id: project,
                    event,
                    scope,
                }];
                match services.save_project_emails(user, &input).await {
                    Ok(saved) => {
                        for choice in saved {
                            println!(
                                "saved: {} · {} · {}",
                                choice.project_name,
                                choice.event.wire_name(),
                                choice.scope.wire_name()
                            );
                        }
                        println!("status: OK");
                        0
                    }
                    Err(err) => fail(name, err),
                }
            }
            Err(code) => code,
        },
        Command::EmailStop {
            email,
            project,
            event,
        } => match user_id(&store, &email).await {
            Ok(user) => match services.stop_project_email(user, project, &event).await {
                Ok(stop) => {
                    println!(
                        "stopped: {} · {}",
                        stop.project_name,
                        stop.event.wire_name()
                    );
                    println!("status: OK");
                    0
                }
                Err(err) => fail(name, err),
            },
            Err(code) => code,
        },
        Command::MatrixConnect {
            workspace,
            email,
            homeserver,
        } => match principal(&store, &workspace, &email).await {
            Ok(principal) => match read_token(name) {
                Ok(token) => {
                    matrix_connect(&services, &store, principal, &homeserver, token, name).await
                }
                Err(code) => code,
            },
            Err(code) => code,
        },
        Command::MatrixTest { workspace, email } => {
            match principal(&store, &workspace, &email).await {
                Ok(principal) => matrix_test(&services, &store, &principal, name).await,
                Err(code) => code,
            }
        }
        Command::DiscordConnect {
            workspace,
            email,
            server,
        } => match principal(&store, &workspace, &email).await {
            Ok(principal) => match read_token(name) {
                Ok(token) => {
                    discord_connect(&services, &store, principal, &server, token, name).await
                }
                Err(code) => code,
            },
            Err(code) => code,
        },
        Command::DiscordTest {
            workspace,
            email,
            channel,
        } => match principal(&store, &workspace, &email).await {
            Ok(principal) => {
                discord_test(&services, &store, &principal, channel.as_deref(), name).await
            }
            Err(code) => code,
        },
        Command::SecretsKeyCreate { email } => match user_id(&store, &email).await {
            Ok(actor) => secrets_key_create(&store, actor, name).await,
            Err(code) => code,
        },
        Command::SlackAppSave { email, client_id } => match user_id(&store, &email).await {
            Ok(actor) => match read_slack_secrets() {
                Ok(secrets) => slack_app_save(&store, actor, client_id, secrets, name).await,
                Err(code) => code,
            },
            Err(code) => code,
        },
        Command::WorkspaceStatus { workspace, email } => {
            match principal(&store, &workspace, &email).await {
                Ok(principal) => match services.workspace_integrations(&principal).await {
                    Ok(view) => {
                        println!(
                            "slack: {}",
                            view.slack.as_deref().unwrap_or("not connected")
                        );
                        println!(
                            "slack-lost: {}",
                            if view.slack_lost.is_some() {
                                "yes"
                            } else {
                                "no"
                            }
                        );
                        match view.matrix {
                            Some(matrix) => {
                                println!("matrix: {}", matrix.connected);
                                println!("matrix-token: {}", matrix.token_saved);
                            }
                            None => println!("matrix: not connected"),
                        }
                        match view.discord {
                            Some(discord) => {
                                println!("discord: {}", discord.server_name);
                                println!("discord-token: {}", discord.token_saved);
                            }
                            None => println!("discord: not connected"),
                        }
                        println!("status: OK");
                        0
                    }
                    Err(err) => fail(name, err),
                },
                Err(code) => code,
            }
        }
        Command::Disconnect {
            kind,
            workspace,
            email,
            confirmed,
        } => match principal(&store, &workspace, &email).await {
            Ok(principal) => disconnect(&services, &principal, &kind, confirmed, name).await,
            Err(code) => code,
        },
        Command::RouteCreate {
            scope,
            kind,
            destination,
            events,
            content_level,
            lanes,
            shared_confirmed,
            email,
        } => match principal(&store, &scope.workspace, &email).await {
            Ok(principal) if kind == "matrix" => {
                route_create_matrix(
                    &services,
                    &store,
                    &principal,
                    &scope,
                    &destination,
                    (events, content_level, lanes),
                    name,
                )
                .await
            }
            Ok(principal) if kind == "slack" => {
                route_create_slack(
                    &services,
                    &store,
                    &principal,
                    &scope,
                    &destination,
                    (events, content_level, lanes, shared_confirmed),
                    name,
                )
                .await
            }
            Ok(principal) if kind == "discord" => {
                route_create_discord(
                    &services,
                    &store,
                    &principal,
                    &scope,
                    &destination,
                    (events, content_level, lanes),
                    name,
                )
                .await
            }
            Ok(_) => {
                eprintln!("{name}: --kind must be slack, matrix or discord");
                2
            }
            Err(code) => code,
        },
        Command::RouteList { scope, email } => {
            match principal(&store, &scope.workspace, &email).await {
                Ok(principal) => match services
                    .project_integrations(&principal, &scope.team, &scope.project)
                    .await
                {
                    Ok(view) => {
                        println!("project: {}", view.project_name);
                        for route in &view.routes {
                            println!(
                                "route: {} · {} · {} · {}",
                                route.id,
                                route.kind,
                                route.destination_label,
                                if route.paused { "paused" } else { "live" }
                            );
                        }
                        println!("status: OK");
                        0
                    }
                    Err(err) => fail(name, err),
                },
                Err(code) => code,
            }
        }
        Command::RouteHistory {
            scope,
            route,
            email,
        } => match principal(&store, &scope.workspace, &email).await {
            Ok(principal) => match services
                .route_history(&principal, &scope.team, &scope.project, route)
                .await
            {
                Ok(history) => {
                    println!("project: {}", history.project_name);
                    println!("route: {} · {}", history.kind, history.destination_label);
                    for row in &history.deliveries {
                        let at = row.occurred_at.format(&Rfc3339).unwrap_or_default();
                        println!(
                            "delivery: {at} · {} · {} · attempts {}",
                            row.event_kind, row.status, row.attempts
                        );
                    }
                    println!("status: OK");
                    0
                }
                Err(err) => fail(name, err),
            },
            Err(code) => code,
        },
        Command::RouteChange {
            scope,
            route,
            action,
            email,
        } => match principal(&store, &scope.workspace, &email).await {
            Ok(principal) => {
                let integrations = match boot(store.clone()).await {
                    Ok(integrations) => integrations,
                    Err(code) => return code,
                };
                let action = match action {
                    ChangeKind::Pause => RouteAction::Pause,
                    ChangeKind::Resume => RouteAction::Resume,
                    ChangeKind::Delete => RouteAction::Delete,
                    ChangeKind::Edit {
                        events,
                        content_level,
                        lanes,
                    } => RouteAction::Edit(RouteEditDraft {
                        events,
                        content_level,
                        lanes,
                    }),
                };
                let catalogs: &dyn DestinationCatalogs = &integrations;
                match services
                    .change_route(
                        &principal,
                        &scope.team,
                        &scope.project,
                        route,
                        action,
                        catalogs,
                        OffsetDateTime::now_utc(),
                    )
                    .await
                {
                    Ok(outcome) => {
                        println!("route: {route}");
                        println!("outcome: {}", describe_route_outcome(&outcome));
                        println!("status: OK");
                        0
                    }
                    Err(err) => fail(name, err),
                }
            }
            Err(code) => code,
        },
    }
}

fn describe_route_outcome(outcome: &foundry_store::integrations::RouteChangeOutcome) -> String {
    use foundry_store::integrations::RouteChangeOutcome::*;
    match outcome {
        Changed { cancelled } => format!("changed, {cancelled} pending deliveries cancelled"),
        Unchanged => "unchanged".to_string(),
        ProjectDeleted => "project deleted".to_string(),
    }
}

async fn email_list(services: &Services, user: Uuid, name: &str) -> i32 {
    match services.project_emails(user).await {
        Ok(emails) => {
            for project in &emails.projects {
                println!(
                    "project: {} · {} · {}",
                    project.project_id, project.workspace_name, project.project_name
                );
            }
            for choice in &emails.choices {
                println!(
                    "choice: {} · {} · {}",
                    choice.project_id, choice.event, choice.scope
                );
            }
            println!("status: OK");
            0
        }
        Err(err) => fail(name, err),
    }
}

async fn disconnect(
    services: &Services,
    principal: &Principal,
    kind: &str,
    confirmed: bool,
    name: &str,
) -> i32 {
    let preview = match services.disconnect_preview(principal, kind).await {
        Ok(Some(preview)) => preview,
        Ok(None) => {
            println!("kind: {kind}");
            println!("outcome: not connected");
            println!("status: OK");
            return 0;
        }
        Err(err) => return fail(name, err),
    };
    println!("kind: {kind} · {}", preview.label);
    println!("routes: {}", preview.routes);
    println!("projects: {}", preview.projects);
    if !confirmed {
        println!("outcome: preview only, pass --yes to disconnect");
        println!("status: OK");
        return 0;
    }
    match services
        .disconnect(principal, kind, OffsetDateTime::now_utc())
        .await
    {
        Ok(foundry_store::integrations::DisconnectOutcome::Disconnected { cancelled, .. }) => {
            println!("outcome: disconnected, {cancelled} pending deliveries cancelled");
            println!(
                "note: the vendor-side token is not revoked here; revoke it in {}",
                ChannelKind::from_wire_name(kind).map_or(kind, |kind| kind.display_name())
            );
            println!("status: OK");
            0
        }
        Ok(_) => {
            println!("outcome: not connected");
            println!("status: OK");
            0
        }
        Err(err) => fail(name, err),
    }
}

/// The acting user's id, by email. Exit 2 when no such user exists.
async fn user_id(store: &Store, email: &str) -> Result<Uuid, i32> {
    match store.user_id_by_email(&email.to_ascii_lowercase()).await {
        Ok(Some(id)) => Ok(id),
        Ok(None) => {
            eprintln!("foundry integrations: no user matches {email:?}");
            Err(2)
        }
        Err(err) => {
            eprintln!("foundry integrations: could not resolve {email:?}: {err}");
            Err(3)
        }
    }
}

/// The acting user acting within a workspace: both selectors resolve here.
async fn principal(store: &Store, workspace: &str, email: &str) -> Result<Principal, i32> {
    let workspaces = store.list_workspaces().await.map_err(|err| {
        eprintln!("foundry integrations: could not list workspaces: {err}");
        3
    })?;
    let Some((workspace_id, _)) = resolve_workspace_selector(&workspaces, workspace) else {
        eprintln!(
            "foundry integrations: no workspace matches {workspace:?}; \
             run `foundry doctor list-workspaces` to see each workspace's id and name."
        );
        return Err(2);
    };
    let user_id = user_id(store, email).await?;
    Ok(Principal::Human {
        user_id,
        workspace_id: *workspace_id,
    })
}

/// The integrations as the server boots them: the same settings, instance
/// keys and key file, so catalogues can open saved credentials.
async fn boot(store: Arc<Store>) -> Result<Integrations, i32> {
    let public_url = crate::integrations::config::public_url_or(
        |name| std::env::var(name).ok(),
        "http://localhost:8080",
    );
    let settings = IntegrationSettings::from_env(&public_url).map_err(|err| {
        eprintln!("foundry integrations: integration settings refused: {err}");
        3
    })?;
    let probe = StoreCapabilities::new(store);
    let key_file = InstanceKeyFile::of(&settings);
    Integrations::boot(settings, &*probe, &key_file, OffsetDateTime::now_utc())
        .await
        .map_err(|err| {
            eprintln!("foundry integrations: the Slack app's client could not be built: {err}");
            3
        })
}

/// The bot token, read from standard input (trailing newline dropped). Exit 2
/// when nothing was given.
fn read_token(name: &str) -> Result<String, i32> {
    let mut raw = String::new();
    if std::io::Read::read_to_string(&mut std::io::stdin(), &mut raw).is_err() {
        eprintln!("{name}: could not read the token from standard input");
        return Err(2);
    }
    let token = raw.trim_end_matches(['\r', '\n']).to_string();
    if token.trim().is_empty() {
        eprintln!(
            "{name}: pipe the bot access token on standard input, \
             for example: printf '%s' \"$TOKEN\" | {name} ..."
        );
        return Err(2);
    }
    Ok(token)
}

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
async fn matrix_connect(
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
async fn matrix_test(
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
                refusal_words(refusal, &connection.external_id)
            );
            4
        }
    }
}

/// Check the bot token and the server at Discord, seal the token for its row
/// and save the workspace's Discord connection, as the connect page does
/// (ADR-EIP-008 d2). Every refusal answers in the page's own words (K-D1 to
/// K-D3) and saves nothing. A sealing key that changed under the save is
/// reloaded once.
async fn discord_connect(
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
/// offers no link. Without `channel` nothing is posted,
/// as the Matrix test does; with it, the channel check a route makes runs and
/// one test message goes there, as the route form's Send test does (K-7). A
/// test is no delivery: nothing is saved.
async fn discord_test(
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
                eprintln!("{name}: {}", discord_refusal_words(refusal));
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
                println!("posted: nothing");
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
            eprintln!("{name}: {}", discord_refusal_words(refusal));
            4
        }
    }
}

/// Save a Discord route to a channel the bot can post in, as the project page
/// does: the same channel check decides it (ADR-EIP-008 d3), so a channel of
/// another type and one the permission rule refuses answer in the page's words
/// and nothing is written.
async fn route_create_discord(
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

/// Generate the instance's secrets key, or move its stored credentials under
/// one, as the instance page's Generate and Move do: the door the key mode
/// offers, then the write in one transaction. Only an instance administrator.
async fn secrets_key_create(store: &Arc<Store>, actor: Uuid, name: &str) -> i32 {
    match store.is_instance_admin(actor).await {
        Ok(true) => {}
        Ok(false) => {
            eprintln!("{name}: only an instance administrator can change the secrets key");
            return 2;
        }
        Err(err) => {
            eprintln!("{name}: could not check instance administrator status: {err}");
            return 3;
        }
    }
    let integrations = match boot(store.clone()).await {
        Ok(integrations) => integrations,
        Err(code) => return code,
    };
    let mode = integrations.key_mode();
    let degraded = integrations.secrets_check().degraded();
    let offered =
        KeyOffer::Generate.applies(mode, degraded) || KeyOffer::Move.applies(mode, degraded);
    if !offered {
        println!("secrets-key: nothing to do, a secrets key is already in use");
        println!("key-mode: {mode:?}");
        println!("status: OK");
        return 0;
    }
    let settings = integrations.settings();
    let Some(instance) = settings.secrets.as_ref() else {
        eprintln!("{name}: no instance key is set; set FOUNDRY_INSTANCE_KEY first");
        return 4;
    };
    let Some(plan) = plan_generate(instance, settings.key_wrapper(), Some(actor)) else {
        eprintln!("{name}: could not generate the secrets key");
        return 3;
    };
    let reseal = |slot, sealed: &[u8]| {
        plan.reseal(instance, &sealed_slot(slot), sealed)
            .map(Some)
            .ok_or(ResealRefused)
    };
    let writes = StoreCapabilities::new(store.clone());
    let outcome = writes
        .store_secrets_key(&plan.key, &plan.canary, OffsetDateTime::now_utc(), &reseal)
        .await;
    match outcome {
        Ok(SecretsKeyOutcome::Stored { resealed, version }) => {
            println!("secrets-key: stored");
            println!("resealed: {resealed}");
            println!("version: {version}");
            println!("status: OK");
            0
        }
        Ok(SecretsKeyOutcome::AlreadyStored { key_id }) => {
            println!("secrets-key: already stored");
            println!("key-id: {key_id}");
            println!("status: OK");
            0
        }
        Ok(SecretsKeyOutcome::Refused(ResealRefused)) => {
            eprintln!("{name}: a stored credential could not be re-sealed; nothing changed");
            4
        }
        Err(err) => {
            eprintln!("{name}: {err}");
            3
        }
    }
}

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
fn read_slack_secrets() -> Result<(String, String), i32> {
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
async fn slack_app_save(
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

/// Save a Matrix route as the project page does: the bot joins the room and
/// reads it, the room must be unencrypted, the route is saved, and the bot
/// leaves a room that no route uses any more when the save fails.
async fn route_create_matrix(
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

/// Save a Slack route to a channel the bot can post to, as the project page
/// does: the channel must be listed for the bot, and a channel shared with
/// another organisation needs the admin's confirmation.
async fn route_create_slack(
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

/// Print a service failure and return its exit code.
fn fail(name: &str, err: IntegrationError) -> i32 {
    match err {
        IntegrationError::NotFound => {
            eprintln!("{name}: not found, or you are not an admin of this workspace");
            2
        }
        IntegrationError::Unavailable(kind) => {
            eprintln!(
                "{name}: the {kind} connection cannot be read; \
                 check the secrets key (see foundry doctor rotate-secrets)"
            );
            4
        }
        IntegrationError::Store(err) => {
            eprintln!("{name}: {err}");
            3
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn a_switch_takes_no_value_and_a_flag_takes_the_next_word() {
        let command = plan(&words(
            "disconnect slack --workspace Canzan --as a@b.c --yes",
        ))
        .unwrap();
        assert_eq!(
            command,
            Command::Disconnect {
                kind: "slack".into(),
                workspace: "Canzan".into(),
                email: "a@b.c".into(),
                confirmed: true,
            }
        );
    }

    #[test]
    fn disconnect_takes_only_a_chat_kind() {
        let err = plan(&words("disconnect teams --workspace W --as a@b.c")).unwrap_err();
        assert!(err.contains("slack, matrix or discord"), "{err}");
    }

    /// The operator disconnects Discord as they disconnect Slack and Matrix:
    /// the same verb, the same flags (the web door's parity, ADR-EIP-008 d7).
    #[test]
    fn disconnect_takes_each_chat_kind() {
        for kind in [SLACK, MATRIX, DISCORD] {
            let command = plan(&words(&format!(
                "disconnect {kind} --workspace Canzan --as a@b.c --yes"
            )))
            .unwrap();
            assert_eq!(
                command,
                Command::Disconnect {
                    kind: kind.to_string(),
                    workspace: "Canzan".into(),
                    email: "a@b.c".into(),
                    confirmed: true,
                }
            );
        }
    }

    #[test]
    fn a_missing_required_flag_names_it() {
        let err = plan(&words("route list --team t --project p --as a@b.c")).unwrap_err();
        assert_eq!(err, "--workspace is required");
    }

    #[test]
    fn route_edit_reads_events_and_optional_lanes() {
        let command = plan(&words(
            "route edit --workspace W --team t --project p --route 0195a1b2-0000-7000-8000-000000000001 --events issue.created,issue.moved --content-level title --as a@b.c",
        ))
        .unwrap();
        match command {
            Command::RouteChange {
                action:
                    ChangeKind::Edit {
                        events,
                        content_level,
                        lanes,
                    },
                ..
            } => {
                assert_eq!(events, vec!["issue.created", "issue.moved"]);
                assert_eq!(content_level, "title");
                assert!(lanes.is_empty());
            }
            other => panic!("expected an edit, got {other:?}"),
        }
    }

    #[test]
    fn email_save_rejects_an_unknown_scope() {
        let err = plan(&words(
            "email save --as a@b.c --project 0195a1b2-0000-7000-8000-000000000001 --event issue.created --scope everyone",
        ))
        .unwrap_err();
        assert!(err.contains("scope must be all or mine"), "{err}");
    }

    #[test]
    fn matrix_connect_needs_a_homeserver_and_never_takes_the_token_as_an_argument() {
        let command = plan(&words(
            "matrix connect --workspace W --homeserver https://matrix.example.org --as a@b.c",
        ))
        .unwrap();
        assert_eq!(
            command,
            Command::MatrixConnect {
                workspace: "W".into(),
                email: "a@b.c".into(),
                homeserver: "https://matrix.example.org".into(),
            }
        );
        let err = plan(&words("matrix connect --workspace W --as a@b.c")).unwrap_err();
        assert_eq!(err, "--homeserver is required");
    }

    #[test]
    fn route_create_reads_destination_events_and_optional_lanes() {
        let command = plan(&words(
            "route create --workspace W --team t --project p --kind matrix --destination !room:example.org --events issue.created --content-level title --as a@b.c",
        ))
        .unwrap();
        match command {
            Command::RouteCreate {
                kind,
                destination,
                events,
                content_level,
                lanes,
                ..
            } => {
                assert_eq!(kind, "matrix");
                assert_eq!(destination, "!room:example.org");
                assert_eq!(events, vec!["issue.created"]);
                assert_eq!(content_level, "title");
                assert!(lanes.is_empty());
            }
            other => panic!("expected a route create, got {other:?}"),
        }
    }

    #[test]
    fn secrets_key_create_and_slack_app_save_parse() {
        assert_eq!(
            plan(&words("secrets-key create --as a@b.c")).unwrap(),
            Command::SecretsKeyCreate {
                email: "a@b.c".into()
            }
        );
        assert_eq!(
            plan(&words("slack app save --client-id 123.456 --as a@b.c")).unwrap(),
            Command::SlackAppSave {
                email: "a@b.c".into(),
                client_id: "123.456".into()
            }
        );
        let err = plan(&words("slack app save --as a@b.c")).unwrap_err();
        assert_eq!(err, "--client-id is required");
    }
}
