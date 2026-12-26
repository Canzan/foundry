#!/usr/bin/env bash
# shellcheck shell=bash
# scripts/examine/slack-double.sh — sourced by scripts/examine-foundry, never run alone.
#
# The Slack double (also the mail double): starting it, slack-info, mail,
# slack-posting, time-passes, slack-event, and its Python server.
#
# It defines functions only; the globals they use are set at the top of
# scripts/examine-foundry.

# ---- the Slack double -----------------------------------------------------------

start_slack_double() {
  slack_double_py >"$STATE_DIR/slack-double.py"
  setsid python3 -I "$STATE_DIR/slack-double.py" "$SLACK_PORT" "$STATE_DIR/slack-next-team" \
    "$STATE_DIR/slack-double.log" "$STATE_DIR/slack-posting" "$STATE_DIR/mail.log" \
    >"$STATE_DIR/slack-double.err" 2>&1 </dev/null 9>&- &
  printf '%s\n' "$!" >"$STATE_DIR/slack-double.pid"
  local _
  for _ in $(seq 1 40); do
    if curl -s -o /dev/null --max-time 2 "$SLACK_BASE/api/api.test"; then
      return 0
    fi
    sleep 0.25
  done
  die "the Slack double did not start: $(tail -n 3 "$STATE_DIR/slack-double.err")"
}

slack_info() {
  cat <<INFO
Slack double: $SLACK_BASE (Foundry's SLACK_API_BASE_URL is $SLACK_BASE/api, SLACK_AUTHORIZE_URL is $SLACK_BASE/oauth/v2/authorize)
Slack workspaces its approval screen knows: Canzan Labs (T0CANZANLABS), Ops Guild (T0OPSGUILD), Reading Club (T0READINGCLUB); it approves $(cat "$STATE_DIR/slack-next-team" 2>/dev/null || echo "Canzan Labs") next
Channels in every Slack workspace: #auth-dev (C0AUTHDEV), #auth-releases (C0AUTHREL), #general (C0GENERAL), #ops-alerts (C0OPSALRT)
Planted Slack app: client ID $SLACK_ID, client secret $SLACK_SECRET, signing secret $SLACK_SIGNING
Another app's client ID: 6123456789012.8888888888888; another signing secret (rotated): $SLACK_SIGNING_ROTATED
The double accepts any client secret and signs nothing; slack-event signs the events it sends.
slack-event signs with the secret it names: planted = $SLACK_SIGNING, rotated = $SLACK_SIGNING_ROTATED. To rotate the saved app's signing secret so slack-event can test it: post Priya admin/instance/integrations/slack client_id=$SLACK_ID client_secret= signing_secret=$SLACK_SIGNING_ROTATED
Posting (chat.postMessage) now: $(cat "$STATE_DIR/slack-posting" 2>/dev/null || echo answering) (change it with slack-posting answering|not-answering|slow-down)
Foundry replicas: $(replicas_line)
Calls Foundry made to the double, oldest first:
INFO
  if [ -s "$STATE_DIR/slack-double.log" ]; then
    python3 -I -c '
import json, sys
for line in open(sys.argv[1], encoding="utf-8"):
    c = json.loads(line)
    extra = " ".join(f"{k}={v}" for k, v in c.items() if k not in ("method",))
    print("  " + c["method"] + (" " + extra if extra else ""))
' "$STATE_DIR/slack-double.log"
  else
    echo "  none"
  fi
}

replicas_line() {
  if [ -f "$STATE_DIR/foundry-2.pid" ]; then
    echo "replica 1 at $PUBLIC_URL (port $PORT) and replica 2 (port $PORT_2), on one database"
  else
    echo "replica 1 only (start with --replicas 2 for a second)"
  fi
}

# slack-posting MODE: how the double answers chat.postMessage from now on:
# answering (ok), not-answering (HTTP 503, no body: Slack not answering) or
# slow-down (HTTP 429, Retry-After 600: Slack asks Foundry to slow down).
slack_posting() {
  printf '%s\n' "$1" >"$STATE_DIR/slack-posting"
  echo "examine-foundry: the Slack double is now $1 to chat.postMessage"
}

# The mail Foundry sent through its email_api provider, oldest first.
mail_print() {
  cat <<INFO
Mail double: Foundry sends mail with NOTIFICATION_PROVIDERS=email_api to $SLACK_BASE/mail/send; it accepts every message.
Mail Foundry sent, oldest first:
INFO
  if [ -s "$STATE_DIR/mail.log" ]; then
    python3 -I -c '
import json, sys
for n, line in enumerate(open(sys.argv[1], encoding="utf-8"), 1):
    m = json.loads(line)
    print("mail %d at %s" % (n, m.get("received_at", "?")))
    print("  from: " + str(m.get("from", "")))
    print("  to: " + str(m.get("to", "")))
    print("  subject: " + str(m.get("subject", "")))
    if m.get("event"):
        print("  event: " + str(m["event"]))
    for body_line in str(m.get("body", "")).splitlines() or [""]:
        print("  | " + body_line)
' "$STATE_DIR/mail.log"
  else
    echo "  none"
  fi
}

# time-passes <N>m|<N>h: as if that time had passed for what is waiting. The
# held Slack app's expiry and every waiting delivery's time stamps move into
# the past; nothing else changes, Foundry's clock included.
time_passes() {
  local amount="$1" interval
  case "$amount" in
    *m) interval="${amount%m} minutes" ;;
    *h) interval="${amount%h} hours" ;;
  esac
  local counts
  counts=$(docker exec "$PG_NAME" psql -q -At -v ON_ERROR_STOP=1 -U postgres -d foundry -c "
    WITH held AS (
      UPDATE instance_slack_app_pending SET expires_at = expires_at - interval '$interval'
      RETURNING 1
    ), waiting AS (
      UPDATE integration_deliveries SET
        occurred_at = occurred_at - interval '$interval',
        give_up_at = give_up_at - interval '$interval',
        first_attempt_at = first_attempt_at - interval '$interval',
        next_attempt_at = next_attempt_at - interval '$interval',
        lease_until = lease_until - interval '$interval'
      WHERE status = 'pending'
      RETURNING 1
    )
    SELECT (SELECT count(*) FROM held) || ' ' || (SELECT count(*) FROM waiting);") ||
    die "could not move the waiting time stamps"
  local held="${counts%% *}" waiting="${counts##* }"
  printf 'examine-foundry: %s passed; moved back: Slack apps waiting for a confirm %s, waiting deliveries %s\n' \
    "$interval" "$held" "$waiting"
}

