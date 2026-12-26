#!/usr/bin/env bash
# shellcheck shell=bash
# scripts/examine/vm-server.sh — sourced by scripts/examine-foundry, never run alone.
#
# Where Foundry runs: the probe's directories, the --before baseline build,
# booting and stopping the postgres container and the Foundry replicas, the
# operator commands (rotate-secrets, doctor, integrations, metrics), upgrade,
# the contributor gate and suite, and stop.
#
# It defines functions only; the globals they use are set at the top of
# scripts/examine-foundry.

# ----------------------------------------------------------------- the VM side
# Everything below runs where Foundry runs (the VM, or a Linux host).

vm_dirs() {
  STATE_DIR="$HOME/examine-foundry"
  JARS="$STATE_DIR/jars"
  BASE="http://127.0.0.1:$PORT"
  BASE_1="$BASE"
  BASE_2="http://127.0.0.1:$PORT_2"
  DATABASE_URL="postgres://postgres:examine@127.0.0.1:$PG_PORT/foundry"
}

# Check out COMMIT in the baseline clone (made from SOURCE, the synced tree or
# this checkout) and build its release binary there. Runs under ~/test.lock.
vm_build_before() {
  local commit="$1" source="$2" clone="$HOME/$BEFORE_TREE"
  case "$source" in /*) ;; *) source="$HOME/$source" ;; esac
  git -C "$source" cat-file -e "$commit^{commit}" 2>/dev/null ||
    die "commit $commit is not in the history of $source"
  if [ ! -d "$clone/.git" ]; then
    mkdir -p "$(dirname "$clone")"
    git clone -q --no-checkout "$source" "$clone" || die "could not clone $source for the baseline"
  fi
  git -C "$clone" fetch -q "$source" '+refs/heads/*:refs/remotes/origin/*' ||
    die "could not fetch $source into the baseline clone"
  git -C "$clone" checkout -q -f --detach "$commit" || die "could not check out $commit"
  git -C "$clone" clean -q -f -d -x -e /target
  (cd "$clone" && CARGO_BUILD_JOBS=4 cargo build --release -p foundry-app --bin foundry) ||
    die "building the release foundry binary at $commit failed"
}

vm_teardown() {
  if [ -f "$STATE_DIR/foundry.pid" ]; then
    local pid
    pid=$(cat "$STATE_DIR/foundry.pid")
    kill "$pid" 2>/dev/null || true

    for _ in $(seq 1 50); do
      kill -0 "$pid" 2>/dev/null || break
      sleep 0.2
    done
    kill -9 "$pid" 2>/dev/null || true
  fi
  if [ -f "$STATE_DIR/foundry-2.pid" ]; then
    kill -9 "$(cat "$STATE_DIR/foundry-2.pid")" 2>/dev/null || true
  fi
  pkill -9 -f "$STATE_DIR/bin/foundry" 2>/dev/null || true
  if [ -f "$STATE_DIR/slack-double.pid" ]; then
    kill -9 "$(cat "$STATE_DIR/slack-double.pid")" 2>/dev/null || true
  fi
  pkill -9 -f "$STATE_DIR/slack-double.py" 2>/dev/null || true
  if [ -f "$STATE_DIR/discord-double.pid" ]; then
    kill -9 "$(cat "$STATE_DIR/discord-double.pid")" 2>/dev/null || true
  fi
  pkill -9 -f "$STATE_DIR/discord-double.py" 2>/dev/null || true
  pkill -9 -f "user-data-dir=$STATE_DIR/browser/" 2>/dev/null || true
  docker rm -f "$PG_NAME" >/dev/null 2>&1 || true
  if [ -f "$STATE_DIR/data-dir" ]; then
    rm -rf "$(cat "$STATE_DIR/data-dir")"
  fi
  rm -rf "$STATE_DIR"
}

vm_require_running() {
  if ! { [ -f "$STATE_DIR/foundry.pid" ] && kill -0 "$(cat "$STATE_DIR/foundry.pid")" 2>/dev/null; }; then
    die "no probe instance is running; run: examine-foundry start <state>"
  fi
}

# use_replica N: point the requests at replica N.
use_replica() {
  case "$1" in
    1) BASE="$BASE_1" ;;
    2)
      if ! { [ -f "$STATE_DIR/foundry-2.pid" ] && kill -0 "$(cat "$STATE_DIR/foundry-2.pid")" 2>/dev/null; }; then
        die "no replica 2 is running; start the state with --replicas 2"
      fi
      BASE="$BASE_2"
      ;;
  esac
}

port_free() {
  ! ss -Hltn "sport = :$1" 2>/dev/null | grep -q .
}

vm_start() {
  local state="$1" root="$2" replicas="${3:-1}"
  case "$root" in /*) ;; *) root="$HOME/$root" ;; esac
  local binary="$root/target/release/foundry"
  [ -x "$binary" ] || die "no release binary at $binary"
  vm_teardown
  local p
  for p in "$PORT" "$METRICS_PORT" "$PG_PORT" "$SLACK_PORT" "$DISCORD_PORT" "$PORT_2" "$METRICS_PORT_2"; do
    port_free "$p" || die "port $p is in use in this machine; stop whatever listens there"
  done
  mkdir -p "$STATE_DIR/bin" "$JARS"
  cp "$binary" "$STATE_DIR/bin/foundry"

  docker run -d --name "$PG_NAME" --label foundry-examine=1 \
    -e POSTGRES_PASSWORD=examine -e POSTGRES_DB=foundry \
    -p "127.0.0.1:$PG_PORT:5432" "$PG_IMAGE" >/dev/null ||
    die "could not start the $PG_IMAGE container"
  local ready=
  for _ in $(seq 1 60); do
    if docker exec "$PG_NAME" pg_isready -U postgres -d foundry -h 127.0.0.1 >/dev/null 2>&1; then
      ready=1
      break
    fi
    sleep 1
  done
  [ -n "$ready" ] || die "Postgres did not become ready within 60 seconds"

  # A fixed temp path, so the pages that name it read the same on every start.
  local data_dir=/tmp/examine-foundry-data
  rm -rf "$data_dir"
  mkdir -m 700 "$data_dir"
  printf '%s\n' "$data_dir" >"$STATE_DIR/data-dir"
  head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n' >"$STATE_DIR/session-secret"
  # The machine-token keypair a deploy supplies; this one lives as long as the probe.
  openssl genpkey -algorithm ed25519 -out "$STATE_DIR/machine-token.pem" 2>/dev/null ||
    die "openssl could not make the machine-token key"
  openssl pkey -in "$STATE_DIR/machine-token.pem" -pubout -out "$STATE_DIR/machine-token.pub" ||
    die "openssl could not derive the machine-token public key"

  # Two operator instance keys (32 random bytes, base64url): the one a state
  # starts with, and the different one it may restart with.
  local k
  for k in instance-key instance-key-other; do
    python3 -I -c 'import base64, os; print(base64.urlsafe_b64encode(os.urandom(32)).decode().rstrip("="))' \
      >"$STATE_DIR/$k" || die "could not make an instance key"
  done

  start_slack_double
  start_discord_double

  # Each replica's own settings, beside the ones every replica has.
  local hook="env_${state//-/_}"
  : >"$STATE_DIR/env-1"
  if declare -F "$hook" >/dev/null; then
    "$hook" >"$STATE_DIR/env-1"
  fi
  cp "$STATE_DIR/env-1" "$STATE_DIR/env-2"

  launch_foundry 1
  if [ "$state" = unclaimed ]; then
    seed_unclaimed
  else
    seed_people_team_project
    "seed_${state//-/_}"
  fi
  # Replica 2 boots once the state is seeded, so the bootstrap link is replica 1's;
  # a state may have started it already.
  if [ "$replicas" = 2 ] && [ ! -f "$STATE_DIR/foundry-2.pid" ]; then
    launch_foundry 2
  fi
  printf '%s %s\n' "$state" "$root" >"$STATE_DIR/state"
  printf 'examine-foundry: started in state %s (%s)\n' "$state" \
    "$(states_table | awk -F'\t' -v s="$state" '$1 == s { print $2 }')"
  printf 'examine-foundry: %s\n' "$(replicas_line)"
}

# server_env N: replica N's settings, in SERVER_ENV, as env takes them. Every
# replica has the same settings but its ports and what $STATE_DIR/env-N adds
# (a later KEY=VALUE wins).
server_env() {
  local n="$1" port="$PORT" metrics="$METRICS_PORT" extra=()
  if [ "$n" = 2 ]; then
    port="$PORT_2"
    metrics="$METRICS_PORT_2"
  fi
  if [ -s "$STATE_DIR/env-$n" ]; then
    mapfile -t extra < <(grep -v '^$' "$STATE_DIR/env-$n" || true)
  fi
  # The stand-in Discord sits on this machine's private address, since the
  # outbound address policy refuses loopback outright, so that one address must
  # be admitted. A state that names addresses of its own keeps them: the two go
  # in one list, and this merged value is the one the server gets.
  local allow line
  allow="$(discord_host)/32"
  for line in "${extra[@]+"${extra[@]}"}"; do
    case "$line" in
      FOUNDRY_OUTBOUND_ALLOW=?*) allow="$allow,${line#*=}" ;;
    esac
  done
  # NixOS keeps its tools in /run/current-system/sw/bin, not /usr/bin.
  SERVER_ENV=(PATH=/usr/local/bin:/usr/bin:/bin:/run/current-system/sw/bin HOME="$HOME"
    DATABASE_URL="$DATABASE_URL"
    SESSION_SECRET="$(cat "$STATE_DIR/session-secret")"
    SESSION_COOKIE_SECURE=false
    MACHINE_TOKEN_PUBLIC_KEYS="$(cat "$STATE_DIR/machine-token.pub")"
    MACHINE_TOKEN_SIGNING_KEY="$(cat "$STATE_DIR/machine-token.pem")"
    FOUNDRY_HOST=127.0.0.1 FOUNDRY_PORT="$port"
    METRICS_HOST=127.0.0.1 METRICS_PORT="$metrics"
    FOUNDRY_DATA_DIR="$(cat "$STATE_DIR/data-dir")"
    FOUNDRY_PUBLIC_URL="$PUBLIC_URL"
    FOUNDRY_INTEGRATIONS_RELOAD_MS=200
    RUST_LOG=info
    SLACK_API_BASE_URL="$SLACK_BASE/api"
    SLACK_AUTHORIZE_URL="$SLACK_BASE/oauth/v2/authorize"
    NOTIFICATION_PROVIDERS=email_api
    EMAIL_API_URL="$SLACK_BASE/mail/send"
    EMAIL_API_KEY=examine-foundry-mail-key
    EMAIL_API_FROM=foundry@foundry.example.org
    FOUNDRY_DISCORD_API_BASE_URL="$(discord_base)"
    "${extra[@]+"${extra[@]}"}"
    FOUNDRY_OUTBOUND_ALLOW="$allow")
}

# launch_foundry N: replica N of this Foundry, and wait until it is ready.
launch_foundry() {
  local n="$1" port="$PORT" suffix=
  if [ "$n" = 2 ]; then
    port="$PORT_2"
    suffix="-$n"
  fi
  server_env "$n"
  # setsid + closed descriptors: the server outlives this shell and holds no lock.
  env -i "${SERVER_ENV[@]}" \
    setsid "$STATE_DIR/bin/foundry" >"$STATE_DIR/foundry$suffix.log" 2>&1 </dev/null 9>&- &
  printf '%s\n' "$!" >"$STATE_DIR/foundry$suffix.pid"

  local ready=
  for _ in $(seq 1 120); do
    kill -0 "$(cat "$STATE_DIR/foundry$suffix.pid")" 2>/dev/null || break
    if [ "$(curl -s -o /dev/null -w '%{http_code}' --max-time 2 "http://127.0.0.1:$port/readyz")" = 200 ]; then
      ready=1
      break
    fi
    sleep 0.5
  done
  if [ -z "$ready" ]; then
    tail -n 20 "$STATE_DIR/foundry$suffix.log" >&2
    vm_teardown
    die "Foundry replica $n did not become ready within 60 seconds"
  fi
}

# stop_replica N: replica N stops as a pod does (TERM, then KILL after 10 s).
stop_replica() {
  local suffix=
  [ "$1" = 1 ] || suffix="-$1"
  local pidfile="$STATE_DIR/foundry$suffix.pid" pid
  [ -f "$pidfile" ] || return 0
  pid=$(cat "$pidfile")
  kill "$pid" 2>/dev/null || true
  for _ in $(seq 1 50); do
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.2
  done
  kill -9 "$pid" 2>/dev/null || true
  rm -f "$pidfile"
}

# restart_replica N KEY=VALUE...: replica N restarts with these settings in
# place of the ones its state gave it.
restart_replica() {
  local n="$1"
  shift
  : >"$STATE_DIR/env-$n"
  [ "$#" -eq 0 ] || printf '%s\n' "$@" >"$STATE_DIR/env-$n"
  stop_replica "$n"
  launch_foundry "$n"
}

# `foundry doctor rotate-secrets`, the operator's own key rotation, run as an
# operator runs it: the same binary with replica 1's settings as they are now.
rotate_secrets() {
  server_env 1
  local out status=0
  out=$(env -i "${SERVER_ENV[@]}" timeout 60 "$STATE_DIR/bin/foundry" doctor rotate-secrets 2>&1) ||
    status=$?
  printf 'ran: foundry doctor rotate-secrets (with the settings replica 1 runs with)\n'
  printf 'exit status: %s\n\n%s\n' "$status" "$out"
}

# `foundry doctor ARGS...`, as an operator runs it: the same binary with replica
# 1's settings as they are now. Its standard output, standard error and exit
# status are printed apart.
run_doctor() {
  server_env 1
  local out="$STATE_DIR/doctor.stdout" err="$STATE_DIR/doctor.stderr" status=0
  env -i "${SERVER_ENV[@]}" timeout 60 "$STATE_DIR/bin/foundry" doctor "$@" >"$out" 2>"$err" ||
    status=$?
  printf 'ran: foundry doctor%s (with the settings replica 1 runs with)\n' "$(printf ' %q' "$@")"
  printf -- '--- stdout ---\n'
  cat "$out"
  printf -- '--- stderr ---\n'
  cat "$err"
  printf 'exit: %s\n' "$status"
}

# `foundry integrations ARGS...`, as an operator runs it: the same binary with
# replica 1's settings as they are now, its three parts printed apart, as
# run_doctor prints them. INPUT is what the caller piped in, which goes to the
# command on its standard input — `discord connect` reads the bot token only
# there. The bytes themselves are never printed back.
run_integrations() {
  local input="$1"
  shift
  server_env 1
  local out="$STATE_DIR/integrations.stdout" err="$STATE_DIR/integrations.stderr"
  local in_file="$STATE_DIR/integrations.stdin" status=0
  (umask 077 && printf '%s' "$input" >"$in_file")
  env -i "${SERVER_ENV[@]}" timeout 60 "$STATE_DIR/bin/foundry" integrations "$@" \
    <"$in_file" >"$out" 2>"$err" || status=$?
  rm -f "$in_file"
  local words=''
  [ "$#" -eq 0 ] || words=$(printf ' %q' "$@")
  printf 'ran: foundry integrations%s (with the settings replica 1 runs with)\n' "$words"
  if [ -n "$input" ]; then
    printf 'standard input: %s bytes went in (not printed back: it may be a token)\n' "${#input}"
  else
    printf 'standard input: empty\n'
  fi
  printf -- '--- stdout ---\n'
  cat "$out"
  printf -- '--- stderr ---\n'
  cat "$err"
  printf 'exit: %s\n' "$status"
}

# The Prometheus text replica N serves on its own metrics listener. Every
# replica boots it with METRICS_HOST=127.0.0.1 and its own METRICS_PORT, so
# nothing has to be turned on and no token is asked for.
print_metrics() {
  local n="$1" port="$METRICS_PORT"
  # The same "is replica N running" check get and post make.
  use_replica "$n"
  [ "$n" = 1 ] || port="$METRICS_PORT_2"
  local body="$STATE_DIR/metrics.body" code
  code=$(curl -s -S -o "$body" -w '%{http_code}' --max-time 30 \
    "http://127.0.0.1:$port/metrics") ||
    die "replica $n did not answer on its metrics listener (http://127.0.0.1:$port/metrics)"
  printf 'metrics of replica %s: GET http://127.0.0.1:%s/metrics\n' "$n" "$port"
  printf 'status: %s\n' "$code"
  printf 'lines: %s\n\n' "$(wc -l <"$body" | tr -d ' ')"
  cat "$body"
}

# Stage the candidate CANDIDATE (relative to the VM home, or absolute) with the
# files in TAR, then run the gate or the scenarios with TAG over it.
vm_contributor() {
  local op="$1" tag="$2" tar="$3" candidate="$4"
  case "$candidate" in /*) ;; *) candidate="$HOME/$candidate" ;; esac
  local stage="$HOME/examine-foundry-gate/repo"
  mkdir -p "$stage"
  # A file whose bytes change gets the time of now, never its source's time: a
  # file put back to the candidate's bytes would otherwise look older than the
  # last build, and cargo would reuse that build.
  rsync -rlp --checksum --delete --exclude=/target --exclude=/.git "$candidate/" "$stage/"
  tar -m -xf "$tar" -C "$stage"
  rm -f "$tar"
  echo "== what the staged tree changes in the candidate"
  (cd "$HOME" && diff -ruN --exclude=target --exclude=.git "$candidate/crates/foundry-app" "$stage/crates/foundry-app" |
    sed "s|$candidate/|candidate/|; s|$stage/|staged/|") || true
  echo "== end of changes"
  local status=0
  if [ "$op" = gate ]; then
    echo "== cargo xtask check-arch over the staged tree"
    (cd "$candidate" && CARGO_BUILD_JOBS=4 cargo run -q -p xtask -- check-arch --root "$stage") 2>&1 || status=$?
    echo "== check-arch exit $status"
    return 0
  fi
  local log="$HOME/examine-foundry-gate/build.log"
  echo "== building the acceptance suite from the staged tree"
  # Its own target directory, kept across stop as a build cache: cargo names the
  # staged crates as it names the candidate's, so a shared one would overwrite
  # the candidate's build. A scenario that runs the foundry binary runs the
  # candidate's release binary.
  local target="$HOME/examine-foundry-gate/target"
  if ! (cd "$stage" && CARGO_TARGET_DIR="$target" CARGO_BUILD_JOBS=4 \
    cargo test -p foundry-acceptance --release --test acceptance --no-run) >"$log" 2>&1; then
    tail -n 40 "$log"
    echo "== the staged tree does not build; no scenario ran"
    return 0
  fi
  echo "== FOUNDRY_ACCEPTANCE_TAGS=$tag cargo test -p foundry-acceptance --release --test acceptance"
  (cd "$stage" && CARGO_TARGET_DIR="$target" CARGO_BUILD_JOBS=4 FOUNDRY_ACCEPTANCE_TAGS="$tag" \
    CARGO_BIN_EXE_foundry="$candidate/target/release/foundry" \
    cargo test -p foundry-acceptance --release --test acceptance) >"$log" 2>&1 || status=$?
  # Failures and the summary come last; the passing steps before them are dropped.
  # and so are the harness's curl retries while a server starts.
  grep -v -E '^\s+✔|^curl: \([0-9]+\)' "$log" | tail -n 150
  echo "== suite exit $status"
}

# Restart every running replica on the release binary under ROOT (relative to
# the VM home, or absolute), keeping the database, data directory and settings.
vm_upgrade() {
  local root="$1"
  vm_require_running
  case "$root" in /*) ;; *) root="$HOME/$root" ;; esac
  local binary="$root/target/release/foundry"
  [ -x "$binary" ] || die "no release binary at $binary"
  local two=
  [ -f "$STATE_DIR/foundry-2.pid" ] && two=1
  stop_replica 2
  stop_replica 1
  cp "$binary" "$STATE_DIR/bin/foundry"
  launch_foundry 1
  [ -z "$two" ] || launch_foundry 2
  local state
  read -r state _ <"$STATE_DIR/state"
  printf '%s %s\n' "$state" "$root" >"$STATE_DIR/state"
  echo "examine-foundry: upgraded in place to the checkout's build; the database and data directory are kept, and Foundry applied any new migrations as it started"
  printf 'examine-foundry: %s\n' "$(replicas_line)"
}

vm_stop() {
  vm_teardown
  rm -rf "$HOME/examine-foundry-gate/repo"
  docker ps -aq --filter label=foundry-examine=1 | xargs -r docker rm -f >/dev/null
  echo "examine-foundry: stopped; no probe container or process is left"
}
