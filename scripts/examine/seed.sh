#!/usr/bin/env bash
# shellcheck shell=bash
# scripts/examine/seed.sh — sourced by scripts/examine-foundry, never run alone.
#
# Seeding through the public flows: the shared people, team and project, and
# the seed_<state> / env_<state> functions of the Slack, Discord and admin states.
#
# It defines functions only; the globals they use are set at the top of
# scripts/examine-foundry.

# ---- seeding through the public flows ----------------------------------------

expect() {
  local what="$1"
  shift
  local code
  for code in "$@"; do
    [ "$HTTP_CODE" = "$code" ] && return 0
  done
  die "seeding: $what answered $HTTP_STATUS at ${HTTP_FINAL:-?}"
}

expect_text() {
  local what="$1" text="$2"
  grep -qF -- "$text" "$STATE_DIR/last.body" || die "seeding: $what did not say \"$text\""
}

# The unclaimed state seeds nothing: it prints the claim path from the
# [BOOTSTRAP] line of the server log, so the first-admin claim page can be
# opened signed out. Claiming it through that page uses the link up.
seed_unclaimed() {
  local url
  url=$(grep -o '\[BOOTSTRAP\] Visit [^ ]* to claim admin' "$STATE_DIR/foundry.log" | head -n1 | cut -d' ' -f3)
  [ -n "$url" ] || die "seeding: the server log has no [BOOTSTRAP] link"
  local path="${url#"$PUBLIC_URL"}"
  path="${path#/}"
  printf '%s\n' "$path" >"$STATE_DIR/claim-path"
  printf 'examine-foundry: the first-admin claim page is at %s (as get, post and browser go take it)\n' "$path"
}

# Priya claims the first admin through the [BOOTSTRAP] link (which makes her the
# instance admin and an admin of the workspace), invites Tomás and Lena, who
# accept with a password; she creates team Backend, adds Lena and makes her
# lead, and creates the project Identity Platform.
seed_people_team_project() {
  local url
  url=$(grep -o '\[BOOTSTRAP\] Visit [^ ]* to claim admin' "$STATE_DIR/foundry.log" | head -n1 | cut -d' ' -f3)
  [ -n "$url" ] || die "seeding: the server log has no [BOOTSTRAP] link"
  local claim="${url#"$PUBLIC_URL"}"
  http priya GET "$claim"
  expect "the bootstrap link" 200
  http priya POST "$claim" "email=$(email_of priya)" "password=$PASSWORD" \
    "display_name=Priya Raman" "workspace_name=$WORKSPACE_NAME"
  expect "the bootstrap claim" 200
  has_session "$JARS/priya.txt" || die "seeding: the bootstrap claim did not sign Priya in"

  invite_and_accept tomas
  invite_and_accept lena

  # Workspace roles change only through the operator CLI, never the web tier.
  DATABASE_URL="$DATABASE_URL" timeout 60 "$STATE_DIR/bin/foundry" doctor set-role \
    --workspace "$WORKSPACE_NAME" --email "$(email_of tomas)" --role admin >/dev/null ||
    die "seeding: foundry doctor set-role could not make Tomás a workspace admin"

  # Direct SQL: an accepted invite names its person after the email's local part,
  # and no public flow changes a display name.
  psql_exec "UPDATE users SET display_name = 'Tomás Rivera' WHERE email_lower = '$(email_of tomas)';
             UPDATE users SET display_name = 'Lena Park' WHERE email_lower = '$(email_of lena)';"

  http priya POST /teams "name=Backend"
  expect "creating team Backend" 200
  http priya GET /team/backend/members
  expect "team Backend's members page" 200
  local lena_id
  lena_id=$(grep -o "<option value=\"[^\"]*\">[^<]*$(email_of lena)" "$STATE_DIR/last.body" |
    sed 's/^<option value="\([^"]*\)".*/\1/' | head -n1)
  [ -n "$lena_id" ] || die "seeding: team Backend's members page offers no Lena to add"
  http priya POST /team/backend/members "user_id=$lena_id"
  expect "adding Lena to Backend" 200
  http priya POST "/team/backend/members/$lena_id/role" "role=lead"
  expect "making Lena lead of Backend" 200
  http priya POST /team/backend/projects "name=Identity Platform" "key_prefix=AUTH"
  expect "creating Identity Platform" 200
  http lena GET /team/backend/project/identity-platform
  expect "Lena opening Identity Platform" 200
}

