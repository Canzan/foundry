//! workspace-owner (ADR-WO-001), P-WO1 and P-WO2, on a real Postgres
//! (testcontainers `postgres:16-alpine`, @real-io): the row lock, the row-local
//! `CHECK`, the partial unique index and the ordering of two writers against one
//! workspace cannot be faked.
//!
//! The two laws the feature stands on:
//!
//!   L1 at most one owner per workspace  — the partial unique index
//!                                         `workspace_one_owner`;
//!   L2 the owner is an admin            — the `CHECK`
//!                                         `workspace_memberships_owner_is_admin`.
//!
//! P-WO1 — each guard refuses and writes nothing:
//! - `set_workspace_role` demoting the owner is `IsOwner`, and `LastAdmin` is
//!   answered first when the owner is the only admin;
//! - `remove_workspace_member` of the owner is `IsOwner`, and `LastAdmin` first
//!   for the only-admin owner;
//! - the `CHECK` refuses a raw demote of the owner, and the partial index a
//!   second owner — the backstop behind the guards (decision 3);
//! - both production creation paths make the first admin the owner;
//! - `set_workspace_owner`: `Changed`, `Unchanged`, and `NotAdmin` for a member
//!   and for a non-member;
//! - the 0040 backfill picks the earliest admin by `(created_at, user_id)` and
//!   leaves an admin-less workspace without an owner.
//!
//! P-WO2 — two concurrent `set_workspace_owner` calls, and a
//! `set_workspace_owner` racing a demote of its target, each end with L1 and L2
//! true.

use foundry_core::WorkspaceRole;
use foundry_store::{
    run_migrations, run_migrations_from_dir, RemoveWorkspaceMemberOutcome,
    SetWorkspaceOwnerOutcome, SetWorkspaceRoleOutcome, Store,
};
use sqlx::postgres::{PgDatabaseError, PgPoolOptions};
use std::path::PathBuf;
use std::time::Duration;
use testcontainers_modules::postgres::Postgres;
use testcontainers_modules::testcontainers::runners::AsyncRunner;
use testcontainers_modules::testcontainers::{ContainerAsync, ImageExt};

/// The last migration written before the owner flag.
const BEFORE_THE_OWNER: &str = "0039";
/// Rounds per race (P-WO2).
const RACE_ROUNDS: u32 = 20;

async fn fresh_postgres() -> (String, ContainerAsync<Postgres>) {
    let container = Postgres::default()
        .with_tag("16-alpine") // match production Postgres
        .start()
        .await
        .expect("start postgres container");
    let host = container.get_host().await.expect("container host");
    let port = container
        .get_host_port_ipv4(5432)
        .await
        .expect("container port");
    let base = format!("postgres://postgres:postgres@{host}:{port}/postgres");
    (base, container)
}

async fn pool(base: &str) -> sqlx::PgPool {
    PgPoolOptions::new()
        .max_connections(4)
        .acquire_timeout(Duration::from_secs(10))
        .connect(base)
        .await
        .expect("connect pool")
}

async fn migrated_store(base: &str) -> Store {
    let pool = pool(base).await;
    run_migrations(&pool).await.expect("run migrations");
    Store::from_pool(pool)
}

async fn seed_workspace(store: &Store, name: &str) -> uuid::Uuid {
    let id = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO workspaces (id, name) VALUES ($1, $2)")
        .bind(id)
        .bind(name)
        .execute(store.pool())
        .await
        .expect("insert workspace");
    id
}

async fn seed_user(store: &Store, email: &str, name: &str) -> uuid::Uuid {
    let id = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO users (id, email_lower, email_display, display_name, password_hash)
              VALUES ($1, $2, $2, $3, 'not-a-real-hash')",
    )
    .bind(id)
    .bind(email)
    .bind(name)
    .execute(store.pool())
    .await
    .expect("insert user");
    id
}

