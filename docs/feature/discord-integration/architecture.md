# Architecture brief: discord-integration

Request: add a Discord bot integration alongside Slack and Matrix.
Size: L (5 crates, 1 migration, UI, CLI, a new fake server for tests). Route: Spine waves (DESIGN done, DISTILL next).
Durable authority: [ADR-EIP-008](../../product/architecture/adr-eip-008-discord-bot.md). This brief does not copy
its decisions; it cites them as `ADR-EIP-008 dN`.

Actors and scope come from external-integration-plugins without change: the workspace admin connects, the
project lead makes routes, members see messages. No new actor and no inbound Discord feature.

## Paradigm

Settled by ADR-EIP-001 and `foundry-integrations/src/lib.rs`: a **functional** pure core (data types and total
functions, no I/O) with **procedural** adapters and handlers in `foundry-app` (structs that implement the
driven ports). Discord follows both. No new paradigm.

## Shared contract (inherited, not redesigned)

- C1: the four-part channel contract and `ChannelOutcome` (ADR-EIP-001 d1).
- C2: durable after-commit delivery, the lease and the 24-hour give-up (ADR-EIP-002).
- C3: sealed credentials, sealing only in connect handlers (ADR-EIP-004, ADR-EIP-001 d6).
- C4: `OutboundHttp` and the address judge (ADR-EIP-006 d6).
- C5: compose and content levels D-3, the preview equals the message (ADR-EIP-001 d1).

No shared decision is open. Every slice below can start once its prefactoring move (P0) is in.

## Value graph (ordered, decomposed once)

| Slice | Value a person can see | Depends on |
|---|---|---|
| S1 connect | A workspace admin connects Discord with a bot token and server ID, sees the server name, and can disconnect. Refusals K-D1, K-D2, K-D3. | P0 |
| S2 route and deliver (walking skeleton) | A lead saves a route to a text channel, presses Send test, and a new issue arrives in the channel as one embed. The route history shows "delivered". | S1 |
| S3 refusals and recovery | Missing permission or a deleted channel pauses the route with the right reason. Resume re-checks. A revoked token or a removed bot loses the connection and mails admins. A 429 retries after `retry_after`. | S2 |
| S4 operator parity | The `integrations` CLI can connect, test and create Discord routes. `/admin/instance/integrations` wayfinding and the metrics list Discord. | S2 |

Each slice gets its own oracle and acceptance-test review in DISTILL. The Request gets one final review.

## Reuse analysis

Code facts came from `grep` and `awk` over `crates/` (a fallback, labelled as one). No LSP or code-fact
provider was queried. Grep cannot see macro-generated or trait-object consumers. The compiler's
exhaustive-`match` errors on `ChannelKind::Discord` are the stronger evidence, and DELIVER must collect them.

| Responsibility | Candidate | Decision | Reason |
|---|---|---|---|
| Kind enum, wire names, metric labels | `kinds.rs`, `wire.rs`, `meter.rs` | EXTEND | Closed enums designed for new variants. |
| Never-ping encoding | `message.rs` (`encode_matrix`, `defuse_mentions`) | EXTEND | `encode_discord` reuses `defuse_mentions`. Discord adds markdown escaping. |
| Answer classification | `classify.rs` | EXTEND (new file) | Same closed-table rule. A Discord table is a new function in `discord/classify.rs`. |
| "Can the bot post here" | none | CREATE_NEW `discord/permissions.rs` | No module decides role or overwrite permissions. Slack asks `is_member` and Matrix reads membership: vendor answers, not computed. |
| HTTP client | `OutboundHttp` | REUSE | Gives the address judge, no redirect and no proxy at no cost (ADR-EIP-008 d7). |
| Adapter | `matrix.rs` `MatrixBot` | CREATE_NEW `discord.rs` `DiscordBot`, same shape | A different vendor protocol. A shared "bot" base would merge two vendors' failure tables. |
| Connect use-case and lines | services `MatrixLine`, `MatrixLogin`, `connect_matrix` | EXTEND, with a parallel `DiscordLine` and `DiscordLogin` | The use-case owns authority checks and audit. Only the vendor facts differ. |
| Connection lost, pause, resume, history, retry | worker, `status.rs`, `retry.rs`, `queue.rs` | REUSE unchanged | Kind-independent by ADR-EIP-001. |
| Test server | `support/matrix_homeserver.rs` (a Synapse container) | CREATE_NEW `support/discord_api.rs` | Discord ships no self-hosted server. An in-process axum fake is the contract double. It reuses `FaultProxy` and the outbound seam. |

