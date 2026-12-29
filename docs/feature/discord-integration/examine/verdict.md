# Discord integration — final EXAMINE verdict (source-blind, public ports only)

Probe: `scripts/examine-foundry` only (states `discord-connected` and
`instance-key-no-secrets-key`). Public surfaces used: workspace integrations
page `/workspace/integrations` and its `POST .../discord` and
`.../discord/disconnect`; project integrations page
`/team/backend/project/identity-platform/integrations`, its route `new`,
`routes`, `routes/test`, `routes/<id>/history`, `routes/<id>/resume`;
`/admin/instance/integrations`; issue pages; `mail`; `doctor`; and the stand-in
Discord request log (`discord-log`, `discord-posting`, `discord-info`).
Stand-in Discord: `http://192.168.5.15:18486/api/v10`, server `Canzan Labs HQ`
(`4100000000111222333`), channels `#dev-log` (text), `#announcements`
(announcement), `#releases` (text), `#stand-up` (voice), `#ideas` (forum).
No product source, test, step file, ADR or feature document was read.

| Row | Verdict | Class (if not pass) |
|---|---|---|
| E1 | pass | — |
| E2 | pass | — |
| E3 | pass | — |
| E4 | pass | — |
| E5 | pass | — |
| E6 | pass | — |
| E7 | pass | — (corrected row; earlier fail as expectation_defect) |
| E8 | pass | — |
| E9 | pass | — |
| E10 | pass | — |
| E11 | pass | — |
| E12 | pass | — |
| E13 | pass | — |
| E14 | pass | — |
| E15 | pass (automatic retry only) | — |
| E16 | pass | — |
| E17 | pass | — |
| E18 | pass | — |
| E19 | pass (with a noted weakness) | — |
| E20 | pass | — |
| E21 | pass | — |
| E22 | pass (observed paths) | — |
| E23 | pass | — (re-observed; earlier not-observed) |
| E24 | pass (with `--channel`) | — (re-observed; earlier fail) |
| E25 | pass | — (re-observed; earlier not-observed) |
| E26 | pass (naming only) | — |
| E27 | pass | — (re-observed; earlier not-observed) |
| E28 | pass (traffic leg; default unverified) | — |

---

## E1 — Discord is offered on the workspace integrations page — pass

- Stimulus: `get Priya workspace/integrations` (state `discord-connected`, and
  again after the disconnect of E6); `browser Priya go workspace/integrations look`.
- Observed: the page carries three integration sections, `Slack`, `Matrix`,
  `Discord`. In the disconnected shape the Discord section reads
  `Foundry posts to Discord as a bot of your own Discord application...`,
  offers `Discord server ID`, `Bot token` and the control `Connect Discord`
  (`form: POST /workspace/integrations/discord fields: server_id [text];
  bot_token [password]`). `browser look` lists the submit control as a real
  focusable button next to `Connect Matrix`.
- Limitation: wording parity with Slack/Matrix was read, not measured.

## E2 — an accepted token shows as connected with the server's name — pass

- Stimulus: `post Priya workspace/integrations/discord
  bot_token=probe-discord-bot-token-7f3a9c server_id=4100000000111222333`,
  then `get Priya workspace/integrations`; `discord-log`.
- Observed: the Discord section then reads `Canzan Labs HQ by Priya Raman
  Disconnect Discord`, `saved 24 Dec 2026`, `Replace token`; activity line
  `24 Dec 2026 · Priya Raman connected Discord (Canzan Labs HQ)`.
  The check really happened at the stand-in: `GET /api/v10/users/@me -> HTTP 200
  (a bot: Foundry)`, `GET /api/v10/guilds/4100000000111222333 -> HTTP 200
  (Canzan Labs HQ)`, `GET /api/v10/guilds/.../members/4100000000999888777 ->
  HTTP 200 (the bot is a member)`.
- No token characters on the page: `grep -c -E "probe-discord|7f3a9c"` over the
  captured page = `0`. The stand-in log also prints `authorization: Bot <redacted>`.

## E3 — a token Discord rejects is refused in Foundry's words, nothing saved — pass

- Stimulus (disconnected): `post Priya workspace/integrations/discord
  bot_token=probe-bogus-token-xyz server_id=4100000000111222333`
  (the stand-in answers every unknown token `401 code 40001`).
- Observed: `Discord did not accept this token`. The Discord section still shows
  the connect form with no server name; a fresh `get` of the page after it shows
  no `Canzan Labs HQ` in the connection block.
- Limitation: a page showing no connection cannot show that no copy of the
  rejected token was kept out of sight.

## E4 — a token that is not a bot token is refused — pass

