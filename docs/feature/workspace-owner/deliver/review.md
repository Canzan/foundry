# DELIVER review: workspace-owner (whole uncommitted candidate)

**Verdict: APPROVED** — 0 blockers, 5 minor findings, 2 notes, 3 stated limits.

Reviewed on 2026-12-22 against ADR-WO-001, `docs/feature/workspace-owner/architecture.md`,
the approved oracle (`crates/foundry-acceptance/tests/features/workspace-owner.feature`
+ `src/steps/feature_workspace_owner.rs`), `distill/red-receipt.md` and
`CODING_STANDARDS.md`. The reviewer ran no VM, Docker or cargo command (the host owns
the VM; a `cargo xtask smoke` was running); the native evidence below is the host's.

## Host evidence consumed (not re-run by the reviewer)

| Check | Result |
|---|---|
| `cargo test -p foundry-store` (VM, `scripts/test-in-lima.sh`) | 384 passed / 0 failed (baseline 376; prefactoring move 376/0 before and after) |
| `@workspace-owner` acceptance | 19 scenarios, 118 steps, all passed |
| `cargo clippy -D warnings` (foundry-store, foundry-app), `cargo fmt` | clean |
| `cargo xtask smoke` | running; host reports separately |

## 1. Correctness against d1-d7 — no finding

| Obligation | Evidence | Judgment |
|---|---|---|
| d1 migration: CHECK, partial index, backfill, admin-less workspace | `crates/foundry-store/migrations/0040_workspace_owner.sql:20-52` | Row-local `CHECK (NOT is_owner OR role = 'admin')` named as the ADR names it; `CREATE UNIQUE INDEX workspace_one_owner … WHERE is_owner`; backfill `DISTINCT ON (workspace_id) … ORDER BY workspace_id, created_at, user_id` is a total order per workspace (the PK makes `(created_at, user_id)` unique), so the tie-break is deterministic, not a pick; `WHERE role = 'admin'` leaves an admin-less workspace unowned. Additive, default `false`, forward-only. |
| d3 guard order: LastAdmin before IsOwner | `crates/foundry-store/src/workspace_roles.rs:62-69` | `Unchanged` → `LastAdmin` (`Some((_, false, _))`) → `IsOwner` (`Some((_, _, true))`), both arms guarded by `role == Member`. Order is as d3 states. |
| d3 guard order: IsOwner before LastLead | `crates/foundry-store/src/lib.rs:3331-3344` | The `is_owner` arm sits after `NotMember` (3306) and `LastAdmin` (3315-3330) and before the last-lead `SELECT t.id FROM teams …` (3345). Rolls back, writes nothing. |
| d4 locking | `crates/foundry-store/src/workspace_owner.rs:83-135` | `SELECT 1 FROM workspaces … FOR UPDATE` first (conflicts with the `FOR NO KEY UPDATE` that `set_workspace_role` (`workspace_roles.rs:43-47`) and `remove_workspace_member` (`lib.rs:3291`) take); then the target `FOR UPDATE OF m`; `NotAdmin` for non-member and for member, `Unchanged` for the standing owner, each rolling back; then the standing owner row `FOR UPDATE OF m`; then clear-then-set as two statements, so the partial unique index is never transiently violated. Workspace-lock-first ordering excludes deadlock between two owner changes. |
| d2 both creation writers | `crates/foundry-store/src/lib.rs:2934-2937` (`provision_workspace`) and `3953-3957` (`seed_initial_workspace`, used by both web creation paths) | Both insert `is_owner = true`. `grep "INSERT INTO workspaces"` over `crates/foundry-store/src` and `crates/foundry-app/src` returns exactly these two sites: there is no third creation writer. |
| d6 doors' gate | `crates/foundry-app/src/workspace_owner.rs:215-239` | Signed-out → `Redirect::to("/sign-in")`; signed-in non-admin → `resource_not_found_page()`; a store error on the `is_workspace_admin` probe fails closed to the same 404. Both doors go through the one helper. |
| d6 CSRF on POST | `crates/foundry-app/src/lib.rs:919-929` vs `1028-1032` | The route is mounted in the chain **above** `.layer(csrf_middleware)` + `.layer(session_layer)`, so the double-submit `_csrf` check applies to the POST. The template emits `_csrf` (`templates/workspace_owner.html:8`). |
| d6/d7 409 copy | `workspace_owner.rs:53,109,127`; `member_invites.rs:301-305,344-347` | `NOT_AN_ADMIN` = "Only a workspace admin can own the workspace." and `owner_notice` = "`<name>` owns this workspace. Make another admin the owner first." — both verbatim as the user ratified them, both returned with `StatusCode::CONFLICT`, nothing written. An unreadable/absent `user_id` takes the same refusal (it names nobody, so it names no admin). |
| d6 CLI words and exit codes | `admin_cli.rs:1612-1748` (`set-owner`), `1576-1585` (`set-role` refusal), `1403-1427` (`workspace-owner:` line), `main.rs:1108-1130` | `workspace-id:` / `workspace-name:` / `owner:` then `status: owner-changed`\|`owner-unchanged`, exit 0; `… — status: not-an-admin`, exit 4; `set-role: <email> owns "<workspace>"; make another admin the owner first — status: owner`, exit 4 (`{workspace_name:?}` gives the quotes the shipped set-role lines print); 2 for missing flags or unresolved selector/email; 3 for DB failure; both `doctor` usage strings list `set-owner`. The `workspace-owner:` line is printed only in the `--workspace` branch, which is also the only branch printing `workspace-role:` — consistent, not a gap. |
| d5 read | `workspace_owner.rs:43-61`; `templates/workspace_owner.html:5`; `templates/integrations/workspace.html:6` | `Option<TeamPerson>`; both pages render nothing in the owner's place under `{% if let Some(owner) = owner %}`. |