Semantic duplicate check: the "is this a refusal of the route or of the connection" rule has one owner
for each kind (`classify_*`). `discord_can_post` and `classify_discord` both speak about permission, but
one predicts (save, Resume) and one reads an answer (send). The send outcome wins, and the route pauses
even if the prediction said yes. They do not decide the same fact twice.

## Impact closure

| Locator | Kind | Decision | Reason |
|---|---|---|---|
| `foundry-integrations/src/kinds.rs` | domain enum | CHANGED | `ChannelKind::Discord`; `ReasonCode::{DiscordNoAnswer, BotMissingPermission}`. |
| `foundry-integrations/src/wire.rs` | wire names | CHANGED | `discord` name, `no_answer`, `display_name`, reason wire names. |
| `foundry-integrations/src/meter.rs` | metric label sets | CHANGED | `METERED_KINDS`, `CONNECTED_KINDS` grow to include Discord. Series count grows. |
| `foundry-integrations/src/event.rs` (`announced_to`) | rule | UNCHANGED_COMPATIBLE or CHANGED | Discord gets the same events as Slack. DELIVER confirms the match arm. |
| `foundry-integrations/src/ports.rs` | `DestinationCheck::clears` | CHANGED | `BotMissingPermission` clears when `can_post`. |
| `foundry-integrations/src/message.rs` | `defuse_mentions` | CHANGED (visibility only) | `pub(crate)` for `encode_discord`. |
| `foundry-integrations/src/discord/{permissions,classify,encode}.rs` | new pure modules | CHANGED (new) | ADR-EIP-008 d3, d5, d6. |
| `foundry-integrations/src/lib.rs` | exports | CHANGED | Re-export the 3 new functions and their types. |
| `foundry-store/migrations/0041_integration_discord.sql (0040 is workspace-owner's)` | schema | CHANGED (new) | Widens 3 `CHECK` constraints. |
| `foundry-store/src/integrations/{connections,routes}.rs` | store | UNCHANGED_COMPATIBLE | They store `kind` by wire name. DELIVER checks for any literal `'matrix'`. |
| `foundry-services/src/integrations/mod.rs` | use-cases | CHANGED | `connect_discord`, `DiscordLine`, `DiscordLogin`, `UnreadableConnections.discord`, `IntegrationError` variants. |
| `foundry-app/src/integrations/discord.rs` | adapter | CHANGED (new) | `DiscordBot`: 3 ports, base URL setting. |
| `foundry-app/src/integrations/mod.rs` | composition | CHANGED | `DiscordOffer`, `discord_bot(_at)`, catalogue selection by kind. `chat_kind` returns `Option` (ADR-EIP-008 d1). |
| `foundry-app/src/integrations/worker.rs` | sender | CHANGED | `PENDING_KINDS`, `encoded()`, bot selection in `Sender`. `connection_lost_emails` stops defaulting to Slack. |
| `handlers/routes.rs` `stored_kind`, 6 `chat_kind` callers | kind parsing | CHANGED | Unknown kind → 404 (submitted) or "Unknown kind" (stored), never Slack. |
| `handlers/matrix_setup.rs` | Matrix doors | UNCHANGED_COMPATIBLE | It compares with `Some(Matrix)` and is already exact. |
| `foundry-app/src/integrations/no_connection.rs` | copy | CHANGED | Discord wording for "no connection". |
| `foundry-app/src/integrations/handlers/{workspace,route_form,routes,instance,mod}.rs` | HTML doors | CHANGED | Connect and disconnect pages, route form channel list, Send test, wayfinding. New `handlers/discord_setup.rs`. |
| `foundry-app/templates/integrations/{workspace,project,instance}.html` + new `discord_connect.html` | templates | CHANGED | Discord card and form. |
| `foundry-app/src/integrations_cli.rs` | CLI | CHANGED (S4) | `discord connect`, `discord test`, `route create --kind discord`. |
| `foundry-app/tests/eip_contract_shapes.rs`, `foundry-store/tests/eip_store.rs` | tests | CHANGED | New kind's shapes and constraint. |
| `foundry-acceptance/src/support/discord_api.rs`, `support/mod.rs`, new `.feature` files, `tests/acceptance.rs` | acceptance | CHANGED | Fake server and scenarios. |
| `foundry-auth/src/secret_box.rs`, `foundry-core/src/team_membership.rs` | mention only | UNCHANGED_COMPATIBLE | They name Matrix in comments only. |
| `Cargo.toml` / `Cargo.lock` / `deny.toml` | manifest | UNCHANGED_COMPATIBLE | No new crate. |
| OpenAPI document (`api-openapi-document`) | public API | UNCHANGED_COMPATIBLE or CHANGED | If `/api/v1` lists route kinds, add `discord`. DISTILL checks `openapi_conformance.rs`. |
| `README.md`, `DEVELOPER.md` settings table | docs | CHANGED | `FOUNDRY_DISCORD_API_BASE_URL` and "How to set up Discord". |

