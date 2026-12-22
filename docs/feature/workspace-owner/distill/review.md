# DISTILL review — workspace-owner public acceptance oracle

Reviewer: independent acceptance review (DISTILL, 2026-12-22). Round 2 (re-review of the
five round-1 blockers and the table rows they change; round-1 judgments on everything else
are retained unchanged).
Scope: `crates/foundry-acceptance/tests/features/workspace-owner.feature`,
`crates/foundry-acceptance/src/steps/feature_workspace_owner.rs`, the `wo` field in
`crates/foundry-acceptance/src/world.rs`. Authority: `docs/product/architecture/adr-wo-001-workspace-owner.md`
(d1-d7), `docs/feature/workspace-owner/architecture.md` (R1-R5, test substrate, "P-WO1 scope,
widened in DISTILL").
Method: static reading of the oracle against the authority and against the shipped surfaces it
pins (`crates/foundry-app/src/admin_cli.rs`, the step registry under
`crates/foundry-acceptance/src/steps/` and `.../support/`), plus the host's RED receipt
`docs/feature/workspace-owner/distill/red-receipt.md`. No scenario was run by the reviewer
(the host owns RED); no file of the oracle was edited.

## Verdict (round 2)

**APPROVED** — 0 blockers, 3 retained non-blocking notes, 3 declared NotTested rows carried
forward as DELIVER completion obligations.

Both closure directions hold: every obligation of d1-d7 and R1-R5 now has either a scenario or
a NotTested row naming its reason and owner, and every scenario observation maps to one declared
obligation. The oracle is constructible before craft, drives only public doors, and the host's
receipt records semantic RED for all 19 scenarios with 0 parsing and 0 hook errors — the
classification table attributes each failure to a missing promised outcome, not to a missing
symbol, fixture or dependency.

## Round-2 disposition of the five blockers

| # | Round-1 blocker | Verified state | Evidence |
|---|---|---|---|
| B1 | Pinned `set-role` last-admin text could not match the shipped binary | **RESOLVED** | `workspace-owner.feature:140`, `:149`, `:214` now pin single-quoted words with the workspace name quoted (`is the only admin of "Canzan Labs"; make another member an admin first — status: last-admin`), matching `crates/foundry-app/src/admin_cli.rs:1551-1556` exactly; the step takes `^the command line refuses with '(.+)' and exits 4$` (`feature_workspace_owner.rs:889`). The receipt independently confirms this step now passes on today's source, with the scenario RED on the owner step after it. |
| B2 | "Priya opens the workspace integrations page" undefined | **REFUTED — reviewer error** | The step is registered at `crates/foundry-acceptance/src/steps/feature_external_integration_plugins.rs:143` as `^(Lena\|Marco\|Priya\|a signed-out visitor) opens (the workspace integrations page\|…)$`, dispatching to `eip::when_open_door` → `when_open`, which sets `world.eip.when_answer` (`support/external_integration_plugins.rs:3616-3623`) — exactly the answer `Priya reads "…"` then observes. Round 1 searched for the literal phrase, which the alternation's `(` hides; the finding was a false positive and is withdrawn. Obligations 3 and 9 are observed. |
| B3 | `Then Tomás reads "…"` undefined | **RESOLVED** | `^(Tomás) reads "(.+)"$` at `feature_instance_integration_setup.rs:568`, now the only registration of that phrase (the duplicate added by discord-integration DISTILL was removed); disjoint from `^(Priya\|Lena\|Sam) reads "(.+)"$` at `feature_external_integration_plugins.rs:210`. `feature:179` matches it, and the receipt classifies that scenario RED on the owner page's 404. |
| B4 | d7's ratified button copy "Make owner" unasserted | **RESOLVED** | `offered_user_ids` (`feature_workspace_owner.rs`) now counts a form only when it carries a `button` or `input[type="submit"]` whose whitespace-normalised label is exactly `Make owner`, so obligation 13 (`feature:193`) observes the ratified copy, not just the form. |
| B5 | d2's web provisioning writer uncovered, with "NotTested: none" | **RESOLVED** | `feature:41-52` declares three NotTested rows, each with reason and owner (DELIVER, P-WO1): the web provisioning writer, `NotAdmin` for a non-member target, and R2's admin-less backfill. `docs/feature/workspace-owner/architecture.md:163-168` ("P-WO1 scope, widened in DISTILL") binds P-WO1 to all three. The round-1 "NotTested: none" claim is gone. |

Round-1 minors closed by the same corrections: **6** (ADR-WO-001 d6 now reads
`owns "<workspace>"; …` with "the name quoted, as the shipped `set-role` lines print it", so the
authority and the oracle agree); **7** and **8** (now declared NotTested with owner P-WO1);
**9** (`when_presses_make_owner` reads the GET and asserts the target's labelled form is offered
before posting, so the press is observed, not synthesised).

## Retained non-blocking notes (owner: oracle; phase: DELIVER)

1. **Nothing pins that the release migration was applied.** `stage_subset(max_version)` copies
   production migrations with `v <= max_version` (`support/test_migration.rs:118`) and the tree's
   last migration is `0039_issue_former_keys.sql`, so `stage_subset(RELEASE)` today re-applies an
   identical history. RED correctly lands on the `Then` (the missing `workspace-owner:` line), so
   the scenario is honest in outcome, but if DELIVER numbers the migration other than `0040` the
   only evidence for d1's backfill silently stops observing it. Remediation: assert the staged
   RELEASE directory holds `0040_workspace_owner.sql`, or that version 40 is recorded applied,
   before the `Then`. Does not block craft.
2. **`set-owner`'s `workspace-id:` / `workspace-name:` lines are unobserved.** d6 promises four
   lines; only `owner:` and `status:` are asserted (`feature_workspace_owner.rs:854-883`).
   Remediation: assert them, or record them as incidental representation.
3. **Decorative Given in two outlines.** `feature:100`-area and `:113`-area outlines carry
   `Given … owns Canzan Labs` but assert nothing about ownership, costing a `set-owner`
   subprocess per example. Remediation: drop it, or state why the precondition matters.

## Checks confirmed (round 1, retained)

1. **Public ports only** — every ownership observation goes through
   `foundry doctor list-users --workspace <name>` (`feature_workspace_owner.rs:198-240`), whose
   keys match the shipped printer (`admin_cli.rs:1405-1410`); web doors go through
   `eip::get`/`eip::post` with a real session cookie and the double-submit `_csrf`
   (`support/external_integration_plugins.rs:775-826`, `:991-992`). No step imports a
   `foundry-store` or `foundry-app` symbol.
2. **Raw SQL justified** — a read-only admin count for the R1 fixture; the pre-release install's
   `workspaces`/`users`/`workspace_memberships` inserts, where the staged schema predates every
   public door that could write them; and the Background's declared R1 seeding. No step writes
   `is_owner`, as the test substrate requires.
3. **No vacuous pass** — the member-404 and signed-out outlines pass their negative step on
   today's source, and each carries the positive anchor `Priya still finds the workspace owner
   page` (200 plus the ratified title), which is RED until the door exists; the receipt's
   per-scenario classification confirms the anchor is where those scenarios fail.
4. **Refusal status** — `tm::then_is_told` asserts 409 before the copy
   (`support/team_membership.rs:1873-1886`), covering d6's "reason on the page with the 409".
5. **Concurrency honest** — `when_race` builds two `doctor` futures and drives them with
   `tokio::join!`, each spawning its own blocking subprocess, so the two `set-owner` commands are
   genuinely in flight together; the header marks the row SAMPLE-BOUNDED and names P-WO2 as the
   law's stronger owner.
6. **Hygiene** — per-scenario schema carried in the URL handed to the binary
   (`support/harness.rs:203-240`), harness-assigned port, no sleep in any step of this feature,
   per-scenario `WoState` (`world.rs:394`). No shared state and no order dependence found.

## Completion obligations carried to DELIVER

- The three NotTested rows become store tests in P-WO1: both creation writers set the owner;
  `set_workspace_owner` returns `NotAdmin` for a non-member target; the backfill leaves an
  admin-less workspace ownerless and the migration succeeds (R2).
- P-WO2 remains the owner of the concurrency law that scenario 17 only samples.
- The three notes above are craft-time corrections, not preconditions.
