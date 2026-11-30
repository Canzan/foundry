//! US-01 step definitions — docker-compose harness.
//!
//! All four @docker-compose scenarios are wired here. The @manual
//! scenario carries no steps (the test runner skips it via tag filter).

use crate::support::compose_harness::{
    image_directory, image_volumes, read_compose_yml, ComposeStack, ImageDirectory,
};
use crate::world::FoundryWorld;
use cucumber::{given, then, when};
use std::time::Duration;

// Background ------------------------------------------------------------

#[given(regex = r"^an empty working directory with a Foundry checkout and a default `\.env`$")]
async fn empty_working_dir(world: &mut FoundryWorld) {
    // The scenario promises "a default `.env`", and `docker compose` refuses
    // to start without one (`env_file: .env`). A developer checkout has its
    // own `.env` and keeps it; the isolated test VM never has one, because
    // `scripts/test-in-lima.sh` syncs only what git tracks and deletes the
    // rest, so the default is staged here from the committed example. Without
    // this the @docker-compose lane can only pass on a machine whose operator
    // hand-made an `.env` — which is a developer's laptop, never the VM.
    let root = crate::support::compose_harness::workspace_root();
    let env_path = root.join(".env");
    if !env_path.exists() {
        std::fs::copy(root.join(".env.example"), &env_path).expect("stage default .env");
    }
    world.compose = None;
    world.compose_bootstrap_url = None;
    world.admin_already_claimed = false;
}

#[given(regex = r"^no Foundry containers or volumes exist on this machine$")]
async fn no_containers(_world: &mut FoundryWorld) {
    // ComposeStack uses a unique project name per scenario, so prior
    // runs cannot interfere. Nothing to do.
}

// Scenario 1 — fresh install -------------------------------------------

#[when(regex = r"^the operator starts the Foundry stack with `docker compose up -d`$")]
async fn compose_up(world: &mut FoundryWorld) {
    let stack = ComposeStack::new();
    stack.up_detached().expect("docker compose up");
    world.compose = Some(stack);
}

#[then(regex = r"^within (\d+) seconds the foundry container reports healthy on `/healthz`$")]
async fn foundry_healthy(world: &mut FoundryWorld, timeout_seconds: u64) {
    let stack = world.compose.as_ref().expect("compose stack present");
    stack
        .wait_for_foundry_healthy(Duration::from_secs(timeout_seconds))
        .await
        .expect("foundry /healthz healthy");
}

#[then(regex = r"^the postgres container reports healthy$")]
async fn postgres_healthy(world: &mut FoundryWorld) {
    let stack = world.compose.as_ref().expect("compose stack present");
    stack
        .assert_service_healthy("postgres")
        .expect("postgres healthy");
}

#[then(
    regex = r"^the foundry container logs contain exactly one line beginning with `\[BOOTSTRAP\]`$"
)]
async fn one_bootstrap_log_line(world: &mut FoundryWorld) {
    let stack = world.compose.as_ref().expect("compose stack present");
    let lines = stack.bootstrap_lines().expect("read logs");
    assert_eq!(
        lines.len(),
        1,
        "expected exactly one [BOOTSTRAP] line, got {}: {:#?}",
        lines.len(),
        lines
    );
    world.compose_bootstrap_url = Some(lines[0].clone());
}

#[then(regex = r"^that line contains a URL with a token query parameter$")]
async fn bootstrap_url_has_token(world: &mut FoundryWorld) {
    let line = world
        .compose_bootstrap_url
        .as_ref()
        .expect("bootstrap line captured by prior step");
    let has_url = line.contains("http://") || line.contains("https://");
    assert!(has_url, "bootstrap line missing URL: {line}");
    assert!(
        line.contains("token="),
        "bootstrap line missing token query parameter: {line}"
    );
}

// Scenario 2 — re-run idempotent ---------------------------------------

#[given(regex = r"^the operator has already claimed admin from a prior install$")]
async fn admin_already_claimed_prior_install(world: &mut FoundryWorld) {
    let stack = ComposeStack::new();
    stack.up_detached().expect("initial docker compose up");
    stack
        .wait_for_foundry_healthy(Duration::from_secs(300))
        .await
        .expect("initial foundry /healthz healthy");
    stack.pre_claim_admin().expect("insert pre-claim workspace");
    let baseline = stack.bootstrap_lines().expect("read logs");
    let mut stack = stack;
    stack.initial_bootstrap_lines = baseline;
    world.compose = Some(stack);
    world.admin_already_claimed = true;
}

#[when(regex = r"^the operator runs `docker compose up -d` a second time$")]
async fn compose_up_again(world: &mut FoundryWorld) {
    let stack = world
        .compose
        .as_ref()
        .expect("compose stack from given step");
    stack
        .restart_service("foundry")
        .expect("restart foundry service");
}

#[then(regex = r"^the foundry container reports healthy on `/healthz` within (\d+) seconds$")]
async fn foundry_healthy_within(world: &mut FoundryWorld, timeout_seconds: u64) {
    let stack = world.compose.as_ref().expect("compose stack present");
    stack
        .wait_for_foundry_healthy(Duration::from_secs(timeout_seconds))
        .await
        .expect("foundry /healthz healthy");
}

