-- bulk-move-issues (D14): the change-history `field` set gains `project`, so a
-- moved issue can record the board it came from and the key it carried there.
--
-- Migration 0013 states the set inline as
-- `CHECK (field IN ('status', 'title', 'description', 'rank'))` and says in its
-- own words that "the `field` CHECK grows as new editable fields land". 0013 is
-- shipped, so it is never edited: the set grows HERE.
--
-- Without this, every cross-project move aborts its whole transaction with
-- `new row for relation "issue_change_events" violates check constraint
-- "issue_change_events_field_check"` (SQLSTATE 23514) on the FIRST issue, which
-- the handler can only answer as a server error. Observed on every move before
-- this migration: the refused row carried exactly the intended values
-- (`project | WEB-1 on Web | PLAT-5`).
--
-- The earlier CHECK was declared without an explicit name, so it is found by
-- its DEFINITION (a CHECK on `issue_change_events` mentioning `field`), never
-- by a generated name that differs between databases restored by different
-- tools. Every catalog read is pinned to `'issue_change_events'::regclass` —
-- THIS schema's table alone — because the acceptance suite migrates its
-- per-scenario schemas side by side, and a scan filtered on
-- `pg_class`/`pg_namespace` instead takes locks on other schemas' tables and
-- deadlocks against their own concurrent run (the 0035 incident, SQLSTATE
-- 40P01).
--
-- The widening is monotone: every value written under the four-member set
-- satisfies the five-member one, so no existing row is rewritten.
-- `ALTER TABLE ... ADD CONSTRAINT` does validate the existing rows, which is
-- exactly the check that no stored field falls outside the widened set.

-- (1) Drop every earlier `field` value CHECK, found by its definition.
DO $drop_earlier$
DECLARE
    earlier text;
BEGIN
    FOR earlier IN
        SELECT con.conname
          FROM pg_constraint con
         WHERE con.conrelid = 'issue_change_events'::regclass
           AND con.contype = 'c'
           AND con.conname <> 'issue_change_events_field_set'
           AND pg_get_constraintdef(con.oid) LIKE '%field%'
    LOOP
        EXECUTE format('ALTER TABLE issue_change_events DROP CONSTRAINT %I', earlier);
    END LOOP;
END
$drop_earlier$;

-- (2) The widened set, NAMED so a later migration can find it by name as well
-- as by definition.
ALTER TABLE issue_change_events
    ADD CONSTRAINT issue_change_events_field_set
    CHECK (field IN ('status', 'title', 'description', 'rank', 'project'));

COMMENT ON CONSTRAINT issue_change_events_field_set ON issue_change_events IS
    'Tracked-field set: status, title, description, rank, and project (the board a moved issue came from).';

-- (3) Earned Trust at apply time: exactly one `field` value CHECK survives the
-- drop above, and it is the widened named one. A database that still carries
-- the older, stricter CHECK — the state that turns every accepted move into a
-- server error — refuses this migration instead of serving that state.
DO $self_check$
DECLARE
    field_checks text[];
BEGIN
    SELECT coalesce(array_agg(con.conname ORDER BY con.conname), ARRAY[]::text[])
      INTO field_checks
      FROM pg_constraint con
     WHERE con.conrelid = 'issue_change_events'::regclass
       AND con.contype = 'c'
       AND pg_get_constraintdef(con.oid) LIKE '%field%';
    IF field_checks <> ARRAY['issue_change_events_field_set'] THEN
        RAISE EXCEPTION
            'migration 0038: issue_change_events carries field value CHECKs %, not exactly {issue_change_events_field_set} — an older, stricter set would refuse every cross-project move (bulk-move-issues D14)',
            field_checks;
    END IF;
END
$self_check$;
