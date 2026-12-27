Card: t-1227

# Discord follow-ups: lost marker, rate-limit words, status line, test-form words, setting docs

## The problem

The Discord integration examination (docs/feature/discord-integration/examine/verdict.md) referred
five items to candidate review. No delivery has fixed them since:

1. E19 (verdict.md lines 296-300): after Discord revokes Foundry's token, the connection block on the
   workspace integrations page (/workspace/integrations) is unchanged. It still reads
   "Canzan Labs HQ by Priya Raman ... saved ... Replace token" with no attention marker. The loss shows
   only as a dated Activity line. An admin who reads only that block takes the connection for healthy.
   Slack already has a lost arm on the same page (crates/foundry-app/src/integrations/handlers/workspace.rs:253-254,
   `slack_lost` -> `lost_words(ChannelKind::Slack, ..)`); Discord has none.
2. E21 (verdict.md lines 327-329): a Discord 429 (rate limit) is reported in history as
   "Retrying (Discord did not answer)" and "Delivered after 2 attempts (Discord did not answer)".
   Discord did answer; it said slow down. Base text: crates/foundry-integrations/src/wire.rs:80-83,
   ReasonCode::DiscordNoAnswer -> "Discord did not answer"; the classifier is
   crates/foundry-integrations/src/discord/classify.rs.
3. `foundry integrations workspace status` (crates/foundry-app/src/integrations_cli/mod.rs:437-473)
   prints `slack-lost: yes|no` for Slack but no lost line for Discord. Base output for a connected
   Discord: `discord: <server name>` and `discord-token: <saved>` only. An operator cannot see a lost
   Discord connection from the command line.
4. The bot-only form of `foundry integrations discord test` (no --channel;
   crates/foundry-app/src/integrations_cli/discord.rs:167-170) prints `posted: nothing` and
   `status: OK`. "posted: nothing" next to "OK" reads like a failed post. The owner decision
   (verdict.md E24) is that this form only checks the bot, so its output must say that.
5. FOUNDRY_DISCORD_API_BASE_URL is documented in deploy/k8s/README.md:130-136 and CHANGELOG.md:51, but not
   in the RELEASING.md settings table (line ~380, which lists SLACK_API_BASE_URL) and not in
   .env.example, which is where compose and single-binary operators read their settings.

Not in scope: E7 (an examiner expectation defect, no product code) and R-D1 (an owner manual drill).

## What to deliver

- Workspace integrations page: when the Discord connection is lost, its connection block carries a
  visible attention marker and Foundry's own lost words (the shape Slack's lost arm uses), with the
  reconnect action. A healthy connection block is unchanged.
- History and notices: a Discord 429 gets its own reason with words that say Discord asked Foundry to
  wait (for example "Discord asked Foundry to slow down"). Other "no answer" cases (timeouts, 5xx,
  unnamed answers) keep "Discord did not answer". Delivery timing after a 429 is unchanged.
- `foundry integrations workspace status`: prints `discord-lost: yes|no` after the Discord lines,
  in the same form as `slack-lost`, and `discord-lost: no` is printed when Discord is not connected,
  matching how slack-lost behaves.
- `foundry integrations discord test` without --channel: replace `posted: nothing` with a line that
  says no message was sent because no channel was given, for example
  `posted: nothing (no --channel given; bot and server checked)`. Exit code stays 0; `status: OK` stays.
- Docs: add FOUNDRY_DISCORD_API_BASE_URL to the RELEASING.md settings table next to SLACK_API_BASE_URL,
  and to .env.example (commented out, with its default). Add a CHANGELOG.md Unreleased entry for the
  user-visible changes.
- Update the acceptance oracle (crates/foundry-acceptance/tests/features/discord-integration-*.feature
  and crates/foundry-acceptance/src/steps/feature_discord_integration.rs, e.g. the `posted: nothing`
  check at line ~1021) to the new words, oracle first.

## Owner decisions

- Owner chose Express route, size S, all five items in one delivery (2026-12-27).
- Owner decision carried from verdict.md E24: the no --channel form of `discord test` only checks the
  bot; it must not post. This delivery changes only its words.
- Deployment independence (AGENTS.md): no Canzan host, cluster or repo name in code, tests or docs.
- Commit on the lane branch only. Do not push. The root integrates.

## Acceptance

A1 (E19). Given a Discord connection whose token Discord revoked (stand-in `discord-posting token-revoked`,
   then a delivery attempt), the workspace integrations page's Discord connection block shows an
   attention marker and Foundry's lost words, and offers the reconnect action. Check: an acceptance
   scenario in discord-integration-*.feature that reads the block, plus the browser lane if the marker
   is styled. A healthy connection shows no marker (same scenario family, existing connected case).
