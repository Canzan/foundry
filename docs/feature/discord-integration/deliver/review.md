# DELIVER review: discord-integration (whole candidate, `82cac035..3833d0df`)

**Verdict: APPROVED** — 0 blockers, 7 minor findings, 5 notes, 4 stated limits.

Reviewed on 2026-12-23 against ADR-EIP-008 (d1-d9, Copy, Enforcement),
`docs/feature/discord-integration/architecture.md`, `design/discord_permissions.qnt` and its
receipt, the approved oracle (`crates/foundry-acceptance/tests/features/discord-integration-0{1,2,3,4}-*.feature`
+ `src/steps/feature_discord_integration.rs` + `src/support/discord_api.rs`),
`distill/red-receipt.md`, `AGENTS.md` and `CODING_STANDARDS.md`. The reviewer ran no cargo,
Docker or VM command (the host owns the VM; a probe crafter holds it), so every native result
below is the host's, cited as its operator reported it. The reviewer executed no selector, test,
gate or mutant and records no observation of its own.

## Host evidence consumed (not re-run by the reviewer)

| Check | Result |
|---|---|
| `FOUNDRY_ACCEPTANCE_TAGS=di-01 … --test acceptance` (Lima VM) | 13 scenarios / 13 passed, 119 steps |
| `… di-02` | 15 / 15, 164 steps |
| `… di-03` | 12 / 12, 151 steps |
| `… di-04` | 6 / 6, 55 steps |
| `cargo xtask smoke` before each of the 3 commits | "all gates green" (clippy `-D warnings`, fmt, workspace tests, check-arch, default acceptance lane) |
| `core_properties` (P-D1..P-D3) | 34 tests, ~2.4 s |

## 1. Correctness against d1-d9 — no finding