## 2. Writers of `workspace_memberships` the design missed — no finding

`grep -E "(INSERT INTO|UPDATE|DELETE FROM)\s+workspace_memberships" crates/*/src` over production
sources gives six sites, all accounted for:

| Site | Writes | Effect under 0040 |
|---|---|---|
| `foundry-store/src/lib.rs:701` (invite consume) | `role = member` | Safe: default `is_owner = false`, `CHECK` holds. |
| `foundry-store/src/lib.rs:787` (`provision_federated_member`) | `role = member` | Safe, same reason. Only `member` is ever granted. |
| `foundry-store/src/lib.rs:3245` (`grant_all_memberships`) | `role = member`, `ON CONFLICT DO NOTHING` | Safe: never touches an existing row's role, so it cannot demote an owner. |
| `foundry-store/src/lib.rs:2935`, `3956` | first admin, `is_owner = true` | The two creation writers, both updated. |
| `foundry-store/src/workspace_roles.rs:76` | `SET role = $3` | The only production `role` UPDATE; guarded by `IsOwner`, with the `CHECK` as backstop. |
| `foundry-store/src/lib.rs:3392` | `DELETE` | The only production DELETE; guarded by `IsOwner`. |

No production writer can break "exactly one owner" and none is newly made to fail by the
`CHECK`. In test sources the only role UPDATEs are promotions to `admin`
(`feature_nav_icon_rail.rs:1076`, `feature_ui_page_frame.rs:769`, `feature_ui_nav_polish.rs:171`),
which the `CHECK` permits, and `feature_ui_bare_pages.rs:290` deletes a membership, which can
only leave a workspace unowned — the `None` the readers handle. `users` rows are not deleted by
any app path (ADR context), so the `ON DELETE CASCADE` path is not reachable in production.

## 3. Tests — no finding; the oracle claims hold

- **P-WO1** (`crates/foundry-store/tests/workspace_owner.rs:166-444`) observes what it claims:
  every refusal asserts both the outcome **and** that nothing was written (`role_of` + raw
  `owner_ids`), and each test also exercises the positive control (the non-owner admin IS demoted
  at `:191-196`, IS removed at `:241-246`), so an always-refusing guard fails it. The `CHECK` and
  index tests assert the SQLSTATE **and the constraint name** (`23514` /
  `workspace_memberships_owner_is_admin`, `23505` / `workspace_one_owner`, `:289-312`), not merely
  "an error". The backfill test (`:471-556`) stands the schema at 0039 through a staged private
  copy, seeds while the column cannot exist, and separates the two tie-breaks (time order
  inverted against insert order; equal instants decided by user id) plus the admin-less workspace.
  Both creation writers are driven through their real store methods (`:345-400`).
