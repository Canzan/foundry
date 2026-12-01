//! work-visualization — the sunburst geometry (design
//! `docs/feature/work-visualization/design/architecture-design.md` §1 and §5).
//!
//! Pure: turns one [`WorkGraph`] and its [`WorkProgress`] into annular sectors
//! for an SVG. Rings, from the centre out:
//! 1. project, 2. milestone group (or "No milestone"), 3–5. issue levels 1–3.
//!
//! A node's angle is proportional to its leaf count (cancelled leaves count, so
//! scope stays visible), and its tone is the progress bucket the stylesheet paints.
//! Nothing here reads a store or writes anything.

use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

use foundry_store::work_graph::{GraphIssue, WorkGraph};
use foundry_store::work_progress::{Progress, WorkProgress, CANCELLED_STATE, DONE_STATE};

/// Side of the square SVG viewbox, and the centre point.
pub const SIZE: u32 = 640;
pub(crate) const CENTRE: f64 = (SIZE as f64) / 2.0;
/// Radius of the centre disc, and the width of each ring.
pub(crate) const CENTRE_RADIUS: f64 = 64.0;
pub(crate) const RING_WIDTH: f64 = 48.0;
/// Deepest issue level drawn; matches the store's parent-depth cap.
const MAX_ISSUE_LEVEL: usize = 3;

/// The progress bucket an arc is painted with. `class()` names the matching
/// `.work-map__arc--*` rule in the page stylesheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Nothing counts under this node (no leaves, or every leaf cancelled).
    None,
    /// A cancelled leaf: scope that was dropped, shown but not counted.
    Cancelled,
    /// Counted work, none done yet.
    Todo,
    /// Counted work, some done.
    Partial,
    /// Every counted leaf done.
    Done,
}

impl Tone {
    pub fn class(self) -> &'static str {
        match self {
            Self::None => "unmeasured",
            Self::Cancelled => "dropped",
            Self::Todo => "not-started",
            Self::Partial => "in-progress",
            Self::Done => "complete",
        }
    }

    pub(crate) fn of(progress: Option<Progress>) -> Self {
        match progress {
            None => Self::None,
            Some(p) if p.total == 0 => Self::None,
            Some(p) if p.done == p.total => Self::Done,
            Some(p) if p.done == 0 => Self::Todo,
            Some(_) => Self::Partial,
        }
    }
}

/// One drawn sector: its ring, its SVG path, its progress bucket, and the text
/// the hover title and the screen-reader text carry.
#[derive(Debug, Clone)]
pub struct SunburstArc {
    pub ring: usize,
    pub d: String,
    pub tone: Tone,
    pub label: String,
}

/// One project row beside the chart: a plain-text alternative to the arcs.
#[derive(Debug, Clone)]
pub struct ProjectRow {
    pub name: String,
    pub summary: String,
}

/// Everything the work-map page draws.
#[derive(Debug, Clone)]
pub struct SunburstView {
    pub size: u32,
    pub centre: u32,
    pub arcs: Vec<SunburstArc>,
    pub centre_text: String,
    pub projects: Vec<ProjectRow>,
}

impl SunburstView {
    pub fn is_empty(&self) -> bool {
        self.arcs.is_empty()
    }
}

/// A node of the tree before layout. `weight` is its leaf count.
struct Node {
    ring: usize,
    label: String,
    tone: Tone,
    weight: u32,
    children: Vec<Node>,
}

/// Build the page view from one graph read and its roll-up.
pub fn build(graph: &WorkGraph, progress: &WorkProgress) -> SunburstView {
    let nodes = project_nodes(graph, progress);

    let mut arcs = Vec::new();
    layout(&nodes, -PI / 2.0, -PI / 2.0 + TAU, &mut arcs);

    let (done, total) = graph.projects.iter().fold((0u32, 0u32), |(d, t), project| {
        let p = progress
            .by_project
            .get(&project.id)
            .copied()
            .unwrap_or_default();
        (d + p.done, t + p.total)
    });
    let centre_text = if total == 0 {
        "No work yet".to_owned()
    } else {
        format!("{}% done", percent(done, total))
    };

    let projects = graph
        .projects
        .iter()
        .filter(|project| graph.issues.iter().any(|i| i.project_id == project.id))
        .map(|project| {
            let p = progress
                .by_project
                .get(&project.id)
                .copied()
                .unwrap_or_default();
            ProjectRow {
                name: project.name.clone(),
                summary: summary_text(p),
            }
        })
        .collect();

    SunburstView {
        size: SIZE,
        centre: CENTRE as u32,
        arcs,
        centre_text,
        projects,
    }
}

