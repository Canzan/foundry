-- crates/foundry-store/migrations/0040_workspace_owner.sql
-- workspace-owner (ADR-WO-001 decision 1): a workspace's owner is a flag on one
-- admin's membership row.
--
-- The flag sits on `workspace_memberships`, not on `workspaces`, so that the two
-- laws the feature stands on are row-local facts the database keeps for EVERY
-- writer, raw SQL included:
--
--   L2 "the owner is an admin"   -> the row-local CHECK below. A path that
--      demotes the owner fails at the database instead of corrupting the data.
--   L1 "at most one owner"       -> the partial unique index below.
--
-- "At least one owner" stays a store guarantee, kept by the same guards that
-- keep "at least one admin" (ADR-WO-001 decision 3); a reader handles a missing
-- owner (decision 5).
--
-- Additive and forward-only. The default is `false`, so the 91 test files and
-- any outside tool that inserts a membership keep working unchanged.

ALTER TABLE workspace_memberships
    ADD COLUMN is_owner BOOLEAN NOT NULL DEFAULT false;

ALTER TABLE workspace_memberships
    ADD CONSTRAINT workspace_memberships_owner_is_admin
    CHECK (NOT is_owner OR role = 'admin');

CREATE UNIQUE INDEX workspace_one_owner
    ON workspace_memberships (workspace_id)
 WHERE is_owner;

-- ---------------------------------------------------------------------------
-- Backfill: the admin who joined first owns the workspace.
-- ---------------------------------------------------------------------------
-- `(created_at, user_id)` is a total order per workspace, because
-- `(workspace_id, user_id)` is the primary key: two admins created in the same
-- transaction share `created_at` (the statement's `now()`), and the user id then
-- decides, so the backfill is deterministic rather than a pick.
--
-- A workspace with no admin gets no owner. Every workspace the app itself
-- created has an admin from its creating transaction; only raw-SQL data (test
-- fixtures) can lack one, and `Store::workspace_owner` answers `None` for it.
UPDATE workspace_memberships m
   SET is_owner = true
  FROM (
        SELECT DISTINCT ON (workspace_id) workspace_id, user_id
          FROM workspace_memberships
         WHERE role = 'admin'
         ORDER BY workspace_id, created_at, user_id
       ) AS first_admin
 WHERE m.workspace_id = first_admin.workspace_id
   AND m.user_id = first_admin.user_id;
