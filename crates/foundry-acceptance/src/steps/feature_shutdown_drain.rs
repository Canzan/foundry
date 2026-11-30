//! Step definitions — the operator can stop and restart Foundry while a
//! reader watches a live stream.
//!
//! The running instance and the reader's open live stream are the EXISTING
//! operator-instance steps (`the operator's foundry instance is running`,
//! `Mei has subscribed to events on "..."`) driving the real prebuilt
//! `foundry` binary as a subprocess with `FOUNDRY_PORT=0` / `METRICS_PORT=0`
//! and the per-scenario Postgres schema. Nothing here re-implements that
//! spawn: this module adds only
//!   - the stop signal sent to that process,
//!   - the "it ended inside its allowance" observation,
//!   - the "the next start answers on the same two ports" observation,
//!   - a variant Given that starts the instance with a one second allowance.
//!
//! Ports: never fixed. Each instance binds ephemeral ports, and the restart
//! observation reuses THAT instance's own two ports, read back from the
//! process it just stopped — so no two LIVE instances can collide on a port.
//! Once the stopped instance has ended, its two ports are back in the
//! ephemeral pool and anything on the machine may take them, which is why the
//! restart step reads whether that process has really gone and names both
//! possible causes instead of blaming port retention for every refusal.
//!
//! The signal goes through `kill`, the same door the browser-driver teardown
//! uses to reach a pid it did not kill itself. `Child::kill()` is SIGKILL,
//! which would prove nothing about a graceful stop.

use crate::steps::handler_instrumentation::FoundrySubprocess;
use crate::support::harness::ensure_postgres;
use crate::world::FoundryWorld;
use cucumber::{given, then, when};
use std::net::SocketAddr;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long the restarted instance gets to answer on each of its two ports.
/// It has already logged both bind lines by the time we ask, so this is
/// slack for the first request, not a startup budget.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(10);

// ---------------------------------------------------------------------
// Givens
// ---------------------------------------------------------------------

#[given("the operator's foundry instance is running with a one second stop allowance")]
async fn given_instance_running_with_a_one_second_stop_allowance(world: &mut FoundryWorld) {
    start_instance(
        world,
        &[("FOUNDRY_SHUTDOWN_GRACE_SECONDS", "1".to_string())],
    )
    .await;
}

// ---------------------------------------------------------------------
// Whens
// ---------------------------------------------------------------------

#[when("the operator sends SIGTERM to the instance")]
async fn when_the_operator_sends_sigterm_to_the_instance(world: &mut FoundryWorld) {
    let pid = running_instance(world).process_id().unwrap_or_else(|| {
        panic!(
            "WHAT: the operator's Foundry has no process id to signal. \
             WHY: the stop request is the whole stimulus of this scenario; \
             with no pid nothing was asked to stop and the observation that \
             follows would be meaningless. \
             HOW: keep the instance running until the stop step, and do not \
             reap it before signalling it."
        )
    });

    let sent = Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false);

    assert!(
        sent,
        "WHAT: the stop signal was not delivered to the operator's Foundry \
         (pid {pid}). \
         WHY: an undelivered signal makes every observation below vacuous — \
         a process that was never asked to stop proves nothing about stopping. \
         HOW: check the process is still alive and owned by this test run \
         before the stop step."
    );
}

// ---------------------------------------------------------------------
// Thens
// ---------------------------------------------------------------------

#[then(regex = r"^the instance ends within (\d+) seconds$")]
async fn then_the_instance_ends_within_seconds(world: &mut FoundryWorld, seconds: u64) {
    let allowance = Duration::from_secs(seconds);
    let instance = world.slice6_foundry.as_mut().unwrap_or_else(|| {
        panic!(
            "WHAT: there is no running Foundry whose end can be observed. \
             WHY: this step reads how the operator's own process ended; \
             without it the scenario would report a pass over nothing. \
             HOW: start the instance in the Given before the stop step."
        )
    });

    let started = Instant::now();
    let ended = instance.wait_for_exit(allowance).await;
    let waited = started.elapsed();

    assert!(
        ended.is_some(),
        "WHAT: the operator's Foundry was still running {waited:?} after the \
         stop request; it was given {seconds} seconds. \
         WHY: an operator who stops Foundry must get the machine back — a \
         process that outlives its stop allowance keeps the application port \
         and the metrics port, and the next start then refuses because a port \
         is still held. One reader holding a live stream open must not be able \
         to hold the stop open with it. \
         HOW: bound the drain: stop accepting, let the open streams finish \
         inside the allowance, then end anyway when the allowance runs out."
    );
}

#[then("Foundry starts again on the ports that instance used")]
async fn then_foundry_starts_again_on_the_same_ports(world: &mut FoundryWorld) {
    restart_on_the_same_ports(world).await;
}

// ---------------------------------------------------------------------
// Helpers — every step body above calls these; no step owns a journey.
// ---------------------------------------------------------------------

fn running_instance(world: &FoundryWorld) -> &FoundrySubprocess {
    world.slice6_foundry.as_ref().unwrap_or_else(|| {
        panic!(
            "WHAT: the operator has no Foundry instance in this scenario. \
             WHY: every observation here is about one real process the \
             operator started. \
             HOW: start it in the Given first."
        )
    })
}