/// One project node per project with work, each holding its milestone groups.
fn project_nodes(graph: &WorkGraph, progress: &WorkProgress) -> Vec<Node> {
    let children_of = children_index(graph);
    let issues_by_id: HashMap<uuid::Uuid, &GraphIssue> =
        graph.issues.iter().map(|i| (i.id, i)).collect();

    let mut projects = Vec::new();
    for project in &graph.projects {
        let top: Vec<&GraphIssue> = graph
            .issues
            .iter()
            .filter(|i| i.project_id == project.id && i.parent_issue_id.is_none())
            .collect();
        if top.is_empty() {
            continue;
        }

        let mut groups = Vec::new();
        let milestones = graph
            .milestones
            .iter()
            .filter(|m| m.project_id == project.id);
        for milestone in milestones {
            let members: Vec<&GraphIssue> = top
                .iter()
                .copied()
                .filter(|i| i.milestone_id == Some(milestone.id))
                .collect();
            if let Some(group) = group_node(
                &milestone.name,
                &members,
                &issues_by_id,
                &children_of,
                progress,
            ) {
                groups.push(group);
            }
        }
        let unassigned: Vec<&GraphIssue> = top
            .iter()
            .copied()
            .filter(|i| i.milestone_id.is_none())
            .collect();
        if let Some(group) = group_node(
            "No milestone",
            &unassigned,
            &issues_by_id,
            &children_of,
            progress,
        ) {
            groups.push(group);
        }

        let weight: u32 = groups.iter().map(|g| g.weight).sum();
        if weight == 0 {
            continue;
        }
        let p = progress
            .by_project
            .get(&project.id)
            .copied()
            .unwrap_or_default();
        projects.push(Node {
            ring: 1,
            label: format!("{}: {}", project.name, summary_text(p)),
            tone: Tone::of(progress.by_project.get(&project.id).copied()),
            weight,
            children: groups,
        });
    }
    projects
}

/// A milestone group (ring 2) over its top-level issues. Its progress is the sum
/// of its issues' progress, because their subtrees are disjoint.
fn group_node(
    name: &str,
    members: &[&GraphIssue],
    issues_by_id: &HashMap<uuid::Uuid, &GraphIssue>,
    children_of: &HashMap<uuid::Uuid, Vec<uuid::Uuid>>,
    progress: &WorkProgress,
) -> Option<Node> {
    if members.is_empty() {
        return None;
    }
    let children: Vec<Node> = members
        .iter()
        .map(|issue| issue_node(issue, 1, issues_by_id, children_of, progress))
        .filter(|node| node.weight > 0)
        .collect();
    let weight: u32 = children.iter().map(|c| c.weight).sum();
    if weight == 0 {
        return None;
    }
    let summed = members.iter().fold(Progress::default(), |acc, issue| {
        let p = progress
            .by_issue
            .get(&issue.id)
            .copied()
            .unwrap_or_default();
        Progress {
            done: acc.done + p.done,
            total: acc.total + p.total,
        }
    });
    Some(Node {
        ring: 2,
        label: format!("{name}: {}", summary_text(summed)),
        tone: Tone::of(Some(summed)),
        weight,
        children,
    })
}