- **P-WO2 races are real** (`:561-641`): two separate pool connections under `tokio::join!`, 20
  rounds each, with the invariant read raw (`exactly_one_admin_owner`), not through the store's
  own `Option`. The demote race asserts a **biconditional** —
  `owner_changed == (demote == IsOwner)` — so neither ordering can pass vacuously, and the losing
  branch is pinned to `NotAdmin` + `Changed`.
- **No vacuous assertion found.** Every `owner_ids` assertion compares against a named expected
  vector, every count is `assert_eq!(…, 1)` against the raw population, and the only `matches!`
  assertions carry the offending value in their message.
- **Carried note 1 (does the upgrade scenario observe 0040?) — yes, today.**
  `feature_workspace_owner.rs:405-423` applies `test_migration::stage_subset(RELEASE=40)`, which
  copies every production migration with `version <= 40` (`support/test_migration.rs:109-118`), and
  `0040_workspace_owner.sql` exists, so the staged set is strictly larger than the `BEFORE_RELEASE=39`
  set and the Then at `:577-592` reads the backfilled owner through `foundry doctor list-users`.
  Were 0040 absent the scenario would FAIL (the `is_owner` column would not exist and the listing
  would exit 3), not pass silently. The note's asserted guard is still absent — see note 6.
- **No test path added or changed beyond the recorded oracle.** The acceptance diff is registration
  only (`src/lib.rs`, `src/world.rs`, `src/support/mod.rs`, `tests/acceptance.rs`); the one touched
  shipped test, `crates/foundry-store/tests/team_lead_guard.rs:295-297`, adds the arm the new
  enum variant forces and makes it a loud `panic!` rather than a silent mapping — it weakens nothing.

## 4. Code craft (`CODING_STANDARDS.md`, file layout) — findings 1, 2, 3, 4

## 5. Deployment independence, secrets, unbounded waits — no finding

No environment, host, cluster or repo name appears in the new code, templates, migration or
scripts; `DATABASE_URL` is the documented setting the shipped `set-role` already uses. No secret
is logged or committed (`password_hash` fixtures are literal `'not-a-real-hash'` /
`'phc$dummy'` test values, never real material). Every new wait is bounded:
`scripts/examine-foundry:1373` runs `timeout 60`, the seeding `set-role` call `timeout 60`, the
store tests' pool `acquire_timeout(10s)`, and `set_workspace_owner` holds its transaction across
three statements with no I/O inside it.

---

## Findings

### 1. Minor — a new file holds three types, against the design's own prefactoring row
- **Location**: `crates/foundry-app/src/workspace_owner.rs:60` (`OwnerPage`), `:73` (`OwnerCandidate`), `:134` (`OwnerForm`)
- **Obligation**: `docs/feature/workspace-owner/architecture.md:68` — "New files | one type each | not-applicable | New." — and the one-type-per-file layout rule for new code.
- **Observation**: the module declares three types. The design asserted the new files hold one type each; this one does not. No behaviour effect (form/report only); the shipped sibling `member_invites.rs` holds two form types, so the candidate follows local precedent rather than the row it was given.
- **Fix**: move `OwnerCandidate` and `OwnerForm` into their own files beside this one, or amend the architecture row to record the page-module convention it actually follows.
- **Owner**: implementation (file split) or design (row amendment).

### 2. Minor — a second owner of the `admin` role literal in `foundry-app`
- **Location**: `crates/foundry-app/src/workspace_owner.rs:56` — `const ADMIN_ROLE: &str = "admin";`, used at `:172`
- **Obligation**: one owner per fact (`nw-code-craftsmanship` rules 2 and 10); `foundry_core::WorkspaceRole` owns the role vocabulary and `foundry-core` is already a dependency of `foundry-app` (`crates/foundry-app/Cargo.toml:30`), used for exactly this purpose at `admin_cli.rs:1459` (`WorkspaceRole::parse`).
- **Observation**: `grep '== "admin"|WorkspaceRole::Admin'` over `crates/foundry-app/src` finds no other site, so this constant is a new, second decider of "which string means admin" in a crate that can ask the owner. `foundry-store` asks the owner (`workspace_owner.rs:102`, `WorkspaceRole::Admin.as_str()`).
- **Fix**: compare `role == foundry_core::WorkspaceRole::Admin.as_str()` and delete the constant.
- **Owner**: implementation.