/// A membership written past the store, as the 91 fixture files write it.
async fn join(store: &Store, workspace_id: uuid::Uuid, user_id: uuid::Uuid, role: &str) {
    sqlx::query(
        "INSERT INTO workspace_memberships (workspace_id, user_id, role) VALUES ($1, $2, $3)",
    )
    .bind(workspace_id)
    .bind(user_id)
    .bind(role)
    .execute(store.pool())
    .await
    .expect("insert membership");
}

/// Make them the owner through the store, so the fixture itself is covered by
/// the laws the feature claims.
async fn make_owner(store: &Store, workspace_id: uuid::Uuid, user_id: uuid::Uuid) {
    let outcome = store
        .set_workspace_owner(workspace_id, user_id)
        .await
        .expect("set the owner");
    assert!(
        matches!(outcome, SetWorkspaceOwnerOutcome::Changed { .. }),
        "the fixture's owner was not set: {outcome:?}"
    );
}

async fn role_of(store: &Store, workspace_id: uuid::Uuid, user_id: uuid::Uuid) -> Option<String> {
    sqlx::query_scalar(
        "SELECT role FROM workspace_memberships WHERE workspace_id = $1 AND user_id = $2",
    )
    .bind(workspace_id)
    .bind(user_id)
    .fetch_optional(store.pool())
    .await
    .expect("read role")
}

/// The ids holding the owner flag in `workspace_id`, read raw: L1 is a count, not
/// a read through the store's own `Option`.
async fn owner_ids(store: &Store, workspace_id: uuid::Uuid) -> Vec<uuid::Uuid> {
    sqlx::query_scalar(
        "SELECT user_id FROM workspace_memberships
          WHERE workspace_id = $1 AND is_owner ORDER BY user_id",
    )
    .bind(workspace_id)
    .fetch_all(store.pool())
    .await
    .expect("read the owner flags")
}

/// L1 and L2 together, read raw after a race.
async fn exactly_one_admin_owner(store: &Store, workspace_id: uuid::Uuid, round: u32) {
    let owners = owner_ids(store, workspace_id).await;
    assert_eq!(owners.len(), 1, "round {round}: L1, owners {owners:?}");
    assert_eq!(
        role_of(store, workspace_id, owners[0]).await.as_deref(),
        Some("admin"),
        "round {round}: L2"
    );
}

// ---------------------------------------------------------------------------
// P-WO1 — the guards
// ---------------------------------------------------------------------------

#[tokio::test]
async fn the_owner_is_not_demoted_and_the_last_admin_is_answered_first() {
    let (base, _guard) = fresh_postgres().await;
    let store = migrated_store(&base).await;

    // Two admins: the owner's demotion is refused as `IsOwner`.
    let ws = seed_workspace(&store, "Acme").await;
    let ada = seed_user(&store, "ada@example.com", "Ada").await;
    let bob = seed_user(&store, "bob@example.com", "Bob").await;
    join(&store, ws, ada, "admin").await;
    join(&store, ws, bob, "admin").await;
    make_owner(&store, ws, ada).await;

    let refused = store
        .set_workspace_role(ws, ada, WorkspaceRole::Member)
        .await
        .expect("demote the owner");
    assert_eq!(refused, SetWorkspaceRoleOutcome::IsOwner);
    assert_eq!(role_of(&store, ws, ada).await.as_deref(), Some("admin"));
    assert_eq!(
        owner_ids(&store, ws).await,
        vec![ada],
        "nothing was written"
    );

    // The other admin is still demoted: the guard is about the owner alone.
    let demoted = store
        .set_workspace_role(ws, bob, WorkspaceRole::Member)
        .await
        .expect("demote the other admin");
    assert_eq!(demoted, SetWorkspaceRoleOutcome::Changed);

    // The owner who is the only admin: `LastAdmin` is the useful answer.
    let solo = seed_workspace(&store, "Solo").await;
    let cleo = seed_user(&store, "cleo@example.com", "Cleo").await;
    join(&store, solo, cleo, "admin").await;
    make_owner(&store, solo, cleo).await;

    let last_admin = store
        .set_workspace_role(solo, cleo, WorkspaceRole::Member)
        .await
        .expect("demote the only admin, who owns it");
    assert_eq!(last_admin, SetWorkspaceRoleOutcome::LastAdmin);
    assert_eq!(role_of(&store, solo, cleo).await.as_deref(), Some("admin"));
    assert_eq!(owner_ids(&store, solo).await, vec![cleo]);
}

