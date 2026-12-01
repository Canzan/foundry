//! work-visualization — the project map: a sunburst of the project tree.
//!
//! Pure: turns one [`WorkGraph`] and its [`WorkProgress`] into annular sectors.
//! Each project is one sector. A project sits one ring further out than its
//! parent, so the root project fills the centre and its children form the next
//! ring. A project with no visible parent is a root. Several roots sit under a
//! synthetic "All projects" centre, so the centre is always one disc.
//!
//! A sector's angle is proportional to its subtree's leaf count, so a parent
//! spans its children. Its tone and label carry the subtree's progress.
//! Nothing here reads a store or writes anything.

use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

use foundry_store::work_graph::{GraphProject, WorkGraph};
use foundry_store::work_progress::{Progress, WorkProgress};
use uuid::Uuid;

use crate::work_sunburst::{
    percent, sector_path, SunburstArc, Tone, CENTRE_RADIUS, RING_WIDTH, SIZE,
};

/// Outer radius the deepest ring may reach, inside the square viewbox.
const MAX_OUTER: f64 = (SIZE as f64) / 2.0 - 8.0;

/// One project row beside the chart: the plain-text alternative to the arcs.
/// `depth` 0 is a root; each level below it is indented.
#[derive(Debug, Clone)]
pub struct ProjectMapRow {
    pub name: String,
    pub summary: String,
    pub depth: usize,
}

impl ProjectMapRow {
    /// The name, indented by depth with non-breaking spaces and an arrow, so the
    /// hierarchy reads without a style rule (the page's CSP forbids inline styles).
    pub fn display_name(&self) -> String {
        if self.depth == 0 {
            return self.name.clone();
        }
        format!(
            "{}\u{21b3} {}",
            "\u{00a0}\u{00a0}\u{00a0}\u{00a0}".repeat(self.depth - 1),
            self.name
        )
    }
}

/// Everything the project map page draws.
#[derive(Debug, Clone)]
pub struct ProjectMapView {
    pub size: u32,
    pub centre: u32,
    pub arcs: Vec<SunburstArc>,
    pub centre_text: String,
    pub rows: Vec<ProjectMapRow>,
}