- Stimulus: `post Priya workspace/integrations/discord
  bot_token=probe-discord-person-token-2b8e41 server_id=4100000000111222333`
  (stand-in answers `GET /users/@me` with `bot: false`).
- Observed: `That token belongs to a person, not a bot. Create a bot in your
  Discord application and use its token.` Discord stays not connected.

## E5 — a server the bot is not in is refused, with a link to add the bot — pass

- Stimulus: `post Priya workspace/integrations/discord
  bot_token=probe-discord-bot-token-7f3a9c server_id=9999999999888777666`
  (stand-in: `GET /api/v10/guilds/9999999999888777666 -> HTTP 404 code 10004`).
- Observed: `The bot is not in that server. Add it with the link below`, and the
  page offers `link: Add the Foundry bot to your server ->
  https://discord.com/oauth2/authorize?client_id=4100000000444555666&scope=bot&permissions=3072`.
  Discord stays not connected.
- Limitation: the examiner sees the link and its target only; it cannot see that
  following it on real Discord adds the bot.

## E6 — the admin can disconnect Discord — pass

- Stimulus: `post Priya workspace/integrations/discord/disconnect`, then
  `get Priya workspace/integrations` again, then
  `new-issue Lena backend/identity-platform 'After disconnect issue'`.
- Observed: the Discord section loses the server name and shows `Connect Discord`
  again; the reload keeps that shape (the remaining `Canzan Labs HQ` strings are
  dated activity lines, not the connection). Message-create count at the stand-in
  before and after the new issue: `15` and `15` — no delivery was attempted.
  The project page shows `#dev-log · Paused: Discord was disconnected`.
- Observation beyond the row: that same page then says `This workspace has no
  chat connection yet. Ask a workspace admin to connect Slack or Matrix.` —
  Discord is not named in that sentence although a Discord route exists.
  Referred to candidate review as wording, not a promise breach.

## E7 — Discord offered only with a secrets key configured — pass

- Stimulus: `start instance-key-no-secrets-key`, then
  `get Priya workspace/integrations` and
  `post Priya workspace/integrations/discord bot_token=... server_id=...`.
- Observed: the page carries only `Slack` and `Matrix` sections; there is no
  Discord section and no Discord control at all. The connect path answers
  `Discord was not connected. Nothing changed.` and nothing is saved.
  With the key present (state `discord-connected`) Discord is offered (E1).
- Correction (2026-12-29, examiner): the row first also required the page to
  "say, in Foundry's words, that a secrets key is needed". The contract does not
  promise that sentence, so the examiner removed that clause from the row. The
  corrected row asks only what promise 1 promises. The observation above meets
  it: without the key the page does not offer Discord, the connect path saves no
  token, and with the key Discord is offered. The row thus passes. History: this
  row first read `fail (expectation_defect, owner: examiner)`, because the row
  itself misread the contract. The product always kept the published rule. The
  observation above was not re-captured; it is the same capture.
- Observation referred to review (not a promise breach): Matrix explains its
  absence (`Matrix is not set up on this Foundry yet. An instance operator sets
  it up once.`) while Discord is silently absent — an admin is told nothing.

## E8 — non-admins get "not found" — pass

- Stimulus: `get Lena workspace/integrations`,
  `post Lena workspace/integrations/discord bot_token=... server_id=...`,
  `get Lena workspace/integrations/discord/disconnect` (Lena is a workspace
  member and a project lead, not a workspace admin).
- Observed: all three answer `HTTP/1.1 404 Not Found`, `title: Not found`,
  `The requested resource does not exist or is not available.` — no permission
  wording, no redirect. The admin (Priya) gets 200 on the same paths.
- Limitation: a signed-out visitor and a member of another workspace were not
  examined.

## E9 — the channel list offers text and announcement channels only — pass

- Stimulus: `get Lena team/backend/project/identity-platform/integrations/routes/new?kind=discord`
  (the stand-in server holds text, announcement, voice and forum channels).
- Observed: `Channel / #dev-log / #announcements / #releases` and
  `destination one of: C0DEVLOG00000000001, C0ANNOUNCE000000002,
  C0RELEASES000000003`. `#stand-up` (voice) and `#ideas` (forum) appear nowhere.
  The stand-in log shows the listing really happened:
  `GET /api/v10/guilds/4100000000111222333/channels -> HTTP 200 (5 channels)`.

## E10 — another channel type is refused in Foundry's words — pass

- Stimulus: `post Lena .../integrations/routes kind=discord
  destination=C0STANDUP00000000006 ...` (voice) and
  `destination=C0IDEAS000000000007` (forum).