#[tokio::test]
async fn the_owner_is_not_removed_and_the_last_admin_is_answered_first() {
    let (base, _guard) = fresh_postgres().await;
    let store = migrated_store(&base).await;

    let ws = seed_workspace(&store, "Acme").await;
    let ada = seed_user(&store, "ada@example.com", "Ada").await;
    let bob = seed_user(&store, "bob@example.com", "Bob").await;
    join(&store, ws, ada, "admin").await;
    join(&store, ws, bob, "admin").await;
    make_owner(&store, ws, ada).await;

    match store
        .remove_workspace_member(ws, ada)
        .await
        .expect("remove the owner")
    {
        RemoveWorkspaceMemberOutcome::IsOwner { person } => {
            assert_eq!(person.user_id, ada);
            assert_eq!(person.display_name, "Ada");
            assert_eq!(person.email, "ada@example.com");
        }
        other => panic!("expected IsOwner, got {other:?}"),
    }
    assert_eq!(role_of(&store, ws, ada).await.as_deref(), Some("admin"));
    assert_eq!(
        owner_ids(&store, ws).await,
        vec![ada],
        "nothing was written"
    );

    // The admin who does not own it is still removed.
    let removed = store
        .remove_workspace_member(ws, bob)
        .await
        .expect("remove the other admin");
    assert_eq!(removed, RemoveWorkspaceMemberOutcome::Removed);

    // The owner who is the only admin: `LastAdmin`, before `IsOwner`.
    let solo = seed_workspace(&store, "Solo").await;
    let cleo = seed_user(&store, "cleo@example.com", "Cleo").await;
    join(&store, solo, cleo, "admin").await;
    make_owner(&store, solo, cleo).await;

    let last_admin = store
        .remove_workspace_member(solo, cleo)
        .await
        .expect("remove the only admin, who owns it");
    assert!(
        matches!(last_admin, RemoveWorkspaceMemberOutcome::LastAdmin { .. }),
        "{last_admin:?}"
    );
    assert_eq!(owner_ids(&store, solo).await, vec![cleo]);
}

#[tokio::test]
async fn the_database_refuses_a_raw_demote_of_the_owner_and_a_second_owner() {
    let (base, _guard) = fresh_postgres().await;
    let store = migrated_store(&base).await;
    let ws = seed_workspace(&store, "Acme").await;
    let ada = seed_user(&store, "ada@example.com", "Ada").await;
    let bob = seed_user(&store, "bob@example.com", "Bob").await;
    join(&store, ws, ada, "admin").await;
    join(&store, ws, bob, "admin").await;
    make_owner(&store, ws, ada).await;

    // L2: a path that forgets the guard fails at the database (decision 3).
    let demote = sqlx::query(
        "UPDATE workspace_memberships SET role = 'member'
          WHERE workspace_id = $1 AND user_id = $2",
    )
    .bind(ws)
    .bind(ada)
    .execute(store.pool())
    .await
    .expect_err("the database refuses a demoted owner");
    let refusal = demote
        .as_database_error()
        .unwrap_or_else(|| panic!("not a database error: {demote:?}"))
        .downcast_ref::<PgDatabaseError>();
    assert_eq!(refusal.code(), "23514", "{}", refusal.message());
    assert_eq!(
        refusal.constraint(),
        Some("workspace_memberships_owner_is_admin")
    );

    // L1: a second owner is refused by the partial unique index.
    let second = sqlx::query(
        "UPDATE workspace_memberships SET is_owner = true
          WHERE workspace_id = $1 AND user_id = $2",
    )
    .bind(ws)
    .bind(bob)
    .execute(store.pool())
    .await
    .expect_err("the database refuses a second owner");
    let refusal = second
        .as_database_error()
        .unwrap_or_else(|| panic!("not a database error: {second:?}"))
        .downcast_ref::<PgDatabaseError>();
    assert_eq!(refusal.code(), "23505", "{}", refusal.message());
    assert_eq!(refusal.constraint(), Some("workspace_one_owner"));

    assert_eq!(role_of(&store, ws, ada).await.as_deref(), Some("admin"));
    assert_eq!(owner_ids(&store, ws).await, vec![ada]);
}

