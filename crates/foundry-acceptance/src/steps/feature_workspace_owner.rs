//! workspace-owner step definitions (`tests/features/workspace-owner.feature`,
//! DISTILL 2026-12-22; ADR-WO-001, docs/feature/workspace-owner/architecture.md).
//!
//! The steps reuse the external-integration-plugins driver
//! ([`crate::support::external_integration_plugins`], `eip`) for the workspace,
//! its people, its sessions, its CSRF token and its page readers, and
//! [`crate::support::team_membership`] (`tm`) for the shipped workspace-removal
//! door and the refusal reader. They own only what is this feature's: the two
//! owner doors, the operator's `set-owner` / `set-role` / `list-users` lines,
//! and the staged upgrade that proves the backfill.
//!
//! Driving ports, and nothing else (WO d6): `GET|POST /workspace/owner`, the
//! workspace integrations page, `POST /workspace/members/remove`, and the
//! prebuilt `foundry doctor` binary (`list-users`, `set-role`, `set-owner`,
//! `provision-workspace`). SQL is used to seed the pre-release install and to
//! read nothing at all afterwards: every observation of who owns a workspace
//! goes through `foundry doctor list-users --workspace <name>`, which is where
//! WO d6 puts the `workspace-owner:` line. No step reaches into `foundry-store`
//! or `foundry-app`: the owner code does not exist yet, and these scenarios
//! must fail on a public observation, never on a missing symbol.
//!
//! Two Givens establish an owner through the public door the feature adds
//! (`foundry doctor set-owner`, WO d6; the brief's test substrate forbids
//! setting it with SQL). They record what the command answered instead of
//! asserting it, so a scenario fails on the observation it exists for, with
//! that answer quoted in the message — not on a precondition panic. Before the
//! feature is built every such scenario is RED on its own `Then`.
//!
//! Phrases are global across the suite (cucumber-rs has one registry), so every
//! regex here is anchored and names something only this feature says (the
//! workspace owner page, an owner change, "owns Canzan Labs", the operator's
//! command line, the upgrade). Where another feature's phrase already says what
//! a scenario means — "the Canzan Labs workspace with these people", "Priya
//! opens the workspace integrations page", "Priya reads …", "Tomás reads …",
//! "Lena gets the same not-found page any unknown address gets", "the visitor
//! is sent to sign in, as from any page that needs a session", "Tomás removes
//! Priya Raman from Canzan Labs", "… is told …", "Priya Raman is this Foundry's
//! instance admin" — the feature file uses it unchanged.

use crate::support::external_integration_plugins as eip;
use crate::support::harness::fresh_schema_pool_no_migrations;
use crate::support::html_assertions::{parse, select_all};
use crate::support::team_membership as tm;
use crate::support::test_migration::{self, TestMigrationsDir};
use crate::world::FoundryWorld;
use cucumber::{given, then, when};
use foundry_store::run_migrations_from_dir;
use sqlx::PgPool;

// =========================================================================== doors

/// The workspace admin's owner doors (WO d6).
const OWNER_PAGE: &str = "/workspace/owner";
/// The workspace the provisioning scenario creates (the suite's second
/// workspace name; the Background seeds only Canzan Labs).
const PROVISIONED: &str = "Globex";
/// The address the provisioning door gives the new workspace's first admin. A
/// provisioned workspace always starts with an account of its own, so this is
/// not a sixth person of the roster: no scenario names or signs in as her.
const FIRST_ADMIN: &str = "first.admin@canzan.dev";
/// The `InProcHarness` session secret, so `provision-workspace` can sign the
/// invite link the shipped server would verify.
const SESSION_SECRET: &str = "test-only-secret-must-be-at-least-32-bytes-long-please-yes";
/// The last migration before the workspace-owner release, and the release's own
/// (WO d1: `0040_workspace_owner.sql`).
const BEFORE_RELEASE: u64 = 39;
const RELEASE: u64 = 40;
/// The home workspace of the Background.
const HOME: &str = "Canzan Labs";

// =========================================================================== state

