//! Progress roll-up for the work visualization (design
//! `docs/feature/work-visualization/design/architecture-design.md` §5).
//!
//! Rules:
//! - A **leaf** is an issue with no children. It counts once: done when its
//!   lane is `done`, open otherwise. A **cancelled** leaf is excluded from every
//!   total.
//! - A **parent** aggregates every leaf in its subtree.
//! - A **milestone** aggregates the leaves whose `milestone_id` is that milestone.
//! - A **project** aggregates every leaf in the project.
//!
//! Progress is kept as counts (`done`, `total`), so a parent's fraction is the
//! leaf-weighted mean by construction. The roll-up is a pure function of one
//! [`WorkGraph`] read; it stores nothing and writes nothing.

use std::collections::{HashMap, HashSet};

use crate::work_graph::{WorkGraph, WorkGraphError};
use crate::Store;

/// Lane slug that means "done" (lanes seeded by migration 0015 and creation).
pub const DONE_STATE: &str = "done";
/// State of a cancelled issue; excluded from every progress total.
pub const CANCELLED_STATE: &str = "cancelled";

/// Counts of counted leaves. `total` excludes cancelled leaves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    pub done: u32,
    pub total: u32,
}

impl Progress {
    /// Completed fraction in `0.0..=1.0`, or `None` when nothing counts (no
    /// leaves, or every leaf cancelled). A `None` is "no progress to show", not
    /// zero progress.
    pub fn fraction(self) -> Option<f64> {
        (self.total > 0).then(|| f64::from(self.done) / f64::from(self.total))
    }

    fn add(&mut self, done: bool) {
        self.total += 1;
        if done {
            self.done += 1;
        }
    }
}

/// Progress keyed by id. A key is absent when nothing counts under it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkProgress {
    pub by_issue: HashMap<uuid::Uuid, Progress>,
    pub by_milestone: HashMap<uuid::Uuid, Progress>,
    pub by_project: HashMap<uuid::Uuid, Progress>,
}

/// Roll progress up the graph. Pure: the same graph always gives the same result.
pub fn roll_up(graph: &WorkGraph) -> WorkProgress {
    let parent_of: HashMap<uuid::Uuid, uuid::Uuid> = graph
        .issues
        .iter()
        .filter_map(|issue| issue.parent_issue_id.map(|parent| (issue.id, parent)))
        .collect();
    let has_children: HashSet<uuid::Uuid> = parent_of.values().copied().collect();

    // Bound each ancestor walk by the issue count. A valid graph is at most
    // three levels deep, so this only matters for corrupt data with a cycle.
    let walk_limit = graph.issues.len();

    let mut out = WorkProgress::default();
    for leaf in graph
        .issues
        .iter()
        .filter(|issue| !has_children.contains(&issue.id))
    {
        if leaf.state == CANCELLED_STATE {
            continue;
        }
        let done = leaf.state == DONE_STATE;

        out.by_issue.entry(leaf.id).or_default().add(done);
        let mut current = leaf.id;
        for _ in 0..walk_limit {
            let Some(parent) = parent_of.get(&current).copied() else {
                break;
            };
            out.by_issue.entry(parent).or_default().add(done);
            current = parent;
        }

        if let Some(milestone) = leaf.milestone_id {
            out.by_milestone.entry(milestone).or_default().add(done);
        }
        out.by_project.entry(leaf.project_id).or_default().add(done);
    }
    out
}