/// The shared Postgres plus the scenario's own schema, exactly as the
/// operator-instance Given reaches them.
async fn database_url(world: &FoundryWorld) -> (String, String) {
    let base = ensure_postgres().await;
    let schema = match (&world.harness, &world.slice6_schema) {
        (Some(harness), _) => harness.schema.clone(),
        (None, Some(schema)) => schema.clone(),
        (None, None) => panic!(
            "WHAT: the scenario has no database schema of its own. \
             WHY: the operator's Foundry reads its own data; a shared or \
             absent schema would let one scenario observe another's. \
             HOW: keep the Background that seeds the workspace, the member \
             and the project."
        ),
    };
    let url = format!("{base}?options=-csearch_path%3D{schema}");
    (schema, url)
}

/// Start the operator's Foundry with the scenario's extra settings.
async fn start_instance(world: &mut FoundryWorld, settings: &[(&str, String)]) {
    let (schema, url) = database_url(world).await;
    world.slice6_schema = Some(schema.clone());
    let instance = FoundrySubprocess::spawn_with_env_overrides(&url, schema, 1, settings)
        .await
        .unwrap_or_else(|err| {
            panic!(
                "WHAT: the operator's Foundry did not start. \
                 WHY: the scenario observes how a RUNNING instance stops; \
                 a start failure says nothing about stopping. \
                 HOW: {err}"
            )
        });
    world.slice6_foundry = Some(instance);
}

/// Start Foundry again on the two ports the stopped instance held, and read
/// back that both of them answer. A port the old process still held makes the
/// start itself refuse, which is what the operator saw.
async fn restart_on_the_same_ports(world: &mut FoundryWorld) {
    // Read, from the instance the operator stopped, the two facts that tell a
    // held port from an unrelated refusal: its ports, and whether it has
    // really gone. No allowance is spent — this reads what is already known.
    let (application_port, metrics_port, stopped_pid, stopped_has_gone) = {
        let stopped = world.slice6_foundry.as_mut().unwrap_or_else(|| {
            panic!(
                "WHAT: the operator has no Foundry instance in this scenario. \
                 WHY: every observation here is about one real process the \
                 operator started. \
                 HOW: start it in the Given first."
            )
        });
        let pid = stopped.process_id();
        let has_gone = stopped.wait_for_exit(Duration::ZERO).await.is_some();
        (
            stopped.main_addr.port(),
            stopped.metrics_addr.port(),
            pid,
            has_gone,
        )
    };
    let (schema, url) = database_url(world).await;

    let restarted = FoundrySubprocess::spawn_with_env_overrides(
        &url,
        schema,
        1,
        &[
            ("FOUNDRY_PORT", application_port.to_string()),
            ("METRICS_PORT", metrics_port.to_string()),
        ],
    )
    .await
    .unwrap_or_else(|err| {
        let cause = match (stopped_has_gone, stopped_pid) {
            (false, Some(pid)) => format!(
                "the Foundry the operator stopped is STILL RUNNING (pid {pid}) \
                 and still holds the application port {application_port} and \
                 the metrics port {metrics_port} — the defect this scenario \
                 exists to catch"
            ),
            (false, None) => format!(
                "the Foundry the operator stopped has not been seen to end, so \
                 it may still hold the application port {application_port} or \
                 the metrics port {metrics_port} — the defect this scenario \
                 exists to catch"
            ),
            (true, _) => format!(
                "the Foundry the operator stopped HAS ended, so there are two \
                 possible causes: it ended without releasing a listener — the \
                 defect this scenario exists to catch — or something else on \
                 this machine took the application port {application_port} or \
                 the metrics port {metrics_port} in the moment between the two \
                 starts, which is a collision inside the test run and not a \
                 product defect"
            ),
        };
        panic!(
            "WHAT: Foundry did not start again on the application port \
             {application_port} and the metrics port {metrics_port}. \
             WHY: this is the operator's restart, and it leaves them with no \
             instance at all; {cause}. \
             HOW: release both listeners when the process ends, so the next \
             start can take the same two ports. Read which port the refusal \
             below names first, and when the stopped Foundry had already \
             ended, confirm no other process holds that port before reading \
             this as the product defect. The refused start reported: {err}"
        )
    });

    assert_eq!(
        (restarted.main_addr.port(), restarted.metrics_addr.port()),
        (application_port, metrics_port),
        "WHAT: the restarted Foundry took different ports than the instance \
         the operator stopped. \
         WHY: the operator's restart must come back where it was; a Foundry \
         on another port is not reachable at the address they use. \
         HOW: start it on the ports the scenario asked for."
    );

    answers_on(restarted.main_addr, "the application port").await;
    answers_on(restarted.metrics_addr, "the metrics port").await;
}

/// Read back that a listener answers, so "started" is the operator's
/// observation and not merely a line in a log.
async fn answers_on(addr: SocketAddr, which: &str) {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .expect("build the reader's http client");
    let url = format!("http://{addr}/healthz");
    let deadline = Instant::now() + ANSWER_TIMEOUT;
    loop {
        // What this attempt got, so the refusal below names the most recent
        // answer rather than a placeholder no attempt ever produced.
        let last = match client.get(&url).send().await {
            Ok(response) if response.status().is_success() => return,
            Ok(response) => format!("answered {}", response.status()),
            Err(err) => format!("{err}"),
        };
        if Instant::now() >= deadline {
            panic!(
                "WHAT: the restarted Foundry does not answer on {which} \
                 ({addr}); it {last}. \
                 WHY: the operator's restart counts only when the instance \
                 serves again on that port; a bound socket that answers \
                 nothing is still an outage. \
                 HOW: serve the health answer on {which} after the restart."
            );
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}
