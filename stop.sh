#!/usr/bin/env bash
#
# stop.sh — stop everything `./run.sh` or `./restart.sh` started.
#
# The exact inverse of run.sh's own teardown, reachable from a DIFFERENT
# terminal. run.sh already stops the app and its Postgres on exit (its own
# `cleanup` EXIT trap) — but only for whoever is holding its Ctrl-C. This script
# is for the other cases: a `FOUNDRY_KEEP_PG=1` run that left Postgres up,
# a detached `./restart.sh`, a run.sh whose terminal is gone, or a bare
# `cargo run` that still owns :3000.
#
# Stops, in order:
#   1. the run.sh supervisor, if one is alive — TERM makes its OWN trap tear
#      down the app and Postgres, which is strictly better than us racing it.
#   2. any remaining Foundry app process (the bare-`cargo run` case), through
#      scripts/lib/reap-foundry.sh — the same code run.sh runs before a launch.
#   3. the script-owned Postgres container (`foundry-ui-pg`).
#   4. leaked acceptance-suite containers (see LEAKED, below).
#
# EXIT STATUS IS THE ANSWER: 0 means every Foundry app process is gone and both
# the app port and the metrics port are free. If a pid survived SIGTERM and
# SIGKILL, or a port stays held, this says which pid and which port and exits
# non-zero — a stop that cannot prove it stopped must not report success, since
# the next ./run.sh will refuse to launch over exactly that. Postgres and the
# leaked containers are still stopped first, so the refusal costs no cleanup.
#
# DOES NOT touch the compose stacks — `docker-compose.yml` (postgres + foundry)
# and `docker-compose.observability.yml` (prometheus/loki/promtail/grafana) are
# long-lived operator stacks, not dev-loop state. Stop those deliberately with
# `docker compose down`.
#
# THE DATABASE SURVIVES. `foundry-ui-pg` is created with `--rm`, so stopping it
# also removes the container — but the data lives in the named volume
# `foundry-ui-pg-data`, which outlives both. The next `./run.sh` picks up
# exactly where you left off. To discard the data you must remove the volume
# yourself: `docker volume rm foundry-ui-pg-data`.
#
# Overridable via env (same names run.sh uses, so both read one config):
#   FOUNDRY_PORT           app port          (default 3000)
#   METRICS_PORT           metrics port      (default 9090)
# Each is read from the environment first, then .env (or .env.example), with
# the same shared reader run.sh uses.
#   FOUNDRY_PG_CONTAINER   pg container name (default foundry-ui-pg)
#   FOUNDRY_SHUTDOWN_GRACE_SECONDS  seconds a TERM'd Foundry may take before
#                          SIGKILL (default 10, as the app's own default)
#
# Flags:
#   --testcontainers   ALSO remove testcontainers-managed containers. Opt-in
#                      and never the default; see LEAKED below for why.
#   -h, --help         this message.

set -euo pipefail
cd "$(dirname "$0")"

# Read .env exactly as run.sh does (shared reader; the real environment still
# wins), so this stop watches the same app/metrics ports and allowance the
# launch it is stopping used.
# shellcheck source=scripts/lib/dotenv.sh
. scripts/lib/dotenv.sh
if   [ -f .env ];         then load_dotenv .env
elif [ -f .env.example ]; then load_dotenv .env.example
fi
APP_PORT="${FOUNDRY_PORT:-3000}"
METRICS_PORT_WATCHED="${METRICS_PORT:-9090}"
PG_CONTAINER="${FOUNDRY_PG_CONTAINER:-foundry-ui-pg}"
PG_VOLUME="${FOUNDRY_PG_VOLUME:-foundry-ui-pg-data}"
WITH_TESTCONTAINERS=0
REAP_FAILED=0

# The four printers are the same four lines run.sh has — trivial, stable, and
# the thing reap-foundry.sh needs from whoever sources it. The Postgres
# lifecycle, the dotenv parsing and the bootstrap claim are NOT duplicated
# anywhere: restart.sh delegates all of that to run.sh.
log()  { printf '\033[1;34m▶ %s\033[0m\n' "$*"; }
ok()   { printf '\033[1;32m✔ %s\033[0m\n' "$*"; }
warn() { printf '\033[1;33m! %s\033[0m\n' "$*"; }
err()  { printf '\033[1;31m✗ %s\033[0m\n' "$*" >&2; }

