-- crates/foundry-store/migrations/0039_issue_former_keys.sql
-- bulk-move-issues (K15/K16, laws L8/L9): the key an issue LEFT BEHIND is a
-- fact of its own, and every change row carries the key its issue held when
-- the row was written.
--
-- Two observed defects this file is the substrate for:
--
--   1. A member holding `WEB-1` after the move reached nothing. Search answered
--      an empty list and the old address answered the uniform not-found page,
--      because no table or column anywhere held a key an issue had left. The
--      change-event text does hold it as PROSE (`WEB-1 on Web`), and parsing
--      that would make search depend on copy — so the key gets a column, not a
--      regular expression.
--   2. The board an issue moved OFF relabelled its own earlier history with the
--      key of the board the issue moved TO: the project change report composed
--      `{key_prefix}-{number}` from the issue's CURRENT project, so a rename
--      recorded on Web under `WEB-1` read as `PLAT-5` after the move and the
--      string `WEB-1` appeared nowhere on the source side.
--
-- Forward-only and additive. The new table starts empty, and the new column is
-- backfilled from each issue's PRESENT key: before this migration no issue had
-- ever changed board under a release that records the move, so every existing
-- row's issue still carries the key it held when the row was written. That
-- premise is what makes the backfill exact rather than a guess, and it is
-- checked at apply time below: no row may be left without a key.

-- ---------------------------------------------------------------------------
-- (1) The keys issues have left behind.
-- ---------------------------------------------------------------------------
-- `(key_prefix, number)` is the key AS IT WAS READ on the board the issue left
-- — not a reference to that board's row, which can be renamed, re-keyed or
-- deleted without changing the string a member has in her bookmark.
--
-- UNIQUE (workspace_id, key_prefix, number): one key names at most one issue,
-- which is the whole promise of the pointer. The number counter of a board only
-- ever grows, so a board hands out `WEB-1` once and only one issue can ever
-- leave it; the constraint is what makes that reachable-state claim refuse
-- rather than quietly keep two answers.
--
-- ON DELETE CASCADE on `issue_id`: a deleted issue leaves no pointer behind,
-- so the key goes back to naming nothing. CASCADE on `workspace_id` matches
-- every other workspace-scoped table (0001).
CREATE TABLE issue_former_keys (
    id            UUID PRIMARY KEY,
    workspace_id  UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    issue_id      UUID NOT NULL REFERENCES issues(id)     ON DELETE CASCADE,
    key_prefix    TEXT NOT NULL,
    number        INTEGER NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (workspace_id, key_prefix, number)
);

-- "Which keys has THIS issue left behind" — the read a per-issue surface makes;
-- the UNIQUE index above already serves the pointer lookup
-- (workspace + prefix + number).
CREATE INDEX idx_issue_former_keys_issue ON issue_former_keys (issue_id);

COMMENT ON TABLE issue_former_keys IS
    'A key an issue carried on a board it has since left (bulk-move-issues K15). The pointer read is (workspace_id, key_prefix, number).';

-- ---------------------------------------------------------------------------
-- (2) The key each change row was written under.
-- ---------------------------------------------------------------------------
-- A change row is a record of what happened on ONE board, to an issue that was
-- CALLED something at that moment. Composing the key at read time from the
-- issue's current project rewrites the past on every move. The key is therefore
-- stored at write time, where it is still true.
ALTER TABLE issue_change_events ADD COLUMN issue_key TEXT;

UPDATE issue_change_events e
   SET issue_key = p.key_prefix || '-' || i.number
  FROM issues i
  JOIN projects p ON p.id = i.project_id
 WHERE i.id = e.issue_id
   AND i.workspace_id = e.workspace_id;

-- Earned Trust at apply time, BEFORE the column is sealed: the backfill joins
-- an issue row under the SAME workspace as the change row, so a row whose
-- issue is missing or sits under another workspace keeps a NULL. `SET NOT NULL`
-- below would refuse that database too, with a message naming only a column —
-- this one names the count and what to do, because a reader of the failure has
-- to decide whether the rows are recoverable or the database is wrong.
DO $backfill_reached_every_row$
DECLARE
    unreached bigint;
BEGIN
    SELECT count(*) INTO unreached
      FROM issue_change_events WHERE issue_key IS NULL;
    IF unreached > 0 THEN
        RAISE EXCEPTION
            'migration 0039: % issue_change_events rows have no issue_key after the backfill — each one''s issue row is missing or sits under a different workspace_id than the change row, so the key it was written under cannot be recovered from the issue. HOW: run SELECT e.id, e.issue_id, e.workspace_id FROM issue_change_events e WHERE e.issue_key IS NULL, then repair or delete those orphan rows and re-run this migration (bulk-move-issues L9)',
            unreached;
    END IF;
END
$backfill_reached_every_row$;

ALTER TABLE issue_change_events ALTER COLUMN issue_key SET NOT NULL;

COMMENT ON COLUMN issue_change_events.issue_key IS
    'The issue key as it read on this row''s board when the row was written (bulk-move-issues L9). Never recomposed from the issue''s current project.';