| Obligation | Evidence | Judgment |
|---|---|---|
| d1 kind, wire name, display name | `crates/foundry-integrations/src/kinds/channel_kind.rs:8`, `wire.rs:6-12,162-178`, `meter.rs:55-66` | `Discord` is in `CHANNEL_KINDS`, `CONNECTED_KINDS` (3) and `METERED_KINDS` (4); `no_answer()` = `DiscordNoAnswer`; display name "Discord". All five `ChannelKind` arms are exhaustive matches, so the compiler enumerated the consumers as the impact closure predicted. |
| d1 migration 0041 | `crates/foundry-store/migrations/0041_integration_discord.sql:20-34` | Exactly the three `kind IN (…)` CHECKs of 0030, each dropped and re-added under the name PostgreSQL gave the anonymous CHECK, each widened by `'discord'` only; the other lists (`webhook`, `email`) are preserved verbatim per table. No table rewrite, no backfill; every stored row already satisfies the wider set. `StoredKind::ALL` (`foundry-store/src/integrations/mod.rs:101-125`) gains the matching variant. |
| d1 unrepresentable third chat kind | `handlers/routes.rs:899-901` (`stored_kind`), `integrations/mod.rs:56-58` (`chat_kind`) | Both return `Option<ChannelKind>`; neither falls back to Slack. A submitted unknown kind gets `resource_not_found_page()` (`routes.rs:326-328`); an unknown stored kind gives 404 at history (`:127`) and delete (`:755`), `editing()` returns `None` (`route_door.rs:191-194`) and the project row reads "Unknown kind" with `send_test: false` (`route_line.rs:12,48-57`). That is d1's sentence, executed. |
| d1 / R-D7 rolling upgrade | `worker.rs:92`, `architecture.md:172` | `PENDING_KINDS` = `["slack","matrix","discord","email"]` on the new replica; an old replica's worker does not know `discord` and never claims such a row, so no Discord delivery can be sent through Slack. The residue is display-only, as accepted. |
| d2 connect door | `handlers/discord_setup.rs:35-142` | `GET /users/@me` must answer `bot: true` AND carry `id` + `application_id` (`discord.rs:230-256`), then `GET /guilds/{server}` must answer 200 (`:260-276`). Only then is the token sealed and the row written. Every refusal returns the workspace page with words and writes nothing — the two checks run before `seal`, and `seal` runs before `connect_discord`. |
| d2 add-bot link | `discord.rs:48,87-92` + test `:563-569` | `permissions=3072` = `(1<<10)|(1<<11)` = exactly the two bits `discord_can_post` reads; `client_id` is percent-encoded; the link is shown only for `NotInServer`, and only once `application_id` is known (`discord_setup.rs:93-100`). |
| d2 token sealed only in the connect use-case | `discord_setup.rs:113-132`, `integrations_cli.rs:977-990` | `seal(&token, &credential_slot(connection_id))` appears in the web connect handler and in the operator command that is the same use-case; nowhere else in the candidate. The `StaleKey` fence re-seals once under the newer key (ADR-IIS-004 r2). |
| d3 catalogue | `discord.rs:306-354,492-541` | Three reads only (`/guilds/{id}`, `/guilds/{id}/members/{bot}`, `/guilds/{id}/channels`), at form and Resume, never per send; `check_destination` re-reads `GET /channels/{id}` plus the same standing. `base` = the `@everyone` role (id == guild id) OR-ed with every role the bot holds; `is_owner` compares `owner_id` to the stored bot user. Overwrites are sorted into the three layers by `(type, id)` with other members skipped (`:358-387`). `member` = `can_post`; `shared_with_another_organisation` and `encrypted` are `false`, as d3 says. |
| d3 channel types | `discord/channel_type.rs:12-32` | A closed two-variant enum, so no route can carry another type by construction; `of()` is total and every other type, including a future one, is `None`. |
| d4 enrolment | `discord.rs:545-554` | Both no-ops, the Slack shape. |
| d5 message | `discord/encode.rs:70-105` | `content` only (no `embeds` key at all), `flags: 4`, `allowed_mentions.parse: []`; bold headline, detail, excerpt, then `Open in Foundry: <url>` added after escaping so the angle brackets survive; the excerpt is cut first and the whole content to 2000. The `AUTH\-12` consequence is explicit in the module docs and asserted. |
| d5 nonce | `discord.rs:421-459,470-477` | `nonce` = the delivery id in decimal (<= 19 characters, inside Discord's 25) with `enforce_nonce: true`; the Send test uses a fresh random 16-hex nonce recorded in no row. |
| d6 classifier | `discord/classify.rs:27-96` | Row by row as the ADR writes it, including the 429 wait: body `retry_after` (finite, non-negative) first, else the `Retry-After` header read in S3 (`discord.rs:213-219`). Unknown status, unknown code, non-JSON body and no answer at all are all `Transient(DiscordNoAnswer)`, bounded by the inherited 24-hour give-up. |
| d6 `clears` | `ports/destination_check.rs:21-27` | Unchanged; `BotMissingPermission` falls to the default arm, which is `can_post` — exactly what d6 asks. This is why the two Resume scenarios clear and keep the problem correctly. |
| d7 HTTP | `discord.rs:197-222`, `integrations/mod.rs:746-766` | Every call is `self.http.request(...)` then `self.http.send(...)` on the shared `OutboundHttp`; the candidate builds no `reqwest::Client` (so check-arch `integrations-outbound-client-seam` needed no change, and `xtask/src/check_arch.rs` is untouched in the whole diff). The base URL comes from `IntegrationSettings::from_lookup` (`config.rs:29-31,336-342`), never `std::env::var` in the adapter. |
| d8 probe | `discord.rs:116-126`, `integrations/mod.rs:266-277` | Shape only, at boot, one `warn!` naming the setting and never its value; refuses no start. |
| d9 no gateway, no inbound | whole adapter | No WebSocket, no inbound route; `disconnect_discord` asks Discord nothing (`workspace.rs:141-147`). |
| Copy | `handlers/mod.rs:166-176`, `workspace.rs:201-202`, `workspace_page.rs:73-85` | K-D1, K-D2, K-D3 and the disconnect question are byte-for-byte the ratified words, in one place, shared by the web door and the CLI (`handlers/mod.rs:110` re-exports `discord_refusal_words`). The connected line is `"<server> by <owner>"`, the server name alone for an unowned workspace. |
| Enforcement | `foundry-integrations/tests/core_properties.rs:2081-2312`, `eip_contract_shapes.rs:2144-2203` | P-D1, P-D2, P-D3 present; the metrics contract test widens to 4 kinds / 64 series and asserts the three Discord connection states. No new label. |

## 2. Security — no finding

- **The token never leaves its boundary.** `grep` over the candidate for every print, log and
  template path: the bot token is a `SecretString` held inside `DiscordBot` and exposed exactly
  once, into the `Authorization: Bot …` header (`discord.rs:204-207`). Every refusal log carries
  `reason = ?refusal` (an enum), never a value (`discord_setup.rs:88,94`). The CLI reads it from
  standard input, never from an argument (`integrations_cli.rs:761-775`, `command.rs:28-33`) and
  prints only `discord: connected` / `server:` / `status:`. The form field is
  `type="password" autocomplete="off"` with only `data-token-saved` beside it
  (`templates/integrations/workspace.html:72`). `BaseUrlFault::words` names the setting and not
  its value.
- **Mention and markdown injection (d5).** Both halves hold: `allowed_mentions.parse` is empty on
  every message, and every line a person can influence passes `defused` before placement. P-D1
  quantifies it over 5000-character inputs plus the hostile literals `@everyone`, `@here`,
  `<@123>`, `[x](http://y)`. The cut cannot re-open either hole: `cut_to` pops a trailing `@`
  (which would otherwise lose its joiner) and a trailing odd backslash run (which would otherwise
  escape the following newline) — `ends_with_escape` counts the run's parity, so `\\\\` is left
  alone and `\\\\\\` loses one. A channel label never reaches the encoder and is Askama-escaped
  on the page (R-D6).
- **Authz on every new door.** `connect_discord` and `disconnect_discord` go through
  `Caller::admin` (workspace admin, otherwise the uniform not-found page);
  `show_discord_disconnect` through the same `show_disconnect`; the route and test doors through
  `Caller::of` + `managed_route` (lead), exactly as Slack's and Matrix's. Signed-out callers are
  redirected by the shared `session::require_signed_in` path these helpers sit on — the candidate
  adds no new gate of its own.
- **CSRF.** Both new POST paths are registered in the main chain under `csrf_middleware` +
  `session_layer` (`lib.rs:970-979`), and `csrf::CSRF_EXEMPT_PATHS` is unchanged (still 3 paths),
  so the double-submit `_csrf` applies; the form emits it
  (`templates/integrations/workspace.html:57`).
- **Deployment independence.** No environment, host, cluster or repo name in the new code,
  templates or migration. `FOUNDRY_DISCORD_API_BASE_URL` defaults to Discord's own address, and
  the harness supplies its own through the settings lookup, so no scenario can reach
  `discord.com`.

## 3. Tests — the oracle's claims hold; findings 5, 7 and notes 8, 9

- **P-D2 kills the model's own mutant.** The Quint mutant is "the member overwrite applied
  before the role overwrites". Under it, L2's case (member denies SEND and does not allow it,
  a role overwrite allows SEND) yields `can_post == true`, and
  `core_properties.rs:2211-2217` asserts `!discord_can_post(&denied)` over random bit sets —
  it fails. L1, L3 and L4 are likewise written from the Quint text, not from
  `permissions.rs`. See note 9 for the two assertions that are not independent.