/// What one `foundry doctor …` answered: exit status, stdout, stderr.
#[derive(Debug, Clone, Default)]
pub struct Cli {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Cli {
    fn quoted(&self, what: &str) -> String {
        format!(
            "`foundry doctor {what}` exited {} with stdout {:?} and stderr {:?}",
            self.code, self.out, self.err
        )
    }
}

/// The install the upgrade scenario stages: a schema migrated to the history
/// before the release, its live URL for the operator's command, and the staged
/// directories (kept alive for the scenario).
#[derive(Debug)]
pub struct Upgrade {
    pub pool: PgPool,
    pub url: String,
    pub staged: Vec<TestMigrationsDir>,
}

/// Per-scenario state of this feature (boxed in the World: an inline field
/// overflows the main thread's stack).
#[derive(Debug, Default)]
pub struct WoState {
    /// The command the scenario's `When` ran.
    pub cli: Option<Cli>,
    /// What a Given's `set-owner` answered, quoted in every failure message.
    pub given: Option<Cli>,
    /// The two commands of the concurrent change.
    pub race: Vec<Cli>,
    /// The staged pre-release install.
    pub upgrade: Option<Upgrade>,
}

fn state(world: &mut FoundryWorld) -> &mut WoState {
    &mut world.wo
}

// =========================================================================== the operator's binary

/// Run the prebuilt `foundry doctor` against `url`, and keep what it answered.
async fn doctor(url: String, args: Vec<String>) -> Cli {
    let out = tokio::task::spawn_blocking(move || {
        assert_cmd::Command::cargo_bin("foundry")
            .expect("the prebuilt foundry binary")
            .env("DATABASE_URL", url)
            .env("SESSION_SECRET", SESSION_SECRET)
            .env("FOUNDRY_PUBLIC_URL", "http://localhost")
            .args(args.iter().map(String::as_str).collect::<Vec<_>>())
            .output()
            .expect("run the operator's foundry doctor")
    })
    .await
    .expect("join the operator's command");
    Cli {
        code: out.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&out.stdout).into_owned(),
        err: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// The same, against the database this scenario's Foundry serves.
async fn doctor_here(world: &FoundryWorld, args: &[&str]) -> Cli {
    let (url, _schema) = eip::database_url(world).await;
    doctor(url, args.iter().map(|a| a.to_string()).collect()).await
}

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

// =========================================================================== the operator's listing

/// One person as `foundry doctor list-users --workspace <name>` prints her.
#[derive(Debug, Clone)]
struct Listed {
    email: String,
    role: String,
    /// `None` when the listing carries no `workspace-owner:` line for her.
    owner: Option<bool>,
}

fn listed(stdout: &str) -> Vec<Listed> {
    let mut rows: Vec<Listed> = Vec::new();
    for line in stdout.lines() {
        let Some((key, value)) = line.split_once(": ") else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "user-id" => rows.push(Listed {
                email: String::new(),
                role: String::new(),
                owner: None,
            }),
            "user-email" => {
                if let Some(last) = rows.last_mut() {
                    last.email = value.to_string();
                }
            }
            "workspace-role" => {
                if let Some(last) = rows.last_mut() {
                    last.role = value.to_string();
                }
            }
            "workspace-owner" => {
                if let Some(last) = rows.last_mut() {
                    last.owner = Some(value == "true");
                }
            }
            _ => {}
        }
    }
    rows
}

/// The workspace's people as the operator reads them. `list-users` ships today,
/// so a non-zero exit here is a broken harness, not this feature's RED.
async fn listing(url: String, workspace: &str) -> (Vec<Listed>, Cli) {
    let cli = doctor(
        url,
        args(&["doctor", "list-users", "--workspace", workspace]),
    )
    .await;
    assert_eq!(
        cli.code,
        0,
        "the operator can list {workspace:?}'s people; {}",
        cli.quoted("list-users")
    );
    let rows = listed(&cli.out);
    assert!(
        !rows.is_empty(),
        "the operator's listing names at least one person of {workspace:?}; {}",
        cli.quoted("list-users")
    );
    (rows, cli)
}

async fn listing_here(world: &FoundryWorld, workspace: &str) -> (Vec<Listed>, Cli) {
    let (url, _schema) = eip::database_url(world).await;
    listing(url, workspace).await
}

/// Every person the listing says owns the workspace. Fails when the listing
/// carries no `workspace-owner:` line at all — the state before WO d6 is built.
fn owners(rows: &[Listed], cli: &Cli, workspace: &str) -> Vec<String> {
    assert!(
        rows.iter().all(|r| r.owner.is_some()),
        "WHAT: `foundry doctor list-users --workspace {workspace:?}` prints no \
         `workspace-owner:` line for every person it lists. \
         WHY: the operator reads who owns a workspace there, beside \
         `workspace-role:` (WO d6). \
         HOW: print `workspace-owner: true|false` for each member; {}",
        cli.quoted("list-users")
    );
    rows.iter()
        .filter(|r| r.owner == Some(true))
        .map(|r| r.email.clone())
        .collect()
}

/// Exactly one of `wanted` owns the workspace, and nobody else does (L1).
fn assert_one_owner(rows: &[Listed], cli: &Cli, workspace: &str, wanted: &[String]) {
    let owners = owners(rows, cli, workspace);
    assert_eq!(
        owners.len(),
        1,
        "WHAT: {} people own {workspace:?}, not one. \
         WHY: a workspace has exactly one owner after every write (WO L1). \
         HOW: clear the old owner in the same transaction as the new one; {}",
        owners.len(),
        cli.quoted("list-users")
    );
    assert!(
        wanted.contains(&owners[0]),
        "WHAT: {:?} owns {workspace:?}, not one of {wanted:?}. \
         WHY: the owner is the person the scenario's door named (WO d4). \
         HOW: move the owner flag to that admin; {}",
        owners[0],
        cli.quoted("list-users")
    );
}

fn email(world: &FoundryWorld, person: &str) -> String {
    tm::resolve_person(world, person).email
}

// =========================================================================== Given

/// "Priya Raman owns Canzan Labs" — through the public door WO d6 adds. What
/// the command answered is kept, not asserted: a scenario of this feature must
/// fail on its own observation, with this answer quoted beside it.
#[given(regex = r"^(Priya Raman|Tomás Rivera) owns Canzan Labs$")]
async fn given_owns(world: &mut FoundryWorld, who: String) {
    let addr = email(world, &who);
    let cli = doctor_here(
        world,
        &["doctor", "set-owner", "--workspace", HOME, "--email", &addr],
    )
    .await;
    state(world).given = Some(cli);
}

/// "Sam Okafor is also a workspace admin" — the shipped role door.
#[given(regex = r"^Sam Okafor is also a workspace admin$")]
async fn given_sam_admin(world: &mut FoundryWorld) {
    let addr = email(world, "Sam Okafor");
    set_role(world, &addr, "admin").await;
}

/// "Tomás Rivera is no longer a workspace admin" — the shipped role door, so
/// the owner becomes the only admin.
#[given(regex = r"^Tomás Rivera is no longer a workspace admin$")]
async fn given_tomas_member(world: &mut FoundryWorld) {
    let addr = email(world, "Tomás Rivera");
    set_role(world, &addr, "member").await;
}

async fn set_role(world: &mut FoundryWorld, addr: &str, role: &str) {
    let cli = doctor_here(
        world,
        &[
            "doctor",
            "set-role",
            "--workspace",
            HOME,
            "--email",
            addr,
            "--role",
            role,
        ],
    )
    .await;
    assert_eq!(
        cli.code,
        0,
        "the shipped role door makes {addr} a {role}; {}",
        cli.quoted("set-role")
    );
}

/// "Canzan Labs was written straight into the database, with no owner" — which
/// is what the Background did (the brief's R1 fixture): the workspace and its
/// memberships were inserted past the store, so no writer ever set an owner.
#[given(regex = r"^Canzan Labs was written straight into the database, with no owner$")]
async fn given_raw_workspace(world: &mut FoundryWorld) {
    let admins: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM workspace_memberships m
          JOIN workspaces w ON w.id = m.workspace_id
          WHERE w.name = $1 AND m.role = 'admin'",
    )
    .bind(HOME)
    .fetch_one(&tm::pool(world))
    .await
    .expect("read how many admins the seeded workspace has");
    assert!(
        admins > 0,
        "the Background's workspace was written with admins, as R1's fixture needs"
    );
}

