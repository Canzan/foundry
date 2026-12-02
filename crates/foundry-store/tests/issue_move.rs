//! bulk-move-issues — the cross-project mover at its store driving port,
//! against a real Postgres (testcontainers, `@real-io`): the positions a moved
//! batch takes (L6), the block re-key and home change the board observation
//! rests on, the origin history rows (D14), and the all-or-nothing refusal (L5)
//! at the writer rather than in the pure plan.
//!
//! L6's domain has exactly two closed cases — an EMPTY landing lane and an
//! OCCUPIED one — so it is covered by two examples, not a generator. The
//! board-order half of the observation is public in the acceptance oracle; what
//! is pinned here is the position arithmetic the oracle can only see indirectly.
//!
//! Expected values come from the FIXTURE: the target board has handed out
//! numbers 1 to 4, so a three-issue batch must read 5, 6, 7. Nothing here
//! recomputes a key, a lane choice or a position with the code under test.

use foundry_core::bulk_move::BulkMoveSelection;
use foundry_core::ProjectKey;
use foundry_store::issue_move::{BulkMoveContext, MoveOutcome};
use foundry_store::{run_migrations, Store};
use sqlx::postgres::PgPoolOptions;
use std::time::Duration;
use testcontainers_modules::postgres::Postgres;
use testcontainers_modules::testcontainers::runners::AsyncRunner;
use testcontainers_modules::testcontainers::ImageExt;

// ===========================================================================
// Harness — one fresh container per test, the full production migration set
// (the same shape every other store integration test uses).
// ===========================================================================

async fn fresh_postgres() -> (
    String,
    testcontainers_modules::testcontainers::ContainerAsync<Postgres>,
) {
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
    let base = format!("postgres://postgres:postgres@{host}:{port}/postgres");
    (base, container)
}

async fn migrated_store(base: &str) -> Store {
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .acquire_timeout(Duration::from_secs(10))
        .connect(base)
        .await
        .expect("connect pool");
    run_migrations(&pool).await.expect("run migrations");
    Store::from_pool(pool)
}

/// One seeded board: its project id, and the member who authors its cards.
pub struct Board {
    project_id: uuid::Uuid,
    name: String,
    key_prefix: String,
}

/// Seed a workspace with ONE member. Returns `(workspace_id, user_id)`.
async fn seed_workspace(store: &Store) -> (uuid::Uuid, uuid::Uuid) {
    let workspace_id = uuid::Uuid::now_v7();
    let user_id = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO workspaces (id, name) VALUES ($1, $2)")
        .bind(workspace_id)
        .bind("Acme")
        .execute(store.pool())
        .await
        .expect("insert workspace");
    sqlx::query(
        "INSERT INTO users (id, email_lower, email_display, display_name, password_hash)
              VALUES ($1, $2, $2, $3, 'x')",
    )
    .bind(user_id)
    .bind("mei@acme.com")
    .bind("Mei")
    .execute(store.pool())
    .await
    .expect("insert member");
    (workspace_id, user_id)
}

/// Seed a board with the named lists (in the order given) and no cards. The
/// board has handed out no number yet.
async fn seed_board(
    store: &Store,
    workspace_id: uuid::Uuid,
    name: &str,
    key_prefix: &str,
    lists: &[&str],
) -> Board {
    let team_id = uuid::Uuid::now_v7();
    let project_id = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO teams (id, workspace_id, name, slug) VALUES ($1, $2, $3, $4)")
        .bind(team_id)
        .bind(workspace_id)
        .bind(format!("{name} team"))
        .bind(format!("{}-team", name.to_ascii_lowercase()))
        .execute(store.pool())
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
    .bind(name.to_ascii_lowercase())
    .bind(key_prefix)
    .execute(store.pool())
    .await
    .expect("insert board");
    for (position, label) in lists.iter().enumerate() {
        sqlx::query(
            "INSERT INTO lanes (id, project_id, workspace_id, slug, label, position)
                  VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(uuid::Uuid::now_v7())
        .bind(project_id)
        .bind(workspace_id)
        .bind(foundry_core::lane_slug(label))
        .bind(label)
        .bind(position as i32)
        .execute(store.pool())
        .await
        .expect("insert the board's list");
    }
    Board {
        project_id,
        name: name.to_string(),
        key_prefix: key_prefix.to_string(),
    }
}

/// Put one card on a board, in the named list at the named slot, and leave the
/// board's counter one past the highest number it has handed out.
async fn seed_card(
    store: &Store,
    workspace_id: uuid::Uuid,
    board: &Board,
    author_id: uuid::Uuid,
    number: i32,
    list: &str,
    position: i32,
) -> uuid::Uuid {
    let issue_id = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO issues
              (id, project_id, workspace_id, number, title, description_md, state, position, author_id)
              VALUES ($1, $2, $3, $4, $5, '', $6, $7, $8)",
    )
    .bind(issue_id)
    .bind(board.project_id)
    .bind(workspace_id)
    .bind(number)
    .bind(format!("{}-{number}", board.key_prefix))
    .bind(foundry_core::lane_slug(list))
    .bind(position)
    .bind(author_id)
    .execute(store.pool())
    .await
    .expect("insert the seeded card");
    sqlx::query(
        "UPDATE projects SET next_issue_number = GREATEST(next_issue_number, $2) WHERE id = $1",
    )
    .bind(board.project_id)
    .bind(number + 1)
    .execute(store.pool())
    .await
    .expect("set the board's next issue number");
    issue_id
}

