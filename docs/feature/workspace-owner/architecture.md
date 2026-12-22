# Architecture brief: workspace-owner

Request: each workspace has one owner, an admin, set by the migration to the first admin and changeable by a
workspace admin. First consumer: the Discord connected line (ADR-EIP-008, "Copy").
Size: S to M. Route: Spine waves (DESIGN done, DISTILL next). Durable authority:
[ADR-WO-001](../../product/architecture/adr-wo-001-workspace-owner.md), cited as `WO dN`.

## Paradigm

Settled by the store's existing code: **procedural** store transactions that return closed outcome enums
(`SetWorkspaceRoleOutcome`, `RemoveWorkspaceMemberOutcome`), behind thin HTML and CLI doors. No new paradigm.

## Value graph

| Slice | Value a person can see | Depends on |
|---|---|---|
| WO-S1 owner exists and is protected | After the upgrade, a workspace admin opens `/workspace/owner` and sees who owns the workspace (the earliest admin). A new workspace's first admin is its owner. Demoting or removing the owner is refused with the reason (web removal and `doctor set-role`). | P0 |
| WO-S2 change the owner | An admin presses `Make owner` on another admin, and the page names the new owner. `foundry doctor set-owner` does the same. A non-admin target is refused. | WO-S1 |

discord-integration S1's `@pending` owner scenario uses WO-S2's door to set the owner. The rest of Discord does
not wait for this feature.

## Reuse analysis

Code facts come from `grep` over `crates/` (a fallback, labelled as one). No LSP or code-fact provider answered.

| Responsibility | Candidate | Decision | Reason |
|---|---|---|---|
| Who is an admin | `workspace_memberships.role`, `WorkspaceRole` | REUSE | The owner is an admin. No second role table. |
| Owner fact | none | CREATE_NEW `is_owner` column | Nothing owns "which admin owns the workspace". Instance admins (`0011_instance_admins.sql`) are a different, instance-wide fact. |
| Keeping at least one | `LastAdmin` guards in `set_workspace_role`, `remove_workspace_member` | EXTEND | The same functions, one outcome variant each. |
| Change of owner | none | CREATE_NEW `Store::set_workspace_owner`, new `foundry-store/src/workspace_owner.rs` | No operation moves a flag between memberships. |
| Admin-only door | `is_workspace_admin`, `member_invites.rs` removal flow | REUSE | Same gate, uniform 404, CSRF, 409 refusal page. |
| CLI | `foundry doctor set-role` in `admin_cli.rs` | EXTEND | The operator's place for membership changes. |

Semantic duplicate check: "who owns the workspace" must not be decided anywhere else, for example as "the first
admin by date" at read time. The migration is the only place that applies the earliest-admin rule. After it, the
flag is the only authority.

## Impact closure

| Locator | Kind | Decision | Reason |
|---|---|---|---|
| `foundry-store/migrations/0040_workspace_owner.sql` | schema | CHANGED (new) | WO d1. Discord's migration moves to `0041`. |
| `foundry-store/src/workspace_roles.rs` (`SetWorkspaceRoleOutcome`, `set_workspace_role`) | store | CHANGED | `IsOwner` variant and guard. |
| `foundry-store/src/teams.rs` (`RemoveWorkspaceMemberOutcome`) | store type | CHANGED | `IsOwner { person }`. |
| `foundry-store/src/lib.rs` (`remove_workspace_member`, `provision_workspace`, web provisioning insert) | store | CHANGED | Guard and owner on creation. |
| `foundry-store/src/workspace_owner.rs` | store | CHANGED (new) | `set_workspace_owner`, `workspace_owner`, `SetWorkspaceOwnerOutcome`. |
| `foundry-store/src/verify_export.rs` | export verifier | UNCHANGED_COMPATIBLE | Whole-row JSONL. A new column does not change the scope predicate. |
| `foundry-app/src/member_invites.rs` (`submit_remove_member`) | web door | CHANGED | Maps `IsOwner` to the refusal copy (409). |
| `foundry-app/src/admin_cli.rs` (`set-role`, the user lines) | CLI | CHANGED | `IsOwner` refusal, `workspace-owner:` line, new `set-owner`. |
| `foundry-app/src/workspace_owner.rs` + `templates/workspace_owner.html` + route in `lib.rs` | web door | CHANGED (new) | WO d6. |
| `foundry-app/src/integrations/handlers/workspace.rs` (`WorkspacePage`) + `templates/integrations/workspace.html` | web page | CHANGED | The owner line and the `Change` link (WO d6). Discord's prefactoring already moves `WorkspacePage` to its own file. |
| `foundry-app/src/main.rs` (`doctor` dispatch) | CLI dispatch | CHANGED | Adds the `set-owner` arm. It does not match on outcomes. |
| `foundry-store/tests/set_workspace_role.rs` | store tests | UNCHANGED_COMPATIBLE | (Amended in DELIVER.) The `IsOwner` cases live in the new `tests/workspace_owner.rs` with the other owner guards. |
| 91 test files with raw `INSERT INTO workspaces` | fixtures | UNCHANGED_COMPATIBLE | The default is `false`. Their workspaces have no owner, which readers handle (WO d5). |
| `foundry-integrations` / Discord connected line | consumer | CHANGED (in discord-integration) | Reads `workspace_owner`. Not part of this feature's diff. |