invite_and_accept() {
  local viewer="$1"
  http priya POST /workspace/invites "email=$(email_of "$viewer")"
  expect "inviting $viewer" 200
  accept_invite "$viewer"
}

# VIEWER accepts the invite link the last page showed.
accept_invite() {
  local viewer="$1" link
  link=$(grep -o "$PUBLIC_URL/invites/accept?[^\"<]*" "$STATE_DIR/last.body" | head -n1)
  [ -n "$link" ] || die "seeding: the invite page shows no accept link for $viewer"
  link=$(python3 -I -c 'import html,sys; print(html.unescape(sys.argv[1]))' "$link")
  local id sig
  id=$(python3 -I -c 'import sys,urllib.parse as u; print(u.parse_qs(u.urlsplit(sys.argv[1]).query)["id"][0])' "$link")
  sig=$(python3 -I -c 'import sys,urllib.parse as u; print(u.parse_qs(u.urlsplit(sys.argv[1]).query)["sig"][0])' "$link")
  http "$viewer" GET "${link#"$PUBLIC_URL"}"
  expect "$viewer opening the invite" 200
  http "$viewer" POST /invites/accept "id=$id" "sig=$sig" "password=$PASSWORD" "confirm=$PASSWORD"
  expect "$viewer accepting the invite" 200
  has_session "$JARS/$viewer.txt" || die "seeding: accepting the invite did not sign $viewer in"
}

psql_exec() {
  docker exec -i "$PG_NAME" psql -q -v ON_ERROR_STOP=1 -U postgres -d foundry -c "$1" >/dev/null ||
    die "seeding: SQL failed: $1"
}

instance_key_made() {
  [ -s "$(cat "$STATE_DIR/data-dir")/instance.key" ] ||
    die "seeding: Foundry made no instance key file in its data directory"
}

seed_secrets_key_no_slack() {
  instance_key_made
  generate_secrets_key
}

generate_secrets_key() {
  http priya POST /admin/instance/integrations/secrets-key
  expect "generating the secrets key" 200
  expect_text "generating the secrets key" "Secrets key generated."
}

seed_instance_key_no_secrets_key() {
  instance_key_made
}

env_env_slack_no_secrets_key() {
  printf '%s\n' "SLACK_CLIENT_ID=$SLACK_ID" "SLACK_CLIENT_SECRET=$SLACK_SECRET" \
    "SLACK_SIGNING_SECRET=$SLACK_SIGNING"
}

seed_env_slack_no_secrets_key() {
  instance_key_made
}

# VIEWER chooses Add to Slack on their workspace's integrations page; the
# double's approval screen approves the Slack workspace SLACK_TEAM and sends
# the browser back to Foundry.
connect_slack() {
  local viewer="$1" team="$2"
  printf '%s\n' "$team" >"$STATE_DIR/slack-next-team"
  http "$viewer" GET /workspace/integrations/slack/install
  expect "$viewer's Add to Slack" 200
  expect_text "$viewer's Add to Slack" "Connected to $team"
}

# Lena routes New issue on Identity Platform to #auth-dev through the
# route form, then creates an issue so one message is delivered.
seed_slack_route() {
  local form=/team/backend/project/identity-platform/integrations/routes
  http lena GET "$form/new?kind=slack"
  expect "Lena's Slack route form" 200
  expect_text "Lena's Slack route form" 'value="issue.created"'
  http lena POST "$form" kind=slack destination=C0AUTHDEV "channel_label.C0AUTHDEV=#auth-dev" \
    events=issue.created content_level=summary
  expect "Lena saving the Slack route" 200
  http lena POST /team/backend/project/identity-platform/issues "title=Rotate the signing key"
  expect "Lena creating an issue" 200
  local _
  for _ in $(seq 1 60); do
    grep -q '"method": "chat.postMessage"' "$STATE_DIR/slack-double.log" 2>/dev/null && return 0
    sleep 0.5
  done
  die "seeding: no message reached the Slack double within 30 seconds"
}