## Prefactoring (one decision for each touched file)

Moves come first, in separate commits, with no behaviour change. The oracle for each move is the GREEN
`cargo test -p <crate>` run before and after the move (argv under Test substrate).

| File | Holds | Decision | Move |
|---|---|---|---|
| `foundry-integrations/src/kinds.rs` | 5 unrelated enums | split-now | `ChannelKind` → `kinds/channel_kind.rs`, `ReasonCode` → `kinds/reason_code.rs`. The untouched enums stay. |
| `foundry-integrations/src/wire.rs` | impl blocks only | not-applicable | No type is declared here. |
| `foundry-integrations/src/meter.rs` | `DeliveryOutcome`, alias `Series` | not-applicable | Only constants change. No type is touched. |
| `foundry-integrations/src/ports.rs` | several types | split-now | `DestinationCheck` → `ports/destination_check.rs`. |
| `foundry-integrations/src/message.rs` | several types | not-applicable | Only a function's visibility changes. No type is touched. |
| `foundry-integrations/src/lib.rs` | none | not-applicable | Exports only. |
| `foundry-services/src/integrations/mod.rs` | 21 types | split-now | `WorkspaceIntegrations`, `UnreadableConnections`, `IntegrationError` → own files under `integrations/`. `MatrixLine` and `MatrixLogin` → `integrations/matrix.rs`, so `discord.rs` sits beside it. |
| `foundry-app/src/integrations/mod.rs` | 5 types | split-now | `SlackOffer`, `MatrixOffer` → `integrations/offers.rs` (`DiscordOffer` joins). `Integrations` stays as the module's primary type. |
| `foundry-app/src/integrations/worker.rs` | 5 types | split-now | `Sender` → `worker/sender.rs`. |
| `foundry-app/src/integrations/no_connection.rs` | 5 types | split-now | `NoConnectionCause` → `no_connection/cause.rs`. |
| `handlers/workspace.rs` | 2 page types | split-now | `WorkspacePage` → `handlers/workspace_page.rs`. |
| `handlers/route_form.rs` | 3 types | split-now | `RouteFormPage`, `RouteDoor` → own files. |
| `handlers/routes.rs` | 5 types | split-now | `RouteLine` → `handlers/route_line.rs`. |
| `handlers/instance.rs` | 14 types | split-now | `PageState` → `handlers/instance_page_state.rs`. |
| `handlers/mod.rs` | none | not-applicable | Route table only. |
| `integrations_cli.rs` | 4 types | split-now | `Command` → `integrations_cli/command.rs`. |
| `foundry-store/src/integrations/{connections,routes}.rs` | several | not-applicable | Not touched unless DELIVER finds a literal kind. Then split-now for that file. |
| New files (`discord*.rs`, `support/discord_api.rs`, migration) | one type each | not-applicable | New. |