# slack_event SECRET [KIND [TEAM]]: an Events API post as Slack sends it, signed
# with SECRET (planted, rotated, none, or the secret itself).
slack_event() {
  local which="$1" kind="${2:-url-verification}" team="${3:-}" secret
  case "$which" in
    planted) secret="$SLACK_SIGNING" ;;
    rotated) secret="$SLACK_SIGNING_ROTATED" ;;
    none) secret= ;;
    *) secret="$which" ;;
  esac
  python3 -I -c '
import hashlib, hmac, json, sys, time, urllib.error, urllib.request
base, secret, kind, team = sys.argv[1:5]
teams = {"Canzan Labs": "T0CANZANLABS", "Ops Guild": "T0OPSGUILD", "Reading Club": "T0READINGCLUB"}
if kind == "url-verification":
    envelope = {"token": "deprecated-verification-token", "challenge": "probe-challenge-1", "type": "url_verification"}
else:
    if team not in teams:
        sys.exit("examine-foundry: the Slack double knows Canzan Labs, Ops Guild and Reading Club, not " + team)
    envelope = {"token": "deprecated-verification-token", "team_id": teams[team], "api_app_id": "A0PROBEFOUNDRY",
                "type": "event_callback", "event_id": "EvProbe%d" % time.time_ns(), "event_time": int(time.time()),
                "event": {"type": "app_uninstalled"}}