/// An issue at `level` (1 = top level). Ring = level + 2. A leaf weighs 1,
/// whatever its state, so a cancelled leaf keeps its place in the map.
fn issue_node(
    issue: &GraphIssue,
    level: usize,
    issues_by_id: &HashMap<uuid::Uuid, &GraphIssue>,
    children_of: &HashMap<uuid::Uuid, Vec<uuid::Uuid>>,
    progress: &WorkProgress,
) -> Node {
    let children: Vec<Node> = if level < MAX_ISSUE_LEVEL {
        children_of
            .get(&issue.id)
            .into_iter()
            .flatten()
            .filter_map(|child_id| issues_by_id.get(child_id).copied())
            .map(|child| issue_node(child, level + 1, issues_by_id, children_of, progress))
            .filter(|node| node.weight > 0)
            .collect()
    } else {
        Vec::new()
    };

    let is_leaf = children.is_empty();
    let weight = if is_leaf {
        1
    } else {
        children.iter().map(|c| c.weight).sum()
    };
    let tone = if is_leaf && issue.state == CANCELLED_STATE {
        Tone::Cancelled
    } else {
        Tone::of(progress.by_issue.get(&issue.id).copied())
    };
    Node {
        ring: level + 2,
        label: format!(
            "#{} {} ({})",
            issue.number,
            issue.title,
            status_text(&issue.state)
        ),
        tone,
        weight,
        children,
    }
}

/// Parent id → child ids, in the graph's own order (project, then number).
fn children_index(graph: &WorkGraph) -> HashMap<uuid::Uuid, Vec<uuid::Uuid>> {
    let mut index: HashMap<uuid::Uuid, Vec<uuid::Uuid>> = HashMap::new();
    for issue in &graph.issues {
        if let Some(parent) = issue.parent_issue_id {
            index.entry(parent).or_default().push(issue.id);
        }
    }
    index
}

/// Lay out siblings across `[start, end)` in proportion to their weights, then
/// their children across each sibling's own span.
fn layout(nodes: &[Node], start: f64, end: f64, out: &mut Vec<SunburstArc>) {
    let total: u32 = nodes.iter().map(|n| n.weight).sum();
    if total == 0 {
        return;
    }
    let span = end - start;
    let mut cursor = start;
    for node in nodes {
        let width = span * f64::from(node.weight) / f64::from(total);
        let (a0, a1) = (cursor, cursor + width);
        out.push(SunburstArc {
            ring: node.ring,
            d: sector_path(ring_inner(node.ring), ring_outer(node.ring), a0, a1),
            tone: node.tone,
            label: node.label.clone(),
        });
        layout(&node.children, a0, a1, out);
        cursor = a1;
    }
}

fn ring_inner(ring: usize) -> f64 {
    CENTRE_RADIUS + RING_WIDTH * (ring as f64 - 1.0)
}

fn ring_outer(ring: usize) -> f64 {
    CENTRE_RADIUS + RING_WIDTH * ring as f64
}

/// SVG path for an annular sector from angle `a0` to `a1` (clockwise, radians).
/// A full circle is drawn as two half-sectors, because one arc cannot span 360°.
pub(crate) fn sector_path(r_in: f64, r_out: f64, a0: f64, a1: f64) -> String {
    if a1 - a0 >= TAU - 1e-9 {
        let mid = a0 + PI;
        return format!(
            "{} {}",
            sector_fragment(r_in, r_out, a0, mid),
            sector_fragment(r_in, r_out, mid, a0 + TAU)
        );
    }
    sector_fragment(r_in, r_out, a0, a1)
}

fn sector_fragment(r_in: f64, r_out: f64, a0: f64, a1: f64) -> String {
    let large = u8::from(a1 - a0 > PI);
    format!(
        "M{} A{r_out:.2} {r_out:.2} 0 {large} 1 {} L{} A{r_in:.2} {r_in:.2} 0 {large} 0 {} Z",
        point(r_out, a0),
        point(r_out, a1),
        point(r_in, a1),
        point(r_in, a0),
    )
}

fn point(radius: f64, angle: f64) -> String {
    format!(
        "{:.2},{:.2}",
        CENTRE + radius * angle.cos(),
        CENTRE + radius * angle.sin()
    )
}

pub(crate) fn percent(done: u32, total: u32) -> u32 {
    ((f64::from(done) / f64::from(total)) * 100.0).round() as u32
}

/// Plain-text progress: "2 of 3 done", or "nothing to count yet" when no leaf counts.
fn summary_text(p: Progress) -> String {
    if p.total == 0 {
        "nothing to count yet".to_owned()
    } else {
        format!("{} of {} done", p.done, p.total)
    }
}

