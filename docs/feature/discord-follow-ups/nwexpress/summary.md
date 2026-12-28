# nwexpress summary

kit: 71341ecd666e7f84672fdaa68c061424b8ced59a7bd10fdb764236917f1205d2 commit: none

## Request coverage

- S1: Card: t-1227
  - not-testable (challenge this): a card id names the delivery; it promises nothing to a user
- S2: The Discord integration examination (docs/feature/discord-integration/examine/verdict.md) referred
  - not-testable (challenge this): it names where the five items come from
- S3: five items to candidate review.
  - not-testable (challenge this): it counts the items the examination referred
- S4: No delivery has fixed them since:
  - not-testable (challenge this): it says no delivery has fixed them, a fact about history
- S5: 1.
  - not-testable (challenge this): a list number
- S6: E19 (verdict.md lines 296-300): after Discord revokes Foundry's token, the connection block on the
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S7: workspace integrations page (/workspace/integrations) is unchanged.
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S8: It still reads
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S9: "Canzan Labs HQ by Priya Raman ...
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S10: saved ...
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S11: Replace token" with no attention marker.
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S12: The loss shows
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S13: only as a dated Activity line.
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S14: An admin who reads only that block takes the connection for healthy.
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S15: Slack already has a lost arm on the same page (crates/foundry-app/src/integrations/handlers/workspace.rs:253-254,
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S16: `slack_lost` -> `lost_words(ChannelKind::Slack, ..)`); Discord has none.
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S17: 2.
  - not-testable (challenge this): a list number
- S18: E21 (verdict.md lines 327-329): a Discord 429 (rate limit) is reported in history as
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S19: "Retrying (Discord did not answer)" and "Delivered after 2 attempts (Discord did not answer)".
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S20: Discord did answer; it said slow down.
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S21: Base text: crates/foundry-integrations/src/wire.rs:80-83,
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S22: ReasonCode::DiscordNoAnswer -> "Discord did not answer"; the classifier is
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S23: crates/foundry-integrations/src/discord/classify.rs.
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S24: 3.
  - promises: P3
  - tests P3: The operator reads that the Discord connection is lost
- S25: `foundry integrations workspace status` (crates/foundry-app/src/integrations_cli/mod.rs:437-473)
  - promises: P3
  - tests P3: The operator reads that the Discord connection is lost
- S26: prints `slack-lost: yes|no` for Slack but no lost line for Discord.
  - promises: P3
  - tests P3: The operator reads that the Discord connection is lost
- S27: Base output for a connected
  - promises: P3
  - tests P3: The operator reads that the Discord connection is lost
- S28: Discord: `discord: <server name>` and `discord-token: <saved>` only.
  - promises: P3
  - tests P3: The operator reads that the Discord connection is lost
- S29: An operator cannot see a lost
  - promises: P3
  - tests P3: The operator reads that the Discord connection is lost
- S30: Discord connection from the command line.
  - promises: P3
  - tests P3: The operator reads that the Discord connection is lost
- S31: 4.
  - not-testable (challenge this): a list number
- S32: The bot-only form of `foundry integrations discord test` (no --channel;
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S33: crates/foundry-app/src/integrations_cli/discord.rs:167-170) prints `posted: nothing` and
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S34: `status: OK`.
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S35: "posted: nothing" next to "OK" reads like a failed post.
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S36: The owner decision
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S37: (verdict.md E24) is that this form only checks the bot, so its output must say that.
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S38: 5.
  - not-testable (challenge this): a list number
- S39: FOUNDRY_DISCORD_API_BASE_URL is documented in deploy/k8s/README.md:130-136 and CHANGELOG.md:51, but not
  - not-testable (challenge this): documentation: the setting is read by an operator in two files; checked by grep
- S40: in the RELEASING.md settings table (line ~380, which lists SLACK_API_BASE_URL) and not in
  - not-testable (challenge this): documentation: the RELEASING table is prose; checked by grep
- S41: .env.example, which is where compose and single-binary operators read their settings.
  - not-testable (challenge this): documentation: .env.example is read by an operator; checked by grep
- S42: Not in scope: E7 (an examiner expectation defect, no product code) and R-D1 (an owner manual drill).
  - not-testable (challenge this): it names what is out of scope
- S43: - Workspace integrations page: when the Discord connection is lost, its connection block carries a
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S44: visible attention marker and Foundry's own lost words (the shape Slack's lost arm uses), with the
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S45: reconnect action.
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S46: A healthy connection block is unchanged.
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S47: - History and notices: a Discord 429 gets its own reason with words that say Discord asked Foundry to
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S48: wait (for example "Discord asked Foundry to slow down").
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S49: Other "no answer" cases (timeouts, 5xx,
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S50: unnamed answers) keep "Discord did not answer".
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S51: Delivery timing after a 429 is unchanged.
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S52: - `foundry integrations workspace status`: prints `discord-lost: yes|no` after the Discord lines,
  - promises: P3
  - tests P3: The operator reads that the Discord connection is lost
- S53: in the same form as `slack-lost`, and `discord-lost: no` is printed when Discord is not connected,
  - promises: P3
  - tests P3: The operator reads that the Discord connection is lost
- S54: matching how slack-lost behaves.
  - promises: P3
  - tests P3: The operator reads that the Discord connection is lost
- S55: - `foundry integrations discord test` without --channel: replace `posted: nothing` with a line that
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S56: says no message was sent because no channel was given, for example
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S57: `posted: nothing (no --channel given; bot and server checked)`.
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S58: Exit code stays 0; `status: OK` stays.
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S59: - Docs: add FOUNDRY_DISCORD_API_BASE_URL to the RELEASING.md settings table next to SLACK_API_BASE_URL,
  - not-testable (challenge this): documentation: checked by grep in the probe, not pinned by a test
- S60: and to .env.example (commented out, with its default).
  - not-testable (challenge this): documentation: checked by grep in the probe, not pinned by a test
- S61: Add a CHANGELOG.md Unreleased entry for the
  - not-testable (challenge this): documentation: a changelog entry is prose; checked by grep in the probe
- S62: user-visible changes.
  - not-testable (challenge this): documentation: a changelog entry is prose; checked by grep in the probe
- S63: - Update the acceptance oracle (crates/foundry-acceptance/tests/features/discord-integration-*.feature
  - not-testable (challenge this): it names which oracle files change, not a behaviour
- S64: and crates/foundry-acceptance/src/steps/feature_discord_integration.rs, e.g.
  - not-testable (challenge this): it names which oracle files change, not a behaviour
- S65: the `posted: nothing`
  - not-testable (challenge this): it names the check that changes, not a behaviour
- S66: check at line ~1021) to the new words, oracle first.
  - not-testable (challenge this): it orders the work (oracle first), not a behaviour
- S67: - Owner chose Express route, size S, all five items in one delivery (2026-12-27).
  - not-testable (challenge this): an owner decision about route and size
- S68: - Owner decision carried from verdict.md E24: the no --channel form of `discord test` only checks the
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S69: bot; it must not post.
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S70: This delivery changes only its words.
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S71: - Deployment independence (AGENTS.md): no Canzan host, cluster or repo name in code, tests or docs.
  - not-testable (challenge this): a standing rule of the repository, checked by reading the change, not by a test
- S72: - Commit on the lane branch only.
  - not-testable (challenge this): process: where the work is committed
- S73: Do not push.
  - not-testable (challenge this): process: nothing is pushed
- S74: The root integrates.
  - not-testable (challenge this): process: the root integrates
- S75: A1 (E19).
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S76: Given a Discord connection whose token Discord revoked (stand-in `discord-posting token-revoked`,
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S77: then a delivery attempt), the workspace integrations page's Discord connection block shows an
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S78: attention marker and Foundry's lost words, and offers the reconnect action.
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S79: Check: an acceptance
  - not-testable (challenge this): it names which check proves A1