body = json.dumps(envelope).encode()
request = urllib.request.Request(base + "/integrations/slack/events", data=body, method="POST",
                                 headers={"Content-Type": "application/json"})
if secret:
    ts = str(int(time.time()))
    mac = hmac.new(secret.encode(), b"v0:" + ts.encode() + b":" + body, hashlib.sha256).hexdigest()
    request.add_header("X-Slack-Request-Timestamp", ts)
    request.add_header("X-Slack-Signature", "v0=" + mac)
try:
    answer = urllib.request.urlopen(request, timeout=30)
except urllib.error.HTTPError as error:
    answer = error
print("sent: " + kind + (" for " + team if team else "") + (" signed" if secret else " unsigned"))
print("status: %d %s" % (answer.status, answer.reason))
print("content-type: " + (answer.headers.get("Content-Type") or "none"))
print()
print(answer.read().decode("utf-8", "replace").strip()[:2000])
' "$BASE" "$secret" "$kind" "$team"
}

slack_double_py() {
  cat <<'PY'
import json, sys, time, uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlsplit, urlencode

port, next_team_file, log_file = int(sys.argv[1]), sys.argv[2], sys.argv[3]
posting_file, mail_file = sys.argv[4], sys.argv[5]
TEAMS = {
    "Canzan Labs": ("T0CANZANLABS", "canzanlabs"),
    "Ops Guild": ("T0OPSGUILD", "opsguild"),
    "Reading Club": ("T0READINGCLUB", "readingclub"),
}
BY_ID = {team_id: (name, domain) for name, (team_id, domain) in TEAMS.items()}
CHANNELS = [("C0AUTHDEV", "auth-dev"), ("C0AUTHREL", "auth-releases"),
            ("C0GENERAL", "general"), ("C0OPSALRT", "ops-alerts")]
APP_ID = "A0PROBEFOUNDRY"

def log(method, **fields):
    with open(log_file, "a", encoding="utf-8") as f:
        f.write(json.dumps({"method": method, **fields}) + "\n")

def posting():
    try:
        mode = open(posting_file, encoding="utf-8").read().strip()
    except OSError:
        mode = ""
    return mode if mode in ("not-answering", "slow-down") else "answering"

def next_team():
    try:
        name = open(next_team_file, encoding="utf-8").read().strip()
    except OSError:
        name = ""
    return name if name in TEAMS else "Canzan Labs"

def channel(cid, name):
    return {"id": cid, "name": name, "is_channel": True, "is_group": False, "is_private": False,
            "is_archived": False, "is_ext_shared": False, "is_shared": False, "is_member": True}

class Slack(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def answer(self, status, body, headers=()):
        data = json.dumps(body).encode() if body is not None else b""
        self.send_response(status)
        if body is not None:
            self.send_header("Content-Type", "application/json; charset=utf-8")
        for k, v in headers:
            self.send_header(k, v)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def args(self):
        url = urlsplit(self.path)
        pairs = {k: v[0] for k, v in parse_qs(url.query).items()}
        length = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(length).decode("utf-8", "replace") if length else ""
        if raw.strip().startswith("{"):
            try:
                pairs.update(json.loads(raw))
            except ValueError:
                pass
        else:
            pairs.update({k: v[0] for k, v in parse_qs(raw).items()})
        return url.path, pairs

    def team(self):
        token = (self.headers.get("Authorization") or "").removeprefix("Bearer ")
        return BY_ID.get(token.removeprefix("xoxb-probe-")) and token.removeprefix("xoxb-probe-")

    def do_GET(self):
        self.handle_call()

    def do_POST(self):
        self.handle_call()

    def handle_call(self):
        path, a = self.args()
        if path == "/mail/send":
            # The email_api provider's send: {from, to, subject, body, event}.
            with open(mail_file, "a", encoding="utf-8") as f:
                f.write(json.dumps({**{k: a.get(k, "") for k in ("from", "to", "subject", "body", "event")},
                                    "received_at": time.strftime("%H:%M:%S UTC", time.gmtime())}) + "\n")
            return self.answer(200, {"ok": True, "id": uuid.uuid4().hex})
        if path == "/oauth/v2/authorize":
            name = next_team()
            team_id = TEAMS[name][0]
            log("oauth.v2.authorize", approved=name)
            code = "probe-code-%s-%s" % (team_id, uuid.uuid4().hex[:8])
            back = a.get("redirect_uri", "")
            sep = "&" if "?" in back else "?"
            return self.answer(302, None, [("Location", back + sep + urlencode({"code": code, "state": a.get("state", "")}))])
        if not path.startswith("/api/"):
            return self.answer(404, {"ok": False, "error": "unknown_method"})
        method = path[len("/api/"):]
        if method == "api.test":
            return self.answer(200, {"ok": True})
        if method == "oauth.v2.access":
            parts = a.get("code", "").split("-")
            team_id = parts[2] if len(parts) > 3 else ""
            if team_id not in BY_ID or not a.get("client_secret"):
                log(method, refused="invalid_code")
                return self.answer(200, {"ok": False, "error": "invalid_code"})
            log(method, team=BY_ID[team_id][0], client_id=a.get("client_id", ""))
            return self.answer(200, {"ok": True, "access_token": "xoxb-probe-" + team_id, "token_type": "bot",
                                     "scope": "chat:write,chat:write.public,channels:read,groups:read",
                                     "bot_user_id": "U0FOUNDRYBOT", "app_id": APP_ID,
                                     "team": {"id": team_id, "name": BY_ID[team_id][0]},
                                     "enterprise": None, "is_enterprise_install": False})
        team_id = self.team()
        if not team_id:
            log(method, refused="invalid_auth")
            return self.answer(200, {"ok": False, "error": "invalid_auth"})
        name, domain = BY_ID[team_id]
        if method == "auth.test":
            log(method, team=name)
            return self.answer(200, {"ok": True, "url": "https://%s.slack.com/" % domain, "team": name,
                                     "user": "foundry", "team_id": team_id, "user_id": "U0FOUNDRYBOT",
                                     "bot_id": "B0FOUNDRYBOT", "is_enterprise_install": False})
        if method == "conversations.list":
            log(method, team=name)
            return self.answer(200, {"ok": True, "channels": [channel(*c) for c in CHANNELS],
                                     "response_metadata": {"next_cursor": ""}})
        if method == "conversations.info":
            found = [c for c in CHANNELS if c[0] == a.get("channel")]
            log(method, team=name, channel=a.get("channel", ""))
            if not found:
                return self.answer(200, {"ok": False, "error": "channel_not_found"})
            return self.answer(200, {"ok": True, "channel": channel(*found[0])})
        if method == "chat.postMessage":
            text = a.get("text") or ""
            mode = posting()
            fields = {"team": name, "channel": a.get("channel", ""), "text": " ".join(str(text).split())[:200]}
            if mode == "not-answering":
                log(method, answered="HTTP 503 (not answering)", **fields)
                return self.answer(503, None)
            if mode == "slow-down":
                log(method, answered="HTTP 429 ratelimited, Retry-After 600 (slow down)", **fields)
                return self.answer(429, {"ok": False, "error": "ratelimited"}, [("Retry-After", "600")])
            log(method, **fields)
            return self.answer(200, {"ok": True, "channel": a.get("channel", ""), "ts": "%.6f" % time.time()})
        if method == "chat.delete":
            log(method, team=name, channel=a.get("channel", ""))
            return self.answer(200, {"ok": True, "channel": a.get("channel", ""), "ts": a.get("ts", "")})
        if method == "apps.uninstall":
            log(method, team=name)
            return self.answer(200, {"ok": True})
        log(method, refused="unknown_method")
        return self.answer(200, {"ok": False, "error": "unknown_method"})

ThreadingHTTPServer(("127.0.0.1", port), Slack).serve_forever()
PY
}