fn status_text(state: &str) -> &'static str {
    match state {
        DONE_STATE => DONE_STATE,
        CANCELLED_STATE => CANCELLED_STATE,
        _ => "open",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use foundry_store::work_graph::{GraphProject, MilestoneRow};

    fn id(n: u128) -> uuid::Uuid {
        uuid::Uuid::from_u128(n)
    }

    fn issue(n: u128, state: &str, parent: Option<u128>) -> GraphIssue {
        GraphIssue {
            id: id(n),
            project_id: id(100),
            number: n as i32,
            title: format!("Issue {n}"),
            state: state.to_owned(),
            milestone_id: None,
            parent_issue_id: parent.map(id),
        }
    }

    fn graph(issues: Vec<GraphIssue>) -> WorkGraph {
        WorkGraph {
            projects: vec![GraphProject {
                id: id(100),
                name: "Portal".into(),
                key_prefix: "PO".into(),
                parent_id: None,
            }],
            milestones: Vec::<MilestoneRow>::new(),
            issues,
            dependencies: vec![],
        }
    }

    fn view(g: &WorkGraph) -> SunburstView {
        build(g, &foundry_store::work_progress::roll_up(g))
    }

    #[test]
    fn two_leaves_split_the_project_and_carry_their_progress() {
        let v = view(&graph(vec![
            issue(1, DONE_STATE, None),
            issue(2, "open", None),
        ]));
        let rings: Vec<usize> = v.arcs.iter().map(|a| a.ring).collect();
        assert_eq!(
            rings.iter().filter(|&&r| r == 1).count(),
            1,
            "one project arc"
        );
        assert_eq!(
            rings.iter().filter(|&&r| r == 2).count(),
            1,
            "one group arc"
        );
        let leaves: Vec<&SunburstArc> = v.arcs.iter().filter(|a| a.ring == 3).collect();
        assert_eq!(leaves.len(), 2);
        assert!(leaves.iter().any(|a| a.tone == Tone::Done));
        assert!(leaves.iter().any(|a| a.tone == Tone::Todo));
        assert_eq!(v.centre_text, "50% done");
    }

    #[test]
    fn a_cancelled_leaf_is_drawn_but_not_counted() {
        let v = view(&graph(vec![
            issue(1, DONE_STATE, None),
            issue(2, CANCELLED_STATE, None),
        ]));
        let cancelled = v
            .arcs
            .iter()
            .find(|a| a.ring == 3 && a.tone == Tone::Cancelled);
        assert!(cancelled.is_some(), "cancelled leaf is drawn");
        assert_eq!(v.centre_text, "100% done", "cancelled leaf is not counted");
    }

    #[test]
    fn a_parent_spans_its_children_one_ring_further_out() {
        let v = view(&graph(vec![
            issue(1, "open", None),
            issue(2, DONE_STATE, Some(1)),
            issue(3, "open", Some(1)),
        ]));
        let parent = v.arcs.iter().find(|a| a.ring == 3).expect("parent arc");
        let children: Vec<&SunburstArc> = v.arcs.iter().filter(|a| a.ring == 4).collect();
        assert_eq!(children.len(), 2);
        assert_eq!(parent.tone, Tone::Partial);
        assert!(children.iter().any(|a| a.tone == Tone::Done));
    }

    #[test]
    fn an_empty_workspace_draws_nothing() {
        let v = view(&graph(vec![]));
        assert!(v.is_empty());
        assert!(v.projects.is_empty());
        assert_eq!(v.centre_text, "No work yet");
    }

    #[test]
    fn a_single_project_fills_the_full_circle_as_two_halves() {
        let v = view(&graph(vec![issue(1, DONE_STATE, None)]));
        let project = v.arcs.iter().find(|a| a.ring == 1).expect("project arc");
        assert_eq!(
            project.d.matches(" A").count(),
            4,
            "two halves, each with two arcs"
        );
    }

    #[test]
    fn tone_follows_the_counts() {
        let p = |done, total| Some(Progress { done, total });
        assert_eq!(Tone::of(None), Tone::None);
        assert_eq!(Tone::of(p(0, 0)), Tone::None);
        assert_eq!(Tone::of(p(0, 2)), Tone::Todo);
        assert_eq!(Tone::of(p(1, 2)), Tone::Partial);
        assert_eq!(Tone::of(p(2, 2)), Tone::Done);
    }
}
