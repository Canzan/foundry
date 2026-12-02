#!/usr/bin/env bash
# scripts/lib/dotenv.sh — the ONE dotenv reader run.sh and stop.sh share.
#
# Parses KEY=VALUE without executing the file: values here are unquoted and can
# contain spaces (the Ed25519 PEM keys embed "BEGIN PUBLIC KEY"), so `source`
# would be wrong. The real environment wins over the file (conventional dotenv
# precedence). Shared so a stop and the next launch read the SAME settings
# (METRICS_PORT, FOUNDRY_SHUTDOWN_GRACE_SECONDS) — otherwise a stop could watch
# :9090 while .env moved the metrics port, report success, and the next launch
# would refuse on the port it really uses.

# shellcheck disable=SC2034
load_dotenv() {
  local line key val
  while IFS= read -r line || [ -n "$line" ]; do
    line="${line%$'\r'}"                              # strip CRLF
    case "$line" in ''|'#'*) continue ;; esac         # blank / comment
    [ "$line" != "${line#*=}" ] || continue           # no '=' → skip
    key="${line%%=*}"; val="${line#*=}"
    key="${key#"${key%%[![:space:]]*}"}"              # ltrim key
    key="${key%"${key##*[![:space:]]}"}"              # rtrim key
    case "$key" in [A-Za-z_][A-Za-z0-9_]*) ;; *) continue ;; esac
    if   [[ $val == \"*\" ]]; then val="${val#\"}"; val="${val%\"}"
    elif [[ $val == \'*\' ]]; then val="${val#\'}"; val="${val%\'}"
    else
      case "$val" in *" #"*) val="${val%% #*}" ;; esac # strip inline comment
      val="${val%"${val##*[![:space:]]}"}"            # rtrim value
    fi
    # Real environment wins over .env (conventional dotenv precedence).
    [ -n "${!key+x}" ] || export "$key=$val"
  done < "$1"
}
