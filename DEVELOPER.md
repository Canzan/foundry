# Foundry Developer Guide

The nuts and bolts of working on Foundry's code: local setup, the gate you must
pass before pushing, the inner loop, crate boundaries, and CI. If you only want
to fix docs or file an issue, you don't need any of this — start at
[CONTRIBUTING.md](./CONTRIBUTING.md). For what Foundry *is* and how to run it,
see the [README](./README.md).

## Quickstart on a fresh machine

The README's [Quickstart](./README.md#quickstart) walks from `git clone` to a
green test run in five commands. Once those work, these are the contributor-only
follow-ups:

```sh
# The full local gate — fmt + clippy + boundary guard + build + test +
# cargo deny + the acceptance suite. This is the command CI runs; it must be
# green before you push (see "The local gate" below). Needs Docker and fails
# without it; FOUNDRY_XTASK_INCLUDE_DOCKER=0 skips the Docker groups on purpose.
cargo xtask ci

# Inner-loop edit/save/reload for the running app.
cargo install cargo-watch
cargo watch -x 'run --bin foundry'
```

First-time notes:

- **`cargo test` works without `DATABASE_URL`.** The acceptance harness boots its
  own ephemeral Postgres via testcontainers; don't export `DATABASE_URL` in your
  shell unless you're running the app outside the test suite.
- **The Rust toolchain auto-installs.** `rust-toolchain.toml` pins the version;
  `rustup` fetches the exact channel on your first `cargo` invocation — there's no
  `rustup install` step.
- **`cargo watch -x 'run --bin foundry'`** plus a browser refresh at
  `http://localhost:3000` is the documented one-line-edit-to-visible loop. See
  manual Drill B in
  [`docs/feature/foundry-contributor-onboarding/distill/manual-drills.md`](./docs/feature/foundry-contributor-onboarding/distill/manual-drills.md).

## The local gate — `cargo xtask ci`

**`cargo xtask ci` is the single source of truth for "is this change OK to
push?"** CI runs the exact same command, so green locally means green in CI —
they cannot drift. It runs every check in order and stops on the first failure:

