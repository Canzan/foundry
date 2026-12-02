# shellcheck shell=bash
#
# reap-foundry.sh — the one owner of "stop every Foundry app process in this
# machine, and prove the ports it needs are free".
#
# Sourced by ./run.sh (to clear the way for a launch) and ./stop.sh (as the
# teardown itself). It used to live in both: run.sh re-checked each pid, let
# Foundry's own stop allowance run out, escalated to SIGKILL and then waited
# for BOTH ports; stop.sh had the same four process patterns but killed once,
# waited for the app port only, and merely WARNED when that port stayed held —
# so `./stop.sh` could exit 0 over a Foundry it had not stopped, which is the
# one thing a stop script must never say. One copy here, one truth for both.
#
# THE SPLIT: this file owns the facts (which pids, which ports, and whether
# anything is left), the caller owns the framing and the consequence. That is
# why nothing here calls `exit`: refusing a launch and failing a teardown read
# differently to an operator, but they must be the same judgement underneath.
#
# The caller defines these BEFORE it calls anything here:
#   log <words>   a step line on stdout
#   err <words>   a refusal line on stderr
# and may use `port_free`, which this file owns because the reaper and the
# launcher must agree on what "free" means.
#
# Set by `foundry_reap`, read by the caller afterwards:
#   FOUNDRY_REAP_PIDS       the pids it found and signalled (empty: none ran)
#   FOUNDRY_REAP_SURVIVORS  the pids still alive after SIGTERM then SIGKILL
#   FOUNDRY_REAP_HELD       the watched ports still listening, with their owner

# True when nothing is listening on 127.0.0.1:$1 (i.e. the port is free).
port_free() { ! (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }

# True when $1 is a non-empty run of decimal digits. Env values that reach
# arithmetic or a port check go through this first: under `set -euo pipefail`
# bash aborts the whole script on `$(( abc ))` ("unbound variable") or
# `$(( 10s ))` ("value too great for base"), which would kill the reaper
# before it reaps and leave the stale Foundry holding both ports.
foundry_is_digits() { case "$1" in ''|*[!0-9]*) return 1 ;; *) return 0 ;; esac; }

# True when $1 is a port the app could really bind: digits, 1 to 65535.
# The length test comes FIRST and is not decoration: `[ 99999999999999999999
# -gt 1 ]` is not a comparison, it is bash printing "integer expected" and
# answering false, and `$(( 10#99999999999999999999 ))` silently wraps to
# 7766279631452241924. Ten digits is the widest value that compares safely.
foundry_is_port() {
  foundry_is_digits "$1" || return 1
  [ "${#1}" -le 10 ] || return 1
  [ "$1" -ge 1 ] && [ "$1" -le 65535 ]
}

# foundry_resolve_port VARNAME ENVNAME DEFAULT — VARNAME holds a port read from
# the environment. When it is not one the app could bind, say so and put
# DEFAULT in VARNAME instead.
#
# The app does the same: `main.rs` parses FOUNDRY_PORT and METRICS_PORT as u16
# and falls back to 3000 / 9090 when that fails, so refusing the launch here
# would be stricter than the thing being launched. What must not happen is a
# SILENT fallback: a watch on a port the app will not bind reports both ports
# free while the stale Foundry still holds the real one, which is how the
# reaper came to print "reaped" over a pid that lived on for hours.
foundry_resolve_port() {
  local var="$1" env_name="$2" fallback="$3" value="${!1-}"
  foundry_is_port "$value" && return 0
  log "${env_name}='${value}' is not a port number — using the default :${fallback} (the port the app binds); set digits only, e.g. ${fallback}, in .env"
  printf -v "$var" '%s' "$fallback"
}

# foundry_resolve_allowance VARNAME — put in VARNAME how many seconds a TERM'd
# Foundry may take to end. It assigns rather than prints because it may have to
# announce the fallback, and a `$(…)` around it would swallow that line.
#
# The 10 mirrors the binary's DEFAULT_SHUTDOWN_GRACE_SECONDS (documented in
# .env.example); if the two ever diverge, the escalation below is early or late
# and says so instead of lying about the outcome. A malformed value is not
# fatal: the binary falls back to its own default for the same input, and this
# falls back the same way and SAYS it did.
#
# The 1-hour ceiling is this file's own, and it is about arithmetic, not taste:
# the binary parses a u64, but bash does its sums in 64 bits and wraps without
# a word, so FOUNDRY_SHUTDOWN_GRACE_SECONDS=99999999999999999999 made
# `allowance + 5` come out as 7766279631452241924 and the SIGKILL escalation
# unreachable. Even an honest 999999999 would hold the reaper for 31 years.
# An hour is longer than any real drain and short enough to wait out.
foundry_resolve_allowance() {
  local into="$1" seconds="${FOUNDRY_SHUTDOWN_GRACE_SECONDS:-10}"
  if ! foundry_is_digits "$seconds" || [ "${#seconds}" -gt 10 ] ||
    [ "$seconds" -gt 3600 ]; then
    log "FOUNDRY_SHUTDOWN_GRACE_SECONDS='${seconds}' is not whole seconds from 0 to 3600 — using the default 10 (as the app does); set digits only, e.g. 10, in .env"
    seconds=10
  fi
  printf -v "$into" '%s' "$(( 10#$seconds ))"
}

# True when no process with this pid exists any more.
foundry_pid_gone() { ! kill -0 "$1" 2>/dev/null; }