# What "every Foundry app process is gone and the ports are free" means lives
# in one file that run.sh sources too, so a stop and the next launch cannot
# disagree. It also gives us `port_free`.
REAP_LIB="scripts/lib/reap-foundry.sh"
[ -f "$REAP_LIB" ] || { err "$REAP_LIB is missing — run ./stop.sh from a complete checkout"; exit 1; }
# shellcheck source=scripts/lib/reap-foundry.sh
. "$REAP_LIB"

while [ $# -gt 0 ]; do
  case "$1" in
    --testcontainers) WITH_TESTCONTAINERS=1; shift ;;
    -h|--help) sed -n '2,49p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) err "unknown flag: $1 (try --help)"; exit 2 ;;
  esac
done

# A port this script cannot watch is a port it cannot tell the truth about, so
# a value the app would not accept falls back to the default the app uses.
foundry_resolve_port APP_PORT FOUNDRY_PORT 3000
foundry_resolve_port METRICS_PORT_WATCHED METRICS_PORT 9090

command -v docker >/dev/null 2>&1 || { err "'docker' not found on PATH"; exit 1; }
DOCKER_UP=1
docker info >/dev/null 2>&1 || DOCKER_UP=0
[ "$DOCKER_UP" = 1 ] || warn "Docker daemon not reachable — stopping processes only"

# --- 1. the supervisor ------------------------------------------------------
# Kill run.sh FIRST and let its EXIT trap do the teardown. Killing the app out
# from under a live run.sh would just leave the supervisor sitting in its
# `wait`, and on a watch-mode run cargo-watch would cheerfully restart the very
# process we just killed.
#
# `-f run.sh` would also match THIS script's own argv on some platforms, and
# matching `restart.sh` would kill a rebuild in progress, so the pattern is
# anchored to how the shell actually invokes the launcher.
stop_supervisor() {
  local pids
  pids="$(pgrep -f '(^|/)(bash|sh|zsh) .*(^|/)run\.sh' 2>/dev/null || true)"
  pids="$(printf '%s\n' "$pids" | grep -vx "$$" | grep -v '^$' || true)"
  if [ -z "$pids" ]; then
    log "no run.sh supervisor alive"
    return
  fi
  log "stopping run.sh supervisor(s): $(echo "$pids" | tr '\n' ' ')"
  # shellcheck disable=SC2086
  kill $pids 2>/dev/null || true
  # Give its trap a moment to stop the app and the container it owns.
  for _ in $(seq 1 25); do
    pgrep -f '(^|/)(bash|sh|zsh) .*(^|/)run\.sh' >/dev/null 2>&1 || break
    sleep 0.2
  done
  ok "supervisor stopped"
}

# --- 2. remaining app processes ---------------------------------------------
# run.sh's reaper, verbatim: scripts/lib/reap-foundry.sh owns the four process
# patterns, the per-pid liveness re-check, the SIGKILL escalation once
# Foundry's own stop allowance is spent, and the wait for BOTH the app and the
# metrics port. A bare `cargo run --bin foundry` has no supervisor to TERM, so
# this is the only thing that catches it.
#
# This used to kill once, wait for the app port alone, and warn — and then exit
# 0 — when the port stayed held. The warning was easy to miss and the status
# said the stack was down, so the next ./run.sh refused to launch over a
# Foundry this script had reported stopped. Now the verdict is recorded and the
# script fails at the end, after Postgres and the leaked containers are stopped.
reap_app() {
  if foundry_reap "$APP_PORT" "$METRICS_PORT_WATCHED"; then
    if [ -n "$FOUNDRY_REAP_PIDS" ]; then
      ok "app stopped (pid $FOUNDRY_REAP_PIDS gone; :$APP_PORT and :$METRICS_PORT_WATCHED free)"
    fi
  else
    REAP_FAILED=1
  fi
}

# --- 3. the script-owned Postgres ------------------------------------------
stop_pg() {
  [ "$DOCKER_UP" = 1 ] || return 0
  if docker ps --format '{{.Names}}' | grep -qx "$PG_CONTAINER"; then
    log "stopping Postgres ($PG_CONTAINER)"
    docker stop "$PG_CONTAINER" >/dev/null 2>&1 || true
    ok "Postgres stopped; data kept in volume $PG_VOLUME"
  else
    # `--rm` means a stopped one is already gone, so "not running" is the
    # normal clean state here, not a surprise.
    log "Postgres ($PG_CONTAINER) not running"
  fi
}

