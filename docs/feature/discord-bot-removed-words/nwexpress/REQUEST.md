Card: t-1228

# Discord words for a removed bot; one helper for the CLI lost line

## The problem

Two follow-ups that the independent review of discord-follow-ups (commit 3002a7cc, round 2) recorded as notes.

1. Wrong vendor in the words for a removed Discord bot. When Discord answers 404 with code 10004
   (the bot was taken out of the server), crates/foundry-integrations/src/discord/classify.rs:25 maps it to
   ReasonCode::AppRemoved. The words of that reason are Slack's (crates/foundry-integrations/src/wire.rs:54-58):
   "the Foundry app was removed from Slack". ConnectionLostNotice::words
   (crates/foundry-integrations/src/status.rs) joins them to the subject, so on the base an admin of a
   Discord connection reads, on the workspace integrations page, the project page and in the email body:
   "Foundry lost its Discord connection for Canzan Labs: the Foundry app was removed from Slack. Routes are paused."
   The base pins those words for Discord at crates/foundry-integrations/tests/discord_rate_limit_words.rs:107-118
   (row "a bot taken out of the server"), with the note at :61-63 that the wording was not that card's to change.
   The lost reason is stored as its wire name in the connection row (lost_reason 'app_removed'), so rows
   written by the base carry the same name.

2. Copied "lost" line in the CLI. `foundry integrations workspace status`
   (crates/foundry-app/src/integrations_cli/mod.rs:437-476) prints `slack-lost: yes|no` (:445-452) and
   `discord-lost: yes|no` (:466-473) with two copies of the same six-line expression. One named helper
   should own the line.

## What to deliver

- The words of a removed Discord bot name Discord, everywhere Foundry shows that reason for a Discord connection
  or route: the lost-connection words (workspace page block, project page, email) and the route history/status words.
- The Slack words of the same situation stay byte for byte as they ship.
- One helper prints the `<channel>-lost: yes|no` line of `foundry integrations workspace status`; the output of the
  command stays byte for byte as it ships.
- Update the note at crates/foundry-integrations/tests/discord_rate_limit_words.rs:61-63 so it no longer says the
  Slack words are pinned for Discord.

## Owner decisions

- Owner chose Express route, size S, both items in one delivery (2026-12-28).
- Deployment independence (AGENTS.md): no Canzan host, cluster or repo name in code, tests or docs.
- No migration and no change to stored data: a Discord connection already stored lost with lost_reason
  'app_removed' must also read the Discord words, so the words depend on the channel kind, not on a new stored name
  alone.
- Commit on the lane branch only. Do not push. The root integrates.

## Acceptance

A1. Removed bot, Discord words. For a Discord connection lost because Discord answered 404 code 10004, the
    lost-connection words read "Foundry lost its Discord connection for Canzan Labs: the Foundry bot was removed from
    the Discord server. Routes are paused." Base output (see "Base outputs" below):
    "...: the Foundry app was removed from Slack. Routes are paused."
    Checks: (a) a new acceptance scenario in crates/foundry-acceptance/tests/features/discord-integration-03-refusals.feature,
    tag @di-bw-removed-block: Given the Foundry bot has been removed from the Discord server (existing step,
    feature_discord_integration.rs:98) and a filed issue, When Priya opens the workspace integrations page, Then the
    page reads the full sentence above; (b) the row "a bot taken out of the server" of
    discord_rate_limit_words.rs reads Discord words, not Slack words.
A2. Stored rows. A Discord connection row stored lost with lost_reason 'app_removed' (as the base writes it) reads
    the same Discord words as A1. Check: a unit test over the words function for (ChannelKind::Discord,
    reason from wire name "app_removed").
A3. Slack unchanged. Closed domain: the five places that pin the Slack words —
    crates/foundry-acceptance/tests/features/external-integration-plugins-03-broken-connection.feature:52 and :131,
    crates/foundry-acceptance/tests/features/integrations-wayfinding.feature:226,
    crates/foundry-integrations/tests/event_messages.rs:391,
    crates/foundry-app/src/integrations/no_connection.rs:411.
    Each keeps its text unchanged and passes [domain: the five places listed in A3].
A4. Other reasons unchanged. The other rows of discord_rate_limit_words.rs keep their text [domain: the rows of the table at discord_rate_limit_words.rs:65-140 other than "a bot taken out of the server"].
    The other ReasonCode words entries keep their text [domain: the entries of REASONS in crates/foundry-integrations/src/wire.rs other than the one a removed Discord bot reads]. Check: git diff of wire.rs shows no changed text in other entries; the unit table passes.
A5. CLI helper. In crates/foundry-app/src/integrations_cli/mod.rs exactly one function formats the
    `<name>-lost: yes|no` line, and both the slack-lost and discord-lost lines are printed through it.
    The bytes of `foundry integrations workspace status` stay as they ship. Check: the three status scenarios
    (@di-fu-status-none, @di-fu-status-healthy, @di-fu-status-lost) pass unchanged [domain: the scenarios of discord-integration-04-operator-parity.feature tagged di-fu-status-*]; `grep -c -- '-lost: {}'` over that file
    (or the helper's own format string) shows one format site.
Contract folders to run once before READY: the six @di-fu-* scenarios, @di-bw-removed-block, the
external-integration-plugins-03 and integrations-wayfinding features, and `cargo test -p foundry-integrations`.

Base outputs (commit b74b5270, the lane base):
- `cargo test -p foundry-integrations --test discord_rate_limit_words -- --exact every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait`
  passes on the base, run inside Forgejo `ci / build + test` for b74b5270 (state success). That test asserts at
  discord_rate_limit_words.rs:107-118 that the Discord answer 404/10004 reads "the Foundry app was removed from Slack".
- The lost-connection sentence is the composition in crates/foundry-integrations/src/status.rs
  (ConnectionLostNotice::words: "{subject}: {reason}. Routes are paused.") over that reason; its subject for
  ChannelKind::Discord is "Foundry lost its Discord connection for {workspace}". The full base sentence is therefore
  "Foundry lost its Discord connection for Canzan Labs: the Foundry app was removed from Slack. Routes are paused."
  This sentence is read from code, not yet run; the executor's RED run of @di-bw-removed-block observes it.

## Declared test changes

crates/foundry-acceptance/tests/features/discord-integration-03-refusals.feature | modify | new scenario @di-bw-removed-block for A1
crates/foundry-acceptance/src/steps/feature_discord_integration.rs | modify | a step that reads the full lost words on the workspace page, if no existing step does
crates/foundry-integrations/tests/discord_rate_limit_words.rs | modify | the removed-bot row reads Discord words; the note at :61-63 changes
crates/foundry-integrations/tests/event_messages.rs | modify | A2: Discord lost notice for a stored app_removed reason
crates/foundry-integrations/tests/core_properties.rs | modify | only if the removed-bot reason changes the P-D3 table at :2282
crates/foundry-app/src/integrations/no_connection.rs | modify | only its tests module, if the words function moves

## Limits and process

Declared scratch folder: ~/Projects/canzan/foundry/.git/worktrees/discord-bot-removed-words/nwdes/nwexpress/discord-bot-removed-words/.scratch

That folder is the reviewer's; do not write in it. Ends when a tool check refuses the violation.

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
