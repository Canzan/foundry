# ADR-WO-001: A workspace's owner is a flag on one admin's membership, guarded like the last admin, and changed by any workspace admin

## Status

Proposed (2026-12-22, workspace-owner DESIGN). The user chose this on 2026-12-22, in the
discord-integration DISTILL copy review:

- each workspace has one owner, set by the migration to the first admin, and a workspace admin can change it;
- it is a separate feature, delivered before discord-integration S1;
- the Discord connected line `<server name> by <workspace owner>` (ADR-EIP-008, "Copy") is its first consumer.
  Slack and Matrix may use it later.

## Context

- `workspaces` holds `id`, `name` and `created_at`. A person's role is `workspace_memberships.role`
  (`admin` | `member`), and a workspace can have several admins (`foundry-core::WorkspaceRole`).
- The store already keeps "at least one admin": `Store::set_workspace_role` → `SetWorkspaceRoleOutcome::LastAdmin`,
  `Store::remove_workspace_member` → `RemoveWorkspaceMemberOutcome::LastAdmin` (`foundry-store/src/teams.rs`).
- Both production creation paths add the workspace and its first admin in one transaction:
  `Store::provision_workspace` and the web provisioning flow (`foundry-store/src/lib.rs`, the second
  `INSERT INTO workspaces`).
- 91 test files insert `workspaces` rows with raw SQL, mostly with no admin membership in the same statement.
- No app path deletes a `users` row. `workspace_memberships.user_id` is `ON DELETE CASCADE`.
- There is no workspace settings or members page. Roles change only through `foundry doctor set-role`.

## Options considered

1. **`workspaces.owner_user_id UUID NOT NULL`**, plus a foreign key to the membership. Postgres cannot defer
   `NOT NULL`, so every raw `INSERT INTO workspaces` in the 91 test files would fail, and so would any outside
   tool that creates a workspace. A foreign key also cannot say "and that member is an admin". Rejected.
2. **The same column, nullable.** "The owner is an admin" still needs a trigger, and the column and the
   membership can disagree. Rejected.
3. **`workspace_memberships.is_owner BOOLEAN NOT NULL DEFAULT false` (chosen).** "The owner is an admin" becomes a
   row-local `CHECK`, so the database refuses a demoted owner whatever path writes it. "At most one owner" becomes
   a partial unique index. "At least one owner" is kept by the store's guards, the same way "at least one admin" is
   kept today. Existing inserts keep working, because the default is `false`.

## Decision

1. **Schema (migration `0040_workspace_owner.sql`):**
   - `ALTER TABLE workspace_memberships ADD COLUMN is_owner BOOLEAN NOT NULL DEFAULT false`;
   - `CHECK (NOT is_owner OR role = 'admin')`, named `workspace_memberships_owner_is_admin`;
   - `CREATE UNIQUE INDEX workspace_one_owner ON workspace_memberships (workspace_id) WHERE is_owner`;
   - backfill: for each workspace, the admin with the earliest `(created_at, user_id)` becomes the owner. A
     workspace with no admin gets no owner (only raw-SQL data can have one, see decision 5).
2. **Creation.** `provision_workspace` and the web provisioning flow insert the first admin with `is_owner = true`.
3. **Guards (refused, nothing written):**
   - `set_workspace_role` to `member` for the owner → new `SetWorkspaceRoleOutcome::IsOwner`. `LastAdmin` is
     checked first: when the owner is the only admin, "add another admin first" is the useful answer.
   - `remove_workspace_member` of the owner → new `RemoveWorkspaceMemberOutcome::IsOwner { person }`, after
     `NotMember` and `LastAdmin`, before `LastLead`.
   - The `CHECK` is the backstop: a path that forgets the guard fails at the database, it does not corrupt.
