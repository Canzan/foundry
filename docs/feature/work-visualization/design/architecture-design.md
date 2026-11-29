# Work Visualization — Architecture Design

Status: proposed. Route: working directly (not an nwdes run). Chosen scope: option C
(parent hierarchy, milestones, dependency links, sunburst view, roll-up progress).

## 1. Scope

A read-only visualization of work across every project in the workspace. The
visualization is a sunburst with rings:

| Ring | Source | Notes |
|---|---|---|
| Center | Workspace | One per instance (`uniq_one_workspace`) |
| 1 | Project | Spans one or more projects |
| 2 | Milestone (or "No milestone") | New entity |
| 3 | Parent issue (or leaf issue when no children) | `parent_issue_id` |
| 4 | Child issue | Leaf |

Each segment size is leaf-issue count. Each segment colour is progress. Dependency
links are drawn as an overlay on hover or select, not as rings.

Out of scope for v1: editing from the visualization, time-based (Gantt) views,
cross-workspace views, and effort/estimate fields.

## 2. Current facts (verified in code)

- `issues.state` holds the lane slug. A composite FK
  `fk_issues_lane (project_id, state) -> lanes (project_id, slug)` enforces it
  (`0015_project_lanes.sql`).
- Each project has four seeded lanes (`backlog`, `todo`, `in_progress`, `done`),
  plus `cancelled` where a cancelled issue exists.
- `issues` has no parent, milestone or dependency field.
- `issues.position` ranks cards per `(project_id, state)` (`0012`).
- Latest migration is `0035_project_key_length.sql`.
- Projects belong to a team and a workspace; the workspace is singular per instance.

## 3. Data model additions

Migration `0036_work_visualization.sql` (forward-only, additive):

1. `milestones`
   - `id UUID PK`, `project_id UUID FK projects ON DELETE CASCADE`,
     `workspace_id UUID FK workspaces`, `name TEXT CHECK length 1..128`,
     `position INTEGER`, `created_at`.
   - `UNIQUE (project_id, name)`.
2. `issues.milestone_id UUID NULL REFERENCES milestones(id) ON DELETE SET NULL`.
   - Composite FK guard: `(project_id, milestone_id)` must reference a milestone in
     the same project. Use `(project_id, milestone_id) REFERENCES milestones (project_id, id)`
     with a `UNIQUE (project_id, id)` on `milestones`.
3. `issues.parent_issue_id UUID NULL`.
   - Composite FK `(project_id, parent_issue_id) REFERENCES issues (project_id, id)`
     with `UNIQUE (project_id, id)` on `issues`. This keeps parents in the same project.
   - `CHECK (parent_issue_id IS NULL OR parent_issue_id <> id)`.
4. `issue_dependencies`
   - `blocker_id`, `blocked_id` (both `issues`), `project_id` of the blocked issue
     is not required, so links may cross projects.
   - `PRIMARY KEY (blocker_id, blocked_id)`, `CHECK (blocker_id <> blocked_id)`.
   - Cycle rejection in the application layer, inside the write transaction, with a
     reachability check from `blocked_id` to `blocker_id`.

Milestones and dependencies are additive. No existing row changes meaning.

## 4. Rules

- **Parent scope.** A parent must be in the same project as its child. Cross-project
  grouping uses milestones or the project ring, not the parent field. Cross-project
  links use dependencies.
- **Parent depth.** Maximum depth 3 (parent → child → grandchild) to keep the rings
  readable. Enforced on write.
- **Cycles.** Parent cycles and dependency cycles are both rejected on write.
- **Done.** An issue is done when its lane slug is `done`. A lane flag is out of
  scope; slugs are fixed by the existing seed.
- **Cancelled.** Cancelled issues are excluded from progress denominators, and are
  shown as a grey wedge.
- **Milestone deletion.** `ON DELETE SET NULL` moves its issues to "No milestone".
- **Parent state.** A parent's state is derived for display only. Writing a parent
  state directly stays allowed in v1, and the roll-up does not change it.

## 5. Progress roll-up

- Leaf progress = 1 if done, 0 if open, excluded if cancelled.
- Parent progress = mean of child leaf progress, weighted by leaf count.
- Milestone progress = same rule over its issues.
- Project progress = same rule over all leaves in the project.
- Computed in one read query per workspace, not per segment, so the view stays
  one request.

## 6. Visualization contract

- One HTTP read endpoint returns the tree for the workspace:
  `projects[] → milestones[] → issues[] (tree) + progress + dependency edges`.
- Dependency edges are returned as a flat list of `(blocker, blocked)` pairs.
- The view is read-only in v1. Click-through goes to the existing issue page.
- The endpoint honours existing workspace membership and team visibility rules;
  no new permission model.

## 7. Open decisions (defaults chosen; owner: product)

| Decision | Default in this brief | Owner | Consequence if changed |
|---|---|---|---|
| Parent may cross projects | No (same project) | Product | Needs a different FK and a cross-project progress rule |
| Maximum parent depth | 3 | Product | Affects ring count and write check only |
| Milestone scope | Per project | Product | Per workspace would need a workspace FK |
| Dependencies cross projects | Yes | Product | Read query already allows it |
| Dependency cycles | Rejected | Product | Rejecting is the only safe default |

## 8. Verification plan

- Migration applies on a copy of live-shaped data; existing rows keep their state,
  position and lane.
- Composite FKs reject: cross-project parent, cross-project milestone, self-parent.
- Write-time checks reject: depth > 3, parent cycle, dependency cycle.
- Roll-up unit tests: leaf, parent, milestone, project, cancelled exclusion, empty
  parent.
- Read endpoint contract test against the real store (no mocked rows).
- Browser check of the sunburst with a seeded multi-project workspace.

Run all tests in the `local-dev` Lima VM through `scripts/test-in-lima.sh`, per
`AGENTS.md`.

## 9. Risks

- Sunburst with many small leaves is unreadable. Mitigation: collapse leaves below a
  minimum angle into an "other" wedge; zoom to a ring on click.
- Roll-up query cost grows with issue count. Mitigation: one query per workspace,
  indexed on `(project_id, parent_issue_id)` and `(project_id, milestone_id)`.
- Dependency cycle check is a graph walk inside a transaction. Mitigation: bounded
  walk, limit set by the number of links in one project.

## 10. Next steps

1. Product confirms the open decisions in section 7.
2. Write `0036_work_visualization.sql` and the store API.
3. Add the read endpoint and roll-up.
4. Add the sunburst view.
