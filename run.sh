#!/usr/bin/env bash
#
# run.sh — launch Foundry locally and open the UI in a browser.
#
# Mode: native app + Dockerized Postgres (the DEVELOPER.md inner-loop shape).
#   1. Start a script-owned Postgres 16 container with a host port mapping
#      (the compose `postgres` service is docker-network-only, so a native
#      `cargo run` cannot reach it — this container is separate and host-
#      reachable, and won't collide with the acceptance-suite compose stacks).
#   2. Load env from .env (or .env.example on a fresh clone) for the required
#      boot secrets (SESSION_SECRET, MACHINE_TOKEN_PUBLIC_KEYS), then override
#      DATABASE_URL to talk to Postgres on localhost.
#   3. Build + run `foundry`, which runs migrations and serves the UI on :3000.
#   4. Wait for GET /healthz, print the first-run admin-claim URL if the
#      database is unclaimed, then open http://localhost:3000 in a browser.
#
# Overridable via env (a value the app itself would not accept — a port that is
# not 1-65535, a stop allowance that is not 0-3600 whole seconds — falls back to
# the default the app uses, and this script says on which line it did):
#   FOUNDRY_PORT           app port          (default 3000)
#   FOUNDRY_PG_HOST_PORT   Postgres host port(default 5432; change if taken)
#   FOUNDRY_RELEASE=1      build --release   (default: debug, faster first build)
#   FOUNDRY_KEEP_PG=1      leave Postgres running on exit (default: stop it)
#   FOUNDRY_NO_OPEN=1      skip opening a browser (./restart.sh sets this)
#
# Ctrl-C stops Foundry and Postgres. The database itself survives in the named
# volume, so the next launch keeps your data. Set FOUNDRY_KEEP_PG=1 to leave
# Postgres up and skip the boot wait next time.

set -euo pipefail
cd "$(dirname "$0")"

APP_PORT="${FOUNDRY_PORT:-3000}"
PG_CONTAINER="${FOUNDRY_PG_CONTAINER:-foundry-ui-pg}"
PG_VOLUME="${FOUNDRY_PG_VOLUME:-foundry-ui-pg-data}"
PROFILE_FLAG=""
[ "${FOUNDRY_RELEASE:-0}" = "1" ] && PROFILE_FLAG="--release"
# Watch mode (--watch or FOUNDRY_WATCH=1): rebuild + restart the app on every
# source/template save — the loop for Askama template & htmx work.
WATCH="${FOUNDRY_WATCH:-0}"
[ "${1:-}" = "--watch" ] && WATCH=1

log()  { printf '\033[1;34m▶ %s\033[0m\n' "$*"; }
ok()   { printf '\033[1;32m✔ %s\033[0m\n' "$*"; }
err()  { printf '\033[1;31m✗ %s\033[0m\n' "$*" >&2; }

# Stopping every Foundry app process, and deciding whether a port is free,
# belong to one owner that stop.sh sources too — so a stop and a launch cannot
# disagree about whether the old Foundry is gone. It gives us `port_free`,
# `foundry_resolve_port`, `foundry_reap` and `foundry_reap_facts`, and it uses
# the `log` and `err` defined just above.
REAP_LIB="scripts/lib/reap-foundry.sh"
[ -f "$REAP_LIB" ] || { err "$REAP_LIB is missing — run ./run.sh from a complete checkout"; exit 1; }
# shellcheck source=scripts/lib/reap-foundry.sh
. "$REAP_LIB"

# The app port decides three things at once: the port the reaper watches, the
# URL this script polls for /healthz, and the URL it opens. The app itself
# parses FOUNDRY_PORT as a u16 and falls back to 3000 when that fails, so a
# nonsense value here must mean 3000 everywhere, not a watch and a wait on a
# port nothing will ever bind.
foundry_resolve_port APP_PORT FOUNDRY_PORT 3000
URL="http://localhost:${APP_PORT}"

# --- preflight -------------------------------------------------------------
for bin in docker cargo curl; do
  command -v "$bin" >/dev/null 2>&1 || { err "'$bin' not found on PATH"; exit 1; }