fn context(
    workspace_id: uuid::Uuid,
    source: &Board,
    target: &Board,
    actor_id: uuid::Uuid,
) -> BulkMoveContext {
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

/// Every card of a board as `(number, state, position)`, in board order.
async fn cards_of(store: &Store, board: &Board) -> Vec<(i32, String, i32)> {
    sqlx::query_as(
        "SELECT number, state, position FROM issues WHERE project_id = $1
          ORDER BY state ASC, position ASC",
    )
    .bind(board.project_id)
    .fetch_all(store.pool())
    .await
    .expect("read the board's cards")
}

/// Every change row written about a board as `(number, field, old, new)`.
async fn changes_of(store: &Store, board: &Board) -> Vec<(i32, String, Option<String>, String)> {
    sqlx::query_as(
        "SELECT i.number, e.field, e.old_value, e.new_value
           FROM issue_change_events e JOIN issues i ON i.id = e.issue_id
          WHERE e.project_id = $1 ORDER BY i.number ASC, e.field ASC",
    )
    .bind(board.project_id)
    .fetch_all(store.pool())
    .await
    .expect("read the board's change rows")
}

async fn next_number_of(store: &Store, board: &Board) -> i32 {
    let (next,): (i32,) = sqlx::query_as("SELECT next_issue_number FROM projects WHERE id = $1")
        .bind(board.project_id)
        .fetch_one(store.pool())
        .await
        .expect("read the board's counter");
    next
}

async fn outbox_count(store: &Store) -> i64 {
    let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM outbox")
        .fetch_one(store.pool())
        .await
        .expect("count the outbox rows");
    count
}

// ===========================================================================
// L6 — where a moved batch lands
// ===========================================================================

/// L6 case 1 (F114): an EMPTY landing lane takes the batch at positions 0
/// upward, contiguously, in batch order. A writer that started from 1, or that
/// gave every card the same slot, fails here.
#[tokio::test]
async fn an_empty_landing_lane_takes_the_batch_from_position_zero() {
    let (base, _container) = fresh_postgres().await;
    let store = migrated_store(&base).await;
    let (workspace, actor) = seed_workspace(&store).await;
    let web = seed_board(&store, workspace, "Web", "WEB", &["Todo"]).await;
    let platform = seed_board(&store, workspace, "Platform", "PLAT", &["Triage"]).await;
    seed_card(&store, workspace, &web, actor, 1, "Todo", 0).await;
    seed_card(&store, workspace, &web, actor, 2, "Todo", 1).await;

    let selection = BulkMoveSelection::try_new(&[1, 2]).expect("two ticked issues");
    let outcome = store
        .move_issues_to_project(&context(workspace, &web, &platform, actor), &selection)
        .await
        .expect("the move runs");

    assert_eq!(outcome, MoveOutcome::Moved { count: 2 });
    // Platform owns no Todo list, so both land in its first list, keyed 1 and 2
    // (Platform had handed out nothing), at positions 0 and 1.
    assert_eq!(
        cards_of(&store, &platform).await,
        vec![(1, "triage".to_string(), 0), (2, "triage".to_string(), 1),]
    );
    assert!(cards_of(&store, &web).await.is_empty());
}

/// L6 case 2: a landing lane holding two cards takes a two-issue batch at
/// positions 2 and 3, and the two cards already there keep their slots — so
/// the board order a reader already knows is unchanged.
#[tokio::test]
async fn an_occupied_landing_lane_takes_the_batch_below_the_cards_already_there() {
    let (base, _container) = fresh_postgres().await;
    let store = migrated_store(&base).await;
    let (workspace, actor) = seed_workspace(&store).await;
    let web = seed_board(&store, workspace, "Web", "WEB", &["Todo", "Done"]).await;
    let platform = seed_board(&store, workspace, "Platform", "PLAT", &["Triage", "Todo"]).await;
    // Platform has handed out 1 to 4 already, so the batch must read 5 and 6.
    seed_card(&store, workspace, &platform, actor, 1, "Todo", 0).await;
    seed_card(&store, workspace, &platform, actor, 2, "Todo", 1).await;
    seed_card(&store, workspace, &platform, actor, 3, "Triage", 0).await;
    seed_card(&store, workspace, &platform, actor, 4, "Triage", 1).await;
    seed_card(&store, workspace, &web, actor, 1, "Todo", 0).await;
    seed_card(&store, workspace, &web, actor, 2, "Todo", 1).await;

    let selection = BulkMoveSelection::try_new(&[1, 2]).expect("two ticked issues");
    let outcome = store
        .move_issues_to_project(&context(workspace, &web, &platform, actor), &selection)
        .await
        .expect("the move runs");

    assert_eq!(outcome, MoveOutcome::Moved { count: 2 });
    assert_eq!(
        cards_of(&store, &platform).await,
        vec![
            // ORDER BY state ASC: "todo" sorts before "triage".
            (1, "todo".to_string(), 0),
            (2, "todo".to_string(), 1),
            (5, "todo".to_string(), 2),
            (6, "todo".to_string(), 3),
            (3, "triage".to_string(), 0),
            (4, "triage".to_string(), 1),
        ],
        "the batch appends at positions 2 and 3 of the same-named list; the cards \
         already there keep theirs"
    );
}

// ===========================================================================
// The re-key, the home and the history
// ===========================================================================

/// The whole batch moves home, is re-keyed from the freshly allocated block in
/// source order, and records where each issue came from — with a list change
/// ONLY for the issue whose list the target board does not own (D14).
#[tokio::test]
async fn a_moved_batch_is_rekeyed_from_the_block_and_records_its_origin() {
    let (base, _container) = fresh_postgres().await;
    let store = migrated_store(&base).await;
    let (workspace, actor) = seed_workspace(&store).await;
    let web = seed_board(
        &store,
        workspace,
        "Web",
        "WEB",
        &["Backlog", "Todo", "Done"],
    )
    .await;
    let platform = seed_board(&store, workspace, "Platform", "PLAT", &["Triage", "Todo"]).await;
    seed_card(&store, workspace, &platform, actor, 1, "Todo", 0).await;
    seed_card(&store, workspace, &platform, actor, 2, "Todo", 1).await;
    seed_card(&store, workspace, &platform, actor, 3, "Triage", 0).await;
    seed_card(&store, workspace, &platform, actor, 4, "Triage", 1).await;
    seed_card(&store, workspace, &web, actor, 1, "Todo", 0).await;
    seed_card(&store, workspace, &web, actor, 2, "Todo", 1).await;
    seed_card(&store, workspace, &web, actor, 3, "Done", 0).await;
    seed_card(&store, workspace, &web, actor, 4, "Backlog", 0).await;

    let selection = BulkMoveSelection::try_new(&[3, 1, 2]).expect("three ticked issues");
    let outcome = store
        .move_issues_to_project(&context(workspace, &web, &platform, actor), &selection)
        .await
        .expect("the move runs");

    assert_eq!(outcome, MoveOutcome::Moved { count: 3 });
    // The block: Platform had handed out 1 to 4, so 5, 6 and 7 go out in
    // ascending SOURCE number order, and the counter stands at 8.
    assert_eq!(next_number_of(&store, &platform).await, 8);
    assert_eq!(
        cards_of(&store, &web).await,
        vec![(4, "backlog".to_string(), 0)],
        "only the card she did not tick is left behind"
    );
    assert_eq!(
        changes_of(&store, &platform).await,
        vec![
            (
                5,
                "project".to_string(),
                Some("WEB-1 on Web".to_string()),
                "PLAT-5".to_string()
            ),
            (
                6,
                "project".to_string(),
                Some("WEB-2 on Web".to_string()),
                "PLAT-6".to_string()
            ),
            (
                7,
                "project".to_string(),
                Some("WEB-3 on Web".to_string()),
                "PLAT-7".to_string()
            ),
            (
                7,
                "status".to_string(),
                Some("done".to_string()),
                "triage".to_string()
            ),
        ],
        "one origin row per moved issue, and a list change only for the issue \
         whose list Platform does not own"
    );
}

// ===========================================================================
// L5 — all or nothing, at the writer
// ===========================================================================

/// A selection naming an issue that is NOT on the source board refuses the
/// whole batch: no issue moved, no number consumed, no change row, no outbox
/// row. The number allocation rides the same transaction, which is what makes
/// "no number consumed" true even though the counter is read and written
/// before the plan is formed.
#[tokio::test]
async fn a_selection_naming_an_absent_issue_moves_nothing_at_all() {
    let (base, _container) = fresh_postgres().await;
    let store = migrated_store(&base).await;
    let (workspace, actor) = seed_workspace(&store).await;
    let web = seed_board(&store, workspace, "Web", "WEB", &["Todo"]).await;
    let platform = seed_board(&store, workspace, "Platform", "PLAT", &["Triage"]).await;
    seed_card(&store, workspace, &web, actor, 1, "Todo", 0).await;
    let before_web = cards_of(&store, &web).await;
    let before_counter = next_number_of(&store, &platform).await;

    let selection = BulkMoveSelection::try_new(&[1, 99]).expect("two ticked numbers");
    let outcome = store
        .move_issues_to_project(&context(workspace, &web, &platform, actor), &selection)
        .await
        .expect("the move answers");

    assert_eq!(
        outcome,
        MoveOutcome::Refused(foundry_core::bulk_move::MoveRefusal::IssueGone)
    );
    assert_eq!(cards_of(&store, &web).await, before_web);
    assert!(cards_of(&store, &platform).await.is_empty());
    assert_eq!(next_number_of(&store, &platform).await, before_counter);
    assert!(changes_of(&store, &platform).await.is_empty());
    assert_eq!(outbox_count(&store).await, 0);
}
