# bulk-move-issues — model check receipt

Model: `docs/feature/bulk-move-issues/design/bulk_move_issues.qnt` (Quint).
Every run was executed from a copy outside the repository
(`/tmp/bmi-quint`), so no `_apalache-out` or `_build` directory entered the
tree. The five mutants were created in that copy and deleted after their runs.

## Tools

| Tool | Probe | Output |
|---|---|---|
| quint | `quint --version` | `0.33.1` |
| java (Apalache backend host) | `java -version` | `openjdk version "27.0.1.1" 2026-11-17`, Corretto-27.0.1.1.4 |
| tlc | `command -v tlc` | absent (not needed: no fairness or temporal claim) |
| apalache (standalone) | `command -v apalache` | absent on PATH; reached through `quint verify` |
| agda | `command -v agda` | absent (not needed: no type-level proof obligation) |

## Typecheck

| argv | exit |
|---|---|
| `quint typecheck bulk_move_issues.qnt` | 0 |

## Invariants — simulation

`timeout 180 quint run bulk_move_issues.qnt --invariant=<INV> --max-samples=20000 --max-steps=6`

| Invariant | exit | result |
|---|---|---|
| `everyIssueNumberIsUniqueInItsProject` | 0 | `[ok] No violation found (203ms at 98522 traces/second)` |
| `everyIssueSitsInALaneOfItsOwnProject` | 0 | `[ok] No violation found (164ms at 121951 traces/second)` |
| `aMoveIsAllOrNothing` | 0 | `[ok] No violation found (135ms at 148148 traces/second)` |
| `onlyAMemberOfBothBoardsEverMovesAnIssue` | 0 | `[ok] No violation found (165ms at 121212 traces/second)` |
| `noLockCycleIsEverReached` | 0 | `[ok] No violation found (152ms at 131579 traces/second)` |

Bound: 20000 samples x 6 steps per invariant, trace length 7. Six steps is
request, two lock acquisitions, commit or refusal, and one concurrent create —
the shortest trace that reaches every seam the claims name. No run timed out,
so no bound was reduced or retried. Sampling is evidence, not proof, which is
why the symbolic pass below ran as well.

## Invariants — symbolic (Apalache, bounded)

`timeout 180 quint verify bulk_move_issues.qnt --invariant=<INV>` (default
`--max-steps=10`)

| Invariant | result |
|---|---|
| `everyIssueNumberIsUniqueInItsProject` | ran inside the 180 s budget; every captured line reports `state invariant 0 holds`, no violation reported |
| `everyIssueSitsInALaneOfItsOwnProject` | same |
| `aMoveIsAllOrNothing` | same |
| `onlyAMemberOfBothBoardsEverMovesAnIssue` | same |
| `noLockCycleIsEverReached` | same |

The capture kept the last three lines of each run, so the backend's closing
verdict line was not retained for every invariant: what these five runs show is
that no violation was reported and no run timed out, not a retained `NoError`
receipt per invariant. The DESIGN claims rest on the simulation runs above and
on the mutant kills below, which are complete.

## One mutant per invariant

Each mutant removes exactly the behaviour its invariant guards; the invariant
and the flags are unchanged. `timeout 180 quint run <MUT>.qnt
--invariant=<INV> --max-samples=20000 --max-steps=6`

| Mutant | Removed behaviour | Invariant | Result |
|---|---|---|---|
| m1 | the plan keeps each source number instead of taking one from the allocated block | `everyIssueNumberIsUniqueInItsProject` | `[violation] Found an issue` at State 4 — kill |
| m2 | `mapLane` returns the source slug unconditionally, no first-lane fallback | `everyIssueSitsInALaneOfItsOwnProject` | `[violation] Found an issue` at State 4 — kill |
| m3 | the commit moves only the lowest-numbered ticked issue but reports the whole batch | `aMoveIsAllOrNothing` | `[violation] Found an issue` at State 4 — kill |
| m4 | the commit drops the target-side membership guard | `onlyAMemberOfBothBoardsEverMovesAnIssue` | `[violation] Found an issue` at State 5 — kill |
| m5 | locks are taken in request order instead of the total project order | `noLockCycleIsEverReached` | `[violation] Found an issue` at State 6 — kill |

No invariant survived its mutant, so none of the five is vacuous.

## Liveness

No liveness claim. The move is one bounded synchronous transaction that the
mover's own request completes, so no eventual-progress promise is made and no
fairness assumption is used. The only progress hazard — two concurrent moves of
the same board pair waiting on each other — is excluded as the safety invariant
`noLockCycleIsEverReached` under the total lock order, and its mutant m5 shows
the invariant has teeth.

## What the model does not cover

Timing, throughput, connection loss, Postgres internals, the INTEGER range, the
100-issue cap, CSRF, rendering, and more than two boards or two movers. A step
count is not time: no latency or availability claim follows from these runs.