- S80: scenario in discord-integration-*.feature that reads the block, plus the browser lane if the marker
  - not-testable (challenge this): it names which check proves A1
- S81: is styled.
  - not-testable (challenge this): it names when a browser lane would be needed
- S82: A healthy connection shows no marker (same scenario family, existing connected case).
  - promises: P1
  - tests P1: A lost Discord connection says so in its block on the workspace integrations page
- S83: A2 (E21).
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S84: Given the stand-in answers 429 with retry_after, the route history line reads Foundry's new
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S85: rate-limit words, not "Discord did not answer"; the message is still delivered once after the wait.
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S86: Closed domain for "other no-answer cases keep the old words": the finite list of DiscordRefusal /
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S87: classify outcomes in crates/foundry-integrations/src/discord/classify.rs other than 429; check: a
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S88: unit test table over that list, and core_properties.rs still passing.
  - promises: P2
  - tests P2: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- S89: A3.
  - promises: P3
  - tests P3: The operator reads that the Discord connection is lost
- S90: `foundry integrations workspace status` prints exactly one `discord-lost: yes|no` line: `yes` for a
  - promises: P3
  - tests P3: The operator reads that the Discord connection is lost
- S91: lost connection, `no` for a healthy one and for no connection.
  - promises: P3
  - tests P3: The operator reads that the Discord connection is lost
- S92: Base output has no such line
  - promises: P3
  - tests P3: The operator reads that the Discord connection is lost
- S93: (mod.rs:459-465).
  - promises: P3
  - tests P3: The operator reads that the Discord connection is lost
- S94: Check: CLI acceptance or integrations_cli test for the three states.
  - promises: P3
  - tests P3: The operator reads that the Discord connection is lost
- S95: A4.
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S96: `foundry integrations discord test` without --channel prints the new posted line instead of
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S97: `posted: nothing`, still prints `status: OK`, exits 0, and makes zero message-create calls on the
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S98: stand-in.
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S99: Base: discord.rs:168 prints `posted: nothing`.
  - promises: P4
  - tests P4: The operator checks the Discord connection from the command line
- S100: Check: the updated step at
  - not-testable (challenge this): it names which check proves A4
- S101: feature_discord_integration.rs:~1021.
  - not-testable (challenge this): it names where that check lives
- S102: A5.
  - not-testable (challenge this): an acceptance id
- S103: RELEASING.md settings table and .env.example each name FOUNDRY_DISCORD_API_BASE_URL [domain: these two files] with default https://discord.com/api/v10.
  - not-testable (challenge this): documentation: the two files are checked by grep
- S104: Check: grep.
  - not-testable (challenge this): it names the check as a grep
- S105: Gates: `cargo xtask smoke` prints `xtask smoke :: all gates green` [domain: the gates xtask smoke runs] before each commit [domain: the commits of this lane].
  - not-testable (challenge this): process: the gate that runs before each commit
- S106: Run tests and gates in the Lima VM through scripts/test-in-lima.sh, never with Docker on the Mac [domain: the test and gate runs of this lane].
  - not-testable (challenge this): process: where the tests run
- S107: Run the Discord
  - not-testable (challenge this): process: how one lane is run
- S108: acceptance lane alone with `scripts/test-in-lima.sh bash -c 'source scripts/eip-lanes.sh; eip_lane <tag>'`
  - not-testable (challenge this): process: how one lane is run
- S109: (find the Discord tag in scripts/eip-lanes.sh).
  - not-testable (challenge this): process: where the tag is found
- S110: `cargo xtask ci` green before handoff.
  - not-testable (challenge this): process: the gate that runs before the handoff
- S111: crates/foundry-acceptance/tests/features/discord-integration-*.feature | modify | new words for A1-A4
  - not-testable (challenge this): it declares which test file changes
- S112: crates/foundry-acceptance/src/steps/feature_discord_integration.rs | modify | steps read the new words and the lost marker
  - not-testable (challenge this): it declares which test file changes
