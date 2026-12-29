# Discord integration — public expectations (fixed before acceptance design)

Owner: source-blind examiner. Status: FIXED. Recorded before any acceptance test
or product code exists. No runtime evidence is expected or supplied at this
stage; absence of evidence here is normal and is not a verdict.

These expectations are written only from the user words of the promise. They
name no file, module, table, type or function. Each one is a claim a user can
see at a public port: a web page, a CLI command, an outbound HTTP request
arriving at a stand-in Discord that the examiner runs, an email, or the metrics
endpoint.

Rules that hold for the whole set:

- A fixed row is never reworded or dropped at final EXAMINE. If a row itself
  turns out to misread the contract, it is corrected explicitly and recorded as
  `expectation_defect`, with the earlier text kept.
- `--blocking yes` unless marked otherwise. `--isolated no` unless marked
  otherwise.
- "Stand-in Discord" means an HTTP service the examiner starts in its own
  scratch, which Foundry reaches because `FOUNDRY_DISCORD_API_BASE_URL` points
  at it. The examiner reads the requests it receives and chooses the replies it
  returns (accept, reject, 403, 404, 429, delay).
- Every row carries a lacuna: what a passing oracle of this promise still does
  not see from the user's point of view.

---

## 1. Connect (workspace admin)

### E1 — Discord is offered on the workspace integrations page
- **Promise**: 1 ("on the workspace integrations page there is a Discord option").
- **Stimulus**: a workspace admin opens the workspace integrations page.
- **Expected observation**: the page names Discord as an available integration,
  next to Slack and Matrix, with a control that starts connecting it.
- **How observed**: `examine-foundry get <admin viewer> <workspace integrations path>`
  for the served text, and `examine-foundry browser <admin viewer> go <path> look`
  for what a sighted user sees.
- **Lacuna**: the presence of an option does not show that the control leads to a
  working connect flow, nor that the wording matches the other two integrations.

### E2 — A token Discord accepts, for a server the bot is in, shows as connected with the server's name
- **Promise**: 1 ("the page shows Discord as connected, with the server's name").
- **Stimulus**: the admin submits a bot token and a server ID on the connect
  page, while the stand-in Discord accepts the token, reports it as a bot, and
  reports the bot as a member of that server under a known name
  (for example `Backend Guild`).
- **Expected observation**: the integrations page afterwards shows Discord as
  connected and shows that server name. No token characters appear anywhere on
  the page.
- **How observed**: `examine-foundry post <admin viewer> <connect path> token=... server=...`,
  then `get` and `browser ... look` on the integrations page; and the request log
  of the stand-in Discord, to confirm the check was actually made against it.
- **Lacuna**: does not show what happens when Discord reports a different name
  later, nor that the stored token is protected at rest, nor that the name shown
  is the server's current name rather than a value typed by the admin.