#[tokio::test]
async fn both_creation_paths_make_the_first_admin_the_owner() {
    let (base, _guard) = fresh_postgres().await;
    let store = migrated_store(&base).await;

    let invited = uuid::Uuid::now_v7();
    let invited_admin = uuid::Uuid::now_v7();
    store
        .provision_workspace(
            invited,
            "Beta Workspace",
            invited_admin,
            "admin@beta.com",
            "Admin@Beta.com",
            "Workspace Admin",
            "not-a-real-hash",
            uuid::Uuid::now_v7(),
            time::OffsetDateTime::now_utc() + time::Duration::days(7),
        )
        .await
        .expect("provision a workspace");

    let initial = uuid::Uuid::now_v7();
    let initial_admin = uuid::Uuid::now_v7();
    store
        .create_initial_workspace(
            initial,
            "Canzan Labs",
            initial_admin,
            "priya@canzan.dev",
            "Priya@Canzan.dev",
            "Priya Raman",
            "not-a-real-hash",
            uuid::Uuid::now_v7(),
            "Platform",
            "platform",
            uuid::Uuid::now_v7(),
            "Website",
            "website",
            "WEB",
        )
        .await
        .expect("create the initial workspace");

    for (workspace, admin, email) in [
        (invited, invited_admin, "Admin@Beta.com"),
        (initial, initial_admin, "Priya@Canzan.dev"),
    ] {
        assert_eq!(owner_ids(&store, workspace).await, vec![admin]);
        let owner = store
            .workspace_owner(workspace)
            .await
            .expect("read the owner")
            .expect("the creation path set an owner");
        assert_eq!(owner.user_id, admin);
        assert_eq!(owner.email, email);
    }
}

#[tokio::test]
async fn the_owner_changes_to_another_admin_only() {
    let (base, _guard) = fresh_postgres().await;
    let store = migrated_store(&base).await;
    let ws = seed_workspace(&store, "Acme").await;
    let ada = seed_user(&store, "ada@example.com", "Ada").await;
    let bob = seed_user(&store, "bob@example.com", "Bob").await;
    let mia = seed_user(&store, "mia@example.com", "Mia").await;
    let eve = seed_user(&store, "eve@example.com", "Eve").await;
    join(&store, ws, ada, "admin").await;
    join(&store, ws, bob, "admin").await;
    join(&store, ws, mia, "member").await;
    make_owner(&store, ws, ada).await;

    match store
        .set_workspace_owner(ws, bob)
        .await
        .expect("change the owner")
    {
        SetWorkspaceOwnerOutcome::Changed { from, to } => {
            let from = from.expect("the standing owner");
            assert_eq!(from.user_id, ada);
            assert_eq!(from.display_name, "Ada");
            assert_eq!(from.email, "ada@example.com");
            assert_eq!(to.user_id, bob);
            assert_eq!(to.display_name, "Bob");
            assert_eq!(to.email, "bob@example.com");
        }
        other => panic!("expected Changed, got {other:?}"),
    }
    assert_eq!(
        owner_ids(&store, ws).await,
        vec![bob],
        "L1 after the change"
    );
    assert_eq!(
        store
            .workspace_owner(ws)
            .await
            .expect("read the owner")
            .expect("an owner")
            .user_id,
        bob
    );

    let again = store
        .set_workspace_owner(ws, bob)
        .await
        .expect("the standing owner again");
    assert_eq!(again, SetWorkspaceOwnerOutcome::Unchanged);
    assert_eq!(owner_ids(&store, ws).await, vec![bob]);

    for (target, who) in [(mia, "a member"), (eve, "a non-member")] {
        let refused = store
            .set_workspace_owner(ws, target)
            .await
            .unwrap_or_else(|e| panic!("set the owner to {who}: {e:?}"));
        assert_eq!(refused, SetWorkspaceOwnerOutcome::NotAdmin, "{who}");
        assert_eq!(owner_ids(&store, ws).await, vec![bob], "{who}");
    }

    // A workspace whose memberships were written past the store has no owner.
    let raw = seed_workspace(&store, "Raw").await;
    join(&store, raw, mia, "member").await;
    assert_eq!(store.workspace_owner(raw).await.expect("read"), None);
}