impl Store {
    /// Progress for every project, milestone and issue the viewer may see.
    pub async fn work_progress(
        &self,
        workspace_id: uuid::Uuid,
        viewer_id: uuid::Uuid,
    ) -> Result<WorkProgress, WorkGraphError> {
        Ok(roll_up(&self.work_graph(workspace_id, viewer_id).await?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::work_graph::{GraphIssue, GraphProject};

    fn id(n: u128) -> uuid::Uuid {
        uuid::Uuid::from_u128(n)
    }

    fn issue(
        n: u128,
        project: u128,
        state: &str,
        parent: Option<u128>,
        milestone: Option<u128>,
    ) -> GraphIssue {
        GraphIssue {
            id: id(n),
            project_id: id(project),
            number: n as i32,
            title: format!("Issue {n}"),
            state: state.to_owned(),
            milestone_id: milestone.map(id),
            parent_issue_id: parent.map(id),
        }
    }

    fn graph(issues: Vec<GraphIssue>) -> WorkGraph {
        WorkGraph {
            projects: vec![GraphProject {
                id: id(100),
                name: "P".into(),
                key_prefix: "PP".into(),
                parent_id: None,
            }],
            milestones: vec![],
            issues,
            dependencies: vec![],
        }
    }

    #[test]
    fn a_lone_leaf_is_zero_or_one() {
        let open = roll_up(&graph(vec![issue(1, 100, "backlog", None, None)]));
        assert_eq!(open.by_project[&id(100)], Progress { done: 0, total: 1 });
        assert_eq!(open.by_project[&id(100)].fraction(), Some(0.0));

        let done = roll_up(&graph(vec![issue(1, 100, "done", None, None)]));
        assert_eq!(done.by_project[&id(100)].fraction(), Some(1.0));
    }

    #[test]
    fn cancelled_leaves_are_excluded_from_every_total() {
        let rolled = roll_up(&graph(vec![
            issue(1, 100, "done", None, None),
            issue(2, 100, "cancelled", None, None),
        ]));
        assert_eq!(rolled.by_project[&id(100)], Progress { done: 1, total: 1 });
        assert!(!rolled.by_issue.contains_key(&id(2)));

        let all_cancelled = roll_up(&graph(vec![issue(1, 100, "cancelled", None, None)]));
        assert_eq!(all_cancelled.by_project.get(&id(100)), None);
    }

    #[test]
    fn a_parent_aggregates_its_leaves() {
        // Parent 1 has two leaves: 2 done, 3 open.
        let rolled = roll_up(&graph(vec![
            issue(1, 100, "backlog", None, None),
            issue(2, 100, "done", Some(1), None),
            issue(3, 100, "backlog", Some(1), None),
        ]));
        assert_eq!(rolled.by_issue[&id(1)], Progress { done: 1, total: 2 });
        assert_eq!(rolled.by_issue[&id(1)].fraction(), Some(0.5));
    }

    #[test]
    fn a_grandparent_counts_every_leaf_below_it_once() {
        // 1 -> 2 -> 3(done) and 1 -> 4(open): root has two leaves, middle has one.
        let rolled = roll_up(&graph(vec![
            issue(1, 100, "backlog", None, None),
            issue(2, 100, "backlog", Some(1), None),
            issue(3, 100, "done", Some(2), None),
            issue(4, 100, "backlog", Some(1), None),
        ]));
        assert_eq!(rolled.by_issue[&id(1)], Progress { done: 1, total: 2 });
        assert_eq!(rolled.by_issue[&id(2)], Progress { done: 1, total: 1 });
        assert_eq!(rolled.by_project[&id(100)], Progress { done: 1, total: 2 });
    }

    #[test]
    fn a_milestone_aggregates_its_own_leaves_across_parents() {
        // Leaf 2 (under parent 1) and leaf 5 (top level) share milestone 50; leaf 4 is outside it.
        let rolled = roll_up(&graph(vec![
            issue(1, 100, "backlog", None, None),
            issue(2, 100, "done", Some(1), Some(50)),
            issue(5, 100, "backlog", None, Some(50)),
            issue(4, 100, "backlog", None, None),
        ]));
        assert_eq!(rolled.by_milestone[&id(50)], Progress { done: 1, total: 2 });
    }

    #[test]
    fn a_parent_with_only_cancelled_children_has_no_progress() {
        let rolled = roll_up(&graph(vec![
            issue(1, 100, "backlog", None, None),
            issue(2, 100, "cancelled", Some(1), None),
        ]));
        assert_eq!(rolled.by_issue.get(&id(1)), None);
    }

    #[test]
    fn a_corrupt_parent_cycle_terminates() {
        // 1 and 2 point at each other; leaf 3 hangs under 1. The walk must stop.
        let rolled = roll_up(&graph(vec![
            issue(1, 100, "backlog", Some(2), None),
            issue(2, 100, "backlog", Some(1), None),
            issue(3, 100, "done", Some(1), None),
        ]));
        assert_eq!(rolled.by_issue[&id(3)], Progress { done: 1, total: 1 });
        assert!(rolled.by_issue.contains_key(&id(1)));
    }
}