/// "an older Canzan Labs install whose admins joined in a known order" — a
/// fresh schema migrated with the history BEFORE the release, holding one
/// workspace whose earliest admin is Priya and whose later admin is Tomás.
#[given(regex = r"^an older Canzan Labs install whose admins joined in a known order$")]
async fn given_older_install(world: &mut FoundryWorld) {
    let (_schema, pool, url) = fresh_schema_pool_no_migrations().await;
    let staged = test_migration::stage_subset(BEFORE_RELEASE)
        .expect("stage the migration history before the workspace-owner release");
    run_migrations_from_dir(&pool, staged.path())
        .await
        .expect("apply the older install's migration history");

    let workspace = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO workspaces (id, name) VALUES ($1, $2)")
        .bind(workspace)
        .bind(HOME)
        .execute(&pool)
        .await
        .expect("insert the older install's workspace");

    for (name, addr, joined) in [
        ("Priya Raman", "priya@canzan.dev", "2025-06-01T00:00:00Z"),
        (
            "Tomás Rivera",
            "tomas.rivera@canzan.dev",
            "2025-09-15T00:00:00Z",
        ),
    ] {
        let person = uuid::Uuid::now_v7();
        sqlx::query(
            "INSERT INTO users (id, email_lower, email_display, display_name, password_hash)
                  VALUES ($1, $2, $2, $3, 'phc$dummy')",
        )
        .bind(person)
        .bind(addr)
        .bind(name)
        .execute(&pool)
        .await
        .expect("insert an older install's person");
        sqlx::query(
            "INSERT INTO workspace_memberships (workspace_id, user_id, role, created_at)
                  VALUES ($1, $2, 'admin', $3)",
        )
        .bind(workspace)
        .bind(person)
        .bind(tm::ts(joined))
        .execute(&pool)
        .await
        .expect("insert an older install's admin membership");
    }

    state(world).upgrade = Some(Upgrade {
        pool,
        url,
        staged: vec![staged],
    });
}

