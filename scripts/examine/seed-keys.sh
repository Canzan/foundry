#!/usr/bin/env bash
# shellcheck shell=bash
# scripts/examine/seed-keys.sh — sourced by scripts/examine-foundry, never run alone.
#
# Seeding the states where the secrets key or the instance key file cannot be
# opened, and the three-credentials states.
#
# It defines functions only; the globals they use are set at the top of
# scripts/examine-foundry.

# ---- the secrets key Foundry cannot open, and the key file it cannot read ----

# The operator's instance key, as the states that set FOUNDRY_INSTANCE_KEY start.
env_operator_key() {
  printf 'FOUNDRY_INSTANCE_KEY=%s\n' "$(cat "$STATE_DIR/instance-key")"
}

env_secrets_key_unopenable() { env_operator_key; }
env_secrets_key_unopenable_live_server() { env_operator_key; }
env_three_credentials_key_opens() { env_operator_key; }

# Priya generates the secrets key, saves the Slack app and connects Canzan
# Labs to Slack; Canzan Labs then gets a Matrix connection with a bot token.
#
# Direct SQL for the Matrix connection: connecting Matrix checks the bot token
# at the homeserver over https, Foundry refuses loopback and trusts only the
# public certificate authorities, so no homeserver this probe can run is one
# Foundry may reach. The row is the one the connect form writes; its sealed
# token is the Canzan Labs Slack credential's sealed bytes, sealed under the
# stored secrets key and bound to another row, so it opens nowhere. That is
# what every credential is to a Foundry that cannot open the secrets key,
# which is the only state that uses this row.
seed_three_credentials_with_matrix() {
  generate_secrets_key
  save_slack_app
  connect_slack priya "Canzan Labs"
  psql_exec "INSERT INTO integration_connections
               (id, workspace_id, kind, state, external_id, bot_user_id, label, detail,
                sealed_credential, credential_saved_at, connected_by, connected_at)
             SELECT gen_random_uuid(), c.workspace_id, 'matrix', 'connected',
                    'https://matrix.example.org', '@foundry:example.org', 'matrix.example.org',
                    '@foundry:example.org', c.sealed_credential, now(), c.connected_by, now()
               FROM integration_connections c JOIN workspaces w ON w.id = c.workspace_id
              WHERE w.name = '$WORKSPACE_NAME' AND c.kind = 'slack' AND c.state = 'connected';"
  local count
  count=$(docker exec "$PG_NAME" psql -q -At -U postgres -d foundry -c \
    "SELECT count(*) FROM integration_connections WHERE sealed_credential IS NOT NULL;")
  [ "$count" = 2 ] || die "seeding: Canzan Labs holds $count connections, not its Slack and Matrix ones"
}

# Replica 1 restarts with a different FOUNDRY_INSTANCE_KEY, so the stored
# secrets key is sealed under an instance key it does not hold (I-26).
#
# FOUNDRY_INTEGRATIONS_RELOAD_MS is the product's default (5000) from here on,
# as an operator's deploy would run. A server counts as still opening the key
# while its last beat is no older than 40 seconds, so a state with no live
# opener waits that long for the old server's last beat to age out.
lose_the_instance_key() {
  restart_replica 1 "FOUNDRY_INSTANCE_KEY=$(cat "$STATE_DIR/instance-key-other")" \
    FOUNDRY_INTEGRATIONS_RELOAD_MS=5000
}

# await_instance_page TEXT WHAT: GET the instance integrations page as Priya
# (reading changes nothing) until it holds TEXT, for at most 75 seconds.
await_instance_page() {
  local text="$1" what="$2"
  for _ in $(seq 1 75); do
    http priya GET /admin/instance/integrations
    [ "$HTTP_CODE" = 200 ] && grep -qF -- "$text" "$STATE_DIR/last.body" && return 0
    sleep 1
  done
  die "seeding: the instance integrations page did not show $what within 75 seconds"
}

seed_secrets_key_unopenable() {
  seed_three_credentials_with_matrix
  lose_the_instance_key
  # The old server's last beat ages out of the gate's window (40 s).
  await_instance_page "secrets-key/start-over" "Start over"
}

env_secrets_key_unopenable_one() { env_operator_key; }
env_secrets_key_unopenable_none() { env_operator_key; }

# One saved credential, the Slack app; no workspace is connected.
seed_secrets_key_unopenable_one() {
  generate_secrets_key
  save_slack_app
  lose_the_instance_key
  await_instance_page "secrets-key/start-over" "Start over"
}

# The secrets key alone: nothing is saved under it.
seed_secrets_key_unopenable_none() {
  generate_secrets_key
  lose_the_instance_key
  await_instance_page "secrets-key/start-over" "Start over"
}

# Replica 2 starts while the key still opens, with the instance key that
# sealed it, and keeps running; then replica 1 loses the key.
seed_secrets_key_unopenable_live_server() {
  seed_three_credentials_with_matrix
  launch_foundry 2
  lose_the_instance_key
  await_instance_page "Another Foundry server still opens the secrets key" \
    "the sentence that another server still opens the key"
}

# Replica 1 restarts with no FOUNDRY_INSTANCE_KEY and its key file replaced by
# one that holds no key (I-31): the operator's lost or damaged file. Direct
# file write: the data directory is the operator's, and no flow of Foundry's
# changes it.
seed_instance_key_file_unreadable() {
  seed_slack_app_saved
  connect_slack priya "Canzan Labs"
  local file
  file="$(cat "$STATE_DIR/data-dir")/instance.key"
  stop_replica 1
  rm -f "$file"
  (umask 077 && printf 'this is not an instance key\n' >"$file")
  restart_replica 1
  await_instance_page "cannot read its instance key file" "that it cannot read its instance key file"
}

seed_three_credentials_key_opens() {
  generate_secrets_key
  save_slack_app
  connect_slack priya "Canzan Labs"
  seed_slack_route
  provision_and_connect "Ops Guild" omar "Omar Haddad"
}

env_three_credentials_one_damaged() { env_operator_key; }

# Direct SQL: no flow of Foundry's damages a stored credential. The last byte
# of Ops Guild's sealed Slack credential is flipped, so its seal no longer
# verifies; the config version is left alone, as damage would leave it.
seed_three_credentials_one_damaged() {
  seed_three_credentials_key_opens
  psql_exec "UPDATE integration_connections c
                SET sealed_credential = overlay(sealed_credential placing
                    set_byte('\\x00'::bytea, 0, get_byte(sealed_credential, length(sealed_credential) - 1) # 1)
                    from length(sealed_credential))
               FROM workspaces w
              WHERE w.id = c.workspace_id AND w.name = 'Ops Guild' AND c.kind = 'slack';"
}
