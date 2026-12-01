-- crates/foundry-store/migrations/0037_project_parent.sql
-- work-visualization (project map): a project may name a parent project.
--
-- Forward-only, additive. Every existing project keeps NULL, so each one is a
-- root of its own tree and no existing row changes meaning.
--
-- 1. projects.parent_project_id: optional parent project in the same workspace.
--    The same-workspace and cycle rules are enforced in the store, inside the
--    write transaction (see crates/foundry-store/src/work_graph.rs).
-- 2. CHECK: a project is not its own parent.
-- 3. live_projects is recreated in this file (standing rule from 0026/0027):
--    the new column is appended last, so CREATE OR REPLACE keeps the old prefix.

ALTER TABLE projects ADD COLUMN parent_project_id UUID NULL
    REFERENCES projects (id) ON DELETE SET NULL;

ALTER TABLE projects ADD CONSTRAINT projects_not_own_parent
    CHECK (parent_project_id IS NULL OR parent_project_id <> id);

CREATE INDEX idx_projects_parent ON projects (parent_project_id)
    WHERE parent_project_id IS NOT NULL;

CREATE OR REPLACE VIEW live_projects AS
    SELECT * FROM projects WHERE deleted_at IS NULL;

DO $$
DECLARE
    proj_cols TEXT;
    live_cols TEXT;
BEGIN
    SELECT string_agg(column_name, ',' ORDER BY ordinal_position)
      INTO proj_cols
      FROM information_schema.columns
     WHERE table_name = 'projects' AND table_schema = current_schema();
    SELECT string_agg(column_name, ',' ORDER BY ordinal_position)
      INTO live_cols
      FROM information_schema.columns
     WHERE table_name = 'live_projects' AND table_schema = current_schema();
    IF proj_cols IS DISTINCT FROM live_cols THEN
        RAISE EXCEPTION 'migration 0037 self-check: live_projects columns (%) differ from projects columns (%)',
            live_cols, proj_cols;
    END IF;
END
$$;
