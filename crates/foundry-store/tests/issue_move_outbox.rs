//! bulk-move-issues T3 — the `IssueUpdated` contract between the cross-project
//! mover (producer) and `foundry-realtime`'s `EventPayload` (consumer), against
//! a real Postgres and the REAL fan-out: the row this writer inserts into
//! `outbox` is published by the shipped `notify_outbox_event` trigger
//! (migration 0003) and decoded here by the consumer's own type.
//!
//! The agreement: the eight shipped fields keep their names and meanings, the
//! added `from_project_id` and `from_key` sit beside them, `schema_version`
//! stays 1, and a consumer that does not declare the added fields IGNORES them
//! rather than failing to decode. That last point is why the decode runs
//! through `EventPayload` itself and not through a local struct: a local copy
//! would prove nothing about the consumer.

use foundry_core::bulk_move::BulkMoveSelection;
use foundry_core::ProjectKey;
use foundry_realtime::EventPayload;
use foundry_store::issue_move::{BulkMoveContext, MoveOutcome};
use foundry_store::{run_migrations, Store};
use sqlx::postgres::{PgListener, PgPoolOptions};
use std::time::Duration;
use testcontainers_modules::postgres::Postgres;
use testcontainers_modules::testcontainers::runners::AsyncRunner;
use testcontainers_modules::testcontainers::ImageExt;

/// How long the test waits for the commit's notifications. The NOTIFY queue
/// dispatches on COMMIT, so this is latency, never a race: a timeout means the
/// move announced nothing.
const FANOUT_WAIT: Duration = Duration::from_secs(20);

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

struct Board {
    project_id: uuid::Uuid,
    name: String,
    key_prefix: String,
}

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

async fn seed_card(
    store: &Store,
    workspace_id: uuid::Uuid,
    board: &Board,
    author_id: uuid::Uuid,
    number: i32,
    list: &str,
    position: i32,
) {
    sqlx::query(
        "INSERT INTO issues
              (id, project_id, workspace_id, number, title, description_md, state, position, author_id)
              VALUES ($1, $2, $3, $4, $5, '', $6, $7, $8)",
    )
    .bind(uuid::Uuid::now_v7())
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
}

