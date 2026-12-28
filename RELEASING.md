# Releasing Foundry

Foundry follows [Semantic Versioning](https://semver.org). Pre-1.0
releases (the current state of the project) permit minor-version
breaking changes; we still flag them in `CHANGELOG.md` with the
`BREAKING:` prefix.

## Cadence

- **Patch (`v0.x.y` -> `v0.x.{y+1}`)**: bug fixes only. Cut whenever a
  user-facing bug ships.
- **Minor (`v0.{x}.y` -> `v0.{x+1}.0`)**: new slice / feature ships.
  Roughly every 2-4 weeks during active MVP development.
- **Major (`v1.0.0` and beyond)**: API/UI stabilization milestone;
  triggers the SemVer "no breaking changes within a major" contract.

## Cutting a release

```sh
# 0. (First release only — and any time the GitHub org changes.)
#    Confirm the release workflow will push to the intended GHCR path.
#    Default is `ghcr.io/${{ github.repository_owner }}/foundry`; this
#    resolves to whatever org owns the repo. If you want a different
#    image namespace, override `IMAGE_NAME:` at the top of
#    `.github/workflows/release.yml` BEFORE the first tag push — once
#    consumers pull from one path, moving it is disruptive.
#
#    Quick check:
#      gh repo view --json owner,name --jq '"ghcr.io/" + .owner.login + "/" + .name'

# 1. Make sure main is green.
git checkout main && git pull --ff-only
FOUNDRY_XTASK_INCLUDE_DOCKER=1 cargo xtask ci   # full local pipeline. Docker forced on:
                                                # without it, ci skips the acceptance and
                                                # browser lanes and still exits 0.

# 2. Update CHANGELOG.md — move everything under "## Unreleased" into
#    a new "## [vX.Y.Z] - YYYY-MM-DD" heading. See `keep-a-changelog`
#    format.
$EDITOR CHANGELOG.md

# 3. Bump every crate under crates/ to X.Y.Z (they are versioned
#    together; there is no workspace.package version yet, and xtask keeps
#    its own 0.1.0). Refresh the lock for the workspace crates only.
$EDITOR crates/*/Cargo.toml
cargo update --workspace
# The API description (crates/foundry-api/openapi.json, served verbatim at
# /api/v1/openapi.json) carries the release in `info.version`. Rewrite that one
# value from crates/foundry-api/Cargo.toml, then re-run the pre-commit gate on the
# bumped tree: step 1 ran BEFORE the bump, and neither publish workflow runs tests.
# smoke needs Docker (the workspace tests start Postgres containers).
cargo xtask openapi
cargo xtask smoke

# 4. Commit, tag, push.
git add CHANGELOG.md Cargo.lock crates/*/Cargo.toml crates/foundry-api/openapi.json
git commit -m "chore(release): vX.Y.Z"
git tag -s vX.Y.Z -m "vX.Y.Z"   # signed tags strongly recommended
git push origin main
git push origin vX.Y.Z

# 5. To publish to ghcr.io, start .github/workflows/release.yml by
#    hand on the tag: gh workflow run release.yml --ref vX.Y.Z
#    It runs only on demand. It builds linux/amd64 + linux/arm64, signs with cosign
#    keyless, generates an SPDX SBOM, and publishes to:
#
#      ghcr.io/<owner>/foundry:vX.Y.Z
#      ghcr.io/<owner>/foundry:vX.Y
#      ghcr.io/<owner>/foundry:latest
#
#    Track progress in the Actions tab.
#
#    A Forgejo mirror build (.forgejo/workflows/build-and-publish.yml)
#    publishes the same tree to a second registry. Both builds run `cargo xtask openapi --check` in the
#    Dockerfile and refuse a tree whose description names another release.
```

## Verifying a deployment

Every full page, including the signed-out `/sign-in` page, names the build
it is running in its footer:

```html
<footer class="site-footer" data-commit="817c16d">Foundry v0.8.0 · 2026-10-04</footer>
```

- `vX.Y.Z` is the release, from `foundry-app`'s `CARGO_PKG_VERSION`.
- `YYYY-MM-DD` is the **commit date** of the build (not the build time).
- `data-commit` is the short SHA of that commit. It is not painted; view the
  page source or inspect the footer element.

After a push or a tag, ask git what the instance should be showing:

```sh
git log -1 --format='%h %cd' --date=short <ref>   # e.g. v0.8.0 or origin/main
```

The rollout has landed when **both** the footer date and `data-commit` match
that line, not just the version. Builds of `:main` between tags all share a
version, so on the dev instance the SHA is the signal. A `data-commit` and
date of `unknown` mean an image built without the stamp build-args; neither
publish workflow can produce one (each refuses to publish on an empty
stamp), so `unknown` from a published image is a bug, not a pending
rollout. Production may be held for approval: a prod footer still showing
the previous commit can mean "awaiting approval" rather than a failed
rollout, so check the deployment's approval status before calling it
failed. Until the new pod is ready, the previous one is still serving.

## Verifying a published image

```sh
# Verify cosign signature (keyless / sigstore):
cosign verify ghcr.io/<owner>/foundry:vX.Y.Z \
  --certificate-identity-regexp "https://github.com/<owner>/foundry" \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com

# Pull and inspect the SBOM:
cosign download attestation \
  --predicate-type https://spdx.dev/Document \
  ghcr.io/<owner>/foundry:vX.Y.Z | jq -r .payload | base64 -d | jq .
```

## CHANGELOG.md format

We follow [keep-a-changelog](https://keepachangelog.com/en/1.1.0/).

```markdown
# Changelog

## [Unreleased]

### Added
- ...

### Changed
- ...

### Fixed
- ...

## [v0.3.0] - 2026-06-10

### Added
- Slice 3 (issue assignment, US-13/14/15). See migration notes below.

### BREAKING
- `FOUNDRY_PORT` env var renamed from `PORT`. Compose users update
  their `.env`; K8s users update `foundry-configmap.yaml`.

## [v0.2.0] - 2026-05-23

Initial public release. Slices 1 + 2.
```

## Operator CLI: `foundry doctor backup-verify`

The release binary ships a `doctor` subcommand for running operational
checks against a Foundry deployment. The first available is
`backup-verify`, which validates a `pg_dump -Fc` custom-format backup
file and reports per-table row counts.

### Why you can't run it directly inside the production container

The runtime image (`gcr.io/distroless/cc-debian12`) is intentionally
minimal — no shell and no `pg_restore`. Running
`foundry doctor backup-verify` inside the container will exit with a
clear error pointing at the missing tooling.

Operators have three supported patterns.

### Pattern 1 — From the host (or any machine with the Postgres client tools)

Easiest if Foundry isn't yet K8s-resident. `pg_restore` is the only
external tool the verifier needs (row counts and the probe-schema cleanup
run inside the binary; no `psql`). Install a client matching the major
version Foundry runs on — currently 16:

```sh
# macOS
brew install postgresql@16

# Debian/Ubuntu
sudo apt-get install postgresql-client-16
```

Capture a backup from the running stack and validate:

```sh
docker compose exec -T postgres pg_dump -U foundry -Fc -d foundry > foundry.dump
foundry doctor backup-verify foundry.dump
```

Exit code 0 + `status: OK` line on stdout = the backup is sound and
the row counts are what you expect. Pipe `stdout` through
`grep -q 'status: OK'` from cron to fail loudly on corruption.

The verifier fails closed: `status: OK` prints only after rows were
actually counted. Every other outcome exits non-zero:

| Exit | Meaning |
|------|---------|
| 0 | Healthy backup; row counts printed, then `status: OK` |
| 2 | The backup file does not exist |
| 3 | `pg_restore` could not be invoked (not installed / `FOUNDRY_PG_RESTORE` wrong) |
| 4 | The archive is unreadable or truncated |
| 5 | `FOUNDRY_DOCTOR_PROBE_URL` is not set |
| 6 | `pg_restore` into the probe database could not be spawned |
| 7 | `pg_restore` into the probe database failed |
| 8 | The probe database is unreachable for row counts (named on stderr) |
| 9 | Counting rows failed on a table that exists (the table is named on stderr) |
| 10 | The restored schema holds none of the known Foundry tables — not a Foundry backup? |

A known Foundry table that is genuinely absent from the dump (an older
release, an optional feature) is skipped, not an error.

### Pattern 2 — Via a transient container that bundles the client tools

For environments where installing client tools on the host isn't
desirable, run an ephemeral container that has both the foundry
binary AND `pg_restore`:

```sh
# Mount your backup file read-only into a postgres:16-alpine container
# (which ships pg_restore matching the production major version),
# then exec the foundry binary against it.

docker run --rm \
  -v $PWD/foundry.dump:/backup/foundry.dump:ro \
  -v /usr/local/bin/foundry:/usr/local/bin/foundry:ro \
  postgres:16-alpine \
  /usr/local/bin/foundry doctor backup-verify /backup/foundry.dump
```

(Replace `/usr/local/bin/foundry` with the path to a copy of the
binary on your host — `docker cp foundry-foundry-1:/app/foundry .`
extracts it from the deployed container.)

### Pattern 3 — As a Kubernetes Job alongside the StatefulSet

For K8s deploys, ship a small Job manifest that pairs the foundry
image with `postgres:16-alpine` in a single Pod and exec'es the CLI:

```yaml
# Not bundled in deploy/k8s/ — operator-specific recipe.
apiVersion: batch/v1
kind: Job
metadata:
  name: foundry-backup-verify
spec:
  template:
    spec:
      restartPolicy: Never
      initContainers:
        - name: dump
          image: postgres:16-alpine
          command: ["sh", "-c", "pg_dump -Fc -h $PG_HOST -U $PG_USER -d $PG_DB > /shared/foundry.dump"]
          envFrom: [{ secretRef: { name: foundry-secret } }]
          volumeMounts: [{ name: shared, mountPath: /shared }]
      containers:
        - name: verify
          image: ghcr.io/foundry-project/foundry:vX.Y.Z
          command: ["/app/foundry", "doctor", "backup-verify", "/shared/foundry.dump"]
          volumeMounts: [{ name: shared, mountPath: /shared }]
      volumes:
        - name: shared
          emptyDir: {}
```

A future release may ship a separate `foundry-doctor:vX.Y.Z` image
variant with the client tools baked in. Until then, one of the three
patterns above is the supported path.

## Recovering an accidentally-deleted comment

When a workspace admin deletes a comment that they later realize
should not have been deleted (a moderation reversal), the comment
can be restored as long as it has been less than 90 days since
deletion. After 90 days the background tombstone GC task
(see ADR-015 in `docs/feature/comment-tombstone-gc/design/adrs/`)
hard-deletes the row and recovery is no longer possible without
restoring from backup (see "Operator CLI: `foundry doctor
backup-verify`" above for the backup-restore path).

Two recovery paths are supported. **Prefer the CLI path.**

### Path 1 — `foundry doctor restore-comment` (recommended)

Run on any host with the `foundry` binary and `DATABASE_URL` set:

```sh
export DATABASE_URL=postgres://foundry:...@your-pg-host:5432/foundry
foundry doctor restore-comment <comment_uuid>
```

Exit codes:

- `0` — restored; stdout shows `status: restored`.
- `2` — `<comment_uuid>` is not a valid UUID; stderr says `invalid UUID`.
- `3` — `DATABASE_URL` is unreachable or `DATABASE_URL` is unset;
  stderr describes the connection failure.
- `4` — not restorable; stderr describes whether the comment was not
  found at all, or exists but is not currently tombstoned. Both
  outcomes map to the same exit code because operationally they
  are identical ("the UPDATE matched zero rows"); the stderr
  message lets the operator log distinguish them.

The restore is idempotent — re-running on an already-restored
comment exits 4 (`not restorable`), not an error.

### Path 2 — psql (fallback)

If the foundry binary is unavailable on the recovery host (e.g.
the operator is SSH'd into a database bastion that does not carry
the foundry image), the same UPDATE can be run manually:

```sql
UPDATE comments
   SET deleted_at = NULL, deleted_by = NULL
 WHERE id = '<comment_uuid>'
   AND deleted_at IS NOT NULL
RETURNING id, body_markdown;
```

Before running:

- Confirm the UUID matches the comment that was actually deleted —
  joining to `issues` for context helps:
  ```sql
  SELECT c.id, c.body_markdown, c.deleted_at, c.deleted_by,
         p.key_prefix || '-' || i.number AS issue_key
    FROM comments c
    JOIN issues   i ON i.id = c.issue_id
    JOIN projects p ON p.id = i.project_id
   WHERE c.id = '<comment_uuid>';
  ```
- Verify `deleted_at` is within the 90-day window. If the row no
  longer exists, the tombstone GC already hard-deleted it; the
  only recovery path is restoring from a backup (the slice-3
  backup runbook above).
- Inform the affected users that the comment is back. The restore
  does not emit an SSE event — viewers will see the comment on
  their next page refresh, not as a realtime update.

Both paths use identical SQL semantics (the CLI calls the same
UPDATE under the hood). Both are safe to run while the foundry
app is serving live traffic — the UPDATE takes a row-level lock
held only for the duration of the single-row UPDATE.

### Quarterly drill recommendation

Operators are encouraged to run the restore-comment path against
a known-tombstoned comment in a non-production environment at
least once per quarter, to confirm the runbook still works against
the deployed version of Foundry and that `DATABASE_URL` is reachable
from the operator host. Set up a sandbox workspace, post a comment,
delete it via the admin UI, then run `foundry doctor restore-comment
<uuid>` and confirm exit 0. The drill takes 2 minutes; it catches
config drift (wrong DATABASE_URL host, expired DB credentials,
missing CLI binary on the bastion) before a real moderation
reversal needs it.

## Integrations: instance key, secrets key and Slack

Slack and Matrix credentials are sealed under a **secrets key** that Foundry keeps in the
database, wrapped under the **instance key**. The instance key comes from the operator
(`FOUNDRY_INSTANCE_KEY`) or, when none is set, from a file Foundry makes once in
`FOUNDRY_DATA_DIR`. An instance admin creates the secrets key and enters the Slack app at
`/admin/instance/integrations`.

On Kubernetes, secrets go in the Secret and everything else in the ConfigMap (see
`deploy/k8s/foundry-secret.example.yaml` and `foundry-configmap.yaml`); with compose or the
single binary they are plain environment settings (`.env.example`).

| Setting | Where | Value |
|---|---|---|
| `FOUNDRY_INSTANCE_KEY` | Secret | 32 random bytes, base64url, padded or not; distinct per instance; generated once (R-1). Unset: Foundry uses its key file |
| `FOUNDRY_INSTANCE_KEY_PREVIOUS` | Secret | Retired instance keys, comma-separated. Empty, except while the instance key changes (R-5) |
| `FOUNDRY_SECRETS_KEY`, `FOUNDRY_SECRETS_KEY_PREVIOUS` | Secret | Legacy names of the two above, still read. The same value under both names counts as the legacy name |
| `FOUNDRY_DATA_DIR` | none | Default `/var/lib/foundry`. Holds `instance.key` only when no operator key is set. Not mounted on Kubernetes |
| `SLACK_CLIENT_ID`, `SLACK_CLIENT_SECRET`, `SLACK_SIGNING_SECRET` | Secret | Optional: the Slack app entered in the UI is used otherwise. All three or none; all three win over the saved app |
| `SLACK_API_BASE_URL`, `SLACK_AUTHORIZE_URL` | none | Never set in a deploy (test seams; the defaults are Slack's) |
| `FOUNDRY_DISCORD_API_BASE_URL` | ConfigMap | Never set in a deploy (a test seam; the default is `https://discord.com/api/v10`). Set only to point Foundry at a stand-in Discord; a private address also needs `FOUNDRY_OUTBOUND_ALLOW` |
| `FOUNDRY_INTEGRATIONS_POLL_MS`, `_GIVE_UP_SECONDS`, `_LEASE_SECONDS` | none | Unset (defaults 1000, 86400, 45) |
| `FOUNDRY_INTEGRATIONS_RELOAD_MS` | none | Unset (default 5000); a test knob, like `_POLL_MS`. Admitted from 1 to 20000 only: a slower poll now stops Foundry at start, because a server polling that slowly looks gone to the other servers of the same Foundry. Lower it before upgrading |

An instance key that is not 32 bytes, `FOUNDRY_INSTANCE_KEY` and `FOUNDRY_SECRETS_KEY` set to
different values, two of the three Slack settings, a lease under 35 seconds, or a reload over
20000 ms stops Foundry at start: `health.startup.refused` names the setting (never a secret's
value; the reload refusal names the number it read), the new pod crash-loops and
the old one keeps serving. An empty value counts as unset, under either name. A missing key, or
one that cannot open the stored secrets key, does **not** stop Foundry (see R-8).

**Backups.** Back up the instance key apart from the database dump: the Secret value, or the key
file (`docker compose cp foundry:/var/lib/foundry/instance.key .`). A dump alone opens nothing.
Keep the instance key of every period whose dumps you keep: a dump restored under a later
instance key shows "cannot open its secrets key" (I-26) until that key is set as
`FOUNDRY_INSTANCE_KEY_PREVIOUS`.

**Compose.** The key file lives in the named volume `foundry-data`, beside `foundry-pg-data`.
`docker compose down -v` deletes **both** the key and the database: back up both first.
`docker compose up --scale foundry=N` (N > 1) needs `FOUNDRY_HOST_PORT=0`, since the default
maps a fixed host port; the replicas share `foundry-data`, so they share one key file. A host
bind mount at `/var/lib/foundry` must be owned by uid 65532, or Foundry shows I-27. A
`docker run` without `-v` gets an anonymous volume: the key survives a container restart, not a
re-creation.

**R-1 Create the instance key** (once per instance; on Kubernetes, required, since no volume is
mounted at `FOUNDRY_DATA_DIR`):

```sh
openssl rand -base64 32 | tr '+/' '-_' | tr -d '=\n'
```

Keep an **offline copy** (a password manager that does not run where Foundry runs), apart from
database backups: that copy is the backup. Set it as `FOUNDRY_INSTANCE_KEY`, apply and roll, then
check `probe_failures_total{probe_name="secrets"} == 0` and no `health.startup.refused` line in
the logs. An instance admin then opens `/admin/instance/integrations` and presses Generate to
create the secrets key. With compose or the single binary and no operator key, Foundry makes
`instance.key` itself; back that file up instead. Losing every copy of the instance key means
workspace admins reconnect Slack; no board data is lost.

**R-2 Create the instance's Slack app** (once per instance): an instance admin opens
`/admin/instance/integrations`, which renders the app manifest for this instance; paste it at
api.slack.com (Create New App, From a manifest). Enter its Client ID, Client Secret and Signing
Secret on the same page and save; every replica picks it up without a restart. Then retry Event
Subscriptions in the Slack app: "Verified" proves the inbound path. Each instance gets its own
app. A Slack app set in the environment (the `SLACK_*` trio) stays in effect until all three are
removed and Foundry restarts. Matrix needs nothing more under Instance admin: once the secrets key
exists, Matrix is ready and a workspace admin connects that workspace's own Matrix bot on the
workspace integrations page.

**R-5 Change the instance key** (the order matters):

1. Set `FOUNDRY_INSTANCE_KEY=<new>` and `FOUNDRY_INSTANCE_KEY_PREVIOUS=<old>` (or the legacy
   names, if the instance still uses them); apply; roll every replica. Check
   `foundry_integration_secrets_degraded == 0` on each.
2. Run the rotation once, with the pod's environment:

   ```sh
   kubectl -n foundry exec deploy/foundry-app -- /app/foundry doctor rotate-secrets
   # rotate-secrets: 1 credential(s) sealed again under key 3f9c…
   # rotate-secrets: the secrets key is now wrapped under instance key 8a1d…
   ```

   It reads `FOUNDRY_INSTANCE_KEY` (or the legacy `FOUNDRY_SECRETS_KEY`) and both previous-key
   lists. The first line counts the credentials sealed again, under the secrets key when one is
   stored (its id is shown), else directly under the new instance key. The second line appears
   when the stored secrets key was wrapped again under the new instance key. It runs in one
   transaction under an exclusive lock; any refusal rolls back. Exit 2: the key settings are
   missing or malformed; 3: the database could not be reached or the transaction failed; 4: the
   secrets key or a credential opens under no key held (nothing was changed; set the key it was
   sealed with as a previous key).
3. Clear `FOUNDRY_INSTANCE_KEY_PREVIOUS`; apply; roll.

Nobody reconnects. A broken order degrades (R-8); it never marks a connection lost or emails
an admin.

**Upgrading from `FOUNDRY_SECRETS_KEY`.** Zero-touch: the instance keeps sealing credentials
directly with that key, and deliveries continue. **Keep the legacy name as it is:** the previous
release reads only `FOUNDRY_SECRETS_KEY`, so renaming early removes the rollback target's key.
Press Move (on `/admin/instance/integrations`) only after every replica runs the new release (the
orchestrator's rollout status; replicas of the previous release write no replica state). Rename
to `FOUNDRY_INSTANCE_KEY` (same value) only after Move has soaked and the rollback window has
closed. On a fresh instance, or one using the key file, press Generate after the roll completes;
same advice.

**Rolling back after Move or Generate.** Before any Generate, Move or Slack-app save, rolling
back to the previous release is lossless: it ignores the new tables. After Generate or Move, the
previous release knows only the environment key, so credentials sealed under the secrets key do
not open: `foundry_integration_secrets_degraded` reads 1 and deliveries wait as
`Transient(secret_unavailable)` (not marked lost, no email). With the key file, the previous
release has no key at all. A Slack app saved in the UI is ignored unless the environment trio
is set, and inbound Slack events answer 401 during the rollback. Recovery is rolling forward:
credentials, connections and issues are intact and every sealed row opens again. Deliveries
still pending resume; any that reached the 24 h give-up meanwhile are already failed and are
**not** resumed (R-6 skips stale events instead). Do not run the previous release's
`doctor rotate-secrets` (it exits 4 and changes nothing). So Move and Generate are the point
after which a rollback costs integration deliveries, not board data: press them after the
release has soaked.

**R-6 Roll forward after a long rollback** (optional). Events written while the previous
release ran are delivered late after the upgrade. To skip them instead, before rolling forward:

```sql
UPDATE outbox SET dispatched_at = now()
 WHERE dispatched_at IS NULL AND event_id IS NOT NULL
   AND created_at < now() - interval '<age>';
```

**R-7 A failed `0029`** (its index is built concurrently, outside a transaction):
`DROP INDEX CONCURRENTLY idx_outbox_undispatched;`, then restart the pod so the migration runs
again. Foundry logs a warning at boot while an invalid index exists.

**R-8 Degraded secrets.** `foundry_integration_secrets_degraded == 1` and a
`health.degraded probe=secrets` warning naming the missing key ids (never a key) mean the
board is up but a stored credential, or the secrets key itself, cannot be opened: its
connection reads "Slack is unavailable: this Foundry cannot read its saved connection. An
instance operator needs to check the secrets key." and its messages wait (given up after a
day). Both alert inputs are set at boot and on every applied reload. Restore the instance key,
or set the old one as `FOUNDRY_INSTANCE_KEY_PREVIOUS`, and roll; the connection recovers without
anyone reconnecting. If the key is truly lost, an admin reconnects Slack.

Recommended alert rules (operator configuration; Foundry ships none):

```yaml
- alert: FoundrySecretsDegraded        # warning
  expr: max(foundry_integration_secrets_degraded) == 1
  for: 15m
- alert: FoundrySecretsProbeFailed     # info
  expr: increase(probe_failures_total{probe_name="secrets"}[15m]) > 0
```

The 15 minutes tolerate the Generate or Move roll window, where a previous-release replica cannot
open the secrets key. Degraded past the roll means a replica holds a different instance key
(I-26), or a previous-release replica is still running. The probe alert fires when a boot or
reload probe failed; after Generate or Move it is expected only from previous-release replicas
that restart before the roll replaces them.

Reload lag and replica heartbeat have no metric. A read-only store query shows them:

```sql
SELECT r.replica, r.applied_version, v.version, r.key_mode, r.opens_secrets_key, r.beat_at
  FROM integration_replica_states r CROSS JOIN integration_config_version v;
```

A replica whose `applied_version` stays below `version` for more than 60 s, or whose `beat_at`
is older than 30 s, is stale. A replica of the previous release writes no row; rows older than
1 h are pruned.

What the instance integrations page shows, and what the operator does:

- **I-27** "Foundry has no instance key and cannot make one (`{path}` cannot be written)."
  Check the volume at `FOUNDRY_DATA_DIR` and that uid 65532 owns it, or set
  `FOUNDRY_INSTANCE_KEY` (R-1); restart.
- **I-31** "This Foundry cannot read its instance key file (`{path}`)." Restore `instance.key`
  from backup, or set `FOUNDRY_INSTANCE_KEY`; restart.
- **I-30** "The secrets key, first sealed with `{path}`, is now sealed with the operator's key."
  The operator key took over the file: nothing to do. Keep a backup of the file until you are
  sure, then it may be removed.

## Backing out a release

For pre-1.0, the simplest correct path:

```sh
# 1. Delete the bad tag (locally and on origin).
git tag -d vX.Y.Z
git push --delete origin vX.Y.Z

# 2. Delete the bad image tag from GHCR (use the web UI or the
#    `gh api` route). Cosign signatures bound to the digest become
#    orphaned but harmless.

# 3. Fix the bug, cut vX.Y.{Z+1} or vX.{Y+1}.0 as appropriate.
```

Once Foundry hits v1.0, retracting a published version is no longer
acceptable; cut a forward fix instead and document the prior version
as "do not use" in the CHANGELOG.

## Migration notes per release (NFR-MIG-03)

Every release that ships a non-trivially-safe schema migration MUST
call it out in the CHANGELOG under a `### Migration notes` heading:

- expected runtime on a 100k-issue / 10k-user database;
- whether the migration is forward-compatible with the previous
  release (safe for rolling deploys) or requires a maintenance window;
- if non-transactional (`CREATE INDEX CONCURRENTLY` etc.), the
  recovery procedure if the migration fails partway.

See `docs/feature/foundry-backend-mvp/design/system/migrations.md`
for the expand-contract patterns.