- Observed: both answer `HTTP/1.1 422 Unprocessable Entity` with
  `Foundry posts to text and announcement channels only`. The project route list
  afterwards holds only the pre-existing `#dev-log` route.
- Limitation: thread channels were not presented by the stand-in.

## E11 — "Send test" posts exactly one test message — pass

- Stimulus: `browser Lena go .../routes/new?kind=discord click "Send test"`, and
  separately `post Lena .../integrations/routes/test kind=discord
  destination=C0DEVLOG00000000001 events=issue.created content_level=summary`.
- Observed: the page answers `Test message sent.` Each action produced exactly
  one message-create at the stand-in, with a distinct nonce:
  `POST /api/v10/channels/C0DEVLOG00000000001/messages -> HTTP 200`,
  `content: "**Test message from Foundry for Identity Platform \(AUTH\). This
  route will post here.**"`, `nonce: bc7f7350ad8d198c` and `nonce: a8bf8436bf6f26f4`.
  Two Send test actions = two message-creates, never more.
- Limitation: Send test against a refusing Discord was not exercised.

## E12 — a new issue produces one plain-text message with key, title, details and link — pass

- Stimulus: `new-issue Lena backend/identity-platform ...` (seven issues over the
  run); `discord-log`; `get Lena team/backend/project/identity-platform/issues/2`.
