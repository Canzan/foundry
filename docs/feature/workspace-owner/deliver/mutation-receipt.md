# Mutation receipt: workspace-owner store logic

Run on 2026-12-22 in the `local-dev` VM, cargo-mutants 27.1.0, through `scripts/test-in-lima.sh`.

```text
cargo mutants --in-place --no-shuffle --timeout 300 -p foundry-store \
  -f crates/foundry-store/src/workspace_owner.rs -f crates/foundry-store/src/workspace_roles.rs \
  -f crates/foundry-store/src/lib.rs \
  --re 'workspace_owner|set_workspace_role|remove_workspace_member|provision_workspace|seed_initial_workspace' \
  -- --test bootstrap_claim_seeds_superadmin --test create_member_and_consume_store --test provision_workspace_store \
     --test set_workspace_role --test team_create --test team_lead_guard --test workspace_owner
exit: 0
Unmutated baseline: 3 s build + 89 s test
20 mutants tested in 12m: 2 missed, 14 caught, 4 unviable
```

Kill rate: 14 / 16 viable = **87.5 %** (CODING_STANDARDS.md bar: 80 %).

## The two missed mutants

| Mutant | Judgment |
|---|---|
| `workspace_roles.rs:68:35` guard `role == WorkspaceRole::Member` (the new `IsOwner` arm) → `true` | Equivalent under the schema. The arm is reached with `role == Admin` only for a target whose current role is `member` (an admin-to-admin change is `Unchanged` first). A member cannot be the owner: `workspace_memberships_owner_is_admin` refuses it. No reachable state tells the mutant apart. |
| `workspace_roles.rs:65:36` guard `role == WorkspaceRole::Member` (the shipped `LastAdmin` arm) → `true` | Shipped before this feature. It differs only for promoting a member in a workspace with no admin, which only raw-SQL data can hold (R1). Not this delivery's code. |

## Not probed

- `crates/foundry-app` doors (`workspace_owner.rs`, the CLI arms, the removal arm): their tests are the acceptance lane
  (19 scenarios, about 15 s for each run plus a build for each mutant). They are observed by the oracle, not by this probe.
- The migration (SQL): observed by the backfill store test and the acceptance upgrade scenario.
