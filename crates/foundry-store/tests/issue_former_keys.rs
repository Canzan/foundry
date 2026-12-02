//! bulk-move-issues K15/K16 — the keys issues leave behind, at the store
//! driving port against a real Postgres (testcontainers, `@real-io`).
//!
//! Two laws live here, and neither is observable in the pure core:
//!
//! - **L8** — `Store::find_issue_by_former_key` answers with EXACTLY the issue
//!   that left the key, at the home it has today, and with nothing at all for
//!   every other question. The property is generated over which issues move and
//!   how far, and carries the three named cases: F441 (a reader who cannot open
//!   the board the issue is on now gets nothing), F442 (a key no issue ever
//!   left gets nothing), F443 (an issue that moved twice left two keys, and both
//!   resolve to that one issue).
//! - **L9 / F450** — a change row written BEFORE migration 0039 reads under the
//!   key its issue held, because the migration backfilled the key onto the row
//!   instead of leaving the report to recompose it from the issue's current
//!   board.
//!
//! The expected keys, numbers and homes are computed HERE from the generated
//! input and from the fixture's own counters (a fresh board starts at 1, so a
//! batch of `k` lands on `1..=k` in ascending source order) — never by asking
//! the code under test what it did.
//!
//! One container for the whole property, a fresh workspace per case: every read
//! this law is about is scoped by `workspace_id`, so one case cannot see
//! another's keys, and the per-case cost stays a few statements instead of a
//! container start (`test:feedback-loop-budget`).

use foundry_core::bulk_move::BulkMoveSelection;
use foundry_core::ProjectKey;
use foundry_store::issue_move::{BulkMoveContext, FormerKeyHome, MoveOutcome};
use foundry_store::{run_migrations_from_dir, Store};
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, TestCaseError, TestRunner};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use std::path::PathBuf;
use std::time::Duration;
use testcontainers_modules::postgres::Postgres;
use testcontainers_modules::testcontainers::runners::AsyncRunner;
use testcontainers_modules::testcontainers::{ContainerAsync, ImageExt};

/// The migration this file is about; named so a tree without it fails with a
/// sentence instead of a missing-column error from deep inside a query.
const M0039: &str = "0039_issue_former_keys.sql";

/// The migration before it — the state a database upgrading INTO 0039 is in.
const THROUGH_0038: &str = "0038";

type Id = uuid::Uuid;

// ===========================================================================
// Harness
// ===========================================================================

async fn fresh_postgres() -> (PgPool, ContainerAsync<Postgres>) {
    let container = Postgres::default()
        .with_tag("16-alpine")
        .start()
        .await
        .expect("start postgres container");
    let host = container.get_host().await.expect("container host");
    let port = container
        .get_host_port_ipv4(5432)
        .await
        .expect("container port");
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&format!(
            "postgres://postgres:postgres@{host}:{port}/postgres"
        ))
        .await
        .expect("connect pool");
    (pool, container)
}

fn production_migrations_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations")
}

/// A private copy of the production migrations up to and including `through` —
/// the staging shape `project_lifecycle_migrations.rs` already uses, so a
/// database can be put in the state an upgrade starts from.
fn staged_migrations(through: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("foundry-former-key-{}", Id::now_v7()));
    std::fs::create_dir_all(&dir).expect("stage dir");
    let mut names: Vec<String> = std::fs::read_dir(production_migrations_dir())
        .expect("read migrations")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".sql") && n.get(..4).is_some_and(|v| v <= through))
        .collect();
    names.sort();
    for name in names {
        std::fs::copy(production_migrations_dir().join(&name), dir.join(&name))
            .expect("stage file");
    }
    dir
}

fn require_0039() {
    assert!(
        production_migrations_dir().join(M0039).exists(),
        "migration {M0039} does not exist: the former-key table and the \
         issue_change_events.issue_key backfill are what these laws are about \
         (bulk-move-issues K15/L9)"
    );
}

/// One seeded board, and what the move context needs to name it.
struct Board {
    project_id: Id,
    team_id: Id,
    name: String,
    key_prefix: String,
}