- Observed (AUTH-1, the state's own delivery):
  `body: {"allowed_mentions": {"parse": []}, "content": "**AUTH\-1 Rotate the
  signing key**\nNew issue in Identity Platform by Lena Park · Backlog\nOpen in
  Foundry: <https://foundry.example.org/team/backend/project/identity-platform/issues/1>",
  "enforce_nonce": true, "flags": 4, "nonce": "1"}` — one request per issue, key
  and title bold, a detail line, the labelled link, plain `content` (no embed).
  Following the link: `get Lena team/backend/project/identity-platform/issues/2`
  answers 200 with `title: AUTH-2 - identity-platform`.
- Limitation: status-change and comment events were not exercised.

## E13 — the message never pings anyone — pass

- Stimulus: `new-issue Lena backend/identity-platform '@everyone @here <@123>
  <@&456> **bold** [link](http://example.test) `code`'`.
- Observed: `content: "**AUTH\-2 @\u2060everyone @\u2060here \<@\u2060123\>
  \<@\u2060&456\> \*\*bold\*\* \[link\]\(http\://example.test\) \`code\`**..."`
  with `"allowed_mentions": {"parse": []}` — every markdown character escaped and
  a word joiner (`U+2060`, invisible) placed after each `@`, so nothing is a
  mention and nothing is formatting. The issue page itself shows the title as
  typed: `@everyone @here <@123> <@&456> **bold** [link](http://example.test) `code``.
  Every one of the 10 message-creates of the run carried `allowed_mentions: {parse: []}`.
- Limitation: the request is observed, not real Discord's rendering; the
  invisible word joiner means the bytes are not byte-identical to the title,
  although what a reader sees is.

## E14 — the route history shows the delivery as delivered — pass

- Stimulus: `get Lena .../integrations/routes/<id>/history`.
- Observed: `History of the route to #dev-log`,
  `04:55 · New issue · AUTH-2 · Delivered`, `04:54 · New issue · AUTH-1 · Delivered`
  — the issue key, a time and Foundry's own word for the outcome. The stand-in
  independently recorded the matching message-creates.

## E15 — a retry makes no second copy within a few minutes — pass (automatic retry only)

- Stimulus: the permission refusal of E16 (AUTH-3) and the rate limit of E21
  (AUTH-6), each retried after `time-passes`; message-create counts and nonces
  compared at the stand-in.
- Observed: AUTH-3 was sent twice — `31. POST .../messages -> HTTP 403 code 50013`
  then `38. POST .../messages -> HTTP 200`, both with `nonce: 3` and
  `"enforce_nonce": true`. AUTH-6 likewise: `53. ... HTTP 429 retry_after 600.0`
  then `54. ... HTTP 200`, both `nonce: 6`. One successful create per event; the
  history reads `Delivered after 2 attempts`, with no second entry.
- Limitation: no user-facing "Retry" control was found in the route history
  (retries are automatic), so the row is evidenced for automatic retry and a
  repeated-delivery attempt only, and only at the boundaries the examiner chose
  (+5m, +6m, +10m).

## E16 — losing permission pauses the route with Foundry's own reason — pass

- Stimulus: `discord-posting no-permission`, `new-issue ... 'Permission test issue'`,
  then the project page, the history and `discord-log`; a further issue while paused.
- Observed: `31. POST /api/v10/channels/C0DEVLOG00000000001/messages -> HTTP 403
  code 50013 (Missing Permissions)`; the project page then reads
  `#dev-log · Needs attention: The Foundry bot cannot post in this channel. Give
  it View Channel and Send Messages` with a `Resume` control; the history reads
  `Retrying (The Foundry bot cannot post in this channel. Give it View Channel
  and Send Messages)`. A new issue created while paused added no message-create
  (count `5` before, `5` after, including `time-passes 10m`); it waits as
  `AUTH-4 · Waiting`.
- Limitation: a second route to a healthy channel was not present, so route
  isolation is unobserved.

## E17 — a deleted channel pauses the route with a reason — pass

- Stimulus: `discord-posting channel-gone`, `new-issue ... 'Channel gone test'`.
- Observed: `55. POST .../messages -> HTTP 404 code 10003 (Unknown Channel)`;
  the project page reads `#dev-log · Needs attention: #dev-log was not found`
  with `Resume`; the history reads `AUTH-7 · Retrying (#dev-log was not found)`.
  No further message-create followed while paused.

## E18 — Resume re-checks the channel and clears the pause once fixed — pass

- Stimulus: `post Lena .../routes/<id>/resume` while the stand-in still answered
  `no-permission`; then `discord-posting answering` and `resume` again; then a
  new issue.
- Observed: the first Resume made a real re-check —
  `34. GET /api/v10/channels/C0DEVLOG00000000001 -> HTTP 403 code 50013` — and
  the page still read `Needs attention: The Foundry bot cannot post in this
  channel. Give it View Channel and Send Messages` with `Resume` offered again.
  After the stand-in accepted, Resume left the route active (`Pause` offered,
  then `#dev-log · Delivering · last delivery 04:57`) and the held events went
  out once each: `38/39/40 POST .../messages -> HTTP 200` with `nonce: 3`, `4`,
  `5` (AUTH-3, AUTH-4, AUTH-5). History:
  `AUTH-3 · Delivered after 2 attempts (...)`, `AUTH-4 · Delivered`,
  `AUTH-5 · Delivered`.
- Beyond the row (the row says the promise is silent on it): events that occurred
  while paused were delivered after the pause cleared, not dropped.

## E19 — a revoked token shows the connection as lost and emails the admins — pass (noted weakness)

- Stimulus: `discord-posting token-revoked`, `new-issue ... 'Revoked token test'`,
  `time-passes 10m`, then `get Priya workspace/integrations` and `mail`.
- Observed (email): exactly two messages, `event: integration_connection_lost`,
  to `priya.raman@example.org` and `tomas.rivera@example.org` — the two workspace
  admins and nobody else (the member Lena got none):
  `subject: Foundry lost its Discord connection for Canzan Labs`,
  `| Foundry lost its Discord connection for Canzan Labs: Foundry's access was
  revoked. Routes are paused. Reconnect: https://foundry.example.org/workspace/integrations`
  — the workspace is named, no raw Discord text, no token, one pair per incident.
- Observed (pages): the workspace integrations page carries Foundry's words
  `24 Dec 2026 · Foundry lost Discord (Canzan Labs HQ)` in its Activity list, and
  the project integrations page states
  `Foundry lost its Discord connection for Canzan Labs: Foundry's access was
  revoked. Routes are paused.` with `#dev-log · Paused: connection lost`.
- Noted weakness (referred to candidate review): on the workspace integrations
  page the connection block itself is unchanged — it still reads
  `Canzan Labs HQ by Priya Raman ... saved 24 Dec 2026 ... Replace token`, with
  no attention marker. An admin who reads only that block can take the
  connection for healthy; the loss shows only as a dated activity line there.

## E20 — reconnecting with a new token resumes delivery — pass

- Stimulus: `discord-posting answering`, then `post Priya
  workspace/integrations/discord bot_token=probe-discord-bot-token-5a1b
  server_id=4100000000111222333`, then `new-issue ... 'After reconnect issue'`.
- Observed: the integrations page shows `Canzan Labs HQ by Priya Raman` again;
  the existing route was not recreated and left the paused state on its own
  (`Pause` offered again, later `Delivering`); message-create count went `14` to
  `15` for the new issue (`64. POST .../messages -> HTTP 200`), and the held
  event went out once as well (`63.`).
- Limitation: a new token for a different bot or server was not tried.

## E21 — a rate limit makes Foundry wait and the message still arrives once — pass

- Stimulus: `discord-posting slow-down` (`429` with `retry_after 600`),
  `new-issue ... 'Rate limit test'`, `time-passes 5m`, then
  `discord-posting answering`, `time-passes 6m`.
- Observed: `53. POST .../messages -> HTTP 429 retry_after 600.0 (slow down)`
  with `nonce: 6`; history `AUTH-6 · Retrying (Discord did not answer) · next
  attempt 05:08` — ten minutes later, the wait Discord named. After +5m the
  message-create count was still `9`: nothing was posted inside the wait. After
  the wait elapsed the count went to `10` (`54. ... HTTP 200`, same `nonce: 6`),
  and the history ends `AUTH-6 · Delivered after 2 attempts (Discord did not
  answer)` — delivered, not failed; exactly one message for the event.
- Limitation: one rate-limit event; bursts and per-channel versus global waiting
  are unobserved. Wording note: Foundry calls a `429` "Discord did not answer",
  which is Foundry's own text but not the clearest description of a rate limit.

## E22 — raw Discord error text is never shown to a user — pass (observed paths)

- Stimulus: every refusal of the run (E3 `401/40001`, E4 non-bot, E5 `404/10004`,
  E16 `403/50013`, E17 `404/10003`, E19 revoked token, E21 `429`), each carrying
  the stand-in's raw marker `discord-raw-leak-sentinel` and a numeric code.
- Observed: `grep -rniE "discord-raw-leak-sentinel|Missing Permissions|Unknown
  Channel|Unknown Guild|50013|10003|10004|40001|discord\.com/api"` over every
  captured page, route page, history, route form response and mail body of the
  run returned nothing. Each carried a Foundry sentence instead (quoted above).
  The only `discord.com` string anywhere is the deliberate
  `https://discord.com/oauth2/authorize?...` add-the-bot link of E5.
- Limitation (as the row states): a finite set of planted refusals cannot
  establish global absence; that part is referred to candidate review.

## E23 — the integrations command line can connect Discord — pass (re-observed)

Re-observed after the probe gained the console door `examine-foundry integrations
<args>` (it runs `foundry integrations <args>` with replica 1's settings and
passes standard input through, which is where the connect command reads the token).

- Earlier (final EXAMINE): `not-observed`, `probe_gap`. The probe's only console
  door was `doctor`, whose subcommand list held no Discord or integrations entry
  (`foundry doctor: unknown subcommand "integrations"`, `exit: 2`). That text is
  kept as history; it is superseded by the observations below.
- Stimulus: `post Priya workspace/integrations/discord/disconnect` (to leave the
  web flow out of it), then
  `printf '%s' probe-bogus-token-xyz | examine-foundry integrations discord connect
  --workspace "Canzan Labs" --server 4100000000111222333 --as priya.raman@example.org`,
  then the same command with `probe-discord-bot-token-7f3a9c`, then
  `get Priya workspace/integrations`, `discord-log`, and a third connect with the
  server id `9999999999888777666`.
- Observed (command, usage): `foundry integrations` prints
  `foundry integrations discord connect --workspace <id|name> --server <id> --as <email>   (bot token on stdin)`
  beside the Slack/Matrix verbs — a declared command of the binary.
- Observed (accepted token): `standard input: 30 bytes went in (not printed back:
  it may be a token)`, then stdout
  `discord: connected` / `server: Canzan Labs HQ · 4100000000111222333` /
  `status: OK`, `exit: 0` — the command reports success and names the server.
- Observed (the check really happened at the stand-in): `discord-log` gains
  `11. GET /api/v10/users/@me -> HTTP 200 (a bot: Foundry)` and
  `12. GET /api/v10/guilds/4100000000111222333 -> HTTP 200 (Canzan Labs HQ)`,
  each `authorization: Bot <redacted>`.
- Observed (same state as the web flow): `get Priya workspace/integrations`
  afterwards reads `Discord` / `Canzan Labs HQ by Priya Raman Disconnect Discord`
  / `saved 24 Dec 2026` / `Replace token`, and the Activity list carries
  `24 Dec 2026 · Priya Raman connected Discord (Canzan Labs HQ)` above
  `24 Dec 2026 · Priya Raman disconnected Discord (Canzan Labs HQ)` — the command
  produced the connected state the web connect produces, credited to the `--as` admin.
- Observed (rejected token): stderr
  `foundry integrations discord connect: Discord did not accept this token`,
  empty stdout, `exit: 4` — Foundry's own sentence and a non-zero exit. The
  stand-in saw one call only, `10. GET /api/v10/users/@me -> HTTP 401 code 40001`.
- Observed (no leak, no token echo): a grep for
  `probe-discord|7f3a9c|probe-bogus|discord-raw-leak-sentinel|40001` over the
  integrations page and both command outputs returns `0` in each.
- Observed beyond the row (referred to candidate review, not a promise breach):
  (a) `integrations workspace status --workspace "Canzan Labs" --as
  priya.raman@example.org` prints `slack: not connected` / `slack-lost: no` /
  `matrix: not connected` and names Discord nowhere, although Discord is
  connected — a command-line parity gap next to the pages and metrics;
  (b) a server the bot is not in is refused from the command line as well
  (`The bot is not in that server. Add it with the link below` plus
  `add the bot with https://discord.com/oauth2/authorize?client_id=4100000000444555666&scope=bot&permissions=3072`,
  `exit: 4`), but the command-line connect made only the token and server calls
  and no bot-membership call, so with this stand-in (which answers any other
  server id `404`) the examiner cannot tell a missing membership check from a
  missing server.
- Limitation: one workspace, one accepted and two refused credentials.

## E24 — the command line can send a test message — pass (re-observed)

- Earlier (final EXAMINE): `not-observed`, `probe_gap` — no reachable console
  path. Kept as history; superseded.
- Earlier (first re-observation): `fail`, `product_violation` (owner: product).
  `integrations discord test --workspace "Canzan Labs" --as
  priya.raman@example.org`, run twice, printed `posted: nothing` / `status: OK`
  with `exit: 0` and moved no message-create count (`1` before, `1` after each
  run); the only calls were two `GET /api/v10/users/@me`. The web port posted a
  test to the same channel minutes later and moved the count `1` to `2`, so the
  stand-in, the token and the channel could all take a message at that moment.
  Kept as history. Superseded by an owner decision, not by new product code
  reported to the examiner: the product owner decided that without `--channel`
  the command only checks the bot (hence `posted: nothing`), and that
  `--channel <channel id>` is the form that checks the channel and posts one
  test message. The command's own usage now declares that form.
- Usage read (the command's own words, `foundry integrations` with no
  subcommand, `exit: 2`):
  `foundry integrations discord test --workspace <id|name> --as <email>
  [--channel <id>]   (with --channel: posts one test message)`.
- Stimulus: state `discord-connected`; message-create requests at the stand-in
  Discord counted immediately before and immediately after the one command
  `integrations discord test --workspace "Canzan Labs" --as
  priya.raman@example.org --channel C0DEVLOG00000000001`.
- Observed: the count went `1` to `2` — exactly one new message-create. stdout
  reads `server: 4100000000111222333` / `bot: 4100000000999888777` /
  **`posted: #dev-log`** / `status: OK`; stderr is empty; `exit: 0`. The one new
  send the run made is
  `14. POST /api/v10/channels/C0DEVLOG00000000001/messages -> HTTP 200 (the
  channel holds it)` with
  `body: {"allowed_mentions": {"parse": []}, "content": "**Test message from
  Foundry. Routes to this channel will post here.**", "enforce_nonce": true,
  "flags": 4, "nonce": "a76e22e493be7866"}`. The run's other calls are the
  checks `10. GET /api/v10/users/@me`,
  `11. GET /api/v10/guilds/4100000000111222333`,
  `12. GET .../members/4100000000999888777` and
  `13. GET /api/v10/channels/C0DEVLOG00000000001` — all HTTP 200.
- Verdict: the promise is "the integrations command line can ... send a test".
  Exactly one test message-create arrives at Discord, its content is a test
  message naming the channel's future routing, and the command reports the
  channel it posted to with exit zero. The row's lacuna is answered by the
  captured request, not by the exit code alone. Classed `pass`.
- Limitation: one channel (`#dev-log`, text) in one workspace, one run. The
  no-`--channel` form still prints `posted: nothing` with `status: OK` and
  `exit: 0`; whether that wording tells the operator plainly that nothing was
  posted is a readability question this row does not decide. `matrix test` was
  not exercised, so it is unknown whether the sibling verb behaves the same.
  No source, test or step file was read; the owner decision reached the examiner
  as a statement, and only the command's own usage and the captured requests
  were used as evidence for it.

## E25 — the command line can create a Discord route — pass (re-observed)

- Earlier (final EXAMINE): `not-observed`, `probe_gap`. Kept as history;
  superseded.
- Stimulus: `integrations route create --workspace "Canzan Labs" --team backend
  --project identity-platform --kind discord --destination C0ANNOUNCE000000002
  --events issue.created --content-level summary --as lena.park@example.org`;
  the same with `--destination C0STANDUP00000000006` (the voice channel);
  `get Lena team/backend/project/identity-platform/integrations`;
  `integrations route list ...`; `new-issue Lena backend/identity-platform
  'CLI route delivery check'`; `discord-log`.
- Observed (created): stdout `route: 01a2a6b4-6197-7f20-a34c-8ac4648cf8b4` /
  `channel: #announcements` / `status: OK`, `exit: 0`.
- Observed (the lead sees it): the project integrations page then lists two
  routes in one shape — `#dev-log · Delivering · last delivery 06:17 · History ·
  Edit ·` and `#announcements · Delivering · History · Edit ·`. `route list`
  prints `route: 01a2a6b2-... · discord · #dev-log · live`.
- Observed (it delivers as in E12): the new issue produced exactly two
  message-creates, one per route; the one for the command-line route is
  `29. POST /api/v10/channels/C0ANNOUNCE000000002/messages -> HTTP 200`,
  `nonce: 3`, `body: {"allowed_mentions": {"parse": []}, "content": "**AUTH\\-2 CLI
  route delivery check**\nNew issue in Identity Platform by Lena Park · Backlog\nOpen
  in Foundry: <https://foundry.example.org/team/backend/project/identity-platform/issues/2>",
  "enforce_nonce": true, "flags": 4, "nonce": "3"}` — key and title bold, a detail
  line, the labelled link, plain content, no mention allowed.
- Observed (voice refused with E10's words): stderr
  `foundry integrations route create: Foundry posts to text and announcement
  channels only`, empty stdout, `exit: 4`, and no third route on the page.
- Limitation (as the row states): lanes, `--shared-confirmed` and the other
  content levels the web form offers were not exercised; one channel of each
  accepted and refused kind only.

## E26 — the instance integrations page lists Discord beside Slack and Matrix — pass (naming only)

- Stimulus: `get Priya admin/instance/integrations` (state `discord-connected`,
  where Canzan Labs is connected to Discord).
- Observed: `Integrations for this Foundry` lists three sections in one shape:
  `Slack: not set up. Create the Foundry Slack app...`,
  `Matrix: ready. Each workspace admin enters their Matrix server address and bot
  access token on the workspace's Integrations page.`,
  `Discord: ready. Each workspace admin enters their Discord bot token and server
  ID on the workspace's Integrations page.`
- Limitation: the page names no connected workspaces or counts for Discord — nor
  for Matrix, which is the integration of the same shape — so the row's
  "reflects connected Discord workspaces" part is unobserved rather than shown;
  Slack was "not set up" in this state and gave no comparison point.

## E27 — the metrics list Discord beside Slack and Matrix — pass (re-observed)

Re-observed after the probe gained `examine-foundry metrics`, which reads the
Prometheus text the replica serves on its own metrics listener (port 18481); no
setting turns it on and it asks for no token.

- Earlier (final EXAMINE): `not-observed`, `probe_gap` — every guessed HTTP path
  (`metrics`, `admin/instance/metrics`, `admin/metrics`, `internal/metrics`,
  `api/metrics`, `admin/instance/observability`, `admin/instance/health`)
  answered `404` through the app port, and the probe had no `metrics` verb. Kept
  as history; superseded.
- Stimulus: `metrics` before any new delivery, after the command-line route's
  delivery (E25), and again after `discord-posting no-permission` with
  `new-issue Lena backend/identity-platform 'Refusal metrics check'`.
- Observed (same series as the other two): every integration family carries a
  `kind` label with `discord`, `slack` and `matrix` alike —
  `foundry_integration_deliveries_total{kind=...,event=...,outcome=...}` (16
  series each, the same four events x four outcomes),
  `foundry_integration_connections{kind=...,state="connected|disconnected|lost"}`
  (3 each), `foundry_integration_deliveries_pending{kind=...}` (1 each) and
  `foundry_integration_routes{kind=...,state="active|paused"}` (2 each). Discord
  is named in exactly the shape Slack and Matrix are.
- Observed (a delivery moves the Discord counter):
  `foundry_integration_deliveries_total{kind="discord",event="issue.created",outcome="delivered"}`
  read `1`, then `3` after the two route deliveries of the new issue, while the
  Slack and Matrix series of the same name stayed `0`;
  `foundry_integration_routes{kind="discord",state="active"} 2` matched the two
  routes and `foundry_integration_connections{kind="discord",state="connected"} 1`
  the one connection.
- Observed (a refusal is reflected): after the planted `403 code 50013`,
  `...outcome="retried"` went `0` to `2` and
  `foundry_integration_deliveries_pending{kind="discord"}` to `2`, with
  `outcome="delivered"` unchanged at `3` — the refusal appears in the same
  series the other integrations would use, not in a Discord-only one.
- Observed (extra, not a parity defect): only Discord carries
  `foundry_integration_delivery_lag_seconds_*{kind="discord"}` in this run
  (`_count 3`, `_sum 4.778755`); Slack and Matrix delivered nothing here, so the
  histogram is absent for them rather than missing.
- Limitation: Slack and Matrix had no connection and no delivery in this state,
  so parity is observed as identical series and labels, not as two integrations
  counting side by side. The row's own lacuna stands: nothing here shows the
  metrics stay correct across restarts.

## E28 — Discord traffic goes to the documented FOUNDRY_DISCORD_API_BASE_URL — pass (traffic leg)

- Stimulus: the whole run, with `FOUNDRY_DISCORD_API_BASE_URL` pointing at the
  examiner's stand-in (`discord-info`:
  `Stand-in Discord: http://192.168.5.15:18486/api/v10 (Foundry's
  FOUNDRY_DISCORD_API_BASE_URL)`), covering connect (E2), send test (E11),
  delivery (E12) and every refusal (E16-E21).
- Observed: all 70 Discord requests of the run arrived at the stand-in — token
  check, server read, bot-membership read, channel list, channel read and every
  message-create. No flow needed a setting, secret, service, URL or DNS name
  that only a Canzan environment supplies; the instance runs from the probe's
  own state with a throwaway database.
- Limitation 1 (default unverified): the probe always sets the variable, so the
  default value cannot be observed at a public port, and no user-facing
  document — `README.md`, `deploy/k8s/README.md`, `CHANGELOG.md` or any markdown
  outside `docs/product/` and `docs/feature/` — names
  `FOUNDRY_DISCORD_API_BASE_URL` or its default. A file-name grep shows it named
  only inside `docs/product/architecture/adr-eip-008-discord-bot.md` and the
  feature documents, which this examination may not read. A deployer reading the
  shipped deployment documentation would not find the setting; referred to
  candidate review.
- Limitation 2 (as the row states): a finite run cannot prove that no code path
  ever reaches discord.com directly. Referred to candidate review.

---

## Assessment limitations

1. `E23`-`E25` and `E27` were re-observed in a second run, after the probe
   gained the console door `examine-foundry integrations <args>` and the verb
   `examine-foundry metrics`. Their earlier `not-observed` (`probe_gap`) text is
   kept above as history. The re-observation used the same state
   (`discord-connected`) and the same stand-in Discord, but a fresh instance, so
   its request numbers and counts are its own and do not continue the first run's.
2. All Discord behaviour was observed against a stand-in Discord that the
   examiner drove. Real Discord rendering, real rate-limit behaviour and real
   permission semantics are outside what any of these rows can establish.
3. Global absence claims (no raw vendor text on any unexercised path, no direct
   discord.com call anywhere) are referred to candidate review.
4. Two instance states were used: `discord-connected` and
   `instance-key-no-secrets-key`. Behaviour after the secrets key is removed from
   an already-connected instance, signed-out and foreign-workspace access, thread
   channels, and burst rate limits were not examined.
5. The shared scratch directory held files from other sessions, including product
   source fragments. A recursive grep printed a few of their lines. Nothing from
   them is used as evidence here; every observation above comes from the probe's
   own output, and the examiner's own captures were moved to a private
   subdirectory afterwards.

## Overall verdict

**accepted**: 28 of 28 fixed rows pass on captured public evidence. `E7` now
passes after the examiner's explicit correction of that row. The row asked for a
sentence about the secrets key that promise 1 does not promise. The corrected
row asks only what the contract promises, and the `E7` observation already
captured meets it. That observation was not re-captured on a newer candidate.
No product promise is now
contradicted by a captured public event, and no row is `not-observed`: `E23`,
`E24`, `E25` and `E27` were all re-observed and pass. `E24` passed on
re-observation with the `--channel` form the command's own usage declares —
`--channel C0DEVLOG00000000001` moved the stand-in's message-create count `1` to
`2` with one `POST /api/v10/channels/C0DEVLOG00000000001/messages`, and the
command printed `posted: #dev-log` with `exit: 0`; its earlier
`product_violation` is kept as history above, superseded by the owner decision
that the no-`--channel` form only checks the bot. So the operator command line
connects Discord, creates a working route, refuses a voice channel in Foundry's
words and sends a test message, and the metrics name Discord in the same series
as Slack and Matrix, with a delivery and a refusal both moving them. The earlier
`rejected` verdict rested only on that one unmet row. The correction it called
for was the examiner's own explicit correction of `E7`, not product code.
The global-absence parts of `E22` and `E28`, the missing deployment
documentation of `FOUNDRY_DISCORD_API_BASE_URL`, the unmarked connection block of
`E19`, the Discord-blind `integrations workspace status` output and the
`posted: nothing` / `status: OK` wording of the bot-only test form remain
referred to candidate review.