4. **Change of owner.** `Store::set_workspace_owner(workspace, target) -> SetWorkspaceOwnerOutcome`, one transaction:
   `SELECT … FROM workspaces WHERE id = $1 FOR UPDATE` (serialises changes in one workspace; it conflicts with the `FOR NO KEY UPDATE` that `set_workspace_role` already takes, so an owner change and a demote are ordered), then
   `SELECT role FROM workspace_memberships WHERE … AND user_id = target FOR UPDATE` (blocks a concurrent demote or
   remove of the target). Not a member, or a member but not an admin → `NotAdmin`. Already the owner →
   `Unchanged`. Otherwise clear the old flag, then set the new one (two statements, because the partial unique
   index is checked for each row) → `Changed { from, to }`.
5. **Read.** `Store::workspace_owner(workspace) -> Option<TeamPerson>`. `None` is reachable only for data written
   past the store (raw SQL, as in test fixtures). Readers show nothing in place of a missing owner: the Discord
   line shows only `<server name>`.
6. **Doors:**
   - web: `GET /workspace/owner` shows the owner and lists the workspace's admins. `POST /workspace/owner` with
     `user_id` and `_csrf` changes it. Workspace admins only. A signed-in person who is not an admin gets the uniform 404 (the
     `is_workspace_admin` gate). A signed-out visitor is sent to sign in, as on every page that needs a session
     (amended in DISTILL, 2026-12-22). A refusal shows its reason on the page with the 409 status, as member removal does.
   - way in (user decision, 2026-12-22): the workspace integrations page (`/workspace/integrations`) shows the
     line `<owner name> owns <workspace name>.` with a `Change` link to `/workspace/owner`. Only admins see that
     page, so only admins see the link.
   - CLI: `foundry doctor set-owner --workspace <id|name> --email <addr>`, next to `set-role`, in its shape. On
     success it prints `workspace-id:`, `workspace-name:`, `owner: <email>` and then `status: owner-changed` or
     `status: owner-unchanged`, with exit 0. A target that is not an admin is refused on stderr with
     `… — status: not-an-admin` and exit 4. `set-role` demoting the owner is refused on stderr with
     `foundry doctor set-role: <email> owns "<workspace>"; make another admin the owner first — status: owner` (the name quoted, as the shipped `set-role` lines print it) and
     exit 4. `last-admin` is checked first (decision 3). (Aligned with the shipped `set-role` lines on
     2026-12-22, in DISTILL.)
   - `foundry doctor` user lines gain `workspace-owner: true|false`, next to `workspace-role:`.
7. **Copy (ratified by the user, 2026-12-22, all as written):**
   - page title `Workspace owner`; the line `<owner name> owns <workspace name>.`;
   - the button `Make owner` on each other admin;
   - refusal of demote or remove: `<name> owns this workspace. Make another admin the owner first.`;
   - refusal of a non-admin target: `Only a workspace admin can own the workspace.`

## Consequences

- Positive: "the owner is an admin" and "at most one owner" hold for every writer, including SQL outside the
  app. The 91 fixture files and the export (`to_jsonb(t.*)` keeps whole rows) need no change.
- Positive: the guards sit next to the shipped `LastAdmin` guards, in the same functions, with the same shape.
- Negative: "exactly one owner" is a store guarantee, not a database one. Raw SQL can still remove the
  owner row. Readers handle `None` (decision 5).
- Negative: any admin can take ownership. That is the user's decision: ownership is a label, not a permission.
  It grants nothing beyond admin.

## Enforcement

- Quint model `docs/feature/workspace-owner/design/workspace_owner.qnt`: L1 exactly one owner and L2 the owner is an
  admin, inductive over every operation, with a planted mutant. Receipt beside it.
- Store tests (P-WO1): each guard refuses and writes nothing. The `CHECK` refuses a raw demote. The partial index
  refuses a second owner. The migration backfill picks the earliest admin.
- Store test (P-WO2): two concurrent `set_workspace_owner` calls, and a `set_workspace_owner` racing a demote of its
  target, end with L1 and L2 true.