# Every lingering Foundry app process as a space-separated pid list, never the
# calling script's own pid. These four patterns are what "a Foundry app
# process" MEANS for the dev loop — the native binary in either profile, and
# the two cargo shapes that supervise it.
foundry_stale_pids() {
  local self=$$ pat pid out=""
  for pat in "target/debug/foundry" "target/release/foundry" \
    "cargo-watch .*--bin foundry" "run .*--bin foundry"; do
    for pid in $(pgrep -f "$pat" 2>/dev/null || true); do
      if [ "$pid" = "$self" ]; then continue; fi
      case " $out " in *" $pid "*) continue ;; esac
      out="$out $pid"
    done
  done
  printf '%s' "${out# }"
}

# Of the given pids, the ones still alive (space separated, empty when none).
foundry_pids_alive() {
  local pid out=""
  for pid in "$@"; do
    if ! foundry_pid_gone "$pid"; then out="$out $pid"; fi
  done
  printf '%s' "${out# }"
}

# Wait up to $1 seconds for the pids in $2… to go, then print the survivors.
foundry_wait_until_gone() {
  local tenths=$(( $1 * 10 )) alive
  shift
  alive="$(foundry_pids_alive "$@")"
  while [ -n "$alive" ] && [ "$tenths" -gt 0 ]; do
    sleep 0.1
    tenths=$(( tenths - 1 ))
    # shellcheck disable=SC2086  # a pid list, split on purpose
    alive="$(foundry_pids_alive $alive)"
  done
  printf '%s' "$alive"
}

# The ports in "$@" that are still held, each with the pid holding it when
# lsof can say — and nothing invented when it cannot.
foundry_ports_held() {
  local port holders out=""
  for port in "$@"; do
    if port_free "$port"; then continue; fi
    holders=""
    if command -v lsof >/dev/null 2>&1; then
      holders="$(lsof -ti "tcp:$port" -sTCP:LISTEN 2>/dev/null | tr '\n' ' ' || true)"
    fi
    if [ -n "${holders// /}" ]; then
      out="$out :$port (held by pid ${holders% })"
    else
      out="$out :$port"
    fi
  done
  printf '%s' "${out# }"
}

# foundry_reap APP_PORT METRICS_PORT — stop every Foundry app process and wait
# for both ports. True only when every pid it named is gone AND both ports are
# free; the caller then decides what that means for what it was about to do.
#
# The report is worth no more than the check behind it. On 2026-11-29 run.sh
# printed "stale Foundry processes reaped" for a pid that then lived on for
# hours, and the launch refused with `metrics_listener_bind_failed` because
# that same pid still held the metrics port. So, in order: SIGTERM, WAIT for
# each named pid to really go, escalate to SIGKILL once Foundry's own stop
# allowance is spent, then wait for BOTH ports to be free.
foundry_reap() {
  local app_port="$1" metrics_port="$2"
  local allowance=10 term_wait held waited=0
  foundry_resolve_allowance allowance
  term_wait=$(( allowance + 5 ))
  FOUNDRY_REAP_PIDS="$(foundry_stale_pids)"
  FOUNDRY_REAP_SURVIVORS=""
  if [ -n "$FOUNDRY_REAP_PIDS" ]; then
    log "reaping stale Foundry process(es): $FOUNDRY_REAP_PIDS"
    # shellcheck disable=SC2086  # a pid list, split on purpose
    kill $FOUNDRY_REAP_PIDS 2>/dev/null || true
    # shellcheck disable=SC2086
    FOUNDRY_REAP_SURVIVORS="$(foundry_wait_until_gone "$term_wait" $FOUNDRY_REAP_PIDS)"
    if [ -n "$FOUNDRY_REAP_SURVIVORS" ]; then
      log "pid $FOUNDRY_REAP_SURVIVORS ignored SIGTERM for ${term_wait}s — sending SIGKILL"
      # shellcheck disable=SC2086
      kill -9 $FOUNDRY_REAP_SURVIVORS 2>/dev/null || true
      # shellcheck disable=SC2086
      FOUNDRY_REAP_SURVIVORS="$(foundry_wait_until_gone 5 $FOUNDRY_REAP_SURVIVORS)"
    fi
  else
    log "no stale Foundry app process found"
  fi

  # Both ports, not only the app port: the metrics sidecar binds
  # :$metrics_port and a refusal there ends a launch just as hard. A listener
  # can outlive its owner by a moment, so allow for that — but only up to ten
  # seconds, and then say what is still held.
  held="$(foundry_ports_held "$app_port" "$metrics_port")"
  while [ -n "$held" ] && [ "$waited" -lt 50 ]; do
    sleep 0.2
    waited=$(( waited + 1 ))
    held="$(foundry_ports_held "$app_port" "$metrics_port")"
  done
  FOUNDRY_REAP_HELD="$held"

  [ -z "$FOUNDRY_REAP_SURVIVORS" ] && [ -z "$FOUNDRY_REAP_HELD" ]
}

# The two facts behind a failed `foundry_reap`, as indented refusal lines under
# whatever headline the caller chose. Says only what it observed: a port that
# is still held after every Foundry pid is gone belongs to something else, and
# the caller's own "how" lines are what name its owner.
foundry_reap_facts() {
  if [ -n "${FOUNDRY_REAP_SURVIVORS:-}" ]; then
    err "  still running after SIGTERM and SIGKILL: pid $FOUNDRY_REAP_SURVIVORS"
  fi
  if [ -n "${FOUNDRY_REAP_HELD:-}" ]; then
    err "  still listening: $FOUNDRY_REAP_HELD"
  fi
}