async fn seed_workspace(pool: &PgPool, name: &str) -> Id {
    let workspace_id = Id::now_v7();
    sqlx::query("INSERT INTO workspaces (id, name) VALUES ($1, $2)")
        .bind(workspace_id)
        .bind(name)
        .execute(pool)
        .await
        .expect("insert workspace");
    workspace_id
}

/// Seed one member of `workspace_id`, named by a `handle` such as `mei`.
///
/// The address is minted from the new user's own id, NOT from the handle: a
/// user is INSTANCE-global and `users.email_lower` is unique across every
/// workspace, so a fixed address collides on the second generated case even
/// though each case seeds its own workspace (observed: SQLSTATE 23505 on
/// `users_email_lower_key`). Minting it here means no call site can reuse one.
async fn seed_member(pool: &PgPool, workspace_id: Id, handle: &str, display: &str) -> Id {
    let user_id = Id::now_v7();
    let email = format!("{handle}-{user_id}@acme.com");
    sqlx::query(
        "INSERT INTO users (id, email_lower, email_display, display_name, password_hash)
              VALUES ($1, $2, $2, $3, 'x')",
    )
    .bind(user_id)
    .bind(&email)
    .bind(display)
    .execute(pool)
    .await
    .expect("insert member");
    sqlx::query(
        "INSERT INTO workspace_memberships (workspace_id, user_id, role) VALUES ($1, $2, 'member')",
    )
    .bind(workspace_id)
    .bind(user_id)
    .execute(pool)
    .await
    .expect("insert workspace membership");
    user_id
}

/// Seed a board with ONE list called `Todo`, its own team, and no cards. Its
/// counter stands at 1, so the first number it hands out is 1.
async fn seed_board(pool: &PgPool, workspace_id: Id, name: &str, key_prefix: &str) -> Board {
    let team_id = Id::now_v7();
    let project_id = Id::now_v7();
    let slug = name.to_ascii_lowercase();
    sqlx::query("INSERT INTO teams (id, workspace_id, name, slug) VALUES ($1, $2, $3, $4)")
        .bind(team_id)
        .bind(workspace_id)
        .bind(format!("{name} team"))
        .bind(format!("{slug}-team"))
        .execute(pool)
        .await
        .expect("insert team");
    sqlx::query(
        "INSERT INTO projects (id, team_id, workspace_id, name, slug, key_prefix, next_issue_number)
              VALUES ($1, $2, $3, $4, $5, $6, 1)",
    )
    .bind(project_id)
    .bind(team_id)
    .bind(workspace_id)
    .bind(name)
    .bind(&slug)
    .bind(key_prefix)
    .execute(pool)
    .await
    .expect("insert board");
    sqlx::query(
        "INSERT INTO lanes (id, project_id, workspace_id, slug, label, position)
              VALUES ($1, $2, $3, $4, $5, 0)",
    )
    .bind(Id::now_v7())
    .bind(project_id)
    .bind(workspace_id)
    .bind(foundry_core::lane_slug("Todo"))
    .bind("Todo")
    .execute(pool)
    .await
    .expect("insert the board's list");
    Board {
        project_id,
        team_id,
        name: name.to_string(),
        key_prefix: key_prefix.to_string(),
    }
}

async fn join_team(pool: &PgPool, team_id: Id, user_id: Id) {
    sqlx::query("INSERT INTO team_memberships (team_id, user_id, role) VALUES ($1, $2, 'member')")
        .bind(team_id)
        .bind(user_id)
        .execute(pool)
        .await
        .expect("insert team membership");
}

/// Put one card on a board at `number`, titled so the card can be told from
/// every other card of the case, and leave the counter one past it.
async fn seed_card(pool: &PgPool, workspace_id: Id, board: &Board, author_id: Id, number: i32) {
    sqlx::query(
        "INSERT INTO issues
              (id, project_id, workspace_id, number, title, description_md, state, position, author_id)
              VALUES ($1, $2, $3, $4, $5, '', 'todo', $6, $7)",
    )
    .bind(Id::now_v7())
    .bind(board.project_id)
    .bind(workspace_id)
    .bind(number)
    .bind(card_title(number))
    .bind(number)
    .bind(author_id)
    .execute(pool)
    .await
    .expect("insert the seeded card");
    sqlx::query(
        "UPDATE projects SET next_issue_number = GREATEST(next_issue_number, $2) WHERE id = $1",
    )
    .bind(board.project_id)
    .bind(number + 1)
    .execute(pool)
    .await
    .expect("set the board's next issue number");
}