- **P-D3 is a genuine restatement**: the expected outcome is computed from d6's table in the test,
  including the "401 with no known code is still TokenRevoked" row and the
  "unknown code with no body" row, over `status in 100..600` and `code in any::<u64>()`.
- **No testing theater found** in the added tests: every added unit test asserts a value or a
  refusal with its reason, none mocks the subject, and `encode_discord`'s three unit tests plus
  P-D1 would all fail if the escaper were removed.
- **No test path is added or changed beyond the recorded oracle.** The whole acceptance diff is
  the four feature files and the steps file; see section 5 for the judgment on each edit.

## 4. Code craft and design quality — findings 1, 2, 3, 4, 6

Paradigm: object-oriented (CODING_STANDARDS.md "Design"). The pure core is data + total
functions, the effects sit in `DiscordBot` behind `OutboundHttp`, and the dependency direction
is inward throughout — `foundry-integrations` gained no dependency (its `Cargo.toml` is untouched),
so `integrations-pure-core` holds unchanged. Decisions sit on their owners: the permission rule on
`PermissionFacts`, the answer table in `classify_discord`, the admitted type set in
`DiscordChannelType`. Illegal states are excluded by construction in two places that matter —
the channel type is a two-variant enum rather than a validated integer, and `chat_kind`/`stored_kind`
return `Option` rather than defaulting. Every domain outcome is a named return value
(`ConnectRefusal`, `ChannelRefusal`, `BaseUrlFault`, `ChannelOutcome`), never `None` or an
exception. File layout follows the standard: every new type is in a file named after it, and the
twelve declared prefactoring splits were executed. No dead code, no debug print, no `TODO`, no
`unwrap()` outside `#[cfg(test)]`.

