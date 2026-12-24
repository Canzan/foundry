# RED receipt: discord-integration oracle

Run on 2026-12-22 in the `local-dev` Lima VM, by the host. The source is HEAD `9afb5d1` with the
oracle files uncommitted. No Discord production code exists.

Oracle bytes (the 4 feature files, the steps file and the fake, concatenated in that order): SHA-256 `0c0433ebeb1c0d2518fe5ad9787e858bacd35eb03bdf8085e3b6e47b1b273100`.

```text
argv: scripts/test-in-lima.sh bash -c 'export CARGO_BUILD_JOBS=4;
        cargo build -p foundry-app --bin foundry && cargo build --release -p foundry-app --bin foundry &&
        FOUNDRY_ACCEPTANCE_TAGS=discord-integration timeout 1800 cargo test -p foundry-acceptance --test acceptance'
profile: debug (the normal gate profile)
exit: 101
4 features
45 scenarios (1 passed, 44 failed)
304 steps (260 passed, 44 failed)

thread 'main' (924732) panicked at crates/foundry-acceptance/tests/acceptance.rs:426:9:
acceptance run failed: 44 step(s) failed, 0 parsing error(s), 0 hook error(s)
```

## Classification

| Group | Cases | Failing assertion | Kind |
|---|---|---|---|
| Background connect (S2, S3, part of S4) | 32 | `/workspace/integrations/discord answered 404` at "Priya has connected Discord" | Semantic RED at the missing connect door. The deeper assertions of these cases are latent until S1 is GREEN (the designer's note 3). |
| S1 connect and refusal pages | 6 | the same 404, read where each K-D1..K-D3 line is expected | Semantic RED |
| S1 connect form offered | 1 | "the workspace integrations page carries no Discord connect form" | Semantic RED |
| S4 CLI | 4 | `foundry integrations discord connect` exits 2 (usage text) | Semantic RED |
| S4 instance page | 1 | "the instance integrations page does not name Discord" | Semantic RED |
| **Passed** | 1 | "Discord is offered only where Foundry can seal a bot token", row "the instance has no secrets key" → no form | Passes on the original source by design: no form exists anywhere today. Its falsifier is the separate positive scenario "Priya is offered Connect Discord on the workspace integrations page" (feature 01), which is RED. The two only discriminate together: keep them named as a pair. |

0 parsing errors, 0 hook errors, 0 undefined or skipped steps, and no stack overflow (the Box in `world.rs` holds).

## Before this run

- The first host run (oracle v1, debug) aborted in `main` with a stack overflow before any scenario ran. That was a setup failure, not RED.
- Baseline: HEAD without the oracle ran `FOUNDRY_ACCEPTANCE_TAGS=pnr` in a clean VM clone: 61 scenarios passed, no overflow.
  So the overflow came from the oracle's World field. It was fixed by boxing it.

## Review

The independent acceptance-test review (2026-12-22) gave REJECTED in round 1 (14 defects, all in the oracle) and
APPROVED in round 2 (defects 1 to 7 re-checked, the 3 added cases sound). After approval the host fixed the
review's 2 non-blocking notes (a `cargo fmt` diff, and the exact bold headline in the cut check). It also fixed
one design gap the notes exposed. d5 escapes every line, the key included, so the steps now compare against the
escaped text (`shows`, `defused`) and not the raw `AUTH-12`.

## Completion obligation (from the review)

The 32 cases that fail at the Background connect have never run their deeper assertions. When S1 is GREEN, run
this lane again and write a second receipt here that classifies each newly reached assertion, before any S2
production code. Owner: DELIVER (host).

## Confirming run on the final oracle (after the review fixes)

Oracle SHA-256 (same file order as above): `6e71f0252e877d05d4c573564770f9fe8573a2a91454f4647321c4b93174b78f`. Argv: `scripts/test-in-lima.sh bash -c 'FOUNDRY_ACCEPTANCE_TAGS=discord-integration timeout 1800 cargo test -p foundry-acceptance --test acceptance'`, exit 101.

```text
45 scenarios (1 passed, 44 failed)
304 steps (260 passed, 44 failed)
acceptance run failed: 44 step(s) failed, 0 parsing error(s), 0 hook error(s)
```

Failing assertions: 37 × `/workspace/integrations/discord answered 404`, 4 × CLI `answered 2` (usage), and 1 each for no connect
form, no add-bot link, the CLI not saying the token was refused, and the instance page not naming Discord. That
is the same classification as the first valid run. This receipt supersedes the hash above.

## Copy ratification (user, 2026-12-22) and its re-run

The user approved K-D1 at the CLI, K-D2, the disconnect question, the saved stamp and the activity line shape. They
changed the connected line to `<server name> by <workspace owner>`, which needs a new workspace-owner feature. In
feature 01, the old "Connected to …" assertion is gone. The new case "The Discord connection names the server and the
workspace owner" is `@pending` on that feature, with Tomás Rivera connecting and Priya as owner. The "no connection"
check now reads the `[data-connection="discord"]` seam.

Oracle SHA-256: `cf86f85d66eea7953d42f85f330ab7cd68cd248c26486e0d85c0c71c6ca7fbad`. Argv: `scripts/test-in-lima.sh bash -c 'FOUNDRY_ACCEPTANCE_TAGS=di-01 … cargo test -p foundry-acceptance --test acceptance'`, exit 101.

```text
12 scenarios (1 passed, 11 failed)
87 steps (76 passed, 11 failed)
acceptance run failed: 11 step(s) failed, 0 parsing error(s), 0 hook error(s)
```

9 × 404 at the connect door, 1 × no connect form, 1 × no add-bot link. The 1 pass is the "no secrets key" case. The
other slices' files did not change since the confirming run above.

## Second receipt: features 02 to 04 after S1 is GREEN (DELIVER host, 2026-12-23)

This is the completion obligation above. S1 is GREEN: `FOUNDRY_ACCEPTANCE_TAGS=di-01` gives 13 scenarios (13 passed),
119 steps (119 passed). The S1 candidate is uncommitted on top of `0c36207`. In the VM copy only, the feature-level
`@pending` of features 02 to 04 was removed for this run. The checkout keeps the tag.

One oracle edit, made by the host in DELIVER and given to the final reviewer: in feature 01, "The Discord connection
names the server and the workspace owner" had `When Tomás opens the workspace integrations page` before
`Then … activity gains the line …`. That `When` takes the activity baseline again (`when_open` → `capture_before`), after the
connect, so "gains" could never hold. The activity `Then` now comes before that `When`. No assertion changed.

Oracle SHA-256 (the 4 features with 02 to 04 un-pended, the steps file and the fake): `a13e45754302ef38518429e4d2aa5b1c1700641916c54d0aa3dd97d1792496b7`.
Argv: `scripts/test-in-lima.sh bash -c 'FOUNDRY_ACCEPTANCE_TAGS=<tag> timeout 1500 cargo test -q -p foundry-acceptance --test acceptance'`, once for each tag.

| Tag | Scenarios | Steps | Newly reached failing assertion | Kind |
|---|---|---|---|---|
| di-02 | 15 failed | 112 passed, 15 failed | 2 × the channel picker offers `[]` (d3 catalogue); 2 × K-D4 not shown, route save answers 422; 11 × the route precondition, route save answers 422 | Semantic RED at S2 (catalogue and route save) |
| di-03 | 12 failed | 72 passed, 12 failed | 12 × the route precondition, route save answers 422 | Semantic RED at S2. The S3 assertions stay latent until S2 is GREEN |
| di-04 | 6 failed | 35 passed, 6 failed | 5 × `foundry integrations discord connect` answers 2 (unknown command); 1 × the instance page does not name Discord | Semantic RED at S4 |

0 parsing errors, 0 hook errors, no setup failure. When S2 is GREEN, run di-03 again and classify the S3 assertions it then reaches.

## S3: di-03 after S2 is GREEN, and one oracle edit (DELIVER host, 2026-12-23)

On S2 (`7982d0f`), with feature 03 un-pended in the VM copy, `FOUNDRY_ACCEPTANCE_TAGS=di-03` gave 12 scenarios (10 passed, 2 failed).
The 2 failures were the two Resume scenarios, at `Lena's Discord route to #dev-log reads "Needs attention: …"`: the row read
"Delivering". Classification: **oracle defect**, not RED. The Givens set only the server's facts (`deny_send` adds a member
overwrite), and the double accepts every send it is not told to refuse. By design Foundry never checks permissions before a send
(ADR-EIP-008 Consequences, "never for each send"; R-D3, "the classifier is the authority at send time"), so the paused state
could not be reached through the public port.