/// The title of the card seeded at source number `number`. The one thing that
/// travels with an issue through every move, so it is how a resolved pointer is
/// checked to name the issue that really left the key.
fn card_title(number: i32) -> String {
    format!("Web card {number}")
}

fn context(workspace_id: Id, source: &Board, target: &Board, actor_id: Id) -> BulkMoveContext {
    BulkMoveContext {
        workspace_id,
        source_project_id: source.project_id,
        source_project_name: source.name.clone(),
        source_key_prefix: source.key_prefix.clone(),
        target_project_id: target.project_id,
        target_project_name: target.name.clone(),
        target_key_prefix: ProjectKey::try_new(&target.key_prefix).expect("a valid key prefix"),
        actor_id,
    }
}

async fn former_key_rows(pool: &PgPool, workspace_id: Id) -> i64 {
    let (count,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM issue_former_keys WHERE workspace_id = $1")
            .bind(workspace_id)
            .fetch_one(pool)
            .await
            .expect("count the former-key rows");
    count
}

// ===========================================================================
// L8 — a former key resolves to exactly the issue that left it
// ===========================================================================

/// Which of the seeded cards move, and whether they move a second time.
///
/// `numbers` are the source numbers the cards sit at (distinct, ascending);
/// `moved` flags which of them are ticked, forced to hold at least one so the
/// move is never the empty refusal; `second_hop` moves the ticked cards on to a
/// THIRD board, which is the F443 case — one issue, two keys left behind.
fn case_strategy() -> impl Strategy<Value = (Vec<i32>, Vec<bool>, bool)> {
    proptest::collection::btree_set(1i32..=9, 2..=4)
        .prop_flat_map(|set| {
            let n = set.len();
            (
                Just(set.into_iter().collect::<Vec<i32>>()),
                proptest::collection::vec(any::<bool>(), n..=n),
                any::<bool>(),
            )
        })
        .prop_map(|(numbers, mut moved, second_hop)| {
            if !moved.iter().any(|ticked| *ticked) {
                moved[0] = true;
            }
            (numbers, moved, second_hop)
        })
}

/// PROPERTY (L8): a key an issue left behind answers with that issue at its
/// present home, to a member of the board it is on now — and every other
/// question answers with nothing.
///
/// Four questions per case, each with its own falsifier:
///
/// - a key that WAS left behind, asked by a member of the board the issue is on
///   now: the issue, at the home the test's own arithmetic says it has;
/// - the same key asked by a reader who is on no team of that board (F441):
///   nothing, exactly as a never-used key answers, so the pointer is no way of
///   asking which boards hold which issues;
/// - a key no issue ever left — a number past every counter, and the key of a
///   card that never moved (F442): nothing;
/// - after a second move (F443): the issue left TWO keys, both resolve to it,
///   and the table holds exactly two rows per moved issue.
#[test]
fn a_former_key_resolves_to_exactly_the_issue_that_left_it() {
    require_0039();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("build tokio runtime");
    let (pool, guard) = rt.block_on(fresh_postgres());
    rt.block_on(async {
        run_migrations_from_dir(&pool, &production_migrations_dir())
            .await
            .expect("run migrations");
    });
    let store = Store::from_pool(pool.clone());

    let mut runner = TestRunner::new(ProptestConfig {
        cases: 8,
        failure_persistence: None,
        ..ProptestConfig::default()
    });
    let outcome = runner.run(&case_strategy(), |(numbers, ticked, second_hop)| {
        rt.block_on(async {
            // A fresh workspace per case: every read under test is
            // workspace-scoped, so the cases cannot see each other and the
            // board key prefixes stay the fixture's own words.
            let workspace = seed_workspace(&pool, "Acme").await;
            let mei = seed_member(&pool, workspace, "mei", "Mei").await;
            let ravi = seed_member(&pool, workspace, "ravi", "Ravi").await;
            let web = seed_board(&pool, workspace, "Web", "WEB").await;
            let platform = seed_board(&pool, workspace, "Platform", "PLAT").await;
            let ops = seed_board(&pool, workspace, "Ops", "OPS").await;
            for board in [&web, &platform, &ops] {
                join_team(&pool, board.team_id, mei).await;
            }
            // Ravi can open the board the issues LEAVE, and no board they
            // arrive on: the one variable the F441 arm turns.
            join_team(&pool, web.team_id, ravi).await;
            for number in &numbers {
                seed_card(&pool, workspace, &web, mei, *number).await;
            }

            let moved: Vec<i32> = numbers
                .iter()
                .zip(ticked.iter())
                .filter(|(_, ticked)| **ticked)
                .map(|(number, _)| *number)
                .collect();
            let stayed: Vec<i32> = numbers
                .iter()
                .zip(ticked.iter())
                .filter(|(_, ticked)| !**ticked)
                .map(|(number, _)| *number)
                .collect();

            let selection = BulkMoveSelection::try_new(&moved).expect("at least one ticked issue");
            let first = store
                .move_issues_to_project(&context(workspace, &web, &platform, mei), &selection)
                .await
                .map_err(|err| TestCaseError::fail(format!("the first move must run: {err:?}")))?;
            prop_assert_eq!(
                first,
                MoveOutcome::Moved { count: moved.len() },
                "every ticked card must move off Web"
            );

            // Platform had handed out nothing, so the batch reads 1..=k in
            // ascending source order (the test's own arithmetic, not the
            // planner's).
            let on_platform: Vec<i32> = (1..=moved.len() as i32).collect();
            if second_hop {
                let onward =
                    BulkMoveSelection::try_new(&on_platform).expect("the same cards, re-keyed");
                let second = store
                    .move_issues_to_project(&context(workspace, &platform, &ops, mei), &onward)
                    .await
                    .map_err(|err| {
                        TestCaseError::fail(format!("the second move must run: {err:?}"))
                    })?;
                prop_assert_eq!(
                    second,
                    MoveOutcome::Moved { count: moved.len() },
                    "the same cards must move on to Ops"
                );
            }
            let (home_board, home_prefix) = if second_hop {
                (&ops, "OPS")
            } else {
                (&platform, "PLAT")
            };

            for (index, source_number) in moved.iter().enumerate() {
                let expected_number = index as i32 + 1;
                let found = store
                    .find_issue_by_former_key(workspace, mei, "WEB", *source_number)
                    .await
                    .map_err(read_failed)?;
                let found = found.ok_or_else(|| {
                    TestCaseError::fail(format!(
                        "WEB-{source_number} was left behind by a moved card, so it must \
                         resolve to that card; it resolved to nothing"
                    ))
                })?;
                prop_assert_eq!(
                    &found,
                    &FormerKeyHome {
                        team_slug: format!("{}-team", home_board.name.to_ascii_lowercase()),
                        project_slug: home_board.name.to_ascii_lowercase(),
                        key_prefix: home_prefix.to_string(),
                        number: expected_number,
                        title: card_title(*source_number),
                    },
                    "WEB-{} must resolve to the card that left it, at the home it has now",
                    source_number
                );

                // F441: the same key, asked by a reader who is on no team of the
                // board the card is on now.
                let refused = store
                    .find_issue_by_former_key(workspace, ravi, "WEB", *source_number)
                    .await
                    .map_err(read_failed)?;
                prop_assert_eq!(
                    refused,
                    None,
                    "WEB-{} must answer nothing to a reader who cannot open the board \
                     the card is on now",
                    source_number
                );

                // F443: a card that moved twice left TWO keys, and the key it
                // left on Platform resolves to the same card at the same home.
                if second_hop {
                    let through_platform = store
                        .find_issue_by_former_key(workspace, mei, "PLAT", expected_number)
                        .await
                        .map_err(read_failed)?;
                    prop_assert_eq!(
                        through_platform.as_ref(),
                        Some(&found),
                        "PLAT-{} must resolve to the same card WEB-{} resolves to",
                        expected_number,
                        source_number
                    );
                }
            }

            // F442, twice: the key of a card that never moved, and a number no
            // board ever handed out.
            for number in &stayed {
                let still_here = store
                    .find_issue_by_former_key(workspace, mei, "WEB", *number)
                    .await
                    .map_err(read_failed)?;
                prop_assert_eq!(
                    still_here,
                    None,
                    "WEB-{} is a key its card still carries, so nothing was left behind \
                     under it",
                    number
                );
            }
            for prefix in ["WEB", "PLAT", "OPS"] {
                let never_used = store
                    .find_issue_by_former_key(workspace, mei, prefix, 50)
                    .await
                    .map_err(read_failed)?;
                prop_assert_eq!(
                    never_used,
                    None,
                    "{}-50 is a key no board ever handed out",
                    prefix
                );
            }

            let hops = if second_hop { 2 } else { 1 };
            prop_assert_eq!(
                former_key_rows(&pool, workspace).await,
                moved.len() as i64 * hops,
                "each move must leave exactly one key behind per card it moved"
            );
            Ok(())
        })
    });
    // The container's async Drop needs a live reactor — drop it explicitly
    // INSIDE the runtime before any failure panic unwinds this thread.
    rt.block_on(async move { drop(guard) });
    outcome.unwrap_or_else(|err| panic!("the former-key resolution law failed: {err}"));
}

fn read_failed(err: foundry_store::StoreError) -> TestCaseError {
    TestCaseError::fail(format!(
        "the former-key read must answer, not fail: {err:?}"
    ))
}

// ===========================================================================
// L9 / F450 — the backfill keeps the key the row was written under
// ===========================================================================

/// F450: a change row that a release before 0039 wrote carries no key of its
/// own, and the migration backfills it from the issue's PRESENT key — so the
/// project change report reads that row under the key its issue holds today
/// instead of composing one at read time.
///
/// The row is written against the 0038 schema (which has no `issue_key`
/// column), exactly as the shipped release wrote it, and then 0039 is applied
/// over it. A migration that left the column NULL, or filled it with anything
/// but the issue's key, fails here — and so does one that cannot be applied
/// over a database that already holds change rows.
#[tokio::test]
async fn a_row_backfilled_by_the_migration_reads_under_the_key_its_issue_holds_today() {
    require_0039();
    let (pool, _guard) = fresh_postgres().await;

    // 1. The state a database upgrading INTO 0039 is in.
    run_migrations_from_dir(&pool, &staged_migrations(THROUGH_0038))
        .await
        .expect("migrate up to 0038");

    let workspace = seed_workspace(&pool, "Acme").await;
    let mei = seed_member(&pool, workspace, "mei", "Mei").await;
    let web = seed_board(&pool, workspace, "Web", "WEB").await;
    join_team(&pool, web.team_id, mei).await;
    seed_card(&pool, workspace, &web, mei, 1).await;
    let (issue_id,): (Id,) =
        sqlx::query_as("SELECT id FROM issues WHERE project_id = $1 AND number = 1")
            .bind(web.project_id)
            .fetch_one(&pool)
            .await
            .expect("read the seeded card");

    // 2. The row as the shipped release wrote it: no key column to write.
    sqlx::query(
        "INSERT INTO issue_change_events
              (id, workspace_id, project_id, issue_id, actor_id, field, old_value, new_value)
          VALUES ($1, $2, $3, $4, $5, 'title', 'Sign-in broken', 'Sign-in times out on submit')",
    )
    .bind(Id::now_v7())
    .bind(workspace)
    .bind(web.project_id)
    .bind(issue_id)
    .bind(mei)
    .execute(&pool)
    .await
    .expect("write the pre-0039 change row");

    // 3. The upgrade.
    let report = run_migrations_from_dir(&pool, &production_migrations_dir())
        .await
        .expect("0039 must apply over a database that already holds change rows");
    assert!(
        report.applied.contains(&39),
        "this run must be the one that applied 0039; it applied {:?}",
        report.applied
    );

    // 4. What the board's change report reads.
    let store = Store::from_pool(pool.clone());
    let rows = store
        .list_project_changes(web.project_id)
        .await
        .expect("read the board's change report");
    let keys: Vec<(String, String, String)> = rows
        .iter()
        .map(|row| {
            (
                row.issue_key.clone(),
                row.field.clone(),
                row.new_value.clone(),
            )
        })
        .collect();
    assert_eq!(
        keys,
        vec![(
            "WEB-1".to_string(),
            "title".to_string(),
            "Sign-in times out on submit".to_string()
        )],
        "the backfilled row must read under WEB-1, the key its issue holds on this board"
    );
}