// =========================================================================== When

/// "the operator upgrades Foundry to the workspace-owner release" — the shipped
/// migration runner, with the release's migrations staged beside the older
/// history, exactly as a binary upgrade applies them.
#[when(regex = r"^the operator upgrades Foundry to the workspace-owner release$")]
async fn when_upgrade(world: &mut FoundryWorld) {
    let pool = state(world)
        .upgrade
        .as_ref()
        .expect("the older install the Given staged")
        .pool
        .clone();
    let staged = test_migration::stage_subset(RELEASE)
        .expect("stage the migration history up to the workspace-owner release");
    run_migrations_from_dir(&pool, staged.path())
        .await
        .expect("apply the upgrade's migration history");
    state(world)
        .upgrade
        .as_mut()
        .expect("the older install the Given staged")
        .staged
        .push(staged);
}

/// "the operator provisions the workspace "Globex" for a first admin" — the
/// shipped provisioning door (WO d2's second creation path).
#[when(regex = r#"^the operator provisions the workspace "Globex" for a first admin$"#)]
async fn when_provision(world: &mut FoundryWorld) {
    let acting = email(world, "Priya Raman");
    let cli = doctor_here(
        world,
        &[
            "doctor",
            "provision-workspace",
            "--name",
            PROVISIONED,
            "--admin-email",
            FIRST_ADMIN,
            "--as",
            &acting,
        ],
    )
    .await;
    assert_eq!(
        cli.code,
        0,
        "the shipped provisioning door creates {PROVISIONED} and its first admin; {}",
        cli.quoted("provision-workspace")
    );
    state(world).cli = Some(cli);
}

/// "<person> opens the workspace owner page".
#[when(regex = r"^(Priya|Tomás|Lena|a signed-out visitor) opens the workspace owner page$")]
async fn when_opens_owner_page(world: &mut FoundryWorld, who: String) {
    let answer = eip::get(world, &who, OWNER_PAGE).await;
    world.eip.when_answer = Some(answer);
}

/// "<person> submits an owner change for Canzan Labs" — the owner door's POST,
/// naming an admin, from someone who may not have it.
#[when(regex = r"^(Lena|a signed-out visitor) submits an owner change for Canzan Labs$")]
async fn when_submits_owner_change(world: &mut FoundryWorld, who: String) {
    let target = tm::resolve_person(world, "Tomás Rivera").id;
    let answer = submit_owner(world, &who, target).await;
    world.eip.when_answer = Some(answer);
}