# Priya connects Canzan Labs to the stand-in Discord server with a bot token on
# the workspace integrations page, as an admin does.
connect_discord() {
  local viewer="$1"
  http "$viewer" POST /workspace/integrations/discord \
    "bot_token=$DISCORD_BOT_TOKEN" "server_id=$DISCORD_SERVER_ID"
  expect "$viewer connecting Discord" 200
  expect_text "$viewer connecting Discord" "$DISCORD_SERVER_NAME"
}

# Lena routes New issue on Identity Platform to #dev-log through the route form,
# then creates an issue so one message is delivered.
seed_discord_route() {
  local form=/team/backend/project/identity-platform/integrations/routes
  http lena GET "$form/new?kind=discord"
  expect "Lena's Discord route form" 200
  expect_text "Lena's Discord route form" 'value="issue.created"'
  http lena POST "$form" kind=discord "destination=$DISCORD_CHANNEL_ID" \
    events=issue.created content_level=summary
  expect "Lena saving the Discord route" 200
  http lena POST /team/backend/project/identity-platform/issues "title=Rotate the signing key"
  expect "Lena creating an issue" 200
  local _
  for _ in $(seq 1 60); do
    grep -q "\"path\": \"/api/v10/channels/$DISCORD_CHANNEL_ID/messages\"" \
      "$STATE_DIR/discord-double.log" 2>/dev/null && return 0
    sleep 0.5
  done
  die "seeding: no message reached the stand-in Discord within 30 seconds"
}

seed_discord_connected() {
  seed_secrets_key_no_slack
  connect_discord priya
  seed_discord_route
}

seed_slack_connected() {
  seed_slack_app_saved
  connect_slack priya "Canzan Labs"
  seed_slack_route
}

# Priya makes each workspace on the instance workspaces page, naming its first
# admin, who accepts the invite and connects it to Slack.
seed_slack_connected_three() {
  seed_slack_connected
  provision_and_connect "Ops Guild" omar "Omar Haddad"
  provision_and_connect "Reading Club" rosa "Rosa Lind"
}

provision_and_connect() {
  local workspace="$1" viewer="$2" name="$3"
  http priya POST /admin/instance/workspaces "name=$workspace" "email=$(email_of "$viewer")"
  expect "making the workspace $workspace" 200
  accept_invite "$viewer"
  # Direct SQL, as for Tomás and Lena: no public flow changes a display name.
  psql_exec "UPDATE users SET display_name = '$name' WHERE email_lower = '$(email_of "$viewer")';"
  connect_slack "$viewer" "$workspace"
}

env_env_slack_connected() {
  env_env_slack_no_secrets_key
}

seed_env_slack_connected() {
  seed_secrets_key_no_slack
  connect_slack priya "Canzan Labs"
}

# Priya invites Kai Tanaka to Canzan Labs and, once Kai accepts, makes Kai an
# instance admin with the instance workspaces page's grant form.
seed_second_instance_admin() {
  invite_and_accept kai
  psql_exec "UPDATE users SET display_name = 'Kai Tanaka' WHERE email_lower = '$(email_of kai)';"
  http priya GET /admin/instance/workspaces
  expect "the instance workspaces page" 200
  http priya POST /admin/instance/super-admins "email=$(email_of kai)"
  expect "making Kai an instance admin" 200
  local count
  count=$(docker exec "$PG_NAME" psql -q -At -U postgres -d foundry -c \
    "SELECT count(*) FROM instance_admins a JOIN users u ON u.id = a.user_id WHERE u.email_lower = '$(email_of kai)';")
  [ "$count" = 1 ] || die "seeding: Kai is not an instance admin after the grant"
}