## Prefactoring

| File | Holds | Decision | Move |
|---|---|---|---|
| `foundry-store/src/workspace_roles.rs` | `SetWorkspaceRoleOutcome` only | not-applicable | One type. |
| `foundry-store/src/teams.rs` | 14 types | split-now | `RemoveWorkspaceMemberOutcome` → `foundry-store/src/workspace_member_removal.rs`. It is about workspace membership, not teams. |
| `foundry-store/src/lib.rs` | `Store` and many types | not-applicable | Only methods of `Store` change, and no type in it is touched. Splitting `Store` is not this slice's move. |
| `foundry-app/src/member_invites.rs` | `IssueForm`, `RemoveMemberForm` | not-applicable | Neither type changes. Only the match on the outcome changes. |
| `foundry-app/src/admin_cli.rs` | `CountFailure`, `ProbeDatabase`, `RotateRefusal` | not-applicable | None of the three changes. New code is functions. |
| New files | one type each | not-applicable | New. |

Oracle for the move: `scripts/test-in-lima.sh cargo test -p foundry-store`, GREEN before and after, separate commit.

## Cross-layer algebra

- **Domain state** for each workspace: `role: User → {none, member, admin}`, `owner: Set[User]`. L1: `|owner| = 1`
  (for every workspace created or migrated through the store). L2: `owner ⊆ admins`.
- **Operations and outcomes:**
  - `set_workspace_role` → `Changed | Unchanged | NotMember | LastAdmin | IsOwner`;
  - `remove_workspace_member` → `Removed | NotMember | LastAdmin | IsOwner | LastLead`;
  - `set_workspace_owner` → `Changed { from, to } | Unchanged | NotAdmin`.
  Every refusal writes nothing.
- **Infrastructure:** one transaction each. Database refusals (`CHECK`, unique index) are not expected outcomes. If
  one fires, it is a bug in a guard, and it surfaces as a store error (500), never as a corrupt state.
- **Formal:** [workspace_owner.qnt](design/workspace_owner.qnt), [receipt](design/workspace_owner.receipt.md).
  L1 and L2 are inductive over every operation: PASS, exhaustive over the model's domain, with a planted mutant
  caught. The runtime refinement (P-WO1, P-WO2) is DESIGNED_NOT_BUILT. Liveness does not apply: every operation
  is one bounded transaction.

### Constructive chain

- WO-S1: migration backfill → `workspace_memberships.is_owner` → `Store::workspace_owner` → `GET /workspace/owner` →
  "Priya Raman owns Canzan Labs."
- WO-S2: `POST /workspace/owner {user_id}` → `set_workspace_owner` → `Changed` → the page → "Tomás Rivera owns
  Canzan Labs." The Discord line reads the same `workspace_owner`. Every symbol named above is new or exists. No cycle.

## Residuality

| # | Negated assumption | Preserved | Allowed | Forbidden | Residue and owner |
|---|---|---|---|---|---|
| R1 | "Only the store writes memberships" | L2 (by `CHECK`), at most one owner (by index) | No owner after raw SQL | A member-role owner, or two owners | Readers handle `None`. Owner: DESIGN (accepted). |
| R2 | "Every workspace has an admin at migration" | Migration succeeds | That workspace has no owner | A failed upgrade | Same as R1. |
| R3 | "Changes do not race" | L1, L2 | The last writer wins | Ownerless after a race | The `FOR UPDATE` locks (WO d4). P-WO2 observes it. |
| R4 | "The owner never leaves" | L1 | The owner is refused until another admin owns the workspace | Ownerless | The guard. An operator can transfer through the CLI. |
| R5 | "Any admin may take ownership" (user decision) | Admin rights unchanged | An admin moves the label | Ownership grants a power | Ownership is display-only in v1. Owner: user. |

