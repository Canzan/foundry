//! Cross-cutting test helpers.

/// How many scenarios the lanes run at once.
///
/// ONE writer, because this number is now a CONTRACT WITH THE BROWSER
/// CONTAINER, not merely a knob. `browser_harness` must give the Selenium node
/// at least this many session slots: the node defaults to ONE and clamps
/// per-browser concurrency unless explicitly overridden, so a lane running six
/// scenarios against an un-overridden node queues five of them and the router
/// times them out. Kept here rather than in `tests/acceptance.rs` so the two
/// sides cannot drift — which is exactly how the mismatch arrived, the host
/// `chromedriver` this container replaced having served any number of sessions.
pub const MAX_CONCURRENT_SCENARIOS: usize = 6;

/// Where this process reaches a port that a test container publishes on the
/// Docker host: `127.0.0.1` (the default). When the suite itself runs in a
/// container on another Docker network (a CI job container), the host's
/// published ports are reached through that network's gateway instead
/// (`FOUNDRY_TEST_DOCKER_HOST=172.17.0.1`). Postgres needs no setting:
/// testcontainers picks the bridge gateway itself when it runs in a container.
pub fn docker_published_host() -> String {
    std::env::var("FOUNDRY_TEST_DOCKER_HOST").unwrap_or_else(|_| "127.0.0.1".to_string())
}

pub mod api_openapi_document;
pub mod browser_harness;
pub mod compose_harness;
pub mod discord_api;
pub mod external_integration_plugins;
pub mod file_upload_env;
pub mod harness;
pub mod heartbeat_env;
pub mod html_assertions;
pub mod instance_integration_setup;
pub mod integrations_wayfinding;
pub mod matrix_homeserver;
pub mod metrics_scrape;
pub mod multi_replica_harness;
pub mod notify_recorder;
pub mod oidc_issuer;
pub mod pg_backup;
pub mod pg_time;
pub mod project_lifecycle;
pub mod rail_reading;
pub mod readme_inspect;
pub mod round_robin_proxy;
pub mod served_markup;
pub mod slack_double;
pub mod sse_client;
pub mod team_lifecycle;
pub mod team_membership;
pub mod test_migration;
pub mod tombstone_factory;
pub mod webhook_receiver;