# --- 4. LEAKED acceptance containers ---------------------------------------
# Two prefixes, both unambiguously this repo's test harness:
#   foundry-acceptance-chrome-<pid>   browser_harness.rs:200 (`docker run --rm`)
#   foundry-at-<8hex>-*              compose_harness.rs:65 (`-p foundry-at-…`)
# Neither can collide with `foundry-ui-pg`, nor with the real compose stack's
# `foundry-postgres-1` / `foundry-foundry-1`. Both are meant to be reaped on a
# clean exit — `browser_harness::shutdown_chromedriver()` and
# `harness::shutdown_postgres()` — but an INTERRUPTED run (Ctrl-C, a panic
# before the reaper, a killed test binary) strands them, and nothing else ever
# collects them. `std::process::Child` does not kill on drop and a `static`'s
# `Drop` never runs at process exit, as browser_harness.rs itself records.
#
# WHY testcontainers IS OPT-IN: testcontainers-managed containers carry
# `org.testcontainers.managed-by=testcontainers` and NOTHING that names the
# project that started them. On this machine that label matches canzan-lift's
# live `canzan-lift-test-pg` and `canzan-lift-test-mailpit` alongside foundry's
# anonymous `postgres:16-alpine` leftovers. Removing by label alone would take
# out another project's running fixtures, so the default is to COUNT them and
# say so. `--testcontainers` opts in, and still skips anything named for
# another project.
clean_leaked() {
  [ "$DOCKER_UP" = 1 ] || return 0
  local -a leaked=() tc=()
  # Read names into an ARRAY rather than splitting a command substitution: a
  # container name can in principle carry anything the shell would glob on, and
  # `docker rm -f "${arr[@]}"` is both safe and empty-safe.
  while IFS= read -r n; do [ -n "$n" ] && leaked+=("$n"); done < <(
    docker ps -a --format '{{.Names}}' \
      | grep -E '^(foundry-acceptance-|foundry-at-)' || true
  )
  if [ "${#leaked[@]}" -gt 0 ]; then
    log "removing ${#leaked[@]} leaked acceptance container(s)"
    docker rm -f "${leaked[@]}" >/dev/null 2>&1 || true
    ok "leaked acceptance containers removed"
  else
    log "no leaked acceptance containers"
  fi

  while IFS= read -r n; do [ -n "$n" ] && tc+=("$n"); done < <(
    docker ps -a --format '{{.Names}}' \
      --filter 'label=org.testcontainers.managed-by=testcontainers' \
      | grep -v '^canzan-lift-' || true
  )
  [ "${#tc[@]}" -gt 0 ] || return 0
  if [ "$WITH_TESTCONTAINERS" = 1 ]; then
    log "removing ${#tc[@]} testcontainers-managed container(s)"
    docker rm -f "${tc[@]}" >/dev/null 2>&1 || true
    ok "testcontainers-managed containers removed"
  else
    warn "${#tc[@]} testcontainers-managed container(s) still up — ownership cannot be"
    warn "proven from Docker metadata, so they are left alone. Remove with:"
    warn "  ./stop.sh --testcontainers"
  fi
}

stop_supervisor
reap_app
stop_pg
clean_leaked

# The verdict, last, with the cleanup already done. Only the facts it checked:
# a port still held once every Foundry pid is gone belongs to something else,
# and the `how` line is what names its owner.
if [ "$REAP_FAILED" = 1 ]; then
  if [ -n "$FOUNDRY_REAP_SURVIVORS" ]; then
    err "could not stop Foundry."
  else
    err "no Foundry app process is left, but a port the dev loop needs is still held."
  fi
  foundry_reap_facts
  err "  why: the next ./run.sh refuses to launch while either the app port"
  err "       :${APP_PORT} or the metrics port :${METRICS_PORT_WATCHED} is held"
  err "       (\"metrics sidecar listener failed to bind\" / Address already in use)."
  err "  how: name the owner with"
  err "         lsof -nP -sTCP:LISTEN -iTCP:${APP_PORT} -iTCP:${METRICS_PORT_WATCHED}"
  err "       then stop it (or the container that publishes that port) and re-run"
  err "       ./stop.sh."
  if [ -n "$FOUNDRY_REAP_SURVIVORS" ]; then
    err "       A pid that survives SIGKILL is stuck in the kernel (uninterruptible"
    err "       I/O) and goes away only when its host reboots."
  fi
  err "  Postgres and any leaked containers were stopped before this refusal."
  exit 1
fi
ok "Foundry dev stack stopped"