## 5. The three recorded oracle edits, and a fourth

| # | Edit | Judgment |
|---|---|---|
| 1 | Feature 01, "The Discord connection names the server and the workspace owner": the activity `Then` moved **before** `When Tomás opens the workspace integrations page` | **Keeps every assertion and its power.** Both assertions survive, unchanged in text. The step `when_open` re-takes the activity baseline (`capture_before`), so with the old order "gains the line" compared the list against itself and could never hold — it was unfalsifiable, which is strictly weaker than what it is now. A reordering that makes an assertion reachable is a repair, not a weakening. |
| 2 | Feature 03, the two Resume scenarios: each gains `And the Discord server will answer Foundry's next send with the bot is missing permissions` after its `deny_send` Given | **Keeps every assertion and its power.** The classification in the receipt is right and I re-derived it: ADR-EIP-008 Consequences ("never for each send") and R-D3 ("the classifier is the authority at send time") mean no permission read happens before a send, so the paused state the two `Then`s need could not be reached through any public port from the server facts alone. The added Given is one-shot, so the Resume re-check still reads the true facts — which is what discriminates the two scenarios from each other: one clears (permission restored), one keeps the problem (still denied). Both outcomes are still distinguished, and the crafter proved the fix with no source change (12/12, 151 steps). |
| 3 | Feature 04, "The operator connects Discord from the command line": `When Priya opens the workspace integrations page` inserted before `Then Priya reads "Canzan Labs HQ"` | **Keeps the assertion and strengthens it.** Without a `When` that opens a page, `then_reads` read the Background's project page, rendered before the connection existed — no product could ever make it pass, and it asserted nothing about Discord. With the page opened after the CLI connect, the assertion now observes the stored server name through the web door, which is the parity S4 claims. The scenario is a `@driving_port` one and still reads only through public doors. |
| 4 | **Unrecorded:** `given_workspace_owner` (steps file) rewritten from a `panic!` to a real Given driving `foundry doctor set-owner`, and the scenario's `@pending` removed | **Sound in substance, unrecorded in the receipt — finding 7.** The Given uses the delivered workspace-owner feature's own public door (WO d6) and writes no row behind the product's back, which is the right way to implement it; the ratified copy depended on that feature and it is now in. But the receipt records three edits, not four, and this scenario has no RED observation anywhere: receipt 1's di-01 run counted 12 scenarios with it `@pending`, receipt 2 reports 13/13 GREEN. |

The `@pending` removals on features 01-04 are not edits: each file's own header records that DISTILL
scaffolded the feature `@pending` and that "DELIVER removes the tag slice by slice". Removing them is
the declared handover, and every removal is matched by a GREEN host run of that tag.

## 6. The nine crafter choices

