#!/usr/bin/env bash
# shellcheck shell=bash
# scripts/examine/discord-double.sh — sourced by scripts/examine-foundry, never run alone.
#
# The stand-in Discord: starting it, discord-info, discord-posting,
# discord-log, and its Python server.
#
# It defines functions only; the globals they use are set at the top of
# scripts/examine-foundry.

# ---- the stand-in Discord -------------------------------------------------
#
# Foundry's outbound address policy refuses 127.0.0.0/8 outright, whatever
# FOUNDRY_OUTBOUND_ALLOW says, so the stand-in cannot sit on loopback as the
# Slack double does. It binds on this machine's own private address, which
# `start` writes to $STATE_DIR/discord-host, and `start` admits exactly that one
# address. A UDP connect only picks the route; nothing is sent.

# The address the stand-in listens on, as `start` found it.
discord_host() {
  cat "$STATE_DIR/discord-host" 2>/dev/null
}

# What Foundry is given as FOUNDRY_DISCORD_API_BASE_URL.
discord_base() {
  printf 'http://%s:%s/api/v10\n' "$(discord_host)" "$DISCORD_PORT"
}

start_discord_double() {
  local host
  host=$(python3 -I -c '
import socket, sys
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
s.connect(("10.255.255.255", 9))
ip = s.getsockname()[0]
s.close()
if ip.startswith("127."):
    sys.exit("the route to a private address is loopback")
print(ip)
') || die "WHAT: this machine has no private address to put the stand-in Discord on. WHY: Foundry's outbound address policy refuses loopback outright, so a stand-in on 127.0.0.1 could never be reached. HOW: run the probe where the machine has a private address (the Lima VM has one; a container with only loopback does not)."
  printf '%s\n' "$host" >"$STATE_DIR/discord-host"
  discord_double_py >"$STATE_DIR/discord-double.py"
  setsid python3 -I "$STATE_DIR/discord-double.py" "$host" "$DISCORD_PORT" \
    "$STATE_DIR/discord-double.log" "$STATE_DIR/discord-posting" \
    "$DISCORD_SERVER_ID" "$DISCORD_SERVER_NAME" "$DISCORD_APP_ID" "$DISCORD_BOT_USER_ID" \
    "$DISCORD_BOT_TOKEN" "$DISCORD_BOT_TOKEN_NEW" "$DISCORD_PERSON_TOKEN" \
    "$DISCORD_RAW_TEXT" \
    >"$STATE_DIR/discord-double.err" 2>&1 </dev/null 9>&- &
  printf '%s\n' "$!" >"$STATE_DIR/discord-double.pid"
  local _
  for _ in $(seq 1 40); do
    if [ "$(curl -s -o /dev/null -w '%{http_code}' --max-time 2 "$(discord_base)/users/@me")" = 401 ]; then
      : >"$STATE_DIR/discord-double.log"
      return 0
    fi
    sleep 0.25
  done
  die "the stand-in Discord did not start: $(tail -n 3 "$STATE_DIR/discord-double.err")"
}

discord_info() {
  cat <<INFO
Stand-in Discord: $(discord_base) (Foundry's FOUNDRY_DISCORD_API_BASE_URL)
It sits on this machine's private address $(discord_host), not on loopback, because Foundry's outbound address policy refuses 127.0.0.0/8 outright; start admits exactly it with FOUNDRY_OUTBOUND_ALLOW=$(discord_host)/32
Server (guild) it knows: $DISCORD_SERVER_NAME, id $DISCORD_SERVER_ID (application id $DISCORD_APP_ID, bot user id $DISCORD_BOT_USER_ID); any other server id is answered 404 code 10004 (Unknown Guild)
Bot token it accepts: $DISCORD_BOT_TOKEN; another one, for connecting again after a revoked token: $DISCORD_BOT_TOKEN_NEW
A token of a person, not a bot: $DISCORD_PERSON_TOKEN (GET /users/@me answers bot: false); every other token is answered 401 code 40001
Channels of the server: #dev-log ($DISCORD_CHANNEL_ID, text 0), #announcements (C0ANNOUNCE000000002, announcement 5), #releases (C0RELEASES000000003, text 0), #stand-up (C0STANDUP00000000006, voice 2), #ideas (C0IDEAS000000000007, forum 15)
Connect it as a workspace admin: post Priya workspace/integrations/discord bot_token=$DISCORD_BOT_TOKEN server_id=$DISCORD_SERVER_ID
Connect it from the command line (the token goes in on standard input): printf '%s' $DISCORD_BOT_TOKEN | examine-foundry integrations discord connect --workspace "$WORKSPACE_NAME" --server $DISCORD_SERVER_ID --as $(email_of priya)
What the deliveries count up in: metrics prints foundry_integration_deliveries_total, Discord's among them; no setting turns that listener on and it asks for no token
Answers to sends (POST /channels/{id}/messages) now: $(cat "$STATE_DIR/discord-posting" 2>/dev/null || echo answering) (change it with discord-posting answering|token-revoked|bot-removed|no-permission|channel-gone|slow-down)
  answering       every call is answered 200
  token-revoked   every call is answered 401 code 40001 (the token is no longer accepted)
  bot-removed     the server, its member and its channel list, and every send, are answered 404 code 10004 (Unknown Guild)
  no-permission   reading a channel and every send are answered 403 code 50013 (Missing Permissions)
  channel-gone    reading a channel and every send are answered 404 code 10003 (Unknown Channel)
  slow-down       every send is answered 429 with retry_after 600 seconds; the other calls are answered 200
Every refusal body carries the raw Discord words "$DISCORD_RAW_TEXT" and its numeric code, so a page that leaks vendor text can be found by searching for them.
Foundry replicas: $(replicas_line)
Requests it received: $(wc -l <"$STATE_DIR/discord-double.log" 2>/dev/null || echo 0) (read them with discord-log)
INFO
}

# discord-posting MODE: how the stand-in answers Foundry's sends from now on
# (and the reads a mode makes impossible). discord-info lists what each answers.
discord_posting() {
  printf '%s\n' "$1" >"$STATE_DIR/discord-posting"
  echo "examine-foundry: the stand-in Discord is now $1 to Foundry's Discord calls"
}

# Every request the stand-in received, oldest first, with the token redacted.
discord_log() {
  cat <<INFO
Stand-in Discord: $(discord_base); requests Foundry made to it, oldest first (the token is never kept):
INFO
  if [ -s "$STATE_DIR/discord-double.log" ]; then
    python3 -I -c '
import json, sys
for n, line in enumerate(open(sys.argv[1], encoding="utf-8"), 1):
    r = json.loads(line)
    print("%d. %s %s -> %s" % (n, r["method"], r["path"], r["answered"]))
    print("     authorization: " + r["authorization"])
    if r.get("nonce"):
        print("     nonce: " + r["nonce"])
    if r.get("body"):
        print("     body: " + r["body"])
' "$STATE_DIR/discord-double.log"
  else
    echo "  none"
  fi
}

discord_double_py() {
  cat <<'PY'
import json, sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit, unquote

(host, port, log_file, posting_file, SERVER_ID, SERVER_NAME, APP_ID, BOT_USER_ID,
 BOT_TOKEN, BOT_TOKEN_NEW, PERSON_TOKEN, RAW) = (
    sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4], sys.argv[5],
    sys.argv[6], sys.argv[7], sys.argv[8], sys.argv[9], sys.argv[10],
    sys.argv[11], sys.argv[12])
BOT_ROLE_ID = "4100000000333222111"
OWNER_ID = "4100000000777666555"
VIEW_CHANNEL, SEND_MESSAGES = 1 << 10, 1 << 11
# id, name, type (0 text, 5 announcement, 2 voice, 15 forum)
CHANNELS = [("C0DEVLOG00000000001", "dev-log", 0),
            ("C0ANNOUNCE000000002", "announcements", 5),
            ("C0RELEASES000000003", "releases", 0),
            ("C0STANDUP00000000006", "stand-up", 2),
            ("C0IDEAS000000000007", "ideas", 15)]
MODES = ("token-revoked", "bot-removed", "no-permission", "channel-gone", "slow-down")
# (channel, nonce) -> the first message accepted under it.
FIRST = {}


def mode():
    try:
        words = open(posting_file, encoding="utf-8").read().strip()
    except OSError:
        words = ""
    return words if words in MODES else "answering"


def channel_json(cid, name, kind):
    return {"id": cid, "type": kind, "name": name, "guild_id": SERVER_ID,
            "permission_overwrites": []}


class Discord(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def answer(self, status, body, headers=()):
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        for k, v in headers:
            self.send_header(k, v)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)
        return status

    # A refusal shaped as Discord's: a numeric code and Discord's own words.
    def refuse(self, status, code):
        return self.answer(status, {
            "code": code,
            "message": "%s: Discord refused this call (%d)" % (RAW, code)})

    def token(self):
        value = self.headers.get("Authorization") or ""
        return value[4:] if value.startswith("Bot ") else None

    def record(self, path, body, answered):
        nonce = ""
        if isinstance(body, dict):
            nonce = str(body.get("nonce") or "")
        with open(log_file, "a", encoding="utf-8") as f:
            f.write(json.dumps({
                "method": self.command,
                "path": path,
                "authorization": "Bot <redacted>" if self.token() is not None else "<none>",
                "nonce": nonce,
                "body": json.dumps(body) if body is not None else "",
                "answered": answered}) + "\n")

    def do_GET(self):
        self.handle_call()

    def do_POST(self):
        self.handle_call()

    def handle_call(self):
        path = unquote(urlsplit(self.path).path)
        length = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(length) if length else b""
        body = None
        if raw:
            try:
                body = json.loads(raw.decode("utf-8", "replace"))
            except ValueError:
                body = {"unparsed": raw.decode("utf-8", "replace")}
        answered = []
        self.serve(path, body, answered)
        self.record(path, body, answered[0] if answered else "no answer")

    def serve(self, path, body, answered):
        now = mode()
        parts = path.strip("/").split("/")
        if parts[:2] != ["api", "v10"]:
            answered.append("HTTP 404 code 0 (not a path of this stand-in)")
            return self.refuse(404, 0)
        rest = parts[2:]
        if now == "token-revoked":
            answered.append("HTTP 401 code 40001 (the token is no longer accepted)")
            return self.refuse(401, 40001)

        # GET /users/@me: who the token belongs to.
        if rest == ["users", "@me"]:
            token = self.token()
            if token in (BOT_TOKEN, BOT_TOKEN_NEW):
                answered.append("HTTP 200 (a bot: Foundry)")
                return self.answer(200, {"id": BOT_USER_ID, "username": "Foundry",
                                         "bot": True, "application_id": APP_ID})
            if token == PERSON_TOKEN:
                answered.append("HTTP 200 (a person, not a bot: priya)")
                return self.answer(200, {"id": OWNER_ID, "username": "priya",
                                         "bot": False, "application_id": APP_ID})
            answered.append("HTTP 401 code 40001 (the token is not accepted)")
            return self.refuse(401, 40001)

        # The server (guild) calls: the server itself, the bot's membership and
        # the channel list.
        if len(rest) >= 2 and rest[0] == "guilds":
            if rest[1] != SERVER_ID or now == "bot-removed":
                answered.append("HTTP 404 code 10004 (Unknown Guild)")
                return self.refuse(404, 10004)
            if len(rest) == 2:
                answered.append("HTTP 200 (%s)" % SERVER_NAME)
                return self.answer(200, {
                    "id": SERVER_ID, "name": SERVER_NAME, "owner_id": OWNER_ID,
                    "roles": [
                        {"id": SERVER_ID, "name": "@everyone",
                         "permissions": str(VIEW_CHANNEL | SEND_MESSAGES)},
                        {"id": BOT_ROLE_ID, "name": "foundry-bot", "permissions": "0"}]})
            if len(rest) == 4 and rest[2] == "members":
                answered.append("HTTP 200 (the bot is a member)")
                return self.answer(200, {"user": {"id": rest[3], "bot": True},
                                         "roles": [BOT_ROLE_ID]})
            if len(rest) == 3 and rest[2] == "channels":
                answered.append("HTTP 200 (%d channels)" % len(CHANNELS))
                return self.answer(200, [channel_json(*c) for c in CHANNELS])

        # One channel, and a send to it.
        if len(rest) >= 2 and rest[0] == "channels":
            cid = rest[1]
            if len(rest) == 2:
                if now == "no-permission":
                    answered.append("HTTP 403 code 50013 (Missing Permissions)")
                    return self.refuse(403, 50013)
                if now in ("channel-gone", "bot-removed"):
                    answered.append("HTTP 404 code %d" % (10003 if now == "channel-gone" else 10004))
                    return self.refuse(404, 10003 if now == "channel-gone" else 10004)
                found = [c for c in CHANNELS if c[0] == cid]
                if not found:
                    answered.append("HTTP 404 code 10003 (Unknown Channel)")
                    return self.refuse(404, 10003)
                answered.append("HTTP 200 (#%s, type %d)" % (found[0][1], found[0][2]))
                return self.answer(200, channel_json(*found[0]))
            if len(rest) == 3 and rest[2] == "messages" and self.command == "POST":
                return self.send_message(cid, body or {}, now, answered)

        answered.append("HTTP 404 code 0 (a call this stand-in does not serve)")
        return self.refuse(404, 0)

    def send_message(self, cid, body, now, answered):
        if now == "no-permission":
            answered.append("HTTP 403 code 50013 (Missing Permissions)")
            return self.refuse(403, 50013)
        if now == "channel-gone":
            answered.append("HTTP 404 code 10003 (Unknown Channel)")
            return self.refuse(404, 10003)
        if now == "bot-removed":
            answered.append("HTTP 404 code 10004 (Unknown Guild)")
            return self.refuse(404, 10004)
        if now == "slow-down":
            answered.append("HTTP 429 retry_after 600.0 (slow down)")
            return self.answer(429, {
                "message": "%s: You are being rate limited." % RAW,
                "retry_after": 600.0, "global": False, "code": 0})
        nonce = body.get("nonce")
        enforce = body.get("enforce_nonce") is True
        # A repeated nonce returns the FIRST message and adds no second copy.
        if nonce and enforce and (cid, nonce) in FIRST:
            answered.append("HTTP 200 (the message of nonce %s again; no second copy)" % nonce)
            return self.answer(200, FIRST[(cid, nonce)])
        message = {"id": "M0%019d" % len(json.dumps(body)),
                   "channel_id": cid,
                   "content": body.get("content"),
                   "author": {"id": BOT_USER_ID, "bot": True},
                   "flags": body.get("flags", 0)}
        if nonce and enforce:
            FIRST[(cid, nonce)] = message
        answered.append("HTTP 200 (the channel holds it)")
        return self.answer(200, message)


ThreadingHTTPServer((host, port), Discord).serve_forever()
PY
}