### E3 — A token Discord rejects is refused in Foundry's words and nothing is saved
- **Promise**: 1 ("refused with a message that Discord did not accept the token,
  and nothing is saved").
- **Stimulus**: the admin submits a token while the stand-in Discord answers
  with an authentication failure.
- **Expected observation**: the page states, in Foundry's own words, that
  Discord did not accept the token. The integrations page still shows Discord as
  not connected, both immediately and after a reload. No server name appears.
- **How observed**: `post` the connect form, read the response, then `get` the
  integrations page again in a second request to confirm nothing persisted.
- **Lacuna**: a page that shows "not connected" does not show that no copy of the
  rejected token was kept anywhere a user cannot see.

### E4 — A token that is not a bot token is refused
- **Promise**: 1 ("a token that is not a bot token is refused").
- **Stimulus**: the admin submits a credential that the stand-in Discord
  identifies as a non-bot (user) credential.
- **Expected observation**: the connect attempt is refused with a message that
  explains a bot token is required. Discord stays not connected.
- **How observed**: `post` the connect form against that stand-in reply; read the
  response text and re-`get` the integrations page.
- **Lacuna**: the promise does not say how Foundry tells the two apart, so this
  row cannot show the refusal is right for every non-bot credential shape, only
  for the one presented.

### E5 — A server the bot is not in is refused, with a link to add the bot
- **Promise**: 1 ("refused with a message that the bot is not in that server,
  plus a link to add the bot").
- **Stimulus**: the admin submits a valid bot token with a server ID that the
  stand-in Discord reports the bot is not a member of.
- **Expected observation**: the page states that the bot is not in that server,
  and offers a link that a user can follow to add the bot to it. Discord stays
  not connected.
- **How observed**: `post` the connect form; read the response for the sentence
  and for a link; `browser ... look` to confirm the link is reachable to a user.
- **Lacuna**: the examiner can see that a link is present and where it points,
  but cannot see that following it on real Discord actually adds the bot.

### E6 — The admin can disconnect Discord
- **Promise**: 1 ("the admin can disconnect Discord").
- **Stimulus**: with Discord connected (E2), the admin uses the disconnect
  control.
- **Expected observation**: the integrations page then shows Discord as not
  connected, and the server name is gone. A later page load still shows it
  disconnected.
- **How observed**: `post` the disconnect control, then `get` and `browser look`
  the integrations page; and confirm no further delivery is attempted at the
  stand-in Discord when an issue is created afterwards.
- **Lacuna**: does not show what happened to routes that pointed at that server,
  nor whether the token was destroyed rather than merely hidden.

### E7 — Discord is offered only when Foundry has its secrets key configured
- **Promise**: 1 ("Discord is offered only when Foundry has its secrets key
  configured").
- **Stimulus**: the admin opens the workspace integrations page on an instance
  started without a secrets key, and on one started with it.
- **Expected observation**: without the key, the page does not offer Discord, and
  the connect path cannot be used to save a token. With the key, Discord is
  offered (E1).
- **Correction (2026-12-29, examiner)**: this row first also asked that the page
  "says, in Foundry's words, that a secrets key is needed". That clause is
  removed. The contract does not promise that sentence. Promise 1 says only that
  Discord is offered when Foundry has its secrets key configured.
- **How observed**: two probe runs, one state with the key absent and one with it
  present (`examine-foundry start <state>` / `rotate-secrets` as the available
  states allow); `get` the integrations page and `post` the connect path in both.
- **Lacuna**: cannot show what happens to an already-connected Discord if the key
  is removed afterwards. `--isolated yes` (needs its own instance state).

### E8 — Non-admins get "not found" for the connect page
- **Promise**: 1 ("non-admins cannot reach the connect page (they get 'not found')").
- **Stimulus**: a signed-in non-admin member of the workspace, and a project lead
  who is not a workspace admin, each request the Discord connect page and the
  connect submit path.
- **Expected observation**: both get a not-found response, not a permission
  message and not a redirect that reveals the page exists.
- **How observed**: `examine-foundry get <non-admin viewer> <connect path>` and
  `post <non-admin viewer> <connect path> ...`; compare with the admin's result.
- **Lacuna**: tells nothing about a signed-out visitor or a member of a different
  workspace, and nothing about any other Discord path.

---

## 2. Route and deliver (project lead)

### E9 — The channel list offers the server's text and announcement channels
- **Promise**: 2 ("chosen from a list of the server's text and announcement channels").
- **Stimulus**: a project lead creates a route from a project to Discord, while
  the stand-in Discord reports a server holding text, announcement, voice, forum
  and thread channels.
- **Expected observation**: the choice offered to the lead contains the text and
  announcement channels by their names, and contains none of the voice, forum or
  thread channels.
- **How observed**: `get` the route-creation page and read the offered options;
  `browser <lead viewer> go <path> look` and `choose <list name> <option>`.
- **Lacuna**: does not show behaviour when the server has many channels, is
  empty, or changes its channels between listing and choosing.

### E10 — Another channel type is refused in Foundry's words
- **Promise**: 2 ("other channel types ... are refused with a message that
  Foundry posts to text and announcement channels only").
- **Stimulus**: the lead submits a route naming a voice (and separately a forum,
  and a thread) channel of that server.
- **Expected observation**: the route is not created, and the message says
  Foundry posts to text and announcement channels only.
- **How observed**: `post <lead viewer> <route path> channel=<voice channel id>`
  and read the response; then `get` the route list to confirm no route exists.
- **Lacuna**: cannot show the refusal for a channel type the stand-in did not
  present, nor for a channel whose type changes after the route is created.

### E11 — "Send test" posts exactly one test message
- **Promise**: 2 ("'Send test' posts one test message").
- **Stimulus**: the lead uses Send test on a Discord route.
- **Expected observation**: exactly one message-create request arrives at the
  stand-in Discord for that channel, its content is a plain-text Foundry test
  message, and the page confirms the test was sent.
- **How observed**: count message-create requests in the stand-in Discord log
  before and after the one action; read their bodies; read the page response.
- **Lacuna**: one successful test says nothing about what Send test reports when
  the post fails.

### E12 — A new issue produces one plain-text message with key, title, details and a link
- **Promise**: 2 ("one plain-text message appears in the channel: the issue key
  and title in bold, detail lines, and an 'Open in Foundry' link").
- **Stimulus**: an issue is created in the routed project
  (`examine-foundry new-issue <viewer> <team>/<project> <title>`).
- **Expected observation**: exactly one message-create request reaches the
  stand-in Discord for that channel. Its text carries the issue key and the
  title, marked bold; carries detail lines about the issue; and carries a link
  labelled "Open in Foundry" that points at that issue in this Foundry instance.
  It is plain text, not an embed-only payload with empty content.
- **How observed**: capture the request body at the stand-in Discord and read it;
  follow the link with `examine-foundry get <viewer> <path>` to confirm it
  reaches the issue.
- **Lacuna**: shows one issue in one project; does not show status-change or
  comment events, which the promise's opening context mentions but whose Discord
  wording it does not state.

### E13 — The message never pings anyone, whatever the title contains
- **Promise**: 2 ("text such as @everyone, @here, <@123> or markdown in an issue
  title is shown literally and mentions nobody").
- **Stimulus**: issues are created whose titles contain, separately,
  `@everyone`, `@here`, `<@123>`, `<@&456>`, and markdown such as
  `**bold** [link](http://example.test) `code``.
- **Expected observation**: for each, the message that arrives shows that text as
  the user typed it, and the request carries an explicit instruction that no
  mention of any kind is allowed, so that a reader of the channel is not pinged.
  No title text is interpreted as formatting or as a mention.
- **How observed**: create each issue with `new-issue`, read each resulting
  request body at the stand-in Discord, and compare the title bytes and the
  allowed-mentions field.
- **Lacuna**: the examiner reads the request Foundry sends; it cannot see how
  real Discord renders it, so "mentions nobody" is observed as the suppression
  Foundry asks for, not as a silent phone.

### E14 — The route history shows the delivery as delivered
- **Promise**: 2 ("the route history shows the delivery as delivered").
- **Stimulus**: after E12, the lead opens the route's history.
- **Expected observation**: the history lists that delivery for that issue and
  shows it as delivered, in Foundry's words, with a time.
- **How observed**: `get <lead viewer> <route history path>` and
  `browser <lead viewer> go <path> look`.
- **Lacuna**: a delivered label is Foundry's own claim; it is trustworthy here
  only because the stand-in Discord independently recorded the request.

### E15 — A retry does not make a second copy within a few minutes
- **Promise**: 2 ("a retry never makes a second copy of the same message within
  a few minutes").
- **Stimulus**: the same delivery is retried (through the route's retry control,
  and by a repeated event) while the stand-in Discord still holds the first
  message, within a few minutes of it.
- **Expected observation**: the channel still holds exactly one message for that
  issue event. No second message-create request creates a duplicate.
- **How observed**: count message-create requests for that channel at the
  stand-in Discord across the retry; `examine-foundry time-passes <N>m` to move
  inside and past the window and count again.
- **Lacuna**: "a few minutes" is not a stated number, so this row can only show
  the behaviour at the boundaries the examiner picks; it cannot establish the
  intended window.

---

## 3. Refusals and recovery

### E16 — Losing permission to post pauses the route with Foundry's own reason
- **Promise**: 3 ("the route is paused with a reason in Foundry's own words (for
  example that the bot cannot post in this channel and needs View Channel and
  Send Messages)").
- **Stimulus**: the stand-in Discord answers the next message-create for that
  channel with a permission refusal; then an issue is created.
- **Expected observation**: the route shows as paused, and the reason shown to
  the lead says, in Foundry's words, that the bot cannot post in this channel and
  names View Channel and Send Messages. No further message-create requests arrive
  for that channel while paused.
- **How observed**: `new-issue`, then `get`/`browser look` the route page; and the
  stand-in Discord log over the following minutes and after `time-passes`.
- **Lacuna**: does not show whether other routes to other channels keep working,
  unless that is captured as well.

### E17 — A deleted channel pauses the route with a reason
- **Promise**: 3 ("or the channel is deleted, the route is paused with a reason").
- **Stimulus**: the stand-in Discord reports that channel as gone; then an issue
  is created.
- **Expected observation**: the route shows as paused with a reason, in Foundry's
  words, that the channel no longer exists. Deliveries stop.
- **How observed**: as E16.
- **Lacuna**: cannot distinguish a deleted channel from one the bot can no longer
  see, which may be the same signal from Discord.

### E18 — Resume re-checks the channel and clears the pause once fixed
- **Promise**: 3 ("Resume re-checks the channel and clears it once fixed").
- **Stimulus**: with the route paused (E16), the lead uses Resume twice: once
  while the stand-in Discord still refuses, and once after it accepts again.
- **Expected observation**: the first Resume leaves the route paused and shows
  the reason again. After the stand-in accepts, Resume clears the pause, the
  route shows as active, and a following new issue delivers one message.
- **How observed**: `post` Resume, read the page, inspect the stand-in log for the
  re-check request; repeat after flipping the stand-in; then `new-issue` and
  count messages.
- **Lacuna**: does not show whether events that occurred while paused are
  delivered, dropped or summarised — the promise does not say.

### E19 — A revoked token or a removed bot shows the connection as lost and emails the admins
- **Promise**: 3 ("the Discord connection is shown as lost and the workspace
  admins get an email").
- **Stimulus**: the stand-in Discord starts rejecting the token (and, separately,
  reports the bot as no longer a member of the server); then an issue is created.
- **Expected observation**: the workspace integrations page shows the Discord
  connection as lost, in Foundry's words. An email reaches every workspace admin
  (and no one else) saying the Discord connection needs attention, naming the
  workspace, with no raw Discord text and no token.
- **How observed**: `get`/`browser look` the integrations page; `examine-foundry mail`
  for the recipients and the body, after `time-passes` if the send is deferred.
- **Lacuna**: cannot show that only one email is sent per incident rather than one
  per failed delivery, unless the count is captured over several events.

### E20 — Reconnecting with a new token resumes delivery
- **Promise**: 3 ("reconnecting with a new token resumes").
- **Stimulus**: after E19, the admin connects again with a token the stand-in
  Discord accepts; then an issue is created in the routed project.
- **Expected observation**: the integrations page shows Discord connected again
  with the server name, the existing route works without being recreated, and one
  message arrives for the new issue.
- **How observed**: `post` the connect form, `get` the integrations page and the
  route page, `new-issue`, and count messages at the stand-in Discord.
- **Lacuna**: does not show what happens if the new token belongs to a different
  bot or a different server than the routes assume.

### E21 — A rate-limit answer makes Foundry wait and retry, and the message still arrives once
- **Promise**: 3 ("if Discord says to slow down (rate limit), Foundry waits and
  retries, and the message still arrives once").
- **Stimulus**: the stand-in Discord answers the first message-create with a
  rate-limit refusal that names a wait, then accepts.
- **Expected observation**: Foundry does not post again before that wait has
  passed, then posts again, and the channel ends with exactly one message for
  that issue. The user-facing route history ends as delivered, not failed.
- **How observed**: record request arrival times at the stand-in Discord, use
  `examine-foundry time-passes <N>m` to let the wait elapse, count the resulting
  messages, and read the route history.
- **Lacuna**: one rate-limit event does not show the behaviour under a burst, nor
  that the wait is honoured per channel rather than globally.

### E22 — Raw Discord error text is never shown to a user
- **Promise**: 3 ("raw Discord error text is never shown").
- **Stimulus**: every refusal above (E3, E4, E5, E16, E17, E19, E21) is produced
  with a stand-in Discord reply carrying a distinctive raw marker, both as a JSON
  error body and as an HTML body, plus a numeric Discord error code.
- **Expected observation**: no page, route history entry, CLI output or email
  shown in those scenarios contains that marker, the Discord error code, or a
  Discord URL. Each carries a Foundry sentence instead.
- **How observed**: search every captured page body, CLI output and mail body for
  the planted marker string and code.
- **Lacuna**: a finite set of planted refusals cannot establish that no raw text
  ever leaks on an unexercised path; this row is evidence for the paths observed,
  not a global absence proof. Global absence belongs to candidate review.

---

## 4. Operator parity

### E23 — The integrations command line can connect Discord
- **Promise**: 4 ("the integrations command line can connect Discord").
- **Stimulus**: an operator runs the integrations command line to connect Discord
  with a token and a server ID.
- **Expected observation**: the command reports success naming the server, the
  check is seen at the stand-in Discord, and the workspace integrations page then
  shows Discord connected. A rejected token makes the command fail with a Foundry
  message and a non-zero exit.
- **How observed**: the declared console command through the probe; then `get`
  the integrations page to confirm the same state the web flow produces.
- **Lacuna**: the probe admits only declared console scripts; a command the
  candidate does not declare cannot be observed here, which would itself be an
  `observation_gap` to name.

### E24 — The command line can send a test message
- **Promise**: 4 ("send a test").
- **Stimulus**: the operator runs the command line's Discord send-test.
- **Expected observation**: exactly one test message-create request arrives at the
  stand-in Discord, and the command reports it sent; exit code zero.
- **How observed**: count requests at the stand-in Discord around the one command;
  read stdout, stderr and the exit code.
- **Lacuna**: exit zero alone would not establish delivery; only the captured
  request does.

### E25 — The command line can create a Discord route
- **Promise**: 4 ("create a Discord route").
- **Stimulus**: the operator creates a project-to-channel Discord route from the
  command line; then an issue is created in that project.
- **Expected observation**: the route appears on the project's route page as the
  lead sees it, and the new issue produces one message as in E12. A voice channel
  is refused with the same message as E10.
- **How observed**: run the command, `get` the route page, `new-issue`, read the
  stand-in Discord log.
- **Lacuna**: does not show that every field the web form offers is reachable
  from the command line.

### E26 — The instance integrations page lists Discord beside Slack and Matrix
- **Promise**: 4 ("the instance integrations page ... list Discord alongside
  Slack and Matrix").
- **Stimulus**: an instance operator opens the instance integrations page.
- **Expected observation**: the page names Discord as a kind of integration in
  the same list and the same shape as Slack and Matrix, and reflects connected
  Discord workspaces.
- **How observed**: `examine-foundry get <operator viewer> admin/instance/integrations`
  and `browser <operator viewer> go admin/instance/integrations look`.
- **Lacuna**: naming it in a list does not show that its counts or statuses are
  correct.

### E27 — The metrics list Discord beside Slack and Matrix
- **Promise**: 4 ("and the metrics list Discord alongside Slack and Matrix").
- **Stimulus**: the metrics endpoint is read before and after a Discord delivery,
  and after a Discord refusal.
- **Expected observation**: the metrics name Discord with the same series the
  other two integrations have, a delivery moves the Discord counter, and a
  refusal is reflected the way the others' refusals are.
- **How observed**: `examine-foundry get <viewer> <metrics path>` before and
  after `new-issue`, and after a planted refusal; compare the Discord lines with
  the Slack and Matrix lines.
- **Lacuna**: does not show the metrics stay correct across restarts or over long
  periods.

---

## 5. Standalone deploy

### E28 — Discord traffic goes to the documented FOUNDRY_DISCORD_API_BASE_URL and nowhere else
- **Promise**: standalone rule ("the Discord API address is a documented
  FOUNDRY_* setting (FOUNDRY_DISCORD_API_BASE_URL, default
  https://discord.com/api/v10)").
- **Stimulus**: the instance is started with `FOUNDRY_DISCORD_API_BASE_URL`
  pointing at the examiner's stand-in; then connect, send test, deliver and
  refuse (E2, E11, E12, E16) are exercised.
- **Expected observation**: every Discord request of those flows arrives at the
  stand-in. Nothing in those flows requires a setting, secret, service, URL or
  DNS name that only a Canzan environment supplies, and the documented default
  is `https://discord.com/api/v10`.
- **How observed**: the stand-in Discord's own request log is the only Discord
  endpoint used; plus the public documentation of the setting and its default as
  a user would read it.
- **Lacuna**: the examiner sees that its stand-in received the traffic; a finite
  run cannot prove that no code path ever reaches discord.com directly. That
  global-absence part is referred to candidate review.
  `--blocking yes`, `--isolated yes` (needs its own instance state).

---

## 6. Public commands found

Source: `.nwave/examine.json` declares one command.

```json
{
  "commands": [
    {
      "name": "examine-foundry",
      "path": "scripts/examine-foundry"
    }
  ],
  "build": "chmod +x scripts/examine-foundry (the probe is a committed bash script; its start subcommand syncs the checkout into the Lima VM local-dev through scripts/test-in-lima.sh, or uses this host on Linux, builds the release binary there with cargo build --release -p foundry-app --bin foundry, and boots it against a throwaway postgres:16-alpine container; create the VM once with scripts/test-vm-setup.sh)"
}
```

Usage text of `scripts/examine-foundry --help`, as printed:

```
usage: examine-foundry start <state> [--before] [--replicas 2]
       examine-foundry upgrade
       examine-foundry get [--replica 2] <viewer> <path>
       examine-foundry post [--replica 2] <viewer> <path> [key=value ...]
       examine-foundry post-file [--replica 2] <viewer> <path> <name>=@<file> [key=value ...]
           a multipart upload with the x-csrf-token header the app requires, as the page's form sends it
           such as: post-file Lena team/backend/project/identity-platform/issues/1/attachments file=@notes.txt
       examine-foundry slack-info
       examine-foundry slack-event [--replica 2] <planted|rotated|none|SECRET> [url-verification | app-uninstalled <Slack workspace>]
       examine-foundry slack-posting <answering|not-answering|slow-down>
       examine-foundry time-passes <N>m | <N>h
       examine-foundry mail
       examine-foundry rotate-secrets
       examine-foundry new-issue [--replica 2] <viewer> <team>/<project> <title>
       examine-foundry browser <viewer> [--width px] [--height px] [--phone] [--js off] [--slow N] [--fresh] <step>...
           steps: go <path> | reload | watch-go <path> | watch-reload | look | key <Tab|Shift+Tab|Enter|Space|Escape> | tab-order <N> | click <name> | hover <name> | sign-in | width <px>
                  | click-card <issue key> | choose <list name> <option> | board | shot <name> | scroll <bottom|top> | style <css selector>
       examine-foundry shots <dir>
       examine-foundry gate [--file <repo path> <your file>]...
       examine-foundry suite <tag> [--file <repo path> <your file>]...
           a --file replaces crates/foundry-app/templates/base.html or a file under crates/foundry-app/static/
           gate takes seconds; suite takes about 8 minutes, so give its call a 10-minute limit
           such as: suite us-cts-04 --file crates/foundry-app/templates/base.html my-head.html
           (us-cts-04 holds the scenario that reads the served head, A chosen dark screen never flashes light)
       examine-foundry stop
       examine-foundry states | viewers
Write each path without its leading slash: admin/instance/integrations, not /admin/instance/integrations.
```

Public verbs these expectations rely on: `start`, `get`, `post`, `browser`,
`new-issue`, `time-passes`, `mail`, `rotate-secrets`, `states`, `viewers`,
`stop`, `suite`, `gate`.

---

## 7. Assessment limitations recorded now

1. **No Discord probe verbs exist.** The probe has `slack-info`, `slack-event`
   and `slack-posting`, which are how a stand-in Slack is addressed, but no
   Discord counterpart. It also shows no way to set `FOUNDRY_DISCORD_API_BASE_URL`
   on `start`, and `start` builds and boots inside the Lima VM, so a stand-in
   running in the examiner's scratch on the Mac may not be reachable from it.
   Unless the candidate adds a Discord-facing stand-in and a way to point Foundry
   at it, every row that depends on seeing an outbound request (E2-E5, E9-E21,
   E23-E25, E27, E28) becomes `observation_gap`, owned by the evidence-capture
   owner, not a product failure.
2. **The instance states and viewers are unknown to me now.** I did not run
   `states` or `viewers`, so I cannot yet name which state has a workspace admin,
   a project lead, a non-admin and a configured or absent secrets key. E7 and E8
   depend on such states existing.
3. **No runtime evidence exists at this stage.** Nothing here is a verdict.