Oracle edit (host, for the final reviewer): each Resume scenario gains
`And the Discord server will answer Foundry's next send with the bot is missing permissions` after its `deny_send` Given. That
answer is one-shot, so the Resume re-check still reads the true facts. No assertion changed. The crafter proved the fix with no
source change: 12 scenarios, 151 steps, all passed.

Product change in S3 (from the same investigation): `DiscordBot::post` now reads the `Retry-After` header and gives it to
`classify_discord`, which uses it when a 429 body names no `retry_after` (ADR-EIP-008 d6). Before, the header was never read.

Host run on the S3 tree: di-03 12 scenarios (12 passed), 151 steps; di-02 15 scenarios (15 passed), 164 steps; clippy
`-D warnings` clean; `cargo fmt --check` clean.

## S4: one oracle edit (DELIVER host, 2026-12-23)

On the S4 candidate, di-04 gave 6 scenarios (5 passed, 1 failed). The failure was `And Priya reads "Canzan Labs HQ"` in "The
operator connects Discord from the command line". The only `When` runs the `foundry` binary and opens no page, so `then_reads`
read the last page fetched, the Background's project page, which was rendered before the connect. Classification: **oracle
defect**, not RED: no product change can put the server name into a page rendered before the connection existed.

Oracle edit (host, for the final reviewer): `When Priya opens the workspace integrations page` now comes before `Then Priya reads
"Canzan Labs HQ"`. No assertion changed. Host run: di-04 6 scenarios (6 passed), 55 steps (55 passed).

## A fourth oracle edit, found by the final review (recorded by the host, 2026-12-23)

In S1 the crafter changed the step `given_workspace_owner` (`feature_discord_integration.rs`) from a `panic!` to the
public `foundry doctor set-owner` door, and removed the `@pending` of "The Discord connection names the server and the
workspace owner". That scenario was pending on the workspace-owner feature, so it was never observed RED. The step
now uses the real owner door. The assertions did not change. The scenario's RED is the S1 baseline: before S1, the
connect door answered 404 (see the first receipt). The final review accepted the substance and asked for this record.