| Check | Command it runs |
|-------|-----------------|
| Format | `cargo fmt --all -- --check` |
| Lints | `cargo clippy --all-targets --release -- -D warnings` |
| Boundary guard | `cargo xtask check-arch` (architecture rules — see [Crate boundaries](#crate-boundaries)) |
| Build | `cargo build --all --release` |
| Tests | `cargo test --workspace` (excludes the heavy acceptance crate, run separately below) |
| Licenses + advisories | `cargo deny check` |
| Acceptance | `cargo test -p foundry-acceptance` with `FOUNDRY_ACCEPTANCE_TAGS=all` |

**Do not push unless `cargo xtask ci` prints `all gates green`.** A new check
goes into `xtask::run_ci`, never only into `ci.yml`: a check that first runs in
CI rather than locally is a process bug, and keeping `run_ci` the single source
of truth is what keeps "green locally" and "green in CI" identical.

Before each commit, run the fast subset, `cargo xtask smoke`. It skips the
acceptance suite, the standalone release build, and `cargo deny`, so it is a
pre-filter, never a substitute for `cargo xtask ci`. It still runs the workspace
tests under `--release`, which catches the most common avoidable red push (a
test that fails only in release), and those tests use Postgres testcontainers,
so smoke needs a reachable Docker daemon too.

```sh
cargo xtask ci
# Force the slow @docker-compose acceptance group on (CI sets this):
FOUNDRY_XTASK_INCLUDE_DOCKER=1 cargo xtask ci
```

`cargo xtask ci` checks for the tools it needs and prints an install hint if one
is missing. Install these once:

- **`cargo-deny`** — `cargo install --locked cargo-deny --version 0.21.0` (0.22 needs rustc 1.95, newer than the pinned toolchain).
- **No host PostgreSQL client.** The US-03 backup lane runs `pg_dump` /
  `pg_restore` from a `postgres:16-alpine` container, and `backup-verify`
  counts rows in-binary (no `psql`).
- **A reachable Docker daemon** for the acceptance suite (see
  [Docker on macOS](#docker-on-macos-colima--orbstack--lima)).
- A `.env` is auto-seeded from `.env.example` when missing.

## Inner loop

For fast iteration you can run the underlying checks directly:

```sh
cargo build --all
cargo test --workspace
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
```

The `@docker-compose` and `@manual` cucumber tag groups are slow and
human-driven respectively; they're excluded from the default run and exercised
via tag filter:

```sh
FOUNDRY_ACCEPTANCE_TAGS=docker-compose cargo test -p foundry-acceptance
```

### System prereqs for the acceptance suite

Some acceptance lanes drive system tooling beyond the Rust toolchain. Install
these once:

| Tool | Lane | Install (macOS) | Install (Debian/Ubuntu) |
|------|------|------------------|--------------------------|
| `docker` (or `colima`, `orbstack`, `lima`) | every acceptance run | Docker Desktop, OrbStack, or `brew install colima` | `apt-get install docker.io` or docker.com docs |

The backup lane needs no host Postgres client: it runs `pg_dump`/`pg_restore`
from the same `postgres:16-alpine` image the test database uses (so the client
can never be older than the server), and points `backup-verify` at that
container through `FOUNDRY_PG_RESTORE`. See
[`docs/architecture/atdd-infrastructure-policy.md`](./docs/architecture/atdd-infrastructure-policy.md).

### Testing on macOS: the isolated Lima VM

Run tests and both gates in the shared `local-dev` Lima VM, not on Docker on the Mac.
The VM has no host mounts and runs its own Docker, so other projects' containers
and ports cannot reach a run.

```sh
scripts/test-vm-setup.sh    # once
scripts/test-in-lima.sh cargo test -p foundry-store
scripts/test-in-lima.sh bash -c 'source scripts/eip-lanes.sh; exec cargo xtask ci'
```

`test-in-lima.sh` copies what git tracks or would track into the VM, so `.env`
stays on the Mac, and runs one command at a time. Build output stays in the VM.
Bound long runs with `timeout` on the Mac side.

### The examine probe (`scripts/examine-foundry`)

At nWave's final EXAMINE, an examiner that cannot read the source looks at
Foundry's public pages through this one command, which `.nwave/examine.json`
declares to `nwdes examine probe`. It boots a throwaway Foundry, seeds a named
state through the public flows, and prints a page the way a named, signed-in
viewer sees it: the status line, the content type, the final URL when redirected,
the main content's visible text (the sidebar left out), then its links
(`link: <text> -> <href>`) and forms.

```sh
scripts/examine-foundry states            # what can be seeded
scripts/examine-foundry viewers           # Priya, Tomás, Lena, Omar, Rosa, Kai, signed-out
scripts/examine-foundry start secrets-key-no-slack
scripts/examine-foundry get Priya workspace/integrations
scripts/examine-foundry post Priya admin/instance/integrations/secrets-key
scripts/examine-foundry stop
```

Write every path without its leading slash (`admin/instance/integrations`, not
`/admin/instance/integrations`): `nwdes examine probe` refuses an argument that
starts with `/`. `states`, `viewers` and the usage text say so too. No
subcommand reads stdin.

On macOS, `start` syncs and builds through `test-in-lima.sh`, then runs
`postgres:16-alpine` and the release binary in the `local-dev` VM on ports
18480 to 18482, under `~/test.lock`. On Linux it uses this host. Paths may omit the
leading slash, and under `nwdes` they must omit it. `post` adds the form's
CSRF token itself. To add a state, add a line to `states_table` and a
`seed_<name>` function in the script, plus an `env_<name>` function when the
server needs settings of its own (a Slack double's `SLACK_API_BASE_URL`, say).

A Slack double runs with every probe instance on port 18483, and Foundry gets
`SLACK_API_BASE_URL` and `SLACK_AUTHORIZE_URL` pointing at it, so Add to Slack,
the channel picker and posting work offline. `slack-info` prints its addresses,
the planted app values and the calls Foundry made to it. `slack-event <secret>`
posts a signed Events API request (`url-verification`, or `app-uninstalled
<Slack workspace>`) to `/integrations/slack/events` as Slack would.
`slack-posting <answering|not-answering|slow-down>` sets how the double answers
`chat.postMessage` from then on: ok, HTTP 503 with no body (Slack not
answering), or HTTP 429 with `Retry-After: 600` (slow down). In the state
`slack-delivery-pending` it is not answering, so a delivery waits on the route's
history (project page, Integrations, History).

The same server is the mail double. Every probe Foundry runs with
`NOTIFICATION_PROVIDERS=email_api` and `EMAIL_API_URL` pointing at
`127.0.0.1:18483/mail/send`, so invites and admin emails reach it. `mail` prints
each message it received (to, subject, event, body), oldest first.

`start <state> --replicas 2` also boots replica 2: a second Foundry process on
the same database, data directory and settings, on port 18484 (metrics 18485),
after the state is seeded. `get`, `post` and `slack-event` take `--replica 2`
as their first argument to ask it, as in
`slack-event --replica 2 rotated url-verification`.

`time-passes <N>m|<N>h` makes time pass for what waits: it moves the expiry of
the Slack app held for its confirm and the time stamps of every waiting
delivery (its give-up time included) that far into the past, through SQL in the
probe's postgres container. Foundry has no setting that moves its clock, so
nothing else changes. `time-passes 11m` ages the held app past its 10 minutes
(state `slack-app-awaiting-confirm`); `time-passes 24h` takes a waiting delivery
past its 24-hour give-up (state `slack-delivery-pending`).

The state `slack-app-awaiting-confirm` adds Kai Tanaka, a member of Canzan Labs
whom Priya made a second instance admin through the instance workspaces page's
grant form, so a confirm by another instance admin can be tried.

`start <state> --before` boots the release binary built from the commit in
`.nwave/examine-baseline` instead, so a page can be compared before and after
a change. It is built in its own clone and target directory in the VM
(`~/examine-foundry-before`), never in the checkout. The orchestrator sets
`.nwave/examine-baseline` to the feature base at the start of each Request.
Only states the baseline already supports seed against it.

`nwdes` starts a declared executable through `/dev/fd/N`, which macOS refuses
to run ("Permission denied"). Run `nwdes examine probe` on Linux, such as in
the VM.

### Docker on macOS (Colima / OrbStack / Lima)

For anything other than tests, the acceptance harness (testcontainers-rs + the
`@docker-compose` group) drives a real Docker daemon. Docker Desktop works out of
the box. On Colima / OrbStack / Lima, export the daemon socket once so both the
`docker` CLI and testcontainers find it:

```sh
# Colima
export DOCKER_HOST="unix://$HOME/.colima/default/docker.sock"

# OrbStack
export DOCKER_HOST="unix://$HOME/.orbstack/run/docker.sock"
```

`docker context use <name>` sets the value for the `docker` CLI but **does not**
propagate to testcontainers — the `DOCKER_HOST` environment variable does.
(`cargo xtask ci` mirrors your current docker context into `DOCKER_HOST`
automatically.)

### Cleaning up leaked testcontainers

The acceptance harness keeps one Postgres container per `cargo test` invocation
alive via a static so per-scenario schemas can reuse it. Rust doesn't guarantee
statics run `Drop` at process exit, so each run can leak a few
`postgres:16-alpine` containers; they accumulate across runs.

Symptoms: tests start flaking, Postgres testcontainers OOM-kill, or `docker ps -a`
shows many anonymously-named `postgres:16-alpine` containers older than a few
minutes. Quick cleanup (safe if no other project uses `postgres:16-alpine` on the
same daemon):

```sh
docker ps -aq --filter "ancestor=postgres:16-alpine" | xargs -r docker rm -f
```

## The operator CLI (`foundry doctor`)

The `foundry` binary doubles as an operator CLI under `foundry doctor`:

| Subcommand | Purpose |
|------------|---------|
| `backup-verify <archive>` | Validate a `pg_dump -Fc` custom-format archive and report row counts. Exit 0 + `status: OK` only after rows were counted; it fails closed otherwise (exit codes below). |
| `list-workspaces` | List workspaces with the identity/selector used by `export-workspace`. |
| `export-workspace <id\|name> <path>` | Export one workspace's tenant tables to a verifiable, isolation-scoped archive (per-workspace logical backup). |
| `verify-export <path>` | Verify an exported archive's completeness and per-tenant isolation from the path alone. |

The per-workspace export/verify surface is documented in
[`docs/evolution/2026-06-16-per-workspace-backup.md`](./docs/evolution/2026-06-16-per-workspace-backup.md);
`backup-verify` covers whole-instance `pg_dump` archives:

```sh
# Boot a throwaway Postgres the verifier can restore into.
docker run --rm -d --name verify-db -p 5544:5432 \
    -e POSTGRES_PASSWORD=postgres postgres:16-alpine
export FOUNDRY_DOCTOR_PROBE_URL=postgres://postgres:postgres@127.0.0.1:5544/postgres

foundry doctor backup-verify /backups/foundry-2026-05-22.dump
# ... row-counts per table ...
# status: OK
```

Pipe the output into `grep -q 'status: OK'` from cron to fail loudly on corruption.
`pg_restore` is the only external tool it needs; row counts and the probe-schema
cleanup run in-binary. It never prints `status: OK` unless it counted rows:
exit 2 file missing, 3 `pg_restore` not invocable, 4 archive unreadable or
truncated, 5 `FOUNDRY_DOCTOR_PROBE_URL` unset, 6/7 restore into the probe could
not spawn / failed, **8** probe unreachable for row counts, **9** a count failed
on a table that exists, **10** the restored schema holds no known Foundry table
("not a Foundry backup?"). A known table genuinely absent from the dump is skipped.

### Manual onboarding drills (release-candidate cuts)

Two human-run drills measure the contributor experience the onboarding promise
relies on (≤10-min time-to-green-tests, one-line-edit visible within 30s). Scripts
live at
[`docs/feature/foundry-contributor-onboarding/distill/manual-drills.md`](./docs/feature/foundry-contributor-onboarding/distill/manual-drills.md).
Run them at release-candidate cuts and whenever you want a fresh onboarding-survey
baseline.

## Crate boundaries

The workspace is layered, and the layering is **enforced** by
`cargo xtask check-arch` (part of `cargo xtask ci`) plus `cargo deny`'s `bans`
section — a change that crosses a boundary goes red before it can merge:

- **`foundry-core`** has no I/O dependencies (no `sqlx`, no `axum`, no `tokio`).
- **`foundry-store`** owns persistence (Postgres via `sqlx`).
- **`foundry-services`** is the application/use-case layer over the store.
- **`foundry-api`** (data API tier) and **`foundry-app`** (web + CLI) are
  adapters. An adapter reaches `foundry-store` **only through `foundry-services`**,
  and the data-API tier renders no HTML.
- **`foundry-auth`** and **`foundry-realtime`** are cross-cutting runtime concerns.
- **`foundry-acceptance`** is the cucumber harness; it depends on `foundry-app`
  through its `test-support` feature.

If you're unsure whether a dependency edge is allowed, run `cargo xtask check-arch`
— it names any offending edge.

## How a slice is built (nWave)

Foundry follows the nWave methodology; feature wave artefacts live under
`docs/feature/<feature>/` (e.g. the MVP under `docs/feature/foundry-backend-mvp/`):

- `distill/features/` — Gherkin scenarios (the contract).
- `distill/driver.md` + `step-skeletons.md` — harness shape and step signatures.
- `design/` — architecture, data access, auth, observability.

A typical contribution:

1. Pick one scenario in a feature's `distill/features/`.
2. Remove its `@skip` if quarantined, run the acceptance test, watch it fail for
   the *right reason*.
3. Write the smallest production code (in one of the library crates or
   `foundry-app`) that turns the test green.
4. Refactor under green, lint clean, `cargo xtask ci`, commit.

Land **one slice at a time** — a PR that turns five scenarios green in one swing
is harder to review than five PRs that each turn one green.

## Continuous Integration

`.forgejo/workflows/ci.yml` runs on every push to `main`: the same gates you
run locally with `cargo xtask ci`. Nothing runs in CI that you can't run
locally, which is the whole point. `.github/workflows/ci.yml` runs the same
`cargo xtask ci` job on GitHub, but only when you start it by hand
(`gh workflow run ci.yml`).

To add a check to CI, see [The local gate](#the-local-gate--cargo-xtask-ci).

### Releases

See [`RELEASING.md`](./RELEASING.md). Cutting a release is
`git tag vX.Y.Z && git push origin vX.Y.Z`. The GitHub release workflow
(`.github/workflows/release.yml`) runs only on demand
(`gh workflow run release.yml --ref vX.Y.Z`); it handles multi-arch image builds,
cosign keyless signing, and SBOM generation for ghcr.io.

### Dependabot

`.github/dependabot.yml` opens daily Cargo PRs and weekly Actions / Docker PRs.
Minor + patch bumps are grouped into one PR per ecosystem per week; major bumps
land individually for review.

To enable auto-merge for patch-level dependabot PRs when CI is green:

1. Repo Settings → General → "Allow auto-merge".
2. Repo Settings → Branches → protect `main`, require the **`cargo xtask ci`**
   check as a required status check.
3. Add a workflow that runs `gh pr merge --auto --squash` on dependabot PRs
   labeled `patch` (a one-line script; not currently bundled).

Without those pieces, dependabot PRs wait for a human merge button — the correct
default for an early project.