// ---------------------------------------------------------------------------
// P-WO1 — the 0040 backfill
// ---------------------------------------------------------------------------

fn production_migrations_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations")
}

/// A private copy of the production migrations up to and including `through`.
fn staged_migrations(through: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("foundry-wo-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).expect("stage dir");
    let mut names: Vec<String> = std::fs::read_dir(production_migrations_dir())
        .expect("read migrations")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".sql") && n.get(..4).is_some_and(|v| v <= through))
        .collect();
    names.sort();
    for n in names {
        std::fs::copy(production_migrations_dir().join(&n), dir.join(&n)).expect("stage file");
    }
    dir
}

#[tokio::test]
async fn the_backfill_picks_the_earliest_admin_and_leaves_an_admin_less_workspace_alone() {
    let (base, _guard) = fresh_postgres().await;
    let pool = pool(&base).await;
    run_migrations_from_dir(&pool, &staged_migrations(BEFORE_THE_OWNER))
        .await
        .expect("stand at 0039");

    // Seeded while the flag does not exist yet, so the backfill is the only
    // writer that can have set it.
    let people: Vec<uuid::Uuid> = (1..=5)
        .map(|n| {
            uuid::Uuid::parse_str(&format!("00000000-0000-4000-8000-00000000000{n}"))
                .expect("a fixed id")
        })
        .collect();
    for (n, id) in people.iter().enumerate() {
        sqlx::query(
            "INSERT INTO users (id, email_lower, email_display, display_name, password_hash)
                  VALUES ($1, $2, $2, $3, 'not-a-real-hash')",
        )
        .bind(id)
        .bind(format!("person{n}@example.com"))
        .bind(format!("Person {n}"))
        .execute(&pool)
        .await
        .expect("insert user");
    }
    let by_time = uuid::Uuid::now_v7();
    let by_id = uuid::Uuid::now_v7();
    let admin_less = uuid::Uuid::now_v7();
    for (id, name) in [
        (by_time, "By time"),
        (by_id, "By id"),
        (admin_less, "No admin"),
    ] {
        sqlx::query("INSERT INTO workspaces (id, name) VALUES ($1, $2)")
            .bind(id)
            .bind(name)
            .execute(&pool)
            .await
            .expect("insert workspace");
    }
    // (workspace, user, role, created_at)
    let rows: [(uuid::Uuid, uuid::Uuid, &str, &str); 6] = [
        // The later admin was written first: the backfill reads the time, not
        // the insert order.
        (by_time, people[2], "admin", "2026-03-02T00:00:00Z"),
        (by_time, people[1], "admin", "2026-03-01T00:00:00Z"),
        // A member who joined before either admin is not a candidate.
        (by_time, people[0], "member", "2026-01-01T00:00:00Z"),
        // Same instant: the user id decides, as two admins created in one
        // transaction share `now()`.
        (by_id, people[4], "admin", "2026-03-01T00:00:00Z"),
        (by_id, people[3], "admin", "2026-03-01T00:00:00Z"),
        // No admin at all: raw-SQL data, as the fixture files write it.
        (admin_less, people[0], "member", "2026-03-01T00:00:00Z"),
    ];
    for (workspace, user, role, created_at) in rows {
        sqlx::query(
            "INSERT INTO workspace_memberships (workspace_id, user_id, role, created_at)
                  VALUES ($1, $2, $3, $4::timestamptz)",
        )
        .bind(workspace)
        .bind(user)
        .bind(role)
        .bind(created_at)
        .execute(&pool)
        .await
        .expect("insert membership");
    }

    run_migrations(&pool).await.expect("0040 applies over 0039");
    let store = Store::from_pool(pool);

    assert_eq!(owner_ids(&store, by_time).await, vec![people[1]]);
    assert_eq!(
        owner_ids(&store, by_id).await,
        vec![people[3]],
        "the lower user id breaks the tie"
    );
    assert!(
        owner_ids(&store, admin_less).await.is_empty(),
        "a workspace with no admin gets no owner"
    );
    assert_eq!(store.workspace_owner(admin_less).await.expect("read"), None);
}