/// "<admin> presses "Make owner" on <admin>'s row" — read the page, then post
/// what its button carries for that person.
#[when(regex = r#"^(Priya|Tomás) presses "Make owner" on (Priya Raman|Tomás Rivera)'s row$"#)]
async fn when_presses_make_owner(world: &mut FoundryWorld, who: String, target: String) {
    let page = eip::get(world, &who, OWNER_PAGE).await;
    let id = tm::resolve_person(world, &target).id;
    let offered = offered_user_ids(&page.body);
    assert!(
        offered.contains(&id.to_string()),
        "WHAT: {who} finds no \"Make owner\" button on {target}'s row. \
         WHY: an admin changes the owner by pressing the button the page offers \
         on another admin (WO d6, d7). \
         HOW: render a {OWNER_PAGE} form with user_id {id} and a \"Make owner\" \
         button; the page offers {offered:?}; {}",
        tm::describe(&page)
    );
    let answer = submit_owner(world, &who, id).await;
    world.eip.when_answer = Some(answer);
}

/// "Priya submits an owner change naming Lena Park" — a target the page offers
/// no button for, because she is a member (WO d4 `NotAdmin`).
#[when(regex = r"^Priya submits an owner change naming (Lena Park|Sam Okafor)$")]
async fn when_submits_member(world: &mut FoundryWorld, target: String) {
    let id = tm::resolve_person(world, &target).id;
    let answer = submit_owner(world, "Priya", id).await;
    world.eip.when_answer = Some(answer);
}

async fn submit_owner(world: &mut FoundryWorld, who: &str, target: uuid::Uuid) -> tm::Answer {
    let fields = vec![("user_id".to_string(), target.to_string())];
    eip::post(world, who, OWNER_PAGE, &fields, true).await
}

/// "the operator makes <person> the owner of Canzan Labs" (WO d6 `set-owner`).
#[when(
    regex = r"^the operator makes (Priya Raman|Tomás Rivera|Lena Park) the owner of Canzan Labs$"
)]
async fn when_operator_sets_owner(world: &mut FoundryWorld, who: String) {
    let addr = email(world, &who);
    let cli = doctor_here(
        world,
        &["doctor", "set-owner", "--workspace", HOME, "--email", &addr],
    )
    .await;
    state(world).cli = Some(cli);
}

/// "the operator makes Priya Raman a member of Canzan Labs" — the shipped
/// `set-role` door, against the owner (WO d3).
#[when(regex = r"^the operator makes (Priya Raman) a member of Canzan Labs$")]
async fn when_operator_demotes(world: &mut FoundryWorld, who: String) {
    let addr = email(world, &who);
    let cli = doctor_here(
        world,
        &[
            "doctor",
            "set-role",
            "--workspace",
            HOME,
            "--email",
            &addr,
            "--role",
            "member",
        ],
    )
    .await;
    state(world).cli = Some(cli);
}

/// "Tomás Rivera and Sam Okafor are made the owner of Canzan Labs at the same
/// moment" — two owner changes in flight together (R3, sample-bounded).
#[when(
    regex = r"^Tomás Rivera and Sam Okafor are made the owner of Canzan Labs at the same moment$"
)]
async fn when_race(world: &mut FoundryWorld) {
    let (url, _schema) = eip::database_url(world).await;
    let first = email(world, "Tomás Rivera");
    let second = email(world, "Sam Okafor");
    let one = doctor(
        url.clone(),
        args(&[
            "doctor",
            "set-owner",
            "--workspace",
            HOME,
            "--email",
            &first,
        ]),
    );
    let two = doctor(
        url,
        args(&[
            "doctor",
            "set-owner",
            "--workspace",
            HOME,
            "--email",
            &second,
        ]),
    );
    let (one, two) = tokio::join!(one, two);
    state(world).race = vec![one, two];
}

// =========================================================================== Then

/// The upgraded install's owner is its earliest admin (WO d1's backfill).
#[then(regex = r"^the upgraded install names (Priya Raman) the owner of Canzan Labs$")]
async fn then_upgraded_owner(world: &mut FoundryWorld, who: String) {
    let url = state(world)
        .upgrade
        .as_ref()
        .expect("the older install the Given staged")
        .url
        .clone();
    let wanted = match who.as_str() {
        "Priya Raman" => "priya@canzan.dev".to_string(),
        other => panic!("{other:?} is not one of the older install's admins"),
    };
    let (rows, cli) = listing(url, HOME).await;
    assert_one_owner(&rows, &cli, HOME, &[wanted]);
}