A2 (E21). Given the stand-in answers 429 with retry_after, the route history line reads Foundry's new
   rate-limit words, not "Discord did not answer"; the message is still delivered once after the wait.
   Closed domain for "other no-answer cases keep the old words": the finite list of DiscordRefusal /
   classify outcomes in crates/foundry-integrations/src/discord/classify.rs other than 429; check: a
   unit test table over that list, and core_properties.rs green.
   *Amended 2026-12-27 (round 1 review, finding OBL-CRAFT-1):* the table lives in
   crates/foundry-integrations/tests/discord_rate_limit_words.rs (host decision on S113; the
   src/discord/** path of the declaration below was a guess), and core_properties.rs is not
   unchanged: its P-D3 property pins the classifier's whole table, so its 429 arm reads the new
   reason. The arm moves with the rule; no assertion is weakened or removed.
A3. `foundry integrations workspace status` prints exactly one `discord-lost: yes|no` line: `yes` for a
   lost connection, `no` for a healthy one and for no connection. Base output has no such line
   (mod.rs:459-465). Check: CLI acceptance or integrations_cli test for the three states.
A4. `foundry integrations discord test` without --channel prints the new posted line instead of
   `posted: nothing`, still prints `status: OK`, exits 0, and makes zero message-create calls on the
   stand-in. Base: discord.rs:168 prints `posted: nothing`. Check: the updated step at
   feature_discord_integration.rs:~1021.
A5. RELEASING.md settings table and .env.example each name FOUNDRY_DISCORD_API_BASE_URL [domain: these two files] with default https://discord.com/api/v10. Check: grep.
Gates: `cargo xtask smoke` prints `xtask smoke :: all gates green` [domain: the gates xtask smoke runs] before each commit [domain: the commits of this lane]. Run tests and gates in the Lima VM through scripts/test-in-lima.sh, never with Docker on the Mac [domain: the test and gate runs of this lane]. Run the Discord
acceptance lane alone with `scripts/test-in-lima.sh bash -c 'source scripts/eip-lanes.sh; eip_lane <tag>'`
(find the Discord tag in scripts/eip-lanes.sh). `cargo xtask ci` green before handoff.

## Declared test changes

crates/foundry-acceptance/tests/features/discord-integration-*.feature | modify | new words for A1-A4
crates/foundry-acceptance/src/steps/feature_discord_integration.rs | modify | steps read the new words and the lost marker
crates/foundry-integrations/tests/discord_rate_limit_words.rs | add | unit table for 429 versus other no-answer outcomes (amended 2026-12-27: it replaces the guessed path crates/foundry-integrations/src/discord/**)
crates/foundry-integrations/tests/core_properties.rs | modify | the 429 arm of P-D3 reads the new rate-limit reason (amended 2026-12-27)
crates/foundry-app/src/integrations_cli/** | modify | discord-lost line and bot-only test words

## Limits and process

Declared scratch folder: ~/.cache/nwave/lane-folders/foundry-9e7243884115/discord-follow-ups

That folder is the reviewer's; do not write in it. Ends when a tool check refuses the violation.
*Amended 2026-12-27:* the executor's scratch folder is the lane's own `.scratch` folder, as the
review packet states; `.gitignore` now ignores it, so the lane can present a commit identity while it
holds its evidence.

Do not read or edit any file outside your lane. Ends when a tool check refuses the violation.

Scratch: write scratch only in <lane>/.scratch, the folder inside your delivery worktree. Git ignores it, and it is removed with the delivery. Ends when a tool check refuses the violation.

Run tests only through `nwave-ai tests run`, never with a file lock and never with a bare pytest: run the files your change selects, run a whole test folder once before READY, delete your base temporary folder after each run, and keep to the owner rule: minimize test execution time and disk use. Ends when a tool check refuses the violation.

Never skip the hooks, by any means. If a hook blocks you, fix its cause; if you cannot, stop and tell the person what the hook said. Commit through all hooks, with the conventional commit type that the acceptance section names. Never use BREAKING CHANGE. Ends when a tool check refuses the violation.

A commit that changes only documents, evidence or records is docs or chore, never feat, fix, perf or refactor; a commit that changes only tests is test. Ends when a tool check refuses the violation.

The lane must have no uncommitted file before you stop. Ends when a tool check refuses the violation.

Generated delivery documents carry the machine's home path (known defect, card t-0512). Apply one literal rule to them: the home folder string becomes ~ and the account name becomes <account>. Never edit them by hand. Search the staged files for /home/, the account name and private product names before you commit.

## Evidence

The RED evidence is a JUnit report of a run of the new tests failing on the base commit. Keep it where the executor declares it, in the workspace, not in docs/feature. Name the base commit and the candidate commit beside it in the closing record.

## Outputs you owe in the closing record

- Name the tier of each new test: unit (at most 10 ms) or integration (within seconds). A test you did not run has no tier claim. Ends when a tool check refuses the violation.
- A list of what was not verified, one line each. Ends when a tool check refuses the violation.

When the candidate is committed and clean, print the review packet with the full commit hash read from git log. Never take the hash from memory or from a report. Then start the independent reviewer and talk to it directly: while a review is open, do not edit, commit or record in the lane. You fix the findings and print a new packet until the review is accepted or an owner decision is needed. Ends when a tool check refuses the violation.