| # | Choice | Judgment |
|---|---|---|
| 1 | `encode_discord` does not reuse `defuse_mentions`; U+2060 after `@` only | **Accept the behaviour, needs-design on the reuse (finding 2).** After-only fully defuses: every Discord mention form is `@` followed by a name, an id or `everyone`/`here`, so a joiner immediately after the `@` breaks all of them, and `allowed_mentions.parse: []` is the second, independent fence. The approved oracle's own `defused()` (steps:1522-1534) fixes the after-only rule, so the implementation matches the contract it was given. What is wrong is the provenance: `architecture.md:47` decided "`encode_discord` reuses `defuse_mentions`" and `:103` planned the visibility change in `message.rs`; neither happened and no amendment is recorded. |
| 2 | Unknown stored kind: "Unknown kind" row, no Send test, uniform 404 at history/delete/edit | **Accept.** This is d1's sentence executed literally, and it is the safe side of R-D7: the alternative (read as Slack) is the one thing the ADR forbids. |
| 3 | Unratified copy (`Foundry could not reach Discord. Nothing was saved.`, `Discord was not connected. Nothing changed.`, `DISCORD_NOT_SET_UP`, `DISCORD_READY`/`DISCORD_NEEDS_KEY`) | **Accept.** All five are the Matrix sentences with the kind's name substituted, they state WHAT/WHY and leave the workspace unchanged, and the ADR's ratified Copy list does not cover them (the user ratified K-D1..K-D3, the stamp, the disconnect question and the activity lines). Feature 04's header is explicit that the instance page's sentence belongs to the instance-integration-setup feature. No new voice is invented. |
| 4 | A Discord delivery a replica cannot open is `Transient(SecretUnavailable)` | **Accept.** It is the shipped behaviour for every kind (`worker/sender.rs`, the `None` channel arm, unchanged by this candidate) and `SecretUnavailable`'s own doc says "a local fault, never a lost connection" — which is exactly right: another replica with the key will send it, and the 24-hour give-up bounds it. |
| 5 | `cut_to` never ends on a bare `@` or a dangling backslash | **Accept, and it is load-bearing.** Without it the 2000-character cut could re-create a live mention or let a backslash escape the newline that follows, which is the one way the escaper could be defeated after the fact. The parity check in `ends_with_escape` is correct for runs of any length. |
| 6 | A "New Discord route" button on the project page | **Accept.** It mirrors "New Matrix route" and is the only way a lead reaches `?kind=discord`; S2's oracle needs a reachable driving port. |
| 7 | CLI shapes, exit codes, shared K-D words; `disconnect` still `slack\|matrix` | **Accept the shapes, needs-design on disconnect (finding 4).** The `key: value` lines plus `status: OK`, refusal 4 and usage 2 are the shipped command contract, and the K-D words come from the one owner. The disconnect gap is a real parity hole the ADR's S4 obligation list does not cover. |
| 8 | `DestinationCheck::clears` unchanged, `message.rs` untouched | **Accept.** d6 asks for `can_post`, and the default arm already gives it; adding a `BotMissingPermission` arm would have been a no-op branch. Leaving `message.rs` alone is right for `clears`, and wrong only for the `defuse_mentions` reuse decision (finding 2). |
| 9 | No settings-table entry for `FOUNDRY_DISCORD_API_BASE_URL` | **Accept.** The repository has no settings table to add a row to; the setting is documented where its siblings are, in `config.rs:27-31`, with its reason. |

---

## Findings

### 1. Minor — a second owner of d6's answer table inside the adapter
- **Location**: `crates/foundry-app/src/integrations/discord.rs:282-295` (`read_reason`)
- **Obligation**: one owner per fact (`nw-code-craftsmanship` rule 2, `nw-code-design-oo` section 1.4); ADR-EIP-001's "one encoder, one classifier and one adapter pair"; ADR-EIP-008 d6 names `classify_discord` as the reader of Discord's answers.
- **Observation**: `read_reason` re-states five of d6's six rows (401/40001/50014 -> `TokenRevoked`, 10004 -> `AppRemoved`, 10003 -> `ChannelNotFound`, 50001/50013 -> `BotMissingPermission`, else `DiscordNoAnswer`) for catalogue GETs, while `crates/foundry-integrations/src/discord/classify.rs:27-96` owns the same mapping for sends. The two agree today; a later change to d6's table must be made twice, and only the pure one is covered by P-D3. No behaviour defect is reachable from this today.
- **Fix**: derive the read's reason from `classify_discord` (map the returned `ChannelOutcome` to its `reason`), or move the shared code->reason table into the pure core and have both call it.
- **Owner**: implementation.