# Priya makes Ops Guild on the instance workspaces page, naming Omar its first
# admin (the page makes Omar's membership, not hers). Omar invites Rosa, who
# accepts, and the operator CLI makes her an admin; then Omar invites Kai, who
# accepts as a member. The memberships are made in that order, so Omar's is the
# earliest admin membership.
seed_two_admins() {
  http priya POST /admin/instance/workspaces "name=Ops Guild" "email=$(email_of omar)"
  expect "making the workspace Ops Guild" 200
  accept_invite omar
  # Direct SQL, as for Tomás and Lena: no public flow changes a display name.
  psql_exec "UPDATE users SET display_name = 'Omar Haddad' WHERE email_lower = '$(email_of omar)';"

  http omar POST /workspace/invites "email=$(email_of rosa)"
  expect "Omar inviting Rosa" 200
  accept_invite rosa
  psql_exec "UPDATE users SET display_name = 'Rosa Lind' WHERE email_lower = '$(email_of rosa)';"
  DATABASE_URL="$DATABASE_URL" timeout 60 "$STATE_DIR/bin/foundry" doctor set-role \
    --workspace "Ops Guild" --email "$(email_of rosa)" --role admin >/dev/null ||
    die "seeding: foundry doctor set-role could not make Rosa an admin of Ops Guild"

  http omar POST /workspace/invites "email=$(email_of kai)"
  expect "Omar inviting Kai" 200
  accept_invite kai
  psql_exec "UPDATE users SET display_name = 'Kai Tanaka' WHERE email_lower = '$(email_of kai)';"

  # The state's promise, read back: Ops Guild's members in membership order.
  local rows
  rows=$(docker exec "$PG_NAME" psql -q -At -F ' ' -U postgres -d foundry -c \
    "SELECT u.email_lower, m.role,
            EXISTS (SELECT 1 FROM instance_admins a WHERE a.user_id = u.id)
       FROM workspace_memberships m
       JOIN workspaces w ON w.id = m.workspace_id
       JOIN users u ON u.id = m.user_id
      WHERE w.name = 'Ops Guild'
      ORDER BY m.created_at, m.user_id;")
  [ "$rows" = "$(email_of omar) admin f
$(email_of rosa) admin f
$(email_of kai) member f" ] ||
    die "seeding: Ops Guild's memberships are not Omar (admin), Rosa (admin), Kai (member) in that order: $rows"
}

seed_slack_app_awaiting_confirm() {
  seed_slack_connected
  seed_second_instance_admin
  http priya POST /admin/instance/integrations/slack "client_id=6123456789012.8888888888888" \
    "client_secret=$SLACK_SECRET" "signing_secret=$SLACK_SIGNING_ROTATED"
  expect "submitting another Slack app" 200
  case "$HTTP_FINAL" in
    /admin/instance/integrations/slack/confirm*) ;;
    *) die "seeding: submitting another Slack app ended at ${HTTP_FINAL:-?}, not its confirm page" ;;
  esac
}

seed_slack_delivery_pending() {
  seed_slack_connected
  slack_posting not-answering >/dev/null
  http lena POST /team/backend/project/identity-platform/issues "title=Expire the old sessions"
  expect "Lena creating an issue" 200
  local _
  for _ in $(seq 1 60); do
    grep -q '"answered": "HTTP 503' "$STATE_DIR/slack-double.log" 2>/dev/null && return 0
    sleep 0.5
  done
  die "seeding: Foundry did not try to post the second issue within 30 seconds"
}

seed_slack_app_saved() {
  seed_secrets_key_no_slack
  save_slack_app
}

save_slack_app() {
  http priya POST /admin/instance/integrations/slack "client_id=$SLACK_ID" \
    "client_secret=$SLACK_SECRET" "signing_secret=$SLACK_SIGNING"
  expect "saving the Slack app" 200
  expect_text "saving the Slack app" "Saved."
}