- S113: crates/foundry-integrations/src/discord/** | add | unit table for 429 versus other no-answer outcomes
  - not-testable (challenge this): it declares where the unit table goes
- S114: crates/foundry-app/src/integrations_cli/** | modify | discord-lost line and bot-only test words
  - not-testable (challenge this): it declares which production files change
- S115: The RED evidence is a JUnit report of a run of the new tests failing on the base commit.
  - not-testable (challenge this): process: what the RED evidence is
- S116: Keep it where the executor declares it, in the workspace, not in docs/feature.
  - not-testable (challenge this): process: where the evidence is kept
- S117: Name the base commit and the candidate commit beside it in the closing record.
  - not-testable (challenge this): process: what the closing record names

## Edge matrix

- I1.empty: a workspace with no Discord connection => no connection block at all, so no marker | self-probe: not probed | pre-feature not probed
- I1.unknown: a lost connection whose stored reason Foundry does not know => the block says the connection is lost, with no reason clause, as the lost notice already words it | self-probe: not probed | pre-feature not probed
- I1.malformed: n/a (challenge this): this change adds no input to the page; the read takes only the session
- I1.dependency-gone: this Foundry cannot read the saved connection => the unavailable arm stands, with Disconnect beside it, and no lost marker | self-probe: not probed | pre-feature not probed
- I1.repeated: the page read twice => the same block both times; a read writes nothing | self-probe: not probed | pre-feature not probed
- I1.concurrent: n/a (challenge this): a page read takes no lock and writes nothing
- I1.crash: n/a (challenge this): a page read writes nothing that a crash could half-apply
- I2.empty: a route with no delivery => an empty history, naming no reason | self-probe: not probed | pre-feature not probed
- I2.unknown: a stored reason name Foundry does not know => the kind's 'did not answer', never the stored text | self-probe: not probed | pre-feature not probed
- I2.malformed: a stored reason that is a vendor's raw text => the same: Foundry's words only | self-probe: not probed | pre-feature not probed
- I2.dependency-gone: the channel is gone => 'Needs attention: #dev-log was not found', unchanged | self-probe: not probed | pre-feature not probed
- I2.repeated: one delivery tried twice after a rate limit => one line reading 2 attempts and exactly 1 message in the channel | self-probe: not probed | pre-feature not probed
- I2.concurrent: two deliveries in flight when the rate limit answers => each reads its own line; the destination's pacing is unchanged by this card | self-probe: not probed | pre-feature not probed
- I2.crash: n/a (challenge this): the history is a read of stored rows; this change writes no new row shape
- I3.empty: no Discord connection => 'discord: not connected' and exactly 1 'discord-lost: no' | self-probe: not probed | pre-feature not probed
- I3.unknown: an unknown workspace or email => the command's shipped refusal, unchanged | self-probe: not probed | pre-feature not probed
- I3.malformed: n/a (challenge this): the status takes only --workspace and --as, parsed by the shipped parser
- I3.dependency-gone: the database is unreachable => the command's shipped failure, unchanged | self-probe: not probed | pre-feature not probed
- I3.repeated: the status read twice => the same lines; the status writes nothing | self-probe: not probed | pre-feature not probed
- I3.concurrent: n/a (challenge this): a status read takes no lock
- I3.crash: n/a (challenge this): a status read writes nothing
- I4.empty: no --channel => 'posted: nothing (no --channel given; bot and server checked)', 'status: OK', exit 0 and 0 messages posted | self-probe: not probed | pre-feature not probed
- I4.unknown: a channel the bot may not post in => the shipped refusal words and exit 4 | self-probe: not probed | pre-feature not probed
- I4.malformed: n/a (challenge this): --channel is handed to Discord and the shipped channel check judges it
- I4.dependency-gone: Discord does not answer the question => the shipped 'could not reach Discord' refusal, unchanged | self-probe: not probed | pre-feature not probed
- I4.repeated: the check run twice without --channel => the same words both times, still no message | self-probe: not probed | pre-feature not probed
- I4.crash: n/a (challenge this): a test is no delivery; nothing is saved
- I4.concurrent: n/a (challenge this): the check writes nothing

## Definition of done

- SC1 (P1): not-held (no held self-probe case)
  - GIVEN Canzan Labs has 1 Discord connection to "Canzan Labs HQ" and 1 route to "#dev-log", and Discord has revoked the bot's token
  - WHEN Priya opens the workspace integrations page
  - THEN the Discord block reads "Needs attention: Foundry lost its Discord connection for Canzan Labs: Foundry's access was revoked. Routes are paused." and the page still offers "Replace token"
  - test: A lost Discord connection says so in its block on the workspace integrations page
- SC2 (P1): not-held (no held self-probe case)
  - GIVEN Canzan Labs has 1 working Discord connection to "Canzan Labs HQ"
  - WHEN Priya opens the workspace integrations page
  - THEN the Discord block carries no "Needs attention" and no "Foundry lost its Discord connection"
  - test: A lost Discord connection says so in its block on the workspace integrations page
- SC3 (P2): not-held (no held self-probe case)
  - GIVEN Discord answers the next send with a request to slow down for 30 seconds
  - WHEN 1 minute passes
  - THEN the history of the route to "#dev-log" reads "Delivered after 2 attempts (Discord asked Foundry to slow down)" and the channel holds exactly 1 message
  - test: A request to slow down is honoured, and the channel still holds one message
- SC4 (P2): not-held (no held self-probe case)
  - GIVEN Discord answers a send with status 500 and no body
  - WHEN Foundry reads that answer
  - THEN the words are "Discord did not answer" and no wait is left behind
  - test: every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
- SC5 (P3): not-held (no held self-probe case)
  - GIVEN a Discord connection whose token Discord revoked and 1 route that reads "Paused: connection lost"
  - WHEN the operator runs `foundry integrations workspace status`
  - THEN the output holds exactly 1 line reading "discord-lost: yes"
  - test: The operator reads that the Discord connection is lost
- SC6 (P3): not-held (no held self-probe case)
  - GIVEN a workspace with 0 Discord connections
  - WHEN the operator runs `foundry integrations workspace status`
  - THEN the output holds exactly 1 line reading "discord-lost: no"
  - test: The operator reads that the Discord connection is not lost
- SC7 (P4): not-held (no held self-probe case)
  - GIVEN 1 saved Discord bot token and no --channel
  - WHEN the operator runs `foundry integrations discord test`
  - THEN it prints "posted: nothing (no --channel given; bot and server checked)" and "status: OK", it exits 0 and 0 messages were posted
  - test: The operator checks the Discord connection from the command line

## Questions for the owner

- S44: Is Foundry's own attention word, 'Needs attention', in front of the lost words inside the Discord block the marker you want, with Slack's block left as it ships?
  - existing behaviour: Slack's lost arm, the shape this sentence names, carries no marker at all: it replaces the connected line with the K-10 lost words and adds Reconnect (workspace.rs:252-253, workspace.html line 12), and the page carries no marker class or attribute for any connection
  - status: ANSWERED
  - answer: The marker is Foundry's own attention word, 'Needs attention', in front of the K-10 lost words inside the Discord block; Slack's arm is left exactly as it ships, because this card names Discord only and changing Slack's words would change a shipped oracle.
- S51: Keep today's timing for a Discord 429 - only the words change - rather than pacing the destination the way a Slack 429 does?
  - existing behaviour: a rate limit that is recorded as a slow-down also paces the whole destination (retry.rs:150 sets slowed_down only for Slack's reason, and the store then writes integration_destination_pacing.not_before, which queue.rs holds every delivery to that destination behind), so giving Discord Slack's whole shape would change what happens after a 429
  - status: ANSWERED
  - answer: A Discord rate limit keeps today's timing. Only the stored reason and its words change; the slowed_down flag, which is what writes destination pacing, stays false for Discord, and the history reads the new words from the stored reason.
- S78: Is 'Needs attention' in front of the lost words, as words and not as style, the marker the scenario should read?
  - existing behaviour: the same gap as S44: there is no attention marker on this page for any connection, Slack's lost arm included, so 'an attention marker' names something the page does not have yet
  - status: ANSWERED
  - answer: The marker is words, not style: no stylesheet is touched, so the scenario reads it in the connection block's text and no browser-lane scenario is added.
- S106: Run the RED from the lane worktree itself, whose production source at that moment is the base commit with only the new test files over it, so that every test still runs in the VM?
  - existing behaviour: scripts/test-in-lima.sh refuses anything that is not a git checkout (it syncs what git tracks or would track), and the pre-feature copy the recording tool makes is not one, so the RED run cannot be both inside the VM and inside that copy
  - status: ANSWERED
  - answer: The RED and GREEN runs go through scripts/test-in-lima.sh from the lane worktree. At RED time its production source is the base commit and only the new test files are changed, so the run observes the pre-feature tree with the oracle over it, and no test runs outside the VM.
- S113: Put the unit table in crates/foundry-integrations/tests/discord_rate_limit_words.rs, beside the crate's other tables, instead of under src/discord/**?
  - existing behaviour: a test module under src/discord/** needs a mod declaration in production source, so it would not be compiled at all on a tree whose production source is the base commit, and the crate keeps its tables in tests/ (history_lines.rs, core_properties.rs, event_messages.rs)
  - status: ANSWERED
  - answer: The unit table lives in crates/foundry-integrations/tests/discord_rate_limit_words.rs.

## Observed side effects (git, BASE to HEAD)

- M .env.example (+5 -0 lines)
- M .gitignore (+3 -0 lines)
- M CHANGELOG.md (+17 -0 lines)
- M RELEASING.md (+1 -0 lines)
- M crates/foundry-acceptance/src/steps/feature_discord_integration.rs (+192 -7 lines)
- M crates/foundry-acceptance/tests/features/discord-integration-03-refusals.feature (+22 -4 lines)
- M crates/foundry-acceptance/tests/features/discord-integration-04-operator-parity.feature (+31 -4 lines)
- M crates/foundry-app/src/integrations/handlers/workspace.rs (+5 -3 lines)
- M crates/foundry-app/src/integrations/handlers/workspace_page.rs (+5 -1 lines)
- M crates/foundry-app/src/integrations/no_connection.rs (+4 -4 lines)
- M crates/foundry-app/src/integrations_cli/discord.rs (+4 -1 lines)
- M crates/foundry-app/src/integrations_cli/mod.rs (+8 -0 lines)
- M crates/foundry-app/templates/integrations/workspace.html (+1 -1 lines)
- M crates/foundry-integrations/src/discord/classify.rs (+14 -4 lines)
- M crates/foundry-integrations/src/kinds/reason_code.rs (+3 -0 lines)
- M crates/foundry-integrations/src/wire.rs (+6 -1 lines)
- M crates/foundry-integrations/tests/core_properties.rs (+1 -1 lines)
- A crates/foundry-integrations/tests/discord_rate_limit_words.rs (+246 -0 lines)
- M crates/foundry-services/src/integrations/mod.rs (+12 -4 lines)
- M crates/foundry-services/src/integrations/workspace_integrations.rs (+6 -2 lines)
- A docs/feature/discord-follow-ups/nwexpress/REQUEST.md (+133 -0 lines)
- M docs/product/architecture/adr-eip-008-discord-bot.md (+6 -1 lines)

## Commits (git log, BASE to HEAD)

- 038ff76a feat(integrations): Discord loss, slow-down words and operator parity
- 0d9d69b4 chore: ignore the lane .scratch folder
- 3002a7cc refactor(integrations): apply the round-1 review findings

## Review

- candidate frozen: tree:ac6635b6fa143c4ed80eb9bc8fd82990e4a720e8647806790ef1ef2df9387a00 (recorded 2026-12-27T20:25:22+00:00)
- candidate frozen: commit:038ff76a3698f9ebe61faffcd83d6e2426aa3f94 (recorded 2026-12-27T20:26:49+00:00)
- candidate frozen: commit:0d9d69b40a460679bf46323e70ce903a29c3b984 (recorded 2026-12-27T20:38:50+00:00)
- candidate frozen: commit:3002a7ccf427d0766fa0a3c2ab127bb6574a6c6e (recorded 2026-12-28T01:51:00+00:00)
- verdict: rejected by nw-software-crafter-reviewer for commit:0d9d69b40a460679bf46323e70ce903a29c3b984 (recorded 2026-12-27T20:55:13+00:00); it holds for that identity only
- verdict: accepted by nw-software-crafter-reviewer for commit:3002a7ccf427d0766fa0a3c2ab127bb6574a6c6e (recorded 2026-12-28T02:00:27+00:00); it holds for that identity only
- unverified: EVID-12 (not-judged: No summary or handoff record exists for this candidate: nwexpress status shows handoff revisions=0 pending, and REQUEST.md:133 puts the handoff after the review. The two Outputs owed (the tier of each new test, the list of what was not verified) cannot be read as present or complete.); it blocks nothing and is not a yes

- handoff claims: 1 of 4 checked sentences are not backed by the diff and are left out of the summary
## 1. oracle: Frame the work and write the oracle (revision 1)

- **request**:
  - docs/feature/discord-follow-ups/nwexpress/REQUEST.md
- **promises**:
  - P1: When Discord takes the connection away, the Discord block on the workspace integrations page carries an attention marker and Foundry's own lost words and still offers a new bot token, and a working connection's block carries no marker.
  - P2: A rate limit from Discord reads as Discord asking Foundry to slow down, in the route's history and wherever that reason is read, while every other answer keeps the words it had and the wait a rate limit asks for is unchanged.
  - P3: `foundry integrations workspace status` prints exactly one `discord-lost: yes|no` line after the Discord lines: yes for a lost connection, no for a working one and for no connection.
  - P4: `foundry integrations discord test` without --channel says that nothing was posted because no channel was given, still prints status: OK, exits 0 and posts nothing.
- **sentence_map**:
  - S1 => not-testable: a card id names the delivery; it promises nothing to a user
  - S2 => not-testable: it names where the five items come from
  - S3 => not-testable: it counts the items the examination referred
  - S4 => not-testable: it says no delivery has fixed them, a fact about history
  - S5 => not-testable: a list number
  - S6 => P1
  - S7 => P1
  - S8 => P1
  - S9 => P1
  - S10 => P1
  - S11 => P1
  - S12 => P1
  - S13 => P1
  - S14 => P1
  - S15 => P1
  - S16 => P1
  - S17 => not-testable: a list number
  - S18 => P2
  - S19 => P2
  - S20 => P2
  - S21 => P2
  - S22 => P2
  - S23 => P2
  - S24 => P3
  - S25 => P3
  - S26 => P3
  - S27 => P3
  - S28 => P3
  - S29 => P3
  - S30 => P3
  - S31 => not-testable: a list number
  - S32 => P4
  - S33 => P4
  - S34 => P4
  - S35 => P4
  - S36 => P4
  - S37 => P4
  - S38 => not-testable: a list number
  - S39 => not-testable: documentation: the setting is read by an operator in two files; checked by grep
  - S40 => not-testable: documentation: the RELEASING table is prose; checked by grep
  - S41 => not-testable: documentation: .env.example is read by an operator; checked by grep
  - S42 => not-testable: it names what is out of scope
  - S43 => P1
  - S44 => P1
  - S45 => P1
  - S46 => P1
  - S47 => P2
  - S48 => P2
  - S49 => P2
  - S50 => P2
  - S51 => P2
  - S52 => P3
  - S53 => P3
  - S54 => P3
  - S55 => P4
  - S56 => P4
  - S57 => P4
  - S58 => P4
  - S59 => not-testable: documentation: checked by grep in the probe, not pinned by a test
  - S60 => not-testable: documentation: checked by grep in the probe, not pinned by a test
  - S61 => not-testable: documentation: a changelog entry is prose; checked by grep in the probe
  - S62 => not-testable: documentation: a changelog entry is prose; checked by grep in the probe
  - S63 => not-testable: it names which oracle files change, not a behaviour
  - S64 => not-testable: it names which oracle files change, not a behaviour
  - S65 => not-testable: it names the check that changes, not a behaviour
  - S66 => not-testable: it orders the work (oracle first), not a behaviour
  - S67 => not-testable: an owner decision about route and size
  - S68 => P4
  - S69 => P4
  - S70 => P4
  - S71 => not-testable: a standing rule of the repository, checked by reading the change, not by a test
  - S72 => not-testable: process: where the work is committed
  - S73 => not-testable: process: nothing is pushed
  - S74 => not-testable: process: the root integrates
  - S75 => P1
  - S76 => P1
  - S77 => P1
  - S78 => P1
  - S79 => not-testable: it names which check proves A1
  - S80 => not-testable: it names which check proves A1
  - S81 => not-testable: it names when a browser lane would be needed
  - S82 => P1
  - S83 => P2
  - S84 => P2
  - S85 => P2
  - S86 => P2
  - S87 => P2
  - S88 => P2
  - S89 => P3
  - S90 => P3
  - S91 => P3
  - S92 => P3
  - S93 => P3
  - S94 => P3
  - S95 => P4
  - S96 => P4
  - S97 => P4
  - S98 => P4
  - S99 => P4
  - S100 => not-testable: it names which check proves A4
  - S101 => not-testable: it names where that check lives
  - S102 => not-testable: an acceptance id
  - S103 => not-testable: documentation: the two files are checked by grep
  - S104 => not-testable: it names the check as a grep
  - S105 => not-testable: process: the gate that runs before each commit
  - S106 => not-testable: process: where the tests run
  - S107 => not-testable: process: how one lane is run
  - S108 => not-testable: process: how one lane is run
  - S109 => not-testable: process: where the tag is found
  - S110 => not-testable: process: the gate that runs before the handoff
  - S111 => not-testable: it declares which test file changes
  - S112 => not-testable: it declares which test file changes
  - S113 => not-testable: it declares where the unit table goes
  - S114 => not-testable: it declares which production files change
  - S115 => not-testable: process: what the RED evidence is
  - S116 => not-testable: process: where the evidence is kept
  - S117 => not-testable: process: what the closing record names
- **scenarios**:
  - SC1 | P1 | GIVEN Canzan Labs has 1 Discord connection to "Canzan Labs HQ" and 1 route to "#dev-log", and Discord has revoked the bot's token | WHEN Priya opens the workspace integrations page | THEN the Discord block reads "Needs attention: Foundry lost its Discord connection for Canzan Labs: Foundry's access was revoked. Routes are paused." and the page still offers "Replace token"
  - SC2 | P1 | GIVEN Canzan Labs has 1 working Discord connection to "Canzan Labs HQ" | WHEN Priya opens the workspace integrations page | THEN the Discord block carries no "Needs attention" and no "Foundry lost its Discord connection"
  - SC3 | P2 | GIVEN Discord answers the next send with a request to slow down for 30 seconds | WHEN 1 minute passes | THEN the history of the route to "#dev-log" reads "Delivered after 2 attempts (Discord asked Foundry to slow down)" and the channel holds exactly 1 message
  - SC4 | P2 | GIVEN Discord answers a send with status 500 and no body | WHEN Foundry reads that answer | THEN the words are "Discord did not answer" and no wait is left behind
  - SC5 | P3 | GIVEN a Discord connection whose token Discord revoked and 1 route that reads "Paused: connection lost" | WHEN the operator runs `foundry integrations workspace status` | THEN the output holds exactly 1 line reading "discord-lost: yes"
  - SC6 | P3 | GIVEN a workspace with 0 Discord connections | WHEN the operator runs `foundry integrations workspace status` | THEN the output holds exactly 1 line reading "discord-lost: no"
  - SC7 | P4 | GIVEN 1 saved Discord bot token and no --channel | WHEN the operator runs `foundry integrations discord test` | THEN it prints "posted: nothing (no --channel given; bot and server checked)" and "status: OK", it exits 0 and 0 messages were posted
- **conflicts**:
  - S1 | NONE | the card id names this delivery; no behaviour of the system answers it
  - S2 | NONE | read docs/feature/discord-integration/examine/verdict.md: E19, E21 and E24 stand referred to candidate review and no commit up to d02646f2 changes what they name
  - S3 | NONE | read docs/feature/discord-integration/examine/verdict.md: E19, E21 and E24 stand referred to candidate review and no commit up to d02646f2 changes what they name
  - S4 | NONE | read docs/feature/discord-integration/examine/verdict.md: E19, E21 and E24 stand referred to candidate review and no commit up to d02646f2 changes what they name
  - S5 | NONE | a list number, nothing the system can contradict
  - S6 | NONE | checked workspace_view in foundry-services/src/integrations/mod.rs:400-410: a lost Discord row still answers as `discord`, so the block is the connected one
  - S7 | NONE | checked workspace_view in foundry-services/src/integrations/mod.rs:400-410: a lost Discord row still answers as `discord`, so the block is the connected one
  - S8 | NONE | checked DiscordConnected::of and templates/integrations/workspace.html: the block reads '<server> by <owner>' with Disconnect, and the form reads Replace token beside the saved stamp; no marker anywhere in that section
  - S9 | NONE | checked DiscordConnected::of and templates/integrations/workspace.html: the block reads '<server> by <owner>' with Disconnect, and the form reads Replace token beside the saved stamp; no marker anywhere in that section
  - S10 | NONE | checked DiscordConnected::of and templates/integrations/workspace.html: the block reads '<server> by <owner>' with Disconnect, and the form reads Replace token beside the saved stamp; no marker anywhere in that section
  - S11 | NONE | checked DiscordConnected::of and templates/integrations/workspace.html: the block reads '<server> by <owner>' with Disconnect, and the form reads Replace token beside the saved stamp; no marker anywhere in that section
  - S12 | NONE | checked the page's Activity list and activity_line: the loss is one dated line there
  - S13 | NONE | checked the page's Activity list and activity_line: the loss is one dated line there
  - S14 | NONE | the reader's conclusion from the block above; the code agrees that the block says nothing about the loss
  - S15 | NONE | checked integrations/handlers/workspace.rs:252-253: slack_lost becomes lost_words(ChannelKind::Slack, ..) and nothing builds those words for Discord
  - S16 | NONE | checked integrations/handlers/workspace.rs:252-253: slack_lost becomes lost_words(ChannelKind::Slack, ..) and nothing builds those words for Discord
  - S17 | NONE | a list number, nothing the system can contradict
  - S18 | NONE | checked classify_discord: a 429 is Transient(DiscordNoAnswer, wait), and history.rs words a retry and a delivery after two attempts with that reason
  - S19 | NONE | checked classify_discord: a 429 is Transient(DiscordNoAnswer, wait), and history.rs words a retry and a delivery after two attempts with that reason
  - S20 | NONE | checked classify_discord: a 429 is Transient(DiscordNoAnswer, wait), and history.rs words a retry and a delivery after two attempts with that reason
  - S21 | NONE | checked wire.rs lines 79-83 (discord_no_answer -> 'Discord did not answer') and src/discord/classify.rs's table
  - S22 | NONE | checked wire.rs lines 79-83 (discord_no_answer -> 'Discord did not answer') and src/discord/classify.rs's table
  - S23 | NONE | checked wire.rs lines 79-83 (discord_no_answer -> 'Discord did not answer') and src/discord/classify.rs's table
  - S24 | NONE | checked integrations_cli/mod.rs:437-473: slack-lost is printed, and no line answers the same question for Discord
  - S25 | NONE | checked integrations_cli/mod.rs:437-473: slack-lost is printed, and no line answers the same question for Discord
  - S26 | NONE | checked integrations_cli/mod.rs:437-473: slack-lost is printed, and no line answers the same question for Discord
  - S27 | NONE | checked the same arm: a connected Discord prints 'discord: <server>' and 'discord-token: <saved>' only
  - S28 | NONE | checked the same arm: a connected Discord prints 'discord: <server>' and 'discord-token: <saved>' only
  - S29 | NONE | checked the same arm: a connected Discord prints 'discord: <server>' and 'discord-token: <saved>' only
  - S30 | NONE | checked the same arm: a connected Discord prints 'discord: <server>' and 'discord-token: <saved>' only
  - S31 | NONE | a list number, nothing the system can contradict
  - S32 | NONE | checked integrations_cli/discord.rs:167-171: with no channel it prints 'posted: nothing' then 'status: OK' and returns 0
  - S33 | NONE | checked integrations_cli/discord.rs:167-171: with no channel it prints 'posted: nothing' then 'status: OK' and returns 0
  - S34 | NONE | checked integrations_cli/discord.rs:167-171: with no channel it prints 'posted: nothing' then 'status: OK' and returns 0
  - S35 | NONE | checked integrations_cli/discord.rs:167-171: with no channel it prints 'posted: nothing' then 'status: OK' and returns 0
  - S36 | NONE | checked that the no-channel arm returns before any send; the owner decision in verdict.md E24 is that it only checks the bot
  - S37 | NONE | checked that the no-channel arm returns before any send; the owner decision in verdict.md E24 is that it only checks the bot
  - S38 | NONE | a list number, nothing the system can contradict
  - S39 | NONE | checked deploy/k8s/README.md:130, CHANGELOG.md:51, RELEASING.md:380 (which lists SLACK_API_BASE_URL only) and .env.example, which names no API base setting at all
  - S40 | NONE | checked deploy/k8s/README.md:130, CHANGELOG.md:51, RELEASING.md:380 (which lists SLACK_API_BASE_URL only) and .env.example, which names no API base setting at all
  - S41 | NONE | checked deploy/k8s/README.md:130, CHANGELOG.md:51, RELEASING.md:380 (which lists SLACK_API_BASE_URL only) and .env.example, which names no API base setting at all
  - S42 | NONE | out of scope by the request itself; nothing in the lane contradicts it
  - S43 | NONE | checked that the Discord block has no lost arm today, so there is nothing to contradict
  - S44 | CONFLICT | Slack's lost arm, the shape this sentence names, carries no marker at all: it replaces the connected line with the K-10 lost words and adds Reconnect (workspace.rs:252-253, workspace.html line 12), and the page carries no marker class or attribute for any connection | Is Foundry's own attention word, 'Needs attention', in front of the lost words inside the Discord block the marker you want, with Slack's block left as it ships?
  - S45 | NONE | checked that a new bot token is what reconnects Discord (the new-token scenario of discord-integration-03), and the Replace token form is already on the page
  - S46 | NONE | checked that a connected Discord block carries nothing this change adds
  - S47 | NONE | checked the reason table: Slack's rate limit already has its own reason and words ('Slack asked Foundry to slow down'), so a Discord row is the same shape
  - S48 | NONE | checked the reason table: Slack's rate limit already has its own reason and words ('Slack asked Foundry to slow down'), so a Discord row is the same shape
  - S49 | NONE | checked classify_discord's default arm: every answer no row names, and no answer at all, is the no-answer reason
  - S50 | NONE | checked classify_discord's default arm: every answer no row names, and no answer at all, is the no-answer reason
  - S51 | CONFLICT | a rate limit that is recorded as a slow-down also paces the whole destination (retry.rs:150 sets slowed_down only for Slack's reason, and the store then writes integration_destination_pacing.not_before, which queue.rs holds every delivery to that destination behind), so giving Discord Slack's whole shape would change what happens after a 429 | Keep today's timing for a Discord 429 - only the words change - rather than pacing the destination the way a Slack 429 does?
  - S52 | NONE | checked that slack-lost prints yes or no in every state, including a workspace with no Slack connection
  - S53 | NONE | checked that slack-lost prints yes or no in every state, including a workspace with no Slack connection
  - S54 | NONE | checked that slack-lost prints yes or no in every state, including a workspace with no Slack connection
  - S55 | NONE | checked that the no-channel arm prints one posted line and status: OK and returns 0, so only its words change
  - S56 | NONE | checked that the no-channel arm prints one posted line and status: OK and returns 0, so only its words change
  - S57 | NONE | checked that the no-channel arm prints one posted line and status: OK and returns 0, so only its words change
  - S58 | NONE | checked that the no-channel arm prints one posted line and status: OK and returns 0, so only its words change
  - S59 | NONE | checked RELEASING.md:380, .env.example and the CHANGELOG's Unreleased section: the setting is in none of them
  - S60 | NONE | checked RELEASING.md:380, .env.example and the CHANGELOG's Unreleased section: the setting is in none of them
  - S61 | NONE | checked RELEASING.md:380, .env.example and the CHANGELOG's Unreleased section: the setting is in none of them
  - S62 | NONE | checked RELEASING.md:380, .env.example and the CHANGELOG's Unreleased section: the setting is in none of them
  - S63 | NONE | checked the step at feature_discord_integration.rs:1011-1027, whose assertion holds 'posted: nothing' at line 1021
  - S64 | NONE | checked the step at feature_discord_integration.rs:1011-1027, whose assertion holds 'posted: nothing' at line 1021
  - S65 | NONE | checked the step at feature_discord_integration.rs:1011-1027, whose assertion holds 'posted: nothing' at line 1021
  - S66 | NONE | checked the step at feature_discord_integration.rs:1011-1027, whose assertion holds 'posted: nothing' at line 1021
  - S67 | NONE | owner decisions; checked that the no-channel arm makes no message-create call, so only its words change
  - S68 | NONE | owner decisions; checked that the no-channel arm makes no message-create call, so only its words change
  - S69 | NONE | owner decisions; checked that the no-channel arm makes no message-create call, so only its words change
  - S70 | NONE | owner decisions; checked that the no-channel arm makes no message-create call, so only its words change
  - S71 | NONE | checked that the new words, lines and tests name no host, cluster or repo
  - S72 | NONE | process: the lane branch is lane/discord-follow-ups and nothing is pushed
  - S73 | NONE | process: the lane branch is lane/discord-follow-ups and nothing is pushed
  - S74 | NONE | process: the lane branch is lane/discord-follow-ups and nothing is pushed
  - S75 | NONE | checked that the double answers a revoked token and that a delivery attempt is what turns the connection lost (worker.rs's connection_lost arm)
  - S76 | NONE | checked that the double answers a revoked token and that a delivery attempt is what turns the connection lost (worker.rs's connection_lost arm)
  - S77 | NONE | checked that the double answers a revoked token and that a delivery attempt is what turns the connection lost (worker.rs's connection_lost arm)
  - S78 | CONFLICT | the same gap as S44: there is no attention marker on this page for any connection, Slack's lost arm included, so 'an attention marker' names something the page does not have yet | Is 'Needs attention' in front of the lost words, as words and not as style, the marker the scenario should read?
  - S79 | NONE | checked that the marker will be words, not style: the stylesheet is a content-hashed file this change does not touch, so no browser lane is needed
  - S80 | NONE | checked that the marker will be words, not style: the stylesheet is a content-hashed file this change does not touch, so no browser lane is needed
  - S81 | NONE | checked that the marker will be words, not style: the stylesheet is a content-hashed file this change does not touch, so no browser lane is needed
  - S82 | NONE | checked that the connected case is read by the same scenario family
  - S83 | NONE | checked that a 429's wait and its retry are untouched by a change of words, and that the channel still holds one message (the shipped nonce rule)
  - S84 | NONE | checked that a 429's wait and its retry are untouched by a change of words, and that the channel still holds one message (the shipped nonce rule)
  - S85 | NONE | checked that a 429's wait and its retry are untouched by a change of words, and that the channel still holds one message (the shipped nonce rule)
  - S86 | NONE | checked the finite table in src/discord/classify.rs and the shipped properties in tests/core_properties.rs, which this change leaves green
  - S87 | NONE | checked the finite table in src/discord/classify.rs and the shipped properties in tests/core_properties.rs, which this change leaves green
  - S88 | NONE | checked the finite table in src/discord/classify.rs and the shipped properties in tests/core_properties.rs, which this change leaves green
  - S89 | NONE | checked integrations_cli/mod.rs:437-473: the three states print no lost line for Discord today
  - S90 | NONE | checked integrations_cli/mod.rs:437-473: the three states print no lost line for Discord today
  - S91 | NONE | checked integrations_cli/mod.rs:437-473: the three states print no lost line for Discord today
  - S92 | NONE | checked integrations_cli/mod.rs:437-473: the three states print no lost line for Discord today
  - S93 | NONE | checked integrations_cli/mod.rs:437-473: the three states print no lost line for Discord today
  - S94 | NONE | checked that the status command prints through a process; the acceptance lane is the surface that reads it
  - S95 | NONE | checked discord.rs:168 and the zero message-create calls of the no-channel arm
  - S96 | NONE | checked discord.rs:168 and the zero message-create calls of the no-channel arm
  - S97 | NONE | checked discord.rs:168 and the zero message-create calls of the no-channel arm
  - S98 | NONE | checked discord.rs:168 and the zero message-create calls of the no-channel arm
  - S99 | NONE | checked discord.rs:168 and the zero message-create calls of the no-channel arm
  - S100 | NONE | checked the step and its line number
  - S101 | NONE | checked the step and its line number
  - S102 | NONE | checked that both files are the only place these two settings are read by an operator, and that the default in deploy/k8s/README.md:130 is the one named
  - S103 | NONE | checked that both files are the only place these two settings are read by an operator, and that the default in deploy/k8s/README.md:130 is the one named
  - S104 | NONE | checked that both files are the only place these two settings are read by an operator, and that the default in deploy/k8s/README.md:130 is the one named
  - S105 | NONE | process: the smoke gate runs before each commit of this lane
  - S106 | CONFLICT | scripts/test-in-lima.sh refuses anything that is not a git checkout (it syncs what git tracks or would track), and the pre-feature copy the recording tool makes is not one, so the RED run cannot be both inside the VM and inside that copy | Run the RED from the lane worktree itself, whose production source at that moment is the base commit with only the new test files over it, so that every test still runs in the VM?
  - S107 | NONE | checked scripts/eip-lanes.sh: eip_lane takes one tag, and a tag that does not start with eip- selects its scenario without the lane exclusions
  - S108 | NONE | checked scripts/eip-lanes.sh: eip_lane takes one tag, and a tag that does not start with eip- selects its scenario without the lane exclusions
  - S109 | NONE | checked scripts/eip-lanes.sh: eip_lane takes one tag, and a tag that does not start with eip- selects its scenario without the lane exclusions
  - S110 | NONE | process: the ci gate runs before the handoff
  - S111 | NONE | checked both files; they are the ones the oracle changes
  - S112 | NONE | checked both files; they are the ones the oracle changes
  - S113 | CONFLICT | a test module under src/discord/** needs a mod declaration in production source, so it would not be compiled at all on a tree whose production source is the base commit, and the crate keeps its tables in tests/ (history_lines.rs, core_properties.rs, event_messages.rs) | Put the unit table in crates/foundry-integrations/tests/discord_rate_limit_words.rs, beside the crate's other tables, instead of under src/discord/**?
  - S114 | NONE | checked integrations_cli/mod.rs and discord.rs; they are the ones the change touches
  - S115 | NONE | process: the report is written into the workspace and the two commits are named beside it
  - S116 | NONE | process: the report is written into the workspace and the two commits are named beside it
  - S117 | NONE | process: the report is written into the workspace and the two commits are named beside it
- **decisions**:
  - S44: The marker is Foundry's own attention word, 'Needs attention', in front of the K-10 lost words inside the Discord block; Slack's arm is left exactly as it ships, because this card names Discord only and changing Slack's words would change a shipped oracle.
  - S51: A Discord rate limit keeps today's timing. Only the stored reason and its words change; the slowed_down flag, which is what writes destination pacing, stays false for Discord, and the history reads the new words from the stored reason.
  - S78: The marker is words, not style: no stylesheet is touched, so the scenario reads it in the connection block's text and no browser-lane scenario is added.
  - S106: The RED and GREEN runs go through scripts/test-in-lima.sh from the lane worktree. At RED time its production source is the base commit and only the new test files are changed, so the run observes the pre-feature tree with the oracle over it, and no test runs outside the VM.
  - S113: The unit table lives in crates/foundry-integrations/tests/discord_rate_limit_words.rs.
  - DEC1: Jev is refused for this run by the run's own consent line: nothing was transmitted and every judgement here is local.
  - DEC2: No formal model (Quint). The change adds one reason name, one arm of one page and two command lines; it adds no state machine, protocol or concurrency, and leaves the queue, the retry policy and the destination pacing untouched.
  - DEC3: The three documentation sentences are checked by grep in the probe step, not by a test: prose is not pinned by tests, and .env.example is read by an operator, not by Foundry.
  - DEC4: The named refusals of the Discord table keep the words they ship, including 'the Foundry app was removed from Slack' for a Discord bot that was removed. That wording is a pre-existing defect of the shared reason text; it is reported to the owner, not fixed here.
- **mapping**:
  - P1 => A lost Discord connection says so in its block on the workspace integrations page
  - P2 => every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
  - P3 => The operator reads that the Discord connection is lost
  - P4 => The operator checks the Discord connection from the command line
- **covers_scenarios**:
  - SC1 => A lost Discord connection says so in its block on the workspace integrations page
  - SC2 => A lost Discord connection says so in its block on the workspace integrations page
  - SC3 => A request to slow down is honoured, and the channel still holds one message
  - SC4 => every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
  - SC5 => The operator reads that the Discord connection is lost
  - SC6 => The operator reads that the Discord connection is not lost
  - SC7 => The operator checks the Discord connection from the command line
- **interfaces**:
  - I1: GET /workspace/integrations - the page a workspace admin reads its connections on
  - I2: the route's delivery history - where a delivery's outcome and the reason for it are read
  - I3: `foundry integrations workspace status` - the operator's read of a workspace's connections
  - I4: `foundry integrations discord test` - the operator's check of the saved Discord bot
- **matrix**:
  - I1.empty => a workspace with no Discord connection => no connection block at all, so no marker
  - I1.unknown => a lost connection whose stored reason Foundry does not know => the block says the connection is lost, with no reason clause, as the lost notice already words it
  - I1.malformed => n/a: this change adds no input to the page; the read takes only the session
  - I1.dependency-gone => this Foundry cannot read the saved connection => the unavailable arm stands, with Disconnect beside it, and no lost marker
  - I1.repeated => the page read twice => the same block both times; a read writes nothing
  - I1.concurrent => n/a: a page read takes no lock and writes nothing
  - I1.crash => n/a: a page read writes nothing that a crash could half-apply
  - I2.empty => a route with no delivery => an empty history, naming no reason
  - I2.unknown => a stored reason name Foundry does not know => the kind's 'did not answer', never the stored text
  - I2.malformed => a stored reason that is a vendor's raw text => the same: Foundry's words only
  - I2.dependency-gone => the channel is gone => 'Needs attention: #dev-log was not found', unchanged
  - I2.repeated => one delivery tried twice after a rate limit => one line reading 2 attempts and exactly 1 message in the channel
  - I2.concurrent => two deliveries in flight when the rate limit answers => each reads its own line; the destination's pacing is unchanged by this card
  - I2.crash => n/a: the history is a read of stored rows; this change writes no new row shape
  - I3.empty => no Discord connection => 'discord: not connected' and exactly 1 'discord-lost: no'
  - I3.unknown => an unknown workspace or email => the command's shipped refusal, unchanged
  - I3.malformed => n/a: the status takes only --workspace and --as, parsed by the shipped parser
  - I3.dependency-gone => the database is unreachable => the command's shipped failure, unchanged
  - I3.repeated => the status read twice => the same lines; the status writes nothing
  - I3.concurrent => n/a: a status read takes no lock
  - I3.crash => n/a: a status read writes nothing
  - I4.empty => no --channel => 'posted: nothing (no --channel given; bot and server checked)', 'status: OK', exit 0 and 0 messages posted
  - I4.unknown => a channel the bot may not post in => the shipped refusal words and exit 4
  - I4.malformed => n/a: --channel is handed to Discord and the shipped channel check judges it
  - I4.dependency-gone => Discord does not answer the question => the shipped 'could not reach Discord' refusal, unchanged
  - I4.repeated => the check run twice without --channel => the same words both times, still no message
  - I4.crash => n/a: a test is no delivery; nothing is saved
  - I4.concurrent => n/a: the check writes nothing
- **laws**:
  - LAW1 | Whatever wait Discord names, a rate limit reads as Discord asking Foundry to wait, never as silence, and Foundry waits what Discord asked for | generator=a_rate_limit_always_reads_as_the_wait_discord_asked_for | observation=the words of the answer and the wait it leaves behind | mutant=a rate limit whose body carries no readable wait falls back to the no-answer reason
    - LAW1: could-not-verify: no tool can check, in any language, that the generator 'a_rate_limit_always_reads_as_the_wait_discord_asked_for' generates inputs; the law is recorded as stated, and the review judges it
- **messages**:
  - MSG1 | a workspace whose Discord token Discord revoked, read on the workspace integrations page | the Discord connection is lost and its routes are paused | Discord revoked Foundry's access | paste a new bot token in the form below, which reads Replace token | test=then_block_needs_attention
  - MSG2 | `foundry integrations discord test` with no --channel | nothing was posted | no --channel was given, so only the bot and the server were checked | pass --channel <channel id> to post one test message | test=then_cli_test_reports
- **tests**:
  - crates/foundry-integrations/tests/discord_rate_limit_words.rs
  - crates/foundry-acceptance/tests/features/discord-integration-03-refusals.feature
  - crates/foundry-acceptance/tests/features/discord-integration-04-operator-parity.feature
  - crates/foundry-acceptance/src/steps/feature_discord_integration.rs
- **red**: `bash /Users/jeffbailey/Projects/canzan/foundry/lanes/discord-follow-ups/.scratch/run-oracle.sh .scratch/red-junit.xml` exited 1 in 1.266s
  - failing on the pre-feature tree (6): A lost Discord connection says so in its block on the workspace integrations page, every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait, The operator reads that the Discord connection is lost, The operator checks the Discord connection from the command line, A request to slow down is honoured, and the channel still holds one message, The operator reads that the Discord connection is not lost
  - tests (read from the run): 0 errors, 9 failures, 0 passed, 0 skipped, 9 tests in 0.00s
  - slowest: 0.00s call every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
  - slowest: 0.00s call the_history_of_a_delivery_discord_asked_to_wait_for_says_so
  - slowest: 0.00s call a_delivery_still_waiting_on_discord_says_what_it_waits_for
  - slowest: 0.00s call a_rate_limit_always_reads_as_the_wait_discord_asked_for
  - slowest: 0.00s call A request to slow down is honoured, and the channel still holds one message
  - slowest: 0.00s call A lost Discord connection says so in its block on the workspace integrations page
  - slowest: 0.00s call The operator checks the Discord connection from the command line
  - slowest: 0.00s call The operator reads that the Discord connection is not lost
  - slowest: 0.00s call The operator reads that the Discord connection is lost
  ```text
  thread 'the_history_of_a_delivery_discord_asked_to_wait_for_says_so' (2759753) panicked at crates/foundry-integrations/tests/discord_rate_limit_words.rs:269:5:
  assertion `left == right` failed: WHAT: the history line of a delivery Discord rate-limited does not say that Discord asked Foundry to wait. WHY: the history is read by the admin who wants to know why a message took two attempts; "Discord did not answer" says Discord was silent, which it was not (card t-1227, EXAMINE E21). HOW: store the rate limit's own reason and give it words that say Discord asked Foundry to slow down
    left: "14:33 · New issue · AUTH-12 · Delivered after 2 attempts (Discord did not answer)"
   right: "14:33 · New issue · AUTH-12 · Delivered after 2 attempts (Discord asked Foundry to slow down)"

  ---- every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait stdout ----

  thread 'every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait' (2759751) panicked at crates/foundry-integrations/tests/discord_rate_limit_words.rs:176:9:
  assertion `left == right` failed: WHAT: a rate limit whose body names 30 seconds reads as "Discord did not answer", not "Discord asked Foundry to slow down". WHY: a rate limit is an answer — Discord asked Foundry to wait — and reading it as silence tells the admin the wrong thing, while every other answer keeps the words it already had (card t-1227, EXAMINE E21). HOW: give the rate limit its own reason and leave the other rows alone
    left: "Discord did not answer"
   right: "Discord asked Foundry to slow down"

  ---- a_rate_limit_always_reads_as_the_wait_discord_asked_for stdout ----
  proptest: FileFailurePersistence::SourceParallel set, but failed to find lib.rs or main.rs
  proptest: FileFailurePersistence::SourceParallel set, but failed to find lib.rs or main.rs
  proptest: Saving this and future failures in /home/jeffbailey.guest/foundry-wt-discord-follow-ups/crates/foundry-integrations/tests/discord_rate_limit_words.proptest-regressions
  proptest: If this test was run on a CI system, you may wish to add the following line to your copy of the file. (You may need to create it.)
  cc 2ef56b2ccc5ad1d1d3f287c253865c469a11fcee05ac64f339e567d063995f3e

  thread 'a_rate_limit_always_reads_as_the_wait_discord_asked_for' (2759750) panicked at crates/foundry-integrations/tests/discord_rate_limit_words.rs:194:1:
  Test failed: assertion failed: `(left == right)`
    left: `"Discord did not answer"`,
   right: `"Discord asked Foundry to slow down"`: WHAT: a rate limit that named None reads as "Discord did not answer". WHY: Discord answered — it asked Foundry to wait — so no rate limit may read as silence (card t-1227, EXAMINE E21). HOW: classify 429 as Foundry's own slow-down reason at crates/foundry-integrations/tests/discord_rate_limit_words.rs:215.
  minimal failing input: seconds = 0.0, header = None, body_is_readable = false
  	successes: 0
  	local rejects: 0
  	global rejects: 0



  failures:
      a_delivery_still_waiting_on_discord_says_what_it_waits_for
      a_rate_limit_always_reads_as_the_wait_discord_asked_for
      every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
      the_history_of_a_delivery_discord_asked_to_wait_for_says_so

  test result: FAILED. 0 passed; 4 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

  error: test failed, to rerun pass `-p foundry-integrations --test discord_rate_limit_words`
  junit_from_log: 9 tests, 9 failed -> /Users/jeffbailey/Projects/canzan/foundry/.git/worktrees/discord-follow-ups/nwdes/nwexpress/discord-follow-ups/red-tree/.scratch/red-junit.xml
  ```
- **results**:
  - .scratch/red-junit.xml

## 8. craft: Craft the change (revision 4)

- **green**: `bash /Users/jeffbailey/Projects/canzan/foundry/lanes/discord-follow-ups/.scratch/run-oracle.sh target/express/green-junit.xml` exited 0 in 1.633s
  - tests (read from the run): 0 errors, 0 failures, 9 passed, 0 skipped, 9 tests in 473.33s
  - slowest: 461.00s call A request to slow down is honoured, and the channel still holds one message
  - slowest: 3.00s call A lost Discord connection says so in its block on the workspace integrations page
  - slowest: 3.00s call The operator reads that the Discord connection is lost
  - slowest: 2.00s call The operator checks the Discord connection from the command line
  - slowest: 2.00s call The operator reads the status before Discord is connected
  - slowest: 2.00s call The operator reads that the Discord connection is not lost
  - slowest: 0.15s call every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait
  - slowest: 0.10s call a_rate_limit_always_reads_as_the_wait_discord_asked_for
  - slowest: 0.09s call a_delivery_still_waiting_on_discord_says_what_it_waits_for
  ```text

  running 1 test
  .
  test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s

  NWTIME every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait 149ms
  NWUNIT every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait 0

  running 1 test
  .
  test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s

  NWTIME a_delivery_still_waiting_on_discord_says_what_it_waits_for 86ms
  NWUNIT a_delivery_still_waiting_on_discord_says_what_it_waits_for 0

  running 1 test
  .
  test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.01s

  NWTIME a_rate_limit_always_reads_as_the_wait_discord_asked_for 97ms
  NWUNIT a_rate_limit_always_reads_as_the_wait_discord_asked_for 0
  junit_from_log: 9 tests, 0 failed -> /Users/jeffbailey/Projects/canzan/foundry/lanes/discord-follow-ups/target/express/green-junit.xml
  ```
- **results**:
  - target/express/green-junit.xml
- **scorecard**: `cargo fmt --all -- --check` exited 0 in 1.129s
- **typesafe**: refused: the run's own JEV CONSENT line (jev: unauthorized in .nwave/config.json)

## 9. selfreview: Self-review (revision 4)


## 10. handoff: Hand off (revision 1)

- **summary** (sentences the diff backs):
  - Five Discord follow-ups from the v0.29.0 examine: the workspace integrations page marks a lost Discord connection (E19); a Discord 429 now reads as a request to slow down, not 'Discord did not answer', with unchanged wait and pacing (E21, ADR-EIP-008 decision 6 amended); 'foundry integrations status' prints a discord-lost line; the bot-only 'discord test' form says it posts nothing; RELEASING.md and .env.example document FOUNDRY_DISCORD_API_BASE_URL.
  - New tests: six acceptance scenarios (@di-fu-*, acceptance tier, through the public HTTP and CLI ports) and one unit table plus its property arm in foundry-integrations (unit tier).
  - The reviewer left three non-blocking notes: a copied lost-line expression in integrations_cli/mod.rs:467, a pre-existing wrong-vendor message for a removed Discord bot, and two Request amendments that the owner should confirm.
- **not_verified**:
  - No drill against a real Discord server: the stand-in Discord fake only (owner drill R-D1 still owed).
  - cargo xtask ci ran green on the lane before the review-fix commit; on 3002a7cc only cargo xtask smoke and the content-stamped oracle runs were seen. The root reruns smoke and ci at integration.
  - No mutation run over the change.
  - The owner has not yet confirmed the two Request amendments cited as host decision S113 (REQUEST.md:76).
- **pre-review receipt** (run by the tool when this record was written):
  - candidate: commit 3002a7ccf427d0766fa0a3c2ab127bb6574a6c6e
  - no checks declared