done
docker info >/dev/null 2>&1 || { err "Docker daemon not reachable — start Docker/OrbStack/colima"; exit 1; }

# --- reap stale Foundry app processes --------------------------------------
# A previous run.sh, a bare `cargo run`, or a `cargo watch` may still own the
# app port (:3000) or the metrics port (:9090) and would make this launch's
# bind fail. Kill any lingering Foundry APP process so simply re-running this
# script is enough — no manual hunt-and-kill. Leaves the Postgres container
# ALONE (it is meant to be reused) and never touches this script's own PID.
#
# HOW it is done — the four process patterns, the per-pid liveness re-check,
# the SIGKILL escalation once Foundry's own stop allowance is spent, and the
# wait for BOTH ports — lives in scripts/lib/reap-foundry.sh, which stop.sh
# sources too. The success line appears only when every named pid is gone and
# both ports are free; any other outcome says which pid and which port are
# still there and starts no second Foundry on top of the first.
#
# The reaper runs AFTER the env is loaded (below), because METRICS_PORT may
# come from .env and the reaper must watch the port the app will really bind.
reap_foundry() {
  local metrics_port="${METRICS_PORT:-9090}"
  foundry_resolve_port metrics_port METRICS_PORT 9090
  if foundry_reap "$APP_PORT" "$metrics_port"; then
    if [ -n "$FOUNDRY_REAP_PIDS" ]; then
      ok "stale Foundry processes reaped (pid $FOUNDRY_REAP_PIDS gone; :${APP_PORT} and :${metrics_port} free)"
    fi
    return 0
  fi
  if [ -n "$FOUNDRY_REAP_SURVIVORS" ]; then
    err "could not stop the old Foundry — not starting a new one."
  else
    err "a port this launch needs is still held — not starting Foundry."
  fi
  foundry_reap_facts
  err "  why: a new Foundry refuses to start while either the app port"
  err "       :${APP_PORT} or the metrics port :${metrics_port} is held"
  err "       (\"metrics sidecar listener failed to bind\" / Address already in use)."
  err "  how: name the owner with"
  err "         lsof -nP -sTCP:LISTEN -iTCP:${APP_PORT} -iTCP:${metrics_port}"
  err "       then stop it (or the container that publishes that port) and re-run"
  err "       ./run.sh."
  if [ -n "$FOUNDRY_REAP_SURVIVORS" ]; then
    err "       A pid that survives SIGKILL is stuck in the kernel (uninterruptible"
    err "       I/O) and goes away only when its host reboots."
  fi
  exit 1
}

# --- environment -----------------------------------------------------------
# Load a dotenv file WITHOUT executing it: values here are unquoted and can
# contain spaces (the Ed25519 PEM keys embed "BEGIN PUBLIC KEY"), so `source`
# would try to run words as commands. Parse KEY=VALUE literally instead.
# load_dotenv lives in scripts/lib/dotenv.sh, shared with stop.sh.
# shellcheck source=scripts/lib/dotenv.sh
. scripts/lib/dotenv.sh
if   [ -f .env ];         then load_dotenv .env;         log "loaded .env"
elif [ -f .env.example ]; then load_dotenv .env.example; log "loaded .env.example (no .env found)"
fi
# Native-mode overrides: reach Postgres on the host, not the compose network.
# (DATABASE_URL is set after the Postgres host port is finalized, below.)
export FOUNDRY_PORT="$APP_PORT"
export FOUNDRY_PUBLIC_URL="$URL"
export SESSION_COOKIE_SECURE="${SESSION_COOKIE_SECURE:-false}"
if [ -z "${SESSION_SECRET:-}" ] || [ "${#SESSION_SECRET}" -lt 32 ]; then
  export SESSION_SECRET="dev-only-secret-change-me-at-least-32-bytes-long-please"
  log "using built-in dev SESSION_SECRET"
fi

# Now that METRICS_PORT and FOUNDRY_SHUTDOWN_GRACE_SECONDS are known (.env may
# set either), clear the way for this launch — or refuse it, loudly.
reap_foundry

