# RED receipt: workspace-owner

Run on 2026-12-22 in the `local-dev` Lima VM, through `scripts/test-in-lima.sh`, on HEAD `9afb5d1` plus the uncommitted
oracle (no owner code exists). The `foundry` binary was rebuilt before the lane.

| Field | Value |
|---|---|
| Feature file SHA-256 (prefix) | `439a150d11a2efeb` |
| Steps file SHA-256 (prefix) | `abe413d13459c05b` |
| Argv | `FOUNDRY_ACCEPTANCE_TAGS=workspace-owner cargo test -p foundry-acceptance --test acceptance` |
| Exit | 101 |
| Result | 19 scenarios (19 failed); 102 steps (83 passed, 19 failed); 0 parsing errors, 0 hook errors |
| Build | `cargo build -p foundry-acceptance --tests`: no warnings. `cargo fmt -p foundry-acceptance --check`: exit 0 |

## Classification (all semantic RED)

| Cause on today's source | Scenarios |
|---|---|
| `foundry doctor list-users` prints no `workspace-owner:` line | upgrade backfill; new workspace's first admin; R1 raw-SQL workspace; concurrency; last-admin (at "still owns") |
| `/workspace/integrations` has no owner line | admin reads the owner |
| `/workspace/owner` answers 404 for its admin | member 404 × 2 (positive anchor); hand-over; any admin takes ownership; member target refused; Make owner only on admins |
| `/workspace/owner` answers 404, not the sign-in redirect | signed-out × 2 |
| `set-role` on the owner is accepted (no IsOwner refusal) | demote the owner |
| member removal answers with the LastLead words, not the IsOwner words | remove the owner (pins d3: IsOwner before LastLead) |
| `foundry doctor set-owner` does not exist (exit 2) | CLI changed; CLI unchanged; CLI not-an-admin |

The last-admin scenario's refusal step passes on today's source: it is the shipped `LastAdmin` refusal, kept as the
ordering guard of d3. Its scenario is RED on the owner step after it.

## Oracle fixes found by the RED runs (host, before the review verdict)

1. Run 1: the `set-role` refusal words lacked the quotes the shipped CLI prints (`{workspace_name:?}`). The step
   now takes single-quoted words; ADR-WO-001 d6 now quotes the name in the owner refusal too.
2. Run 1: `Tomás reads "…"` was ambiguous. The step that discord-integration DISTILL added duplicated the shipped
   one in `feature_instance_integration_setup.rs`. It was removed. The Discord `@pending` scenario now opens the
   workspace integrations page first.
3. ADR-WO-001 d6: a signed-out visitor is sent to sign in, as the shipped session gate does (the designer's note).

## Not run here

- Per-test timing over 9 runs: done once the review approves, on the final oracle.
- Store tests P-WO1, P-WO2: DELIVER writes them (store-level, not public-port).

## Run 3, after the review (REJECTED, 5 blockers) fixes

Same argv, same VM. Feature `352b7f03208d46bd`, steps `d9a6dcc4fa7a346f`. Exit 101: 19 scenarios (19 failed); 100 steps (81 passed,
19 failed); 0 parsing and 0 hook errors; fmt exit 0, no build warnings. The two "presses Make owner" scenarios now fail
at the button ("finds no \"Make owner\" button"), because the press reads the page's labelled form. The other causes
are as in the table above.

Review blockers: 1 (quotes) and 3 (Tomás reads) were fixed before the verdict; the reviewer read the earlier text.
2 is not a defect: run 2's log shows "When Priya opens the workspace integrations page" matched and passed. 4 fixed
(only forms whose submit control reads "Make owner" count). 5 → NotTested row, owner P-WO1 (brief widened). Minor 7, 8
→ NotTested rows, owner P-WO1. Minor 9 fixed (the press posts only what the page offers).

## Review and timing

- Acceptance review round 2: **APPROVED**, 0 blockers (`review.md`). Blocker 2 of round 1 was withdrawn by the reviewer.
- Timing, 9 sequential runs of the whole `@workspace-owner` lane (19 scenarios, RED, harness start included), VM with 8
  vCPU, load 5.4 before and 6.2 after: n = 9, median 14.66 s, maximum 16.99 s; every run is under the brief's 30 s budget.
  This times the lane, not each scenario: the median per scenario is under 0.8 s. A GREEN run can be slower, so DELIVER
  measures again on GREEN.

## Notes carried to DELIVER (from the review, non-blocking)

1. Assert that the staged upgrade directory holds `0040_workspace_owner.sql`. If it does not, the upgrade scenario
   re-applies an identical history and stops observing the d1 backfill.
2. The `workspace-id:` and `workspace-name:` lines of `set-owner` are not observed.
3. The `Given … owns Canzan Labs` in the two outlines is not observed.