/// The move the contract is read from: WEB-1 (in a list Platform also carries)
/// and WEB-2 (in a list Platform does not), onto a Platform board that has
/// handed out 1 to 4.
#[tokio::test]
async fn the_move_announcement_decodes_in_the_realtime_consumer() {
    let (base, _container) = fresh_postgres().await;
    let store = migrated_store(&base).await;

    let workspace = uuid::Uuid::now_v7();
    let actor = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO workspaces (id, name) VALUES ($1, 'Acme')")
        .bind(workspace)
        .execute(store.pool())
        .await
        .expect("insert workspace");
    sqlx::query(
        "INSERT INTO users (id, email_lower, email_display, display_name, password_hash)
              VALUES ($1, 'mei@acme.com', 'mei@acme.com', 'Mei', 'x')",
    )
    .bind(actor)
    .execute(store.pool())
    .await
    .expect("insert member");

    let web = seed_board(&store, workspace, "Web", "WEB", &["Todo", "Done"]).await;
    let platform = seed_board(&store, workspace, "Platform", "PLAT", &["Triage", "Todo"]).await;
    for number in 1..=4 {
        seed_card(
            &store,
            workspace,
            &platform,
            actor,
            number,
            "Triage",
            number - 1,
        )
        .await;
    }
    seed_card(&store, workspace, &web, actor, 1, "Todo", 0).await;
    seed_card(&store, workspace, &web, actor, 2, "Done", 0).await;

    // Listen BEFORE the move: the trigger publishes on COMMIT, so a listener
    // connected here cannot miss the batch.
    let mut listener = PgListener::connect(&base)
        .await
        .expect("connect a LISTEN connection");
    listener
        .listen("issue_events")
        .await
        .expect("listen on the shipped channel");

    let selection = BulkMoveSelection::try_new(&[1, 2]).expect("two ticked issues");
    let outcome = store
        .move_issues_to_project(
            &BulkMoveContext {
                workspace_id: workspace,
                source_project_id: web.project_id,
                source_project_name: web.name.clone(),
                source_key_prefix: web.key_prefix.clone(),
                target_project_id: platform.project_id,
                target_project_name: platform.name.clone(),
                target_key_prefix: ProjectKey::try_new(&platform.key_prefix).expect("PLAT"),
                actor_id: actor,
            },
            &selection,
        )
        .await
        .expect("the move runs");
    assert_eq!(outcome, MoveOutcome::Moved { count: 2 });

    // ---- the stored rows: the producer's own side of the agreement --------
    let rows: Vec<(String, serde_json::Value)> =
        sqlx::query_as("SELECT event_type, payload FROM outbox ORDER BY id ASC")
            .fetch_all(store.pool())
            .await
            .expect("read the outbox");
    assert_eq!(rows.len(), 2, "one announcement per moved issue");
    for (event_type, _) in &rows {
        assert_eq!(event_type, "IssueUpdated");
    }
    let field = |row: &serde_json::Value, name: &str| -> String {
        row.get(name)
            .map(|value| value.to_string().trim_matches('"').to_string())
            .unwrap_or_else(|| panic!("the payload carries no {name}: {row}"))
    };
    // WEB-1 landed in the list whose label Platform also carries; WEB-2 fell
    // back to Platform's first list. Both name their origin.
    assert_eq!(field(&rows[0].1, "key"), "PLAT-5");
    assert_eq!(field(&rows[0].1, "state"), "todo");
    assert_eq!(field(&rows[0].1, "from_state"), "todo");
    assert_eq!(field(&rows[0].1, "from_key"), "WEB-1");
    assert_eq!(field(&rows[1].1, "key"), "PLAT-6");
    assert_eq!(field(&rows[1].1, "state"), "triage");
    assert_eq!(field(&rows[1].1, "from_state"), "done");
    assert_eq!(field(&rows[1].1, "from_key"), "WEB-2");
    for (_, payload) in &rows {
        assert_eq!(
            field(payload, "project_id"),
            platform.project_id.to_string(),
            "project_id names the board the issue belongs to NOW"
        );
        assert_eq!(
            field(payload, "from_project_id"),
            web.project_id.to_string(),
            "from_project_id names the board it left"
        );
        assert_eq!(field(payload, "workspace_id"), workspace.to_string());
        assert_eq!(field(payload, "author_id"), actor.to_string());
    }

    // ---- the consumer: decodes the real envelope, ignores what it does not
    // declare, and still reads schema_version 1 ----------------------------
    let mut decoded: Vec<EventPayload> = Vec::new();
    for _ in 0..rows.len() {
        let notification = tokio::time::timeout(FANOUT_WAIT, listener.recv())
            .await
            .expect("the committed move must announce itself on issue_events")
            .expect("a notification");
        decoded.push(
            serde_json::from_str(notification.payload())
                .expect("EventPayload decodes the move announcement"),
        );
    }
    for event in &decoded {
        assert_eq!(event.event_type, "IssueUpdated");
        assert_eq!(
            event.schema_version, 1,
            "the added fields are forward-compatible, so the version does not move"
        );
        assert_eq!(event.project_id, platform.project_id);
        assert_eq!(event.workspace_id, Some(workspace));
    }
    assert_eq!(
        decoded
            .iter()
            .map(|event| (
                event.key.clone().unwrap_or_default(),
                event.state.clone().unwrap_or_default(),
                event.number.unwrap_or_default()
            ))
            .collect::<Vec<_>>(),
        vec![
            ("PLAT-5".to_string(), "todo".to_string(), 5),
            ("PLAT-6".to_string(), "triage".to_string(), 6),
        ],
        "the card the target board receives carries the new key and the mapped list"
    );
}