Second stressor set (a walkthrough, not run): a restored backup from before the feature (no import path exists, so
none); a rolling upgrade where an old replica demotes the owner (the `CHECK` refuses it, and the old binary shows a
store error, which is acceptable and short-lived); the owner's user row is deleted by SQL (cascade, so ownerless,
which is R1).

## Test substrate

- Store tests: real Postgres through the existing `foundry-store` test harness (`crates/foundry-store/tests/`).
  Argv: `scripts/test-in-lima.sh cargo test -p foundry-store`.
- Acceptance: cucumber in `foundry-acceptance`, new `workspace-owner.feature`, tag `@workspace-owner`, default lane.
  Fixtures must set the owner through `foundry doctor set-owner` or the web door, never raw SQL, except one
  fixture that writes raw SQL to observe R1.
  Argv: `scripts/test-in-lima.sh bash -c 'FOUNDRY_ACCEPTANCE_TAGS=workspace-owner cargo test -p foundry-acceptance --test acceptance'`.
- Gates: `cargo xtask smoke` before a commit, and `cargo xtask ci` before a push.
- Budget: under 1 s for each store test. The acceptance scenarios add under 30 s to the default suite.

## Agreement analysis

| Contract | Party | Locator | Decision | Reason |
|---|---|---|---|---|
| `workspace_memberships` columns | Producer | store, provisioning | Migrated | The migration adds the column with a default. |
| `workspace_memberships` columns | Consumer | 91 fixture files, `verify_export.rs`, export | UnchangedCompatible | The default is `false`; export writes whole rows. |
| `workspace_memberships` columns | Consumer | an old replica during a rolling upgrade | UnchangedCompatible | It never reads `is_owner`. A demote of the owner is refused by the `CHECK` (R2 walkthrough). |
| `SetWorkspaceRoleOutcome`, `RemoveWorkspaceMemberOutcome` | Consumer | `admin_cli.rs`, `member_invites.rs`, `main.rs` | Migrated | The same commit. The compiler finds every match. |

## Architectural and contract tests

- Architecture: no new boundary. The store owns the fact, and doors only map outcomes. The existing laws cover it.
- Contract: not applicable. All producers and consumers are in one deployable and change in one commit. The rolling
  upgrade row is covered by the `CHECK`, not by a contract test.

## Open items

| Item | Owner | State |
|---|---|---|
| Copy in WO d7 | user, in DISTILL | Proposed |
| How admins reach `/workspace/owner` | user | Decided 2026-12-22: from the workspace integrations page (WO d6) |

## Answers to the examiner (DESIGN owner, 2026-12-22)

The examiner's expectations are in [examine/expectations.md](examine/expectations.md).

| Item | Answer |
|---|---|
| A1 "first admin" when one person makes a workspace for another | The owner is the admin row that creation inserts (WO d2): the named first admin, not the person who ran the command. |
| A2 join order is not public | Accepted. EXAMINE uses a state whose earliest admin is known by construction (see the probe obligation below). |
| A3 exit code for unchanged | 0, with `status: owner-unchanged`. The CLI statuses follow the shipped `set-role` shape (WO d6, amended): `owner-changed`, `owner-unchanged`, and `not-an-admin` (exit 4). The examiner reads these words where the expectations file says `unchanged` and `refused-not-admin`. |
| A4 `set-role` on the owner, and the last-admin words | `… owns <workspace>; make another admin the owner first — status: owner`, exit 4. The shipped last-admin line: `… is the only admin of <workspace>; make another member an admin first — status: last-admin`, exit 4. |
| A5 "not found" | It is the uniform 404 page: status 404 and its text. |
| A6 global absence | Referred to the candidate review, as the examiner proposed. |
| A7 no admin, or the owner's account disabled | No admin: no owner line is shown (WO d5). A disabled account stays the owner. Ownership is a label (R5). Not promised beyond that. |

### Obligation added: examine probe surface (DELIVER, WO-S2)

`scripts/examine-foundry` gains `doctor <args…>`. It runs `foundry doctor` against the running instance, and returns
stdout, stderr and the exit status apart. It also gains one state with 2 admins, where the earliest admin is
neither the creator nor an instance admin. The Discord verbs (discord-integration brief) are separate.

### P-WO1 scope, widened in DISTILL (2026-12-22)

The acceptance oracle marks three cases NotTested and names P-WO1 as their owner. P-WO1 must cover:
both creation writers (`provision_workspace` and the web provisioning insert) set the owner; `set_workspace_owner`
with a target who is not a member returns `NotAdmin`; the backfill leaves an admin-less workspace without an owner
and the migration succeeds (R2).