### 3. Minor — a declared impact-closure locator was left unchanged
- **Location**: `docs/feature/workspace-owner/architecture.md:55` vs `crates/foundry-store/tests/set_workspace_role.rs` (untouched in `git status`)
- **Obligation**: the impact closure is the design's statement of what this slice changes; a row marked CHANGED is executed or amended.
- **Observation**: the row says "`foundry-store/tests/set_workspace_role.rs` | store tests | CHANGED | Adds the `IsOwner` cases." The candidate leaves that file byte-identical and covers the `IsOwner` demote cases in the new `crates/foundry-store/tests/workspace_owner.rs:166-213` instead. The underlying obligation (the `IsOwner` cases are tested) **is met**; the closure row is now stale, which costs a later reader the ability to trust the table.
- **Fix**: amend the row to name `tests/workspace_owner.rs` as the cases' home, or add the two cases where the row says.
- **Owner**: design.

### 4. Minor — the prefactoring move is not yet its own commit
- **Location**: whole tree (nothing committed); the move is `crates/foundry-store/src/workspace_member_removal.rs` (new) + `crates/foundry-store/src/teams.rs:115-122` (re-export) + `crates/foundry-store/src/lib.rs:25` (mod line)
- **Obligation**: `docs/feature/workspace-owner/architecture.md:70` — "Oracle for the move: `scripts/test-in-lima.sh cargo test -p foundry-store`, GREEN before and after, **separate commit**."
- **Observation**: the move's oracle was run (host: 376/0 before and after), but the candidate is one uncommitted tree, so the behaviour-preserving move and the behaviour change are not yet separable in history. This is an open process obligation, not a code defect.
- **Fix**: commit the three move hunks alone first, then the behaviour change. The `IsOwner` arm in `tests/team_lead_guard.rs:295-297` belongs to the second commit, since the variant does not exist in the first.
- **Owner**: implementation.

### 5. Minor — the per-feature mutation probe is not evidenced
- **Location**: `CODING_STANDARDS.md:29-31`
- **Obligation**: "Mutation-test per feature: after refactoring in each delivery, run mutation testing scoped to the files that delivery modified. The kill rate must reach 80% or more."
- **Observation**: no mutation run appears in the host evidence for this candidate. The reviewer did not run one (cargo/VM are the host's, and a mutant is the reviewer's option, never a required gate), so the standard's threshold is **unmeasured**, not failed. The oracle plus P-WO1/P-WO2 look strong against the obvious mutants (each guard has a positive control; the race assertion is a biconditional), but that is an expectation, not a measurement.
- **Fix**: run the scoped mutation probe over the changed `foundry-store`/`foundry-app` files and record the kill rate before integration; a result under 80% returns here.
- **Owner**: implementation.

### 6. Note (non-blocking) — the receipt's carried note 1 remains unimplemented
`distill/red-receipt.md` asks DELIVER to assert that the staged upgrade directory holds
`0040_workspace_owner.sql`. It does not (`feature_workspace_owner.rs:405-423`). The scenario
nevertheless observes the d1 backfill today, for the reason given in section 3, so there is no
present defect; the exposure is latent against a future renumbering of the migration. The step
file is the approved, immutable oracle, so this stays a note for the oracle owner rather than a
correction asked of DELIVER.

### 7. Note (non-blocking) — the `FOR UPDATE` on `workspaces` also blocks FK key-share lockers
`crates/foundry-store/src/workspace_owner.rs:83` takes `FOR UPDATE`, which Postgres conflicts not
only with the `FOR NO KEY UPDATE` the ADR wants it ordered against, but also with the
`FOR KEY SHARE` that any concurrent insert carrying a foreign key to `workspaces(id)` takes (an
invite acceptance, a team, a provisioning insert). The blocking window is three statements with no
I/O in the transaction, and ADR-WO-001 d4 chose `FOR UPDATE` deliberately, so this is recorded as
an observation of a ratified trade-off, not a defect.

---

## Limits of this review

1. The Quint model `docs/feature/workspace-owner/design/workspace_owner.qnt` and its planted mutant were **not run** (no VM/tooling access in this review). L1 and L2 are judged here from the schema, the guards and the store tests only.
2. Every command result in "Host evidence consumed" is the host's native run, cited as its operator reported it; the reviewer executed no selector, test, gate or mutant and therefore records no observation of its own.
3. `cargo xtask smoke` was in flight at review time; its verdict is the host's to report and is not part of this judgment.