# --- Postgres --------------------------------------------------------------
# A container's published port is fixed at creation. So: reuse ours if it's
# already running (reading its actual host port), otherwise drop any stopped
# remnant and create fresh on a free port. 5432 is often taken (another
# Postgres, an SSH tunnel), so auto-advance unless FOUNDRY_PG_HOST_PORT pins it.
if docker ps --format '{{.Names}}' | grep -qx "$PG_CONTAINER"; then
  PG_PORT="$(docker port "$PG_CONTAINER" 5432/tcp 2>/dev/null | head -1 | sed 's/.*://')"
  log "reusing running Postgres ($PG_CONTAINER) on :${PG_PORT}"
else
  docker rm -f "$PG_CONTAINER" >/dev/null 2>&1 || true   # clear stopped remnant
  if [ -n "${FOUNDRY_PG_HOST_PORT:-}" ]; then
    PG_PORT="$FOUNDRY_PG_HOST_PORT"
    port_free "$PG_PORT" || { err "port $PG_PORT (FOUNDRY_PG_HOST_PORT) is already in use"; exit 1; }
  else
    PG_PORT=5432
    while ! port_free "$PG_PORT"; do PG_PORT=$((PG_PORT + 1)); done
  fi
  log "creating Postgres on :${PG_PORT} ($PG_CONTAINER)"
  # --rm: stopping the container also removes it, so no stopped remnants
  # accumulate. Safe because the data is in the named volume, not the container.
  docker run -d --rm --name "$PG_CONTAINER" \
    -e POSTGRES_USER=foundry -e POSTGRES_PASSWORD=foundry -e POSTGRES_DB=foundry \
    -p "${PG_PORT}:5432" -v "${PG_VOLUME}:/var/lib/postgresql/data" \
    postgres:16-alpine >/dev/null
fi
# Now that the host port is known, point the app at it.
export DATABASE_URL="postgres://foundry:foundry@localhost:${PG_PORT}/foundry"

log "waiting for Postgres…"
for _ in $(seq 1 30); do
  docker exec "$PG_CONTAINER" pg_isready -U foundry -d foundry >/dev/null 2>&1 && break
  sleep 1
done
docker exec "$PG_CONTAINER" pg_isready -U foundry -d foundry >/dev/null 2>&1 \
  || { err "Postgres did not become ready"; exit 1; }
ok "Postgres ready on :${PG_PORT}"

# --- build + run -----------------------------------------------------------
APP_LOG="$(mktemp -t foundry-run.XXXXXX)"
if [ "$WATCH" = "1" ]; then
  command -v cargo-watch >/dev/null 2>&1 \
    || { err "cargo-watch not installed — run: cargo install cargo-watch"; exit 1; }
  log "watch mode: rebuild + restart on save (first build can take a few minutes)…"
  # -w src -w templates -w static: recompile on Rust, Askama template, and asset
  # changes. Askama templates are compiled in, so template edits need a rebuild.
  cargo watch -w crates -x "run $PROFILE_FLAG --bin foundry" >"$APP_LOG" 2>&1 &
  APP_PID=$!
else
  log "building foundry (first build can take a few minutes)…"
  cargo build $PROFILE_FLAG --bin foundry
  cargo run $PROFILE_FLAG --bin foundry >"$APP_LOG" 2>&1 &
  APP_PID=$!
fi

# Stop Postgres on exit so a run leaves nothing behind. The container is
# created with `--rm`, so stopping also removes it; the data lives in the
# named volume ($PG_VOLUME), which outlives both, so nothing is lost.
# Set FOUNDRY_KEEP_PG=1 to leave it up and skip the next run's boot wait.
cleanup() {
  kill "$APP_PID" 2>/dev/null || true
  wait "$APP_PID" 2>/dev/null || true
  if [ "${FOUNDRY_KEEP_PG:-0}" = "1" ]; then
    log "Foundry stopped. Postgres left running (FOUNDRY_KEEP_PG=1) — stop it with: docker stop $PG_CONTAINER"
  else
    docker stop "$PG_CONTAINER" >/dev/null 2>&1 || true
    log "Foundry stopped. Postgres ($PG_CONTAINER) stopped; data kept in volume $PG_VOLUME"
  fi
}
trap cleanup EXIT
trap 'exit 130' INT TERM