### 2. Minor — the design's reuse decision for the never-ping rule was not executed or amended
- **Location**: `crates/foundry-integrations/src/discord/encode.rs:28-46` (`WORD_JOINER`, `defused`) against `crates/foundry-integrations/src/message.rs:217-248` (`WORD_JOINER`, `defuse_mentions`)
- **Obligation**: `docs/feature/discord-integration/architecture.md:47` — "Never-ping encoding | `message.rs` (`encode_matrix`, `defuse_mentions`) | EXTEND | `encode_discord` reuses `defuse_mentions`" — and `:103`, which planned `message.rs`'s only change as "a function's visibility".
- **Observation**: `message.rs` is byte-identical in the whole candidate (`git diff 82cac035..3833d0df --stat` lists it nowhere), `defuse_mentions` is still private, and `discord/encode.rs` declares its own `WORD_JOINER` and its own joiner rule. The "an `@` never pings" rule now has two deciders with two different shapes (both sides vs. after only). Reuse was mechanically available — `escape_markdown(defuse_mentions(text))` produces a correctly defused, correctly escaped line, since the joiner is not a markdown control. The chosen shape is the one the approved oracle asserts, so there is no behaviour defect; the deviation from a stated design decision is simply unrecorded.
- **Fix**: either reuse the owner (make `defuse_mentions` `pub(crate)` and compose it, accepting the both-sides form the oracle also admits via `shows`), or amend the architecture row to record why Discord's single-pass escape cannot reuse it and that the rule now has two homes.
- **Owner**: design (amend the row) or implementation (reuse the owner).

### 3. Minor — the catalogue branch is duplicated per kind, and `asks_slack` now decides a Discord question
- **Location**: `crates/foundry-app/src/integrations/handlers/route_door.rs:220-241` (the Discord arm) against `:234-243` (the Slack arm); `answer.asks_slack()` at `:222` and `:235`
- **Obligation**: `nw-code-craftsmanship` rules 6 and 10 (one named owner for a shared algorithm; names from the domain, not from mechanics); `nw-code-design-oo` section 6.
- **Observation**: the two arms are the same eight lines — ask the catalogue when the answer asks for it, else echo the typed destination, else nothing — differing only in which field holds the bot. Both fields implement the same `DestinationCatalog` port, so one arm over a resolved `&dyn DestinationCatalog` would serve both. Separately, a method named `asks_slack` is now the predicate for whether to read **Discord's** catalogue, which misnames the question for every future reader.
- **Fix**: resolve the kind to its catalogue once and keep one branch; rename `asks_slack` to what it decides (for example `asks_the_catalogue`).
- **Owner**: implementation.

### 4. Minor — the operator cannot disconnect Discord, while the admin can
- **Location**: `crates/foundry-app/src/integrations_cli.rs:158-161` and the usage line at `:63`
- **Obligation**: ADR-EIP-001's parity promise for a new kind, as S4 states it ("the `integrations` CLI connects, tests and creates Discord routes"); `nw-code-craftsmanship` rule 16 (a refusal names HOW to fix).
- **Observation**: `["disconnect", kind, …]` refuses anything but `slack` and `matrix` with `disconnect takes slack or matrix, not "discord"`, and the usage line still reads `<slack|matrix>`, while `/workspace/integrations/discord/disconnect` exists and the ratified Copy gives the Discord disconnect its own question. The services and store paths behind `disconnect` are kind-generic, so only the parser blocks it. Neither the ADR's S4 obligation list nor feature 04's oracle requires it, so this is a scope question, not a broken promise — but the refusal now tells an operator nothing about how to do the thing Foundry can plainly do.
- **Fix**: admit `discord` in the parser and the usage line (the branch below needs no change), or record in the ADR that CLI disconnect stays Slack/Matrix and say so in the refusal's HOW.
- **Owner**: product / design (scope), then implementation.