/// The provisioned workspace's first admin owns it (WO d2).
#[then(regex = r"^the first admin of Globex owns it$")]
async fn then_first_admin_owns(world: &mut FoundryWorld) {
    let (rows, cli) = listing_here(world, PROVISIONED).await;
    let owners = owners(&rows, &cli, PROVISIONED);
    assert_eq!(
        owners,
        vec![FIRST_ADMIN.to_string()],
        "WHAT: {PROVISIONED}'s first admin does not own it. \
         WHY: creation makes the first admin the owner (WO d2). \
         HOW: insert that membership with the owner flag set; {}",
        cli.quoted("list-users")
    );
}

#[then(regex = r"^exactly one person owns Globex$")]
async fn then_one_owner_globex(world: &mut FoundryWorld) {
    let (rows, cli) = listing_here(world, PROVISIONED).await;
    assert_one_owner(&rows, &cli, PROVISIONED, &[FIRST_ADMIN.to_string()]);
}

#[then(regex = r"^exactly one person owns Canzan Labs: (Priya Raman|Tomás Rivera)$")]
async fn then_one_owner_home(world: &mut FoundryWorld, who: String) {
    let wanted = email(world, &who);
    let (rows, cli) = listing_here(world, HOME).await;
    assert_one_owner(&rows, &cli, HOME, &[wanted]);
}

#[then(regex = r"^exactly one person owns Canzan Labs, either (Tomás Rivera) or (Sam Okafor)$")]
async fn then_one_owner_of_two(world: &mut FoundryWorld, first: String, second: String) {
    let wanted = vec![email(world, &first), email(world, &second)];
    let (rows, cli) = listing_here(world, HOME).await;
    assert_one_owner(&rows, &cli, HOME, &wanted);
}

#[then(regex = r"^both commands exit 0$")]
async fn then_both_exit_zero(world: &mut FoundryWorld) {
    let race = state(world).race.clone();
    assert_eq!(race.len(), 2, "the When ran two commands");
    for cli in &race {
        assert_eq!(
            cli.code,
            0,
            "WHAT: an owner change did not succeed. \
             WHY: two changes to two different admins are both lawful; one is \
             serialised behind the other, neither fails (WO d4, R3). \
             HOW: take the workspace row FOR UPDATE and let the second change \
             follow the first; {}",
            cli.quoted("set-owner")
        );
    }
}

/// `<name> still owns Canzan Labs` — nothing was written by the refusal.
#[then(regex = r"^(Priya Raman|Tomás Rivera) still owns Canzan Labs$")]
async fn then_still_owns(world: &mut FoundryWorld, who: String) {
    let wanted = email(world, &who);
    let given = state(world).given.clone();
    let (rows, cli) = listing_here(world, HOME).await;
    let owners = owners(&rows, &cli, HOME);
    assert_eq!(
        owners,
        vec![wanted.clone()],
        "WHAT: {wanted} no longer owns {HOME}. \
         WHY: a refused operation writes nothing (WO d3/d4). \
         HOW: refuse before the write; {}{}",
        cli.quoted("list-users"),
        given
            .map(|g| format!(
                "; the scenario's owner was set with {}",
                g.quoted("set-owner")
            ))
            .unwrap_or_default()
    );
}

#[then(regex = r"^(Priya Raman) is still a workspace admin$")]
async fn then_still_admin(world: &mut FoundryWorld, who: String) {
    let addr = email(world, &who);
    let (rows, cli) = listing_here(world, HOME).await;
    let role = rows
        .iter()
        .find(|r| r.email == addr)
        .map(|r| r.role.clone())
        .unwrap_or_default();
    assert_eq!(
        role,
        "admin",
        "WHAT: {addr} is no longer an admin of {HOME}. \
         WHY: a refused demote leaves the role as it was (WO d3). \
         HOW: refuse before the write; {}",
        cli.quoted("list-users")
    );
}

#[then(regex = r"^(Priya Raman) is still in Canzan Labs$")]
async fn then_still_member(world: &mut FoundryWorld, who: String) {
    let addr = email(world, &who);
    let (rows, cli) = listing_here(world, HOME).await;
    assert!(
        rows.iter().any(|r| r.email == addr),
        "WHAT: {addr} is no longer in {HOME}. \
         WHY: a refused removal keeps the membership (WO d3). \
         HOW: refuse before the write; {}",
        cli.quoted("list-users")
    );
}