log "waiting for Foundry at ${URL}/healthz …"
for _ in $(seq 1 600); do
  kill -0 "$APP_PID" 2>/dev/null || { err "foundry exited during startup:"; tail -20 "$APP_LOG" >&2; exit 1; }
  curl -fsS "${URL}/healthz" >/dev/null 2>&1 && break
  sleep 1
done
curl -fsS "${URL}/healthz" >/dev/null 2>&1 || { err "foundry not healthy; see $APP_LOG"; exit 1; }
ok "Foundry is up at ${URL}"

# --- first-run login -------------------------------------------------------
# On a fresh database the app mints a single-use bootstrap token and logs a
# [BOOTSTRAP] line. To spare a downloader the manual claim dance, auto-claim a
# dev admin with known creds, then open the sign-in page with them shown.
#
# DEV-ONLY: this bakes well-known credentials. It is safe here because run.sh
# is a local dev launcher a real deployment never runs (production uses
# docker-compose + the genuine bootstrap flow). Opt out with
# FOUNDRY_NO_AUTOCLAIM=1 to set your own admin via the printed link instead.
DEV_EMAIL="${FOUNDRY_DEV_EMAIL:-dev@foundry.local}"
DEV_PASSWORD="${FOUNDRY_DEV_PASSWORD:-foundry-dev-password}"
OPEN_URL="$URL"

BOOTSTRAP="$(grep -m1 '\[BOOTSTRAP\]' "$APP_LOG" 2>/dev/null || true)"
if [ -n "$BOOTSTRAP" ] && [ "${FOUNDRY_NO_AUTOCLAIM:-0}" != "1" ]; then
  TOKEN="$(printf '%s' "$BOOTSTRAP" | sed -n 's/.*token=\([A-Za-z0-9_-]*\).*/\1/p')"
  if [ -n "$TOKEN" ]; then
    log "first run — auto-claiming dev admin (${DEV_EMAIL})…"
    code="$(curl -sS -o /dev/null -w '%{http_code}' -X POST "${URL}/bootstrap?token=${TOKEN}" \
      --data-urlencode "email=${DEV_EMAIL}" \
      --data-urlencode "password=${DEV_PASSWORD}" \
      --data-urlencode "display_name=Dev Admin" \
      --data-urlencode "workspace_name=Dev Workspace" 2>/dev/null || true)"
    if [ "$code" = "303" ]; then
      ok "dev admin created"
      OPEN_URL="${URL}/signin"
      printf '\033[1;33m┌─ DEV LOGIN ────────────────────────────\n│ email:    %s\n│ password: %s\n└────────────────────────────────────────\033[0m\n' \
        "$DEV_EMAIL" "$DEV_PASSWORD"
    else
      err "auto-claim failed (HTTP ${code:-none}) — use the link below to claim manually"
      printf '\033[1;33m%s\033[0m\n' "$BOOTSTRAP"
    fi
  fi
elif [ -n "$BOOTSTRAP" ]; then
  # auto-claim disabled but workspace unclaimed → show the manual claim link
  printf '\033[1;33m%s\033[0m\n' "$BOOTSTRAP"
fi

# FOUNDRY_NO_OPEN=1 suppresses the browser launch. `./restart.sh` sets it: a
# rebuild-and-relaunch should not steal window focus, and the tab the operator
# already has open is still pointing at the right URL. The link is still
# printed, so nothing is lost by not opening it.
if [ "${FOUNDRY_NO_OPEN:-0}" = "1" ]; then
  log "not opening a browser (FOUNDRY_NO_OPEN=1) — Foundry is at $OPEN_URL"
elif command -v open     >/dev/null 2>&1; then open "$OPEN_URL"
elif command -v xdg-open >/dev/null 2>&1; then xdg-open "$OPEN_URL"
else log "open your browser at $OPEN_URL"
fi

log "logs → $APP_LOG   ·   Ctrl-C to stop"
wait "$APP_PID"