### 5. Minor — the per-feature mutation probe is not evidenced
- **Location**: `CODING_STANDARDS.md:29-31`
- **Obligation**: "Mutation-test per feature: after refactoring in each delivery, run mutation testing scoped to the files that delivery modified. The kill rate must reach 80% or more."
- **Observation**: no mutation run appears in the host evidence and `docs/feature/discord-integration/` holds no mutation receipt (sibling features carry one, e.g. `docs/feature/workspace-owner/deliver/mutation-receipt.md`). The reviewer ran none (cargo and the VM are the host's, and a mutant is the reviewer's option, never a required gate), so the threshold is **unmeasured, not failed**. The pure core looks strong against the obvious mutants — P-D2 provably kills the model's own planted mutant, P-D3 pins every row of d6, P-D1 quantifies the escaper — but that is an expectation, not a measurement, and the adapter and handler files are not covered by it at all.
- **Fix**: run the scoped probe over the changed `foundry-integrations` / `foundry-app` files and record the kill rate before integration; a result under 80% returns here.
- **Owner**: implementation.

### 6. Minor — twelve declared prefactoring moves ship in the behaviour commit, with no move oracle recorded
- **Location**: commit `7982d0f6`; the moves are `kinds/{channel_kind,reason_code}.rs`, `ports/destination_check.rs`, `no_connection/cause.rs`, `offers.rs`, `worker/sender.rs`, `handlers/{workspace_page,route_door,route_form_page,route_line}.rs`, and in `3833d0df` `handlers/instance_page_state.rs` and `integrations_cli/command.rs`
- **Obligation**: `docs/feature/discord-integration/architecture.md:94-95` — "Moves come first, in separate commits, with no behaviour change. The oracle for each move is the GREEN `cargo test -p <crate>` run before and after the move."
- **Observation**: ~1,900 moved lines sit in the same commit as S1+S2's behaviour, and no receipt records a before/after per-crate GREEN for any move. The host reports it could not split them. I checked the largest move for silent loss by comparing the non-blank line sets removed from `route_form.rs` with those added to `route_door.rs` + `route_form_page.rs`: 54 removed lines have no counterpart, and every one of them is accounted for by a change ADR-EIP-008 d1 requires (`editing()` becoming `Option<Self>` for an unknown stored kind; `asks_slack`/`send_test: slack` giving way to the kind-aware `picked`) or by a doc comment rewritten for the new module. I found no behaviour change that the design does not call for. The residual cost is reviewability and bisect, not a defect: a future reader cannot separate the move from the change, and the move's own oracle (per-crate GREEN either side) does not exist to be re-run.
- **Fix**: for the next slice, commit the declared moves alone first. For this one, record in the receipt that the moves were verified only by the whole-candidate green (`xtask smoke` + the four tags), not by a per-move oracle.
- **Owner**: implementation (process).