## Ports and boundaries

- Driving: `POST /workspace/integrations/discord`, `GET/POST /workspace/integrations/discord/disconnect`,
  the existing route form and Send test doors, and the CLI. All doors are behind the existing workspace-admin
  or lead checks in services (uniform 404).
- Driven: `DiscordBot` implements `DeliveryChannel`, `DestinationCatalog` and `DestinationEnrolment` (no-op).
- Dependency direction is unchanged: app → services → store; app and services → integrations → core.
- Per-process state: none new. The bot is built for each connection by the existing factory, and the
  sealed token is opened inside it.

## Cross-layer algebra

- **Domain.** `PermissionFacts { base, is_owner, everyone_overwrite, roles_overwrite, member_overwrite }`
  (u64 bit sets) → `discord_can_post` → bool. Laws L1 to L5 in `discord_permissions.qnt`. Equality is
  structural. Channel type is a closed set: `{Text=0, Announcement=5}` admitted, all others refused (OD-D2).
- **Application.** `connect_discord` → `Connected(DiscordLine) | Refused(K-D1 | K-D2 | K-D3) |
  Unavailable(SecretUnavailable)`. Route save → `Saved | Refused(K-D4 | BotMissingPermission | ChannelNotFound)`.
- **Adapter.** `encode_discord` gives `content` only, with `flags: 4` (no embed, so EMBED_LINKS is never needed). `classify_discord` total over `Option<DiscordAnswer{status, retry_after, body}>` (ADR-EIP-008 d6).
  Idempotency: `nonce` = delivery id, `enforce_nonce`.
- **Infrastructure.** Timeouts and partial answers → `Transient` → retry until the give-up (C2). A lease
  expiry during a send → re-claim → the same nonce → Discord returns the first message (inside its window).

### Formal claims

| Claim | Checker | Result |
|---|---|---|
| F1 permission laws L1 to L5 on the model | Quint 0.32.0 | PASS. Exhaustive over the model's domain. A planted mutant fails. [Receipt](design/discord_permissions.receipt.md). |
| F1′ the Rust `discord_can_post` refines the model | proptest P-D2 (runtime) | DESIGNED_NOT_BUILT |
| F2 the classifier is total and unknown answers are transient | proptest P-D3 | DESIGNED_NOT_BUILT. A pure total function, so no state model is needed. |
| F3 no ping and no format injection | proptest P-D1 | DESIGNED_NOT_BUILT |
| Liveness (a delivery ends delivered or failed by the give-up) | inherited from ADR-EIP-002 | not new: Discord adds no state or transition |

DESIGN axis: PASS for F1. The runtime claims F1′ to F3 are DESIGNED_NOT_BUILT, with their buildable sites
named above.

### Constructive chain (S2 walking skeleton)

`token + server ID` → `connect_discord` (services) → `integration_connections` row → route form →
`DiscordBot::list_destinations` → `discord_can_post` → route save → issue created → outbox →
`DispatchPlan::build` → `Sender` → `encode_discord` → `DiscordBot::deliver` → fake Discord `POST /channels/{id}/messages`
→ observed in the fake's message log and in the route history page. Every symbol exists except the
`discord*` ones named above. There is no cycle.

## Residuality

Stressors come from negating the design's assumptions.