impl ProjectMapView {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// A project node before layout. `depth` is its ring: 0 is the centre disc.
struct Node {
    name: String,
    depth: usize,
    tone: Tone,
    progress: Progress,
    /// Sibling share of the parent's span. Never 0, so an empty project still shows.
    weight: u32,
    children: Vec<Node>,
}

/// Build the project map from one graph read and its roll-up.
pub fn build(graph: &WorkGraph, progress: &WorkProgress) -> ProjectMapView {
    let by_id: HashMap<Uuid, &GraphProject> = graph.projects.iter().map(|p| (p.id, p)).collect();

    // A parent the viewer cannot see does not exist for this map: its children are roots.
    let mut children_of: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    let mut root_ids = Vec::new();
    for project in &graph.projects {
        match project.parent_id {
            Some(parent) if parent != project.id && by_id.contains_key(&parent) => {
                children_of.entry(parent).or_default().push(project.id);
            }
            _ => root_ids.push(project.id),
        }
    }

    // One root is the centre; several roots sit one ring out under a synthetic centre.
    let base_depth = usize::from(root_ids.len() != 1);
    let mut seen = HashSet::new();
    let roots: Vec<Node> = root_ids
        .iter()
        .filter_map(|id| node(*id, base_depth, &by_id, &children_of, progress, &mut seen))
        .collect();

    if roots.is_empty() {
        return ProjectMapView {
            size: SIZE,
            centre: SIZE / 2,
            arcs: Vec::new(),
            centre_text: "No work yet".to_owned(),
            rows: Vec::new(),
        };
    }

    let total = roots
        .iter()
        .fold(Progress::default(), |acc, r| add(acc, r.progress));
    let centre_text = if total.total == 0 {
        "No work yet".to_owned()
    } else if root_ids.len() == 1 {
        format!(
            "{}: {}% done",
            roots[0].name,
            percent(total.done, total.total)
        )
    } else {
        format!("All projects: {}% done", percent(total.done, total.total))
    };

    let max_depth = max_depth(&roots);
    let width = ring_width(max_depth);

    let mut arcs = Vec::new();
    let mut rows = Vec::new();
    if root_ids.len() == 1 {
        let centre = roots.into_iter().next().expect("one root");
        push_arc(&centre, width, &mut arcs);
        let (start, end) = (
            -std::f64::consts::FRAC_PI_2,
            -std::f64::consts::FRAC_PI_2 + TAU,
        );
        layout(&centre.children, start, end, width, &mut arcs, &mut rows);
        // Rows follow the tree in order, root first. `layout` already emitted the children.
        rows.insert(0, row(&centre));
    } else {
        // Synthetic centre: every root is a child of it.
        let centre = Node {
            name: "All projects".to_owned(),
            depth: 0,
            tone: Tone::of(Some(total)),
            progress: total,
            weight: total.total.max(1),
            children: roots,
        };
        push_arc(&centre, width, &mut arcs);
        let (start, end) = (
            -std::f64::consts::FRAC_PI_2,
            -std::f64::consts::FRAC_PI_2 + TAU,
        );
        layout(&centre.children, start, end, width, &mut arcs, &mut rows);
    }

    ProjectMapView {
        size: SIZE,
        centre: SIZE / 2,
        arcs,
        centre_text,
        rows,
    }
}

/// One project and its visible descendants. A project already placed is
/// skipped, so a cycle in stored data cannot recurse forever.
fn node(
    id: Uuid,
    depth: usize,
    by_id: &HashMap<Uuid, &GraphProject>,
    children_of: &HashMap<Uuid, Vec<Uuid>>,
    progress: &WorkProgress,
    seen: &mut HashSet<Uuid>,
) -> Option<Node> {
    if !seen.insert(id) {
        return None;
    }
    let project = by_id.get(&id)?;
    let children: Vec<Node> = children_of
        .get(&id)
        .into_iter()
        .flatten()
        .filter_map(|child| node(*child, depth + 1, by_id, children_of, progress, seen))
        .collect();
    let own = progress.by_project.get(&id).copied().unwrap_or_default();
    let subtree = children.iter().fold(own, |acc, c| add(acc, c.progress));
    Some(Node {
        name: project.name.clone(),
        depth,
        tone: Tone::of(Some(subtree)),
        progress: subtree,
        weight: subtree.total.max(1),
        children,
    })
}

/// Lay out siblings across `[start, end)` in proportion to their weights, then
/// their children across each sibling's own span. Rows are emitted in tree order.
fn layout(
    nodes: &[Node],
    start: f64,
    end: f64,
    width: f64,
    arcs: &mut Vec<SunburstArc>,
    rows: &mut Vec<ProjectMapRow>,
) {
    let total: u32 = nodes.iter().map(|n| n.weight).sum();
    if total == 0 {
        return;
    }
    let span = end - start;
    let mut cursor = start;
    for node in nodes {
        let share = span * f64::from(node.weight) / f64::from(total);
        let (a0, a1) = (cursor, cursor + share);
        push_arc_span(node, a0, a1, width, arcs);
        rows.push(row(node));
        layout(&node.children, a0, a1, width, arcs, rows);
        cursor = a1;
    }
}

fn push_arc(node: &Node, width: f64, arcs: &mut Vec<SunburstArc>) {
    push_arc_span(
        node,
        -std::f64::consts::FRAC_PI_2,
        -std::f64::consts::FRAC_PI_2 + TAU,
        width,
        arcs,
    );
}

fn push_arc_span(node: &Node, a0: f64, a1: f64, width: f64, arcs: &mut Vec<SunburstArc>) {
    let (r_in, r_out) = if node.depth == 0 {
        (0.0, CENTRE_RADIUS)
    } else {
        (
            CENTRE_RADIUS + width * (node.depth as f64 - 1.0),
            CENTRE_RADIUS + width * node.depth as f64,
        )
    };
    arcs.push(SunburstArc {
        ring: node.depth,
        d: sector_path(r_in, r_out, a0, a1),
        tone: node.tone,
        label: format!("{}: {}", node.name, summary_text(node.progress)),
    });
}

fn row(node: &Node) -> ProjectMapRow {
    ProjectMapRow {
        name: node.name.clone(),
        summary: summary_text(node.progress),
        depth: node.depth,
    }
}

fn max_depth(nodes: &[Node]) -> usize {
    nodes
        .iter()
        .map(|n| n.depth.max(max_depth(&n.children)))
        .max()
        .unwrap_or(0)
}

/// Ring width: the default, or less when a deep tree would run past the viewbox.
fn ring_width(max_depth: usize) -> f64 {
    if max_depth == 0 {
        return RING_WIDTH;
    }
    RING_WIDTH.min((MAX_OUTER - CENTRE_RADIUS) / max_depth as f64)
}

fn add(acc: Progress, p: Progress) -> Progress {
    Progress {
        done: acc.done + p.done,
        total: acc.total + p.total,
    }
}

/// Plain-text progress: "2 of 3 done (67%)", or "nothing to count yet".
fn summary_text(p: Progress) -> String {
    if p.total == 0 {
        "nothing to count yet".to_owned()
    } else {
        format!(
            "{} of {} done ({}%)",
            p.done,
            p.total,
            percent(p.done, p.total)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use foundry_store::work_graph::GraphIssue;
    use foundry_store::work_progress::{roll_up, DONE_STATE};

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn project(n: u128, parent: Option<u128>) -> GraphProject {
        GraphProject {
            id: id(n),
            name: format!("P{n}"),
            key_prefix: "PP".into(),
            parent_id: parent.map(id),
        }
    }

    /// One issue per project in `issues`, done or open, so each project has a leaf count.
    fn graph(projects: Vec<GraphProject>, issues: &[(u128, bool)]) -> WorkGraph {
        WorkGraph {
            projects,
            milestones: vec![],
            issues: issues
                .iter()
                .enumerate()
                .map(|(i, (project, done))| GraphIssue {
                    id: id(1000 + i as u128),
                    project_id: id(*project),
                    number: i as i32 + 1,
                    title: format!("I{i}"),
                    state: if *done {
                        DONE_STATE.into()
                    } else {
                        "open".into()
                    },
                    milestone_id: None,
                    parent_issue_id: None,
                })
                .collect(),
            dependencies: vec![],
        }
    }

    fn view(g: &WorkGraph) -> ProjectMapView {
        build(g, &roll_up(g))
    }

    #[test]
    fn a_single_root_is_the_centre_and_its_child_is_the_next_ring() {
        let v = view(&graph(
            vec![project(1, None), project(2, Some(1))],
            &[(1, true), (2, false)],
        ));
        let rings: Vec<usize> = v.arcs.iter().map(|a| a.ring).collect();
        assert!(rings.contains(&0), "root is the centre disc");
        assert!(rings.contains(&1), "child is in the next ring");
        let centre = v.arcs.iter().find(|a| a.ring == 0).expect("centre");
        assert!(centre.label.starts_with("P1:"));
        assert_eq!(v.centre_text, "P1: 50% done");
    }

    #[test]
    fn several_roots_sit_under_an_all_projects_centre() {
        let v = view(&graph(
            vec![project(1, None), project(2, None)],
            &[(1, true), (2, false)],
        ));
        let centre = v.arcs.iter().find(|a| a.ring == 0).expect("centre");
        assert!(centre.label.starts_with("All projects:"));
        assert_eq!(
            v.arcs.iter().filter(|a| a.ring == 1).count(),
            2,
            "two roots in ring 1"
        );
        assert_eq!(v.centre_text, "All projects: 50% done");
    }

    #[test]
    fn a_child_whose_parent_is_hidden_becomes_a_root() {
        // Parent id 9 is not in the graph (hidden from the viewer), so project 2 is a root.
        let v = view(&graph(vec![project(2, Some(9))], &[(2, true)]));
        assert!(v
            .arcs
            .iter()
            .any(|a| a.ring == 0 && a.label.starts_with("P2:")));
    }

    #[test]
    fn a_parent_reports_its_subtree_progress() {
        let v = view(&graph(
            vec![project(1, None), project(2, Some(1))],
            &[(2, true), (2, true), (1, false)],
        ));
        let root = v.rows.iter().find(|r| r.name == "P1").expect("root row");
        assert_eq!(root.summary, "2 of 3 done (67%)");
        assert_eq!(root.depth, 0);
        let child = v.rows.iter().find(|r| r.name == "P2").expect("child row");
        assert_eq!(child.depth, 1);
    }

    #[test]
    fn a_cycle_in_stored_data_does_not_recurse() {
        let v = view(&graph(
            vec![project(1, Some(2)), project(2, Some(1))],
            &[(1, true), (2, true)],
        ));
        assert!(v.arcs.len() <= 3, "cycle is cut, not walked forever");
    }

    #[test]
    fn an_empty_graph_draws_nothing() {
        let v = view(&graph(vec![], &[]));
        assert!(v.is_empty());
        assert_eq!(v.centre_text, "No work yet");
    }
}