// ---------------------------------------------------------------------------
// P-WO2 — the races
// ---------------------------------------------------------------------------

#[tokio::test]
async fn two_owner_changes_at_once_leave_exactly_one_admin_owner() {
    let (base, _guard) = fresh_postgres().await;
    let store = migrated_store(&base).await;

    for round in 0..RACE_ROUNDS {
        let ws = seed_workspace(&store, &format!("Race {round}")).await;
        let ada = seed_user(&store, &format!("ada{round}@example.com"), "Ada").await;
        let bob = seed_user(&store, &format!("bob{round}@example.com"), "Bob").await;
        let cleo = seed_user(&store, &format!("cleo{round}@example.com"), "Cleo").await;
        join(&store, ws, ada, "admin").await;
        join(&store, ws, bob, "admin").await;
        join(&store, ws, cleo, "admin").await;
        make_owner(&store, ws, ada).await;

        let (to_bob, to_cleo) = tokio::join!(
            store.set_workspace_owner(ws, bob),
            store.set_workspace_owner(ws, cleo),
        );
        let to_bob = to_bob.expect("to bob");
        let to_cleo = to_cleo.expect("to cleo");
        for outcome in [&to_bob, &to_cleo] {
            assert!(
                matches!(outcome, SetWorkspaceOwnerOutcome::Changed { .. }),
                "round {round}: both targets are admins: {outcome:?}"
            );
        }
        exactly_one_admin_owner(&store, ws, round).await;
        let owner = owner_ids(&store, ws).await[0];
        assert!(
            owner == bob || owner == cleo,
            "round {round}: the owner is one of the two targets"
        );
    }
}

#[tokio::test]
async fn an_owner_change_racing_a_demote_of_its_target_leaves_exactly_one_admin_owner() {
    let (base, _guard) = fresh_postgres().await;
    let store = migrated_store(&base).await;

    for round in 0..RACE_ROUNDS {
        let ws = seed_workspace(&store, &format!("Race {round}")).await;
        let ada = seed_user(&store, &format!("ada{round}@example.com"), "Ada").await;
        let bob = seed_user(&store, &format!("bob{round}@example.com"), "Bob").await;
        let cleo = seed_user(&store, &format!("cleo{round}@example.com"), "Cleo").await;
        join(&store, ws, ada, "admin").await;
        join(&store, ws, bob, "admin").await;
        join(&store, ws, cleo, "admin").await;
        make_owner(&store, ws, ada).await;

        // Bob is made the owner while Bob is demoted to member. Whichever runs
        // first, the other sees the committed row: the demote of the new owner
        // is `IsOwner`, and the owner change to a demoted admin is `NotAdmin`.
        let (owner_change, demote) = tokio::join!(
            store.set_workspace_owner(ws, bob),
            store.set_workspace_role(ws, bob, WorkspaceRole::Member),
        );
        let owner_change = owner_change.expect("owner change");
        let demote = demote.expect("demote");
        let owner_changed = matches!(owner_change, SetWorkspaceOwnerOutcome::Changed { .. });
        assert_eq!(
            owner_changed,
            demote == SetWorkspaceRoleOutcome::IsOwner,
            "round {round}: the owner change went through exactly when the demote \
             found an owner: {owner_change:?} / {demote:?}"
        );
        if !owner_changed {
            assert_eq!(
                owner_change,
                SetWorkspaceOwnerOutcome::NotAdmin,
                "round {round}: the demote won, so Bob was no admin"
            );
            assert_eq!(demote, SetWorkspaceRoleOutcome::Changed, "round {round}");
        }
        exactly_one_admin_owner(&store, ws, round).await;
    }
}