/// The integrations page offers the way in to the owner page (WO d6).
#[then(regex = r#"^Priya is offered a "Change" link to the workspace owner page$"#)]
async fn then_change_link(world: &mut FoundryWorld) {
    let answer = world
        .eip
        .when_answer
        .clone()
        .unwrap_or_else(|| tm::last(world).clone());
    let doc = parse(&answer.body);
    let found = select_all(&doc, &format!(r#"a[href="{OWNER_PAGE}"]"#))
        .into_iter()
        .map(|a| a.text().collect::<Vec<_>>().join(" "))
        .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>();
    assert!(
        found.iter().any(|t| t == "Change"),
        "WHAT: the workspace integrations page offers no \"Change\" link to {OWNER_PAGE}. \
         WHY: that page is how an admin reaches the owner page (WO d6, the \
         user's decision of 2026-12-22). \
         HOW: render the owner line with a Change link; the links to {OWNER_PAGE} \
         read {found:?}; {}",
        tm::describe(&answer)
    );
}

/// A door that answers a member with the uniform not-found page still answers
/// its admin (so "turned away" is told apart from "no such door").
#[then(regex = r"^Priya still finds the workspace owner page$")]
async fn then_priya_still_finds(world: &mut FoundryWorld) {
    let answer = eip::get(world, "Priya", OWNER_PAGE).await;
    assert_eq!(
        answer.status.as_u16(),
        200,
        "WHAT: the workspace owner page does not answer its own admin. \
         WHY: workspace admins reach it; only everyone else gets the uniform \
         404 (WO d6). \
         HOW: serve the page behind the is_workspace_admin gate; {}",
        tm::describe(&answer)
    );
    let text = tm::page_text(&answer.body);
    assert!(
        text.contains("Workspace owner"),
        "WHAT: the page an admin reaches is not titled \"Workspace owner\". \
         WHY: WO d7's copy, ratified on 2026-12-22. \
         HOW: title it so; the page reads {text:?}"
    );
}

/// Only the workspace's admins carry the button (WO d7).
#[then(regex = r#"^the people offered "Make owner" are exactly (Tomás Rivera)$"#)]
async fn then_make_owner_offered(world: &mut FoundryWorld, wanted: String) {
    let answer = world
        .eip
        .when_answer
        .clone()
        .unwrap_or_else(|| tm::last(world).clone());
    let ids = offered_user_ids(&answer.body);
    let mut names: Vec<String> = world
        .tm
        .people
        .iter()
        .filter(|p| ids.contains(&p.id.to_string()))
        .map(|p| p.name.clone())
        .collect();
    names.sort();
    let mut expected: Vec<String> = wanted.split(" and ").map(str::to_string).collect();
    expected.sort();
    assert_eq!(
        names,
        expected,
        "WHAT: the workspace owner page offers \"Make owner\" to {names:?}, not {expected:?}. \
         WHY: the button sits on each other admin, and ownership is only an \
         admin's (WO d7, d4). \
         HOW: render one Make owner form per admin who is not the owner; the \
         page posts {ids:?} to {OWNER_PAGE}; {}",
        tm::describe(&answer)
    );
}

/// The `user_id` values of the page's owner forms whose submit control reads
/// "Make owner" (WO d7, ratified copy). A form with another label is not
/// counted, so a page that says "Take ownership" offers nobody.
fn offered_user_ids(body: &str) -> Vec<String> {
    let doc = parse(body);
    let field = scraper::Selector::parse(r#"[name="user_id"]"#).expect("a user_id selector");
    let control = scraper::Selector::parse(r#"button, input[type="submit"]"#)
        .expect("a submit control selector");
    let mut out = Vec::new();
    for form in select_all(&doc, &format!(r#"form[action="{OWNER_PAGE}"]"#)) {
        let labelled = form.select(&control).any(|c| {
            let label = c
                .value()
                .attr("value")
                .map(str::to_string)
                .unwrap_or_else(|| c.text().collect::<String>());
            label.split_whitespace().collect::<Vec<_>>().join(" ") == "Make owner"
        });
        if !labelled {
            continue;
        }
        for element in form.select(&field) {
            if let Some(value) = element.value().attr("value") {
                if !value.is_empty() {
                    out.push(value.to_string());
                }
            }
        }
    }
    out
}

/// A workspace nobody ever owned shows no owner line, and no error (WO d5, R1).
#[then(regex = r"^Priya reads no owner line on the workspace integrations page$")]
async fn then_no_owner_line(world: &mut FoundryWorld) {
    let answer = world
        .eip
        .when_answer
        .clone()
        .unwrap_or_else(|| tm::last(world).clone());
    assert_eq!(
        answer.status.as_u16(),
        200,
        "WHAT: the workspace integrations page does not open. \
         WHY: a workspace with no owner is served whole, with nothing in the \
         owner's place (WO d5, R1). \
         HOW: treat a missing owner as nothing to show; {}",
        tm::describe(&answer)
    );
    let text = tm::page_text(&answer.body);
    assert!(
        !text.contains(&format!("owns {HOME}")),
        "WHAT: the page names an owner for a workspace that has none. \
         WHY: readers show nothing in place of a missing owner (WO d5). \
         HOW: render the line only when there is an owner; the page reads {text:?}"
    );
}

#[then(regex = r"^the operator's listing names no owner for Canzan Labs$")]
async fn then_listing_no_owner(world: &mut FoundryWorld) {
    let (rows, cli) = listing_here(world, HOME).await;
    let owners = owners(&rows, &cli, HOME);
    assert!(
        owners.is_empty(),
        "WHAT: {owners:?} owns {HOME}, which was written past the store. \
         WHY: only a writer that went through the store sets an owner; raw SQL \
         leaves none (WO d5, R1). \
         HOW: set the flag in the store's writers only; {}",
        cli.quoted("list-users")
    );
}

/// The operator's command succeeded and said so (WO d6).
#[then(regex = r#"^the command line prints "([^"]+)" and exits 0$"#)]
async fn then_cli_prints(world: &mut FoundryWorld, wanted: String) {
    let cli = state(world).cli.clone().expect("the When ran a command");
    assert_eq!(
        cli.code,
        0,
        "WHAT: the operator's command did not succeed. \
         WHY: an owner change the store accepts exits 0 (WO d6). \
         HOW: report it with that status; {}",
        cli.quoted("set-owner")
    );
    assert!(
        cli.out.contains(&wanted),
        "WHAT: the command's answer does not read {wanted:?}. \
         WHY: WO d6's words, aligned with the shipped set-role lines. \
         HOW: print them on stdout; {}",
        cli.quoted("set-owner")
    );
}

#[then(regex = r"^the command line names the new owner (\S+@\S+)$")]
async fn then_cli_names_owner(world: &mut FoundryWorld, addr: String) {
    let cli = state(world).cli.clone().expect("the When ran a command");
    assert!(
        cli.out.contains(&format!("owner: {addr}")),
        "WHAT: the command's answer does not read \"owner: {addr}\". \
         WHY: the operator reads who owns the workspace now (WO d6). \
         HOW: print the owner's address beside the workspace's; {}",
        cli.quoted("set-owner")
    );
}

/// The operator's command was refused, with its reason and exit 4 (WO d6).
// The words are in single quotes: the shipped `set-role` lines quote the
// workspace name with double quotes.
#[then(regex = r"^the command line refuses with '(.+)' and exits 4$")]
async fn then_cli_refuses(world: &mut FoundryWorld, wanted: String) {
    let cli = state(world).cli.clone().expect("the When ran a command");
    assert!(
        cli.err.contains(&wanted),
        "WHAT: the command's refusal does not read {wanted:?} on stderr. \
         WHY: WO d6's words for this refusal. \
         HOW: write them to stderr, and nothing to the database; {}",
        cli.quoted("the refused command")
    );
    assert_eq!(
        cli.code,
        4,
        "WHAT: the refused command exited {}, not 4. \
         WHY: a refusal the operator can act on exits 4, as the shipped \
         set-role refusals do (WO d6). \
         HOW: return 4; {}",
        cli.code,
        cli.quoted("the refused command")
    );
}

/// `last-admin` is answered before ownership (WO d3): the useful answer first.
#[then(regex = r"^that refusal says nothing about ownership$")]
async fn then_refusal_silent_on_ownership(world: &mut FoundryWorld) {
    let cli = state(world).cli.clone().expect("the When ran a command");
    assert!(
        !cli.err.contains("status: owner") && !cli.err.contains("the owner first"),
        "WHAT: the refusal talks about ownership. \
         WHY: when the owner is the only admin, \"add another admin first\" is \
         the useful answer, so last-admin is checked first (WO d3). \
         HOW: check last-admin before the owner guard; {}",
        cli.quoted("set-role")
    );
}
