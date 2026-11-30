# project-switcher — model check receipt

Model: `docs/feature/project-switcher/design/project_switcher.qnt` (Quint).
Runs executed from a copy outside the repository, so no `_apalache-out` or
`_build` directory entered the tree. Mutants were created in that copy and
deleted after their runs.

## Tools

| Tool | Probe | Output |
|---|---|---|
| quint | `quint --version` | `0.33.1` |
| java (Apalache backend host) | `java -version` | `openjdk version "27.0.1.1" 2026-11-17`, Corretto-27.0.1.1.4 |
| tlc | `command -v tlc` | absent (not needed: no fairness or temporal claim) |
| apalache (standalone) | `command -v apalache` | absent on PATH; reached through `quint verify`, which ran it |
| agda | `command -v agda` | absent (not needed: no type-level proof obligation) |

## Typecheck

| argv | exit |
|---|---|
| `quint typecheck project_switcher.qnt` | 0 |

## Invariants — simulation

`timeout 180 quint run project_switcher.qnt --invariant=<INV> --max-samples=20000 --max-steps=3`

| Invariant | exit | result |
|---|---|---|
| `everyOtherOpenableBoardIsOnePressAway` | 0 | `[ok] No violation found (89ms at 224719 traces/second)` |
| `everyOfferedBoardIsOneTheViewerCanOpen` | 0 | `[ok] No violation found (82ms at 243902 traces/second)` |
| `noOfferLeadsBackToTheCurrentBoard` | 0 | `[ok] No violation found (79ms at 253165 traces/second)` |
| `everyAddressIsItsOwnStoredBoard` | 0 | `[ok] No violation found (92ms at 217391 traces/second)` |
| `aFailedListReadOffersNoBoard` | 0 | `[ok] No violation found (91ms at 219780 traces/second)` |

Bound: 20000 samples x 3 steps per invariant, trace length 4 (init plus three
renders). The situation space is 4 projects x subsets containing the current
project x 2 read outcomes, so the sampling covers it many times over; sampling
is evidence, not proof, which is why `quint verify` ran as well.

## Invariants — symbolic (Apalache, bounded)

`timeout 180 quint verify project_switcher.qnt --invariant=<INV>` (default
`--max-steps=10`)

| Invariant | exit | result |
|---|---|---|
| `everyOtherOpenableBoardIsOnePressAway` | 0 | `The outcome is: NoError` / `[ok] No violation found (3581ms)` |
| `everyOfferedBoardIsOneTheViewerCanOpen` | 0 | `The outcome is: NoError` / `[ok] No violation found (3531ms)` |
| `noOfferLeadsBackToTheCurrentBoard` | 0 | `The outcome is: NoError` / `[ok] No violation found (3400ms)` |
| `everyAddressIsItsOwnStoredBoard` | 0 | `The outcome is: NoError` / `[ok] No violation found (3310ms)` |
| `aFailedListReadOffersNoBoard` | 0 | `The outcome is: NoError` / `[ok] No violation found (3285ms)` |

Stopping bound: 10 steps, the backend default; no run timed out, so no bound
was reduced or retried. Every state of the model is one rendered board page, so
10 steps is 10 independent renders; the claim is a state invariant, not a
multi-render property.

## One mutant per invariant

Each mutant replaces only the body of `switcher`, leaving every invariant and
every other definition unchanged. `timeout 180 quint run <MUTANT> --invariant=<INV>
--max-samples=20000 --max-steps=3`.

| Mutant | Behaviour removed | Invariant | exit | result |
|---|---|---|---|---|
| m1 | offers only the default project, the shipped ADR-003 first-project-only rail resolution | `everyOtherOpenableBoardIsOnePressAway` | 1 | `[violation] Found an issue (14ms)` |
| m2 | offers the workspace-wide project universe instead of the member-scoped rows | `everyOfferedBoardIsOneTheViewerCanOpen` | 1 | `[violation] Found an issue (12ms)` |
| m3 | drops the exclusion of the current board | `noOfferLeadsBackToTheCurrentBoard` | 1 | `[violation] Found an issue (11ms)` |
| m4 | addresses each board with the slug its display name would produce | `everyAddressIsItsOwnStoredBoard` | 1 | `[violation] Found an issue (13ms)` |
| m5 | ignores the failed read and offers the rows anyway | `aFailedListReadOffersNoBoard` | 1 | `[violation] Found an issue (12ms)` |

No invariant survived its own mutant, so none of the five is vacuous.

## Atom to symbol, and what the model does not cover

| Atom | Runtime symbol |
|---|---|
| `visible` | the rows of `Store::list_projects_for_workspace(workspace_id, user_id)` |
| `current` | the `(team_slug, project_slug)` pair `show_board` resolved from the path |
| `readOk` | whether that read answered, at the degradation site in `project_switcher.rs` |
| `offered` | `BoardPage.project_switcher` as rendered |
| `arrive` | one `show_board` render |
| `allProjects` | model-only: no runtime symbol holds the workspace project universe |

Not covered by the model, and owned elsewhere:

- **Order.** The carrier is a set, so the `ORDER BY p.name` sequence cannot be
  stated in it. The native property test owns that law.
- **HTML.** The model carries no markup, no classes and no `aria-current`; the
  acceptance oracle observes the served page.
- **Time and concurrency.** One state is one render. The model claims no
  latency, no availability and no behaviour for a membership change between a
  render and a press; that case is carried as a stressor instead.
- **Runtime.** Nothing is built yet, so every closure row is
  `DESIGNED_NOT_BUILT`.
