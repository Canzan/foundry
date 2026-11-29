-- crates/foundry-store/migrations/0036_work_visualization.sql
-- work-visualization — design: docs/feature/work-visualization/design/architecture-design.md §3.
--
-- Forward-only, additive. No existing row changes meaning: every new issue
-- column is NULL, and the new tables start empty.
--
-- 1. milestones: a named grouping of issues inside one project.
-- 2. issues.milestone_id: optional milestone. The composite FK keeps the
--    milestone in the same project as the issue.
-- 3. issues.parent_issue_id: optional parent issue. The composite FK keeps the
--    parent in the same project. Parent depth and cycles are enforced in the
--    store, inside the write transaction (see crates/foundry-store/src/work_graph.rs).
-- 4. issue_dependencies: blocker -> blocked links. They may cross projects.
--    Cycles are rejected in the store.

-- Composite-FK target for issues. The primary key is already unique on id;
-- this adds the (project_id, id) pair the parent FK references.
ALTER TABLE issues ADD CONSTRAINT uniq_issues_project_id UNIQUE (project_id, id);

CREATE TABLE milestones (
    id            UUID PRIMARY KEY,
    project_id    UUID NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    workspace_id  UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    name          TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 128),
    position      INTEGER NOT NULL CHECK (position >= 0),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (project_id, name),
    UNIQUE (project_id, id)
);

ALTER TABLE issues ADD COLUMN milestone_id UUID NULL;
ALTER TABLE issues ADD COLUMN parent_issue_id UUID NULL;

-- Deleting a milestone moves its issues to "No milestone". Only milestone_id
-- is nulled, because project_id is NOT NULL (PG15+ column list).
ALTER TABLE issues ADD CONSTRAINT fk_issues_milestone
    FOREIGN KEY (project_id, milestone_id) REFERENCES milestones (project_id, id)
    ON DELETE SET NULL (milestone_id);

-- Deleting a parent leaves its children top-level. Same column-list reason.
ALTER TABLE issues ADD CONSTRAINT fk_issues_parent
    FOREIGN KEY (project_id, parent_issue_id) REFERENCES issues (project_id, id)
    ON DELETE SET NULL (parent_issue_id);

ALTER TABLE issues ADD CONSTRAINT issues_not_own_parent
    CHECK (parent_issue_id IS NULL OR parent_issue_id <> id);

CREATE INDEX idx_issues_project_parent    ON issues (project_id, parent_issue_id)
    WHERE parent_issue_id IS NOT NULL;
CREATE INDEX idx_issues_project_milestone ON issues (project_id, milestone_id)
    WHERE milestone_id IS NOT NULL;

CREATE TABLE issue_dependencies (
    blocker_id  UUID NOT NULL REFERENCES issues(id) ON DELETE CASCADE,
    blocked_id  UUID NOT NULL REFERENCES issues(id) ON DELETE CASCADE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (blocker_id, blocked_id),
    CHECK (blocker_id <> blocked_id)
);

CREATE INDEX idx_issue_dependencies_blocked ON issue_dependencies (blocked_id);