| # | Negated assumption | Preserved | Allowed | Forbidden | Residue and owner |
|---|---|---|---|---|---|
| R-D1 | "A REST-only bot can send without a gateway identify" | No silent loss | Sends retry, then fail at 24 h with a reason | A delivered status for an unsent message | Unknown answer → transient, visible in history. Manual drill against real Discord before release. Owner: user. |
| R-D2 | "A retry stays inside the nonce window" | At least once | One duplicate message | Lost message | Accepted. Owner: DESIGN. |
| R-D3 | "Discord follows its documented permission order" | The send outcome wins | The route form says yes, the send pauses the route | Delivered while refused | The classifier is the authority at send time. Owner: DESIGN. |
| R-D4 | "The admin enters the right server ID" | Isolation between workspaces | A refused connect | Posting into another workspace's server | The bot token belongs to the admin's own application. Owner: the admin. |
| R-D5 | "The 429 body is JSON" | Backoff | Use the `Retry-After` header, or the default backoff | A tight retry loop | The retry policy bounds it. |
| R-D7 | "Every replica knows every kind" | Nothing sent wrongly | An old replica lists a Discord route as Slack. Its Send test gets a Slack refusal | A Discord delivery sent through Slack | `PENDING_KINDS` keeps old workers off Discord rows. Owner: DESIGN (accepted). |
| R-D6 | "Channel names are safe text" | No injection | Escaped labels | HTML or markdown from a channel name | Askama escapes the label, and the encoder never carries it. |

Second stressor set (a walkthrough, not run): the token is rotated during a send (the old token gets 401 →
connection lost, and a new token resumes it: the Matrix path); the server is deleted (10004 → connection
lost); `discord.com` resolves to a private address (the judge refuses: `Transient`, never connected); the
key mode is `None` (Discord is not offered, K-19 parity). Each walkthrough ends in an existing outcome.
No new type is needed.

## Test substrate

- Native runner: `cargo test`, with `proptest = "1"` already in `foundry-integrations/Cargo.toml`.
  Acceptance uses cucumber-rs in `foundry-acceptance` (existing).
- Argv, all through the VM:
  - `scripts/test-in-lima.sh cargo test -p foundry-integrations` (P-D1 to P-D3, unit tests)
  - `scripts/test-in-lima.sh cargo test -p foundry-store --test eip_store` (constraint)
  - `scripts/test-in-lima.sh cargo test -p foundry-app --test eip_contract_shapes`
  - acceptance: the existing EIP lane through `scripts/eip-lanes.sh`. The new scenarios are tagged
    `@discord`. They need no Docker, because the fake is in-process.
  - gates: `cargo xtask smoke` before a commit, and `cargo xtask ci` before a push (AGENTS.md).
- Quint model re-run: `quint run --max-samples=1 --max-steps=1 --invariant=lawsHold discord_permissions.qnt`
  in `local-dev`.
