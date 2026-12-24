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
| E7 | fail | expectation_defect (owner: examiner) — product follows the published rule |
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
| E23 | not-observed | probe_gap (owner: evidence-capture owner) |
| E24 | not-observed | probe_gap (owner: evidence-capture owner) |
| E25 | not-observed | probe_gap (owner: evidence-capture owner) |
| E26 | pass (naming only) | — |
| E27 | not-observed | probe_gap (owner: evidence-capture owner) |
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

## E7 — Discord offered only with a secrets key configured — fail (expectation_defect, owner: examiner)

- Stimulus: `start instance-key-no-secrets-key`, then
  `get Priya workspace/integrations` and
  `post Priya workspace/integrations/discord bot_token=... server_id=...`.
- Observed: the page carries only `Slack` and `Matrix` sections; there is no
  Discord section and no Discord control at all. The connect path answers
  `Discord was not connected. Nothing changed.` and nothing is saved.
  With the key present (state `discord-connected`) Discord is offered (E1).
- Correction: the promise says only "Discord is offered only when Foundry has
  its secrets key configured", and the product keeps that rule exactly. The
  fixed row additionally required the page to "say, in Foundry's words, that a
  secrets key is needed"; the contract does not promise that sentence. The row
  misreads the contract, so it is recorded as `expectation_defect` and its text
  is kept unchanged.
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

## E23 — the integrations command line can connect Discord — not-observed (probe_gap)

- Stimulus: `doctor --help`, `doctor integrations`, `doctor discord connect --help`.
- Observed: `foundry doctor: unknown subcommand "integrations"` /
  `unknown subcommand "discord"`, `exit: 2`, and the printed subcommand list is
  `backup-verify, restore-comment, list-deleted-projects, restore-project,
  provision-workspace, grant-super-admin, list-workspaces, list-users, set-role,
  set-owner, export-workspace, verify-export, reset-password, add-test-user,
  rotate-secrets` — no Discord or integrations entry.
- The probe's only console door is `examine-foundry doctor <args>`, which runs
  `foundry doctor <args>`. If the integrations command line lives elsewhere in
  the binary, no public verb of the probe reaches it. Missing evidence, not an
  observed product failure: the evidence-capture owner must expose the declared
  command before this row can be judged.

## E24 — the command line can send a test message — not-observed (probe_gap)

- Same stimulus and the same reason as E23: no reachable console path to a
  Discord send-test. No message-create attributable to a command line appears in
  the stand-in log.

## E25 — the command line can create a Discord route — not-observed (probe_gap)

- Same stimulus and the same reason as E23. The web route creation and its voice
  refusal were observed instead (E9, E10, E12); that says nothing about the
  command line.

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

## E27 — the metrics list Discord beside Slack and Matrix — not-observed (probe_gap)

- Stimulus: `get Priya metrics`, `admin/instance/metrics`, `admin/metrics`,
  `internal/metrics`, `api/metrics`, `admin/instance/observability`,
  `admin/instance/health`.
- Observed: every one answers `HTTP/1.1 404 Not Found` (`healthz` answers 200
  but is a plain health check, not metrics). The probe exposes no `metrics`
  verb — `examine-foundry metrics` only prints the usage text, which lists no
  such subcommand.
- No metrics surface was reachable from this probe, so nothing can be said about
  Discord series. Evidence-capture owner.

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

1. `E23`-`E25` and `E27` have no reachable public surface through this probe;
   they are missing evidence, not product failures, and are owned by the
   evidence-capture owner.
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

**rejected on evidence, not on observed product behaviour**: 23 of 28 rows pass
on captured public evidence; one row (`E7`) fails as an `expectation_defect` the
examiner owns, and four rows (`E23`, `E24`, `E25`, `E27`) are `not-observed`
because the probe exposes no public surface for the operator command line or the
metrics endpoint. No `product_defect` was observed in any exercised flow. The
promise cannot be judged complete until the command-line and metrics surfaces are
observable.