#[then(
    regex = r"^the foundry container logs contain zero new lines beginning with `\[BOOTSTRAP\]`$"
)]
async fn zero_new_bootstrap_lines(world: &mut FoundryWorld) {
    let stack = world.compose.as_ref().expect("compose stack present");
    let now = stack.bootstrap_lines().expect("read logs");
    let baseline = &stack.initial_bootstrap_lines;
    let new_lines: Vec<_> = now.iter().filter(|l| !baseline.contains(l)).collect();
    assert!(
        new_lines.is_empty(),
        "expected zero new [BOOTSTRAP] lines after re-run, got: {new_lines:#?}"
    );
}

// Scenario 3 — no host-bind volumes ------------------------------------

#[when(regex = r"^the operator inspects the foundry service definition in `docker-compose\.yml`$")]
async fn inspect_compose_yml(_world: &mut FoundryWorld) {
    // No side effect — scenario 3 is a pure-file inspection.
}

#[then(regex = r"^the foundry service declares zero host-bind mounts under `volumes`$")]
async fn no_host_binds(_world: &mut FoundryWorld) {
    let yml = read_compose_yml().expect("read docker-compose.yml");
    let doc: serde_yaml_ng::Value =
        serde_yaml_ng::from_str(&yml).expect("parse docker-compose.yml");
    let foundry = doc
        .get("services")
        .and_then(|s| s.get("foundry"))
        .expect("services.foundry present");
    if let Some(volumes) = foundry.get("volumes") {
        let list = volumes.as_sequence().cloned().unwrap_or_default();
        for entry in list {
            match entry {
                serde_yaml_ng::Value::String(s) => {
                    let first = s.split(':').next().unwrap_or("");
                    assert!(
                        !(first.starts_with('.') || first.starts_with('/')),
                        "foundry service has a host-bind volume: {s:?}"
                    );
                }
                serde_yaml_ng::Value::Mapping(m) => {
                    if let Some(t) = m.get(serde_yaml_ng::Value::String("type".into())) {
                        assert_ne!(
                            t.as_str(),
                            Some("bind"),
                            "foundry service has a long-form bind volume: {m:?}"
                        );
                    }
                }
                _ => {}
            }
        }
    }
}

#[then(
    regex = r"^the only persistent volumes are two named volumes, one backing postgres data and one backing Foundry data$"
)]
async fn two_named_volumes(_world: &mut FoundryWorld) {
    let yml = read_compose_yml().expect("read docker-compose.yml");
    let doc: serde_yaml_ng::Value =
        serde_yaml_ng::from_str(&yml).expect("parse docker-compose.yml");
    let mut names: Vec<String> = doc
        .get("volumes")
        .and_then(|v| v.as_mapping())
        .map(|m| {
            m.iter()
                .filter_map(|(k, _)| k.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    assert_eq!(
        names.len(),
        2,
        "expected exactly two named volumes, got: {names:?}"
    );
    let postgres = named_volume_at(&doc, "postgres", "/var/lib/postgresql/data");
    let foundry = named_volume_at(&doc, "foundry", "/var/lib/foundry");
    let mut backing: Vec<String> = [postgres, foundry].into_iter().flatten().collect();
    backing.sort();
    assert_eq!(
        backing, names,
        "the named volumes must back postgres at /var/lib/postgresql/data and foundry at \
         /var/lib/foundry, one each"
    );
}

/// The named volume `service` mounts at `target`, if any (short or long form).
fn named_volume_at(doc: &serde_yaml_ng::Value, service: &str, target: &str) -> Option<String> {
    let key = |k: &str| serde_yaml_ng::Value::String(k.into());
    doc.get("services")?
        .get(service)?
        .get("volumes")?
        .as_sequence()?
        .iter()
        .find_map(|entry| match entry {
            serde_yaml_ng::Value::String(s) => {
                let mut parts = s.split(':');
                let source = parts.next()?;
                (parts.next() == Some(target)).then(|| source.to_string())
            }
            serde_yaml_ng::Value::Mapping(m) => {
                let is_volume = m.get(key("type")).and_then(|t| t.as_str()) == Some("volume");
                let at_target = m.get(key("target")).and_then(|t| t.as_str()) == Some(target);
                (is_volume && at_target)
                    .then(|| {
                        m.get(key("source"))
                            .and_then(|s| s.as_str())
                            .map(str::to_string)
                    })
                    .flatten()
            }
            _ => None,
        })
}

// Scenario 4 — the image's data directory -------------------------------

#[when(regex = r"^the operator inspects the built Foundry image$")]
async fn inspect_built_image(_world: &mut FoundryWorld) {
    // No side effect: the Then steps read the shared acceptance image,
    // which the runner builds once before the @docker-compose lane.
}

#[then(regex = r"^the image's `([^`]+)` is a directory owned by (\d+):(\d+) with mode ([0-7]{4})$")]
async fn image_directory_shape(
    _world: &mut FoundryWorld,
    path: String,
    uid: u64,
    gid: u64,
    mode: String,
) {
    let mode = u32::from_str_radix(&mode, 8).expect("octal mode");
    let found = image_directory(&path).expect("read the directory out of the built image");
    assert_eq!(
        found,
        ImageDirectory { uid, gid, mode },
        "{path} in the built image (mode shown in decimal: expected {mode:o} octal)"
    );
}

#[then(regex = r"^the image declares `([^`]+)` as a volume$")]
async fn image_declares_volume(_world: &mut FoundryWorld, path: String) {
    let volumes = image_volumes().expect("inspect the built image");
    assert!(
        volumes.contains(&path),
        "{path} is not under Config.Volumes of the built image: {volumes:?}"
    );
}