### 7. Minor — an oracle edit outside the recorded three, on a scenario never observed RED
- **Location**: `crates/foundry-acceptance/src/steps/feature_discord_integration.rs:126-149` (`given_workspace_owner`) and `tests/features/discord-integration-01-connect.feature:68-74`
- **Obligation**: `docs/feature/discord-integration/distill/red-receipt.md` records the oracle edits DELIVER made and classifies each newly reached assertion; a test is seen failing before it is seen passing.
- **Observation**: the Given was rewritten from a deliberate `panic!` into a real step driving `foundry doctor set-owner`, and the scenario's `@pending` was removed. The receipt records three edits and does not mention this one. No run anywhere observes this scenario failing: the copy-ratification run counted 12 di-01 scenarios with it `@pending`, and the second receipt reports 13/13 GREEN. The substance is right — the Given uses the workspace-owner feature's own public door and fabricates no row, and the two assertions are genuine (`"Canzan Labs HQ by Priya Raman"` distinguishes owner from connecting admin, which is the whole point of the ratified line) — and the connected line it reads did not exist before S1, so it would have failed at the 404. But that is an inference, not an observation.
- **Fix**: add the fourth edit to the receipt, and record one RED observation for this scenario (it is enough to run di-01 against `82cac035` with the tag removed) before integration.
- **Owner**: oracle (the receipt's owner, the DELIVER host).

### 8. Note (non-blocking) — the oracle's `shows()` admits the unescaped text
`crates/foundry-acceptance/src/steps/feature_discord_integration.rs:1538-1540` returns
`content.contains(&defused(text)) || content.contains(text)`. For a text carrying a markdown
control the second disjunct would also pass an encoder that escaped nothing, so this helper alone
does not discriminate the d5 escape. The discriminating observation exists elsewhere —
`core_properties.rs:2156-2167` asserts the exact `**{defused(text)}**` headline, and
`encode.rs:140-148` asserts the hostile literal — so there is no coverage gap, only a helper
weaker than it reads. The steps file is the approved, immutable oracle, so this stays a note for
its owner rather than a correction asked of DELIVER.

### 9. Note (non-blocking) — two of P-D2's assertions read the implementation
`core_properties.rs:2237-2247`: the L5 guard is `if facts.effective() & VIEW_CHANNEL == 0`, and
the closing assertion compares `discord_can_post(&facts)` against
`effective & VIEW_CHANNEL != 0 && effective & SEND_MESSAGES != 0` — both over the
implementation's own `effective()`, where the Quint laws range over the model's. A wrong
`effective` would therefore satisfy those two lines by construction. It is not a theater finding:
L1 to L4 are independent re-statements over random bit sets, and L2 provably fails under the
model's planted mutant (member overwrite before role overwrites), which is the error order most
worth catching. The claim "P-D2's oracle is an independent restatement of L1-L5" holds for L1-L4
and is weaker for L5.

### 10. Note (non-blocking) — `classify_discord` reads the code table before the 401 status
`crates/foundry-integrations/src/discord/classify.rs:76-95` tests `50013`, then the `REFUSALS`
table, and only then `status == 401`, whereas d6 lists "401, or code 40001 / 50014" above the
10003/10004 rows. A 401 carrying code `10003` therefore answers `RouteRefused(ChannelNotFound)`
rather than `ConnectionRefused(TokenRevoked)`. Discord documents no such combination (10003/10004
come with 404, 50001/50013 with 403), so the rows are disjoint in practice and nothing reachable
changes. Worth a sentence in the module docs if the order is deliberate.

### 11. Note (non-blocking) — `whoami` treats 403 as K-D1
`crates/foundry-app/src/integrations/discord.rs:234` maps `401 | 403` on `GET /users/@me` to
`TokenRefused`, where d2 names 401 only. A 403 there is still a credential the instance cannot
use, and K-D1's words fit it, so this widening is safe; it is simply not what d2 says.

### 12. Note (non-blocking) — a 2000-character cut can truncate the `Open in Foundry` URL
`crates/foundry-integrations/src/discord/encode.rs:88-96`: when the headline plus detail plus link
already exceed 2000 characters, the whole content is cut, which can leave
`Open in Foundry: <https://…` without its closing bracket. It needs an issue title of roughly
2000 characters to reach, the content stays inside the limit, and `SUPPRESS_EMBEDS` plus the
angle bracket prefix mean nothing renders as a card, so there is no security or limit effect —
only an ugly line in an extreme case. d5 says the content is cut to 2000 with the excerpt first,
which is exactly what the code does, so this is an observation on the ADR's own ordering.

---

## Limits of this review

1. **No command was executed.** The reviewer ran no selector, test, gate, mutant or Quint check
   (the host owns the VM and a probe crafter holds it; cargo and Docker were out of scope by
   instruction). Every native result in "Host evidence consumed" is the host's, cited as its
   operator reported it, and this review records no observation of its own. The verdict therefore
   rests on static reading plus the host's evidence, not on a reproduction.
2. **The Quint model and its planted mutant were not run.** L1 to L5 and `mutantCaught` are judged
   here by reading `discord_permissions.qnt` against `permissions.rs` and against P-D2's
   re-statement. The receipt beside the model is the only evidence that the model-check and the
   mutant run passed.
3. **The mutation threshold is unmeasured** (finding 5), so `CODING_STANDARDS.md:29-31` is neither
   satisfied nor refuted by this review.
4. **No nwdes or nwexpress review packet was supplied** for this Request, so there were no
   generated recording verbs to call and no answer rows to set; this file is the whole review
   record, and the host owns carrying its findings to their owners.