- Property bounds:
  - P-D1: user text from `\PC{0,5000}` plus a biased mix of `@everyone`, `<@123>`, `[x](http://y)`,
    `` ` ``, `*`. Default shrinking. Falsifier: an unescaped control character, a bare `@`, a non-empty `parse`, or content over 2000 characters.
  - P-D2: random u64 bit sets for every field, 2,000 cases. The oracle is an independent re-statement
    of L1 to L5, not the implementation.
  - P-D3: status 100 to 599 × a code from the table plus random codes × an optional body.
- Fake server (`support/discord_api.rs`): an axum app on 127.0.0.1. It serves the 6 endpoints, records
  messages, honours `nonce`, and has switches for each refusal (401, 10003, 10004, 50001, 50013, 429 with
  `retry_after`). Foundry reaches it through `FaultProxy` and `FOUNDRY_DISCORD_API_BASE_URL`. Loopback is
  allowed only through the existing test-support outbound seam (as in the Matrix lane).
- Budget: under 1 s for each unit test, and under 5 s for the property suite. The new acceptance
  scenarios add under 60 s to the default 300 s CI suite. No derogation is needed.

## Agreement analysis

| Contract | Party | Locator | Decision | Reason |
|---|---|---|---|---|
| `kind` text in 3 tables | Producer | services and store writes | Migrated | The migration widens the checks first. |
| `kind` text in 3 tables | Consumer | an older replica reading `discord` during a rolling upgrade | UnchangedCompatible (display residue R-D7) | Probe of 2026-12-22: no `from_wire_name` caller panics. The worker skips an unknown kind (`worker.rs:439`, and `PENDING_KINDS` leaves it out). `chat_kind` and `stored_kind` show it as Slack: display only, until the old replica is gone. |
| Metric label sets | Consumer | dashboards in `observability/` | UnchangedCompatible | New label values only. |
| `/api/v1` route kinds | Consumer | API clients | UnchangedCompatible | An added enum value. The OpenAPI document is updated if it lists kinds. |
| Discord REST | Consumer (Foundry) | `discord.rs` | Migrated (new) | Verified by the fake server, and once by the manual drill (R-D1). |

## Architectural and contract tests

- Architecture: the existing laws already cover the new code: `integrations-pure-core` (allow-list),
  `integrations-outbound-client-seam` (no new client), `integrations-store-capability`. No new row is added:
  Discord crosses no boundary that those laws do not already govern.
- Contract: the parties that can change apart are Foundry and Discord. The fake server is the contract
  double, and the manual drill against real Discord is the release check (R-D1). Older and newer replicas
  share the `kind` column: the agreement row above holds the rolling-upgrade obligation.

## Open items

| Item | Owner | State |
|---|---|---|
| K-D1 to K-D4 final wording | DISTILL (ux copy), user approves | Drafted in ADR-EIP-008 |
| Old-replica handling of an unknown kind (agreement row 2) | DESIGN | Closed by probe: display residue R-D7 only |
| Manual drill on real Discord (R-D1) | user | Before release |

## Answers to the examiner (DESIGN owner, 2026-12-22)

The examiner's expectations are in [examine/expectations.md](examine/expectations.md). These answers come
from the inherited EIP behaviour or from ADR-EIP-008. They do not change any decision.

| Examiner item | Answer |
|---|---|
| 1 nonce window | Foundry's promise: a retry of one delivery carries the same `nonce` with `enforce_nonce: true`. The examiner observes the repeated nonce at the stand-in. Discord's window is Discord's (R-D2). |
| 2 "never pings" | Observed in the request: `allowed_mentions.parse` is empty, every `@` is joined apart with U+2060, and markdown control characters are escaped. Real rendering is the manual drill (R-D1). |
| 3, 4 raw text and token absence | Referred to the candidate review, as the examiner proposed. |
| 5 events | The same events as Slack and Matrix (`EventKind::announced_to`): every event except comment edit and comment delete. |
| 6 events during a pause | Inherited: a pause cancels the route's unfinished deliveries (`cancel_set`), and Resume delivers only events after it. The same as Slack and Matrix. |
| 7 non-bot token | `GET /users/@me` answers a user without `bot: true`. The stand-in can serve that. |
| 8 email count | Inherited: one email for each `connected → lost` change (the compare-and-set), not one for each failed delivery. |
| 9 deleted or invisible | Different codes: 10003 means deleted (`ChannelNotFound`), 50001 means not visible (`BotMissingPermission`). |
| 10 states and viewers | The probe's existing workspace states are used. The probe must add a state with the secrets key absent, if it has none. |
| 11 metrics | The examiner's reading is right: the same series as Slack and Matrix, with `kind="discord"`. |

### Obligation added: Discord verbs in the examine probe (DELIVER, slice S2)

`scripts/examine-foundry` has `slack-info`, `slack-event` and `slack-posting`, and nothing for Discord. Without
Discord verbs, 22 of the 28 expectations cannot be observed. DELIVER adds, inside the VM next to the instance:

- `discord-info`: the stand-in's address, its server id and name, and its bot and non-bot tokens;
- `discord-posting <answering|token-revoked|bot-removed|no-permission|channel-gone|slow-down>`: how the stand-in answers next;
- `discord-log`: every request the stand-in received (method, path, body, nonce), with the token redacted.

`start` sets `FOUNDRY_DISCORD_API_BASE_URL` to the stand-in and lets that one host through the outbound policy
(`FOUNDRY_OUTBOUND_ALLOW`). This uses only public settings, so it is also how an operator would use a proxy
in front of Discord. The stand-in may reuse the acceptance fake (`support/discord_api.rs`) as a small binary.

### Decision: the acceptance substrate (DESIGN owner, 2026-12-22, from the DISTILL designer's question)

The test-support outbound seam holds one host, and Matrix claims it. No second TLS leaf can be minted (the
test CA's key was discarded). So the Discord fake does not use that seam:

- The fake listens on the VM's own private address over plain `http`. The scenario sets
  `FOUNDRY_DISCORD_API_BASE_URL=http://<addr>/api/v10` and `FOUNDRY_OUTBOUND_ALLOW=<addr>/32`. These are public
  settings only. `tests/eip_kpi4_bench.rs` uses the same shape, and the examine probe uses it too.
- Therefore `FOUNDRY_DISCORD_API_BASE_URL` accepts `http` and `https`. It is operator-set, like
  `SLACK_API_BASE_URL`, and not entered by an admin, so the Matrix "https only" rule does not apply. Every
  request still goes through the address judge.
- Residue: the TLS path to Discord is not exercised by acceptance. It is covered by the manual drill (R-D1).

## Dependency: workspace owner (user decision, 2026-12-22)

The connected line names the workspace owner. Foundry has no such fact today: `workspaces` holds `id`, `name`
and `created_at`, and a workspace can have several admins. The user chose to add a workspace owner as a
separate small feature, **before Discord S1**:

- one owner for each workspace, set to the first admin by the migration, and changeable by an admin;
- Slack and Matrix may use it too (their decision, not this feature's).

It needs its own DESIGN and DISTILL. Until it lands, the scenario "The Discord connection names the server and
the workspace owner" (feature 01) is `@pending`, and its Given step says why. The rest of S1 does not depend on it.

## Amendment in DELIVER (2026-12-23)

- Reuse row "Never-ping encoding" and impact row `message.rs`: `encode_discord` does **not** reuse `defuse_mentions`, and
  `message.rs` is unchanged. Matrix joins U+2060 on both sides of `@`. The approved Discord oracle (`defused()` in the steps)
  joins it after `@` only, so `discord/encode.rs` owns its own escape-then-join pass. There are now two owners of the
  never-ping rule, one for each vendor's format: Matrix's in `message.rs`, Discord's in `discord/encode.rs`. P-D1 guards
  Discord's.
- Value graph row S2: the message is plain `content` (ADR-EIP-008 d5), not an embed.
- Impact row `ports.rs`: `DestinationCheck::clears` needed no new arm. Its default arm already gives `can_post` for
  `BotMissingPermission`. The type moved to `ports/destination_check.rs`.
- Prefactoring: the S1 and S2 moves share commit `7982d0f` with the behaviour change, because the host did not commit between
  them. The final review compared the largest move line by line and found no change of behaviour.

## Owner decisions after EXAMINE (2026-12-24)

- E24: `foundry integrations discord test` keeps the check-only answer (`posted: nothing`) without `--channel`. With
  `--channel <id>` it runs the route's channel check and posts one test message (`connection_test_message` in
  `message.rs`, the one change to that file), printing `posted: #<channel>`. Feature 04 gained the scenario "The operator
  sends a Discord test message from the command line". The Matrix CLI test is unchanged.
- E6: the K-4 sentence reads "Ask a workspace admin to connect Slack, Matrix or Discord." and the K-19 link
  "Connect Slack, Matrix or Discord in workspace integrations" (`CONNECT_CHAT`). integrations-wayfinding, eip-01 and
  iis:669 were changed to the new words.
- `foundry integrations workspace status` prints `discord:` and `discord-token:` lines (EXAMINE referral).
