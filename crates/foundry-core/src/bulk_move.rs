//! bulk-move-issues — the pure plan behind moving a handful of ticked issues
//! from one board onto another. No I/O, no clock, no store.
//!
//! The carriers and the two rules this module owns (architecture.md D9/D11):
//!
//!   * [`BulkMoveSelection`] — the ticked issue numbers, non-empty,
//!     de-duplicated and ascending BY CONSTRUCTION (L4). It is the only input
//!     [`plan_bulk_move`] accepts, so an empty or repeat-bearing POST cannot
//!     reach a write (claim C1).
//!   * [`map_lane`] — where a moved issue lands: the target lane whose LABEL is
//!     byte-equal to the label of the lane it left, lowest position winning a
//!     tie, else the target lane with the lowest position (L2, D13). It can
//!     only answer with a row it was given, so a placement naming a lane the
//!     target does not own is not representable (claim C2).
//!   * [`plan_bulk_move`] — one plan row per ticked issue: the number it takes
//!     from the freshly allocated block (L1), in source-number order (L3), or
//!     a refusal and NO plan when a ticked issue is not on the source board
//!     (L5).
//!
//! What this module deliberately does NOT decide: who may move (membership,
//! `foundry_services::issues`), whether the target is offered (the
//! member-scoped read), and whether the block it was handed is really free
//! (the `next_issue_number` allocation under the target's row lock,
//! `foundry_store::issue_move`). The claim strength here is mainstream Rust:
//! construction is centralised behind a private field and no `Deserialize` is
//! derived on the carrier, which is not a proof — SQL written outside
//! `foundry-store` bypasses all of it, which is why the writer refuses an empty
//! plan too and `fk_issues_lane` stays the last guard on the lane.

use crate::{IssueKey, ProjectKey};

/// The most issues one move carries (K2, a deliberate narrowing: the Request
/// states no bound). One owner for the number — the cap arm reads it and the
/// refusal sentence interpolates it.
pub const BULK_MOVE_MAX_ISSUES: usize = 100;

/// Why a move was refused. Every arm is decided on a pure description before
/// anything is issued or written (D12), so a refused move leaves both boards,
/// the counter, the history and the outbox untouched.
///
/// `NotOffered` is an ADDRESSING refusal and renders the one uniform
/// not-found page, naming nothing (D15); the others are validation refusals
/// the board re-renders in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveRefusal {
    /// The target is not a board this mover can move issues to: absent, not
    /// one of her boards, not live, or holding no lane to land in.
    NotOffered,
    /// No issue was ticked.
    EmptySelection,
    /// The target named is the board the issues are already on.
    SameBoard,
    /// More than [`BULK_MOVE_MAX_ISSUES`] issues were ticked.
    TooMany,
    /// A ticked issue is no longer on the source board.
    IssueGone,
    /// The target's number counter cannot hand out a block this size. It
    /// carries the board it refused (B5), by the DISPLAY NAME the Move to
    /// picker offered, because that is the word the mover chose it by; a
    /// refusal that only said "the board you chose" leaves her guessing which
    /// of her boards is full.
    NumbersExhausted { target_board: String },
}

impl std::fmt::Display for MoveRefusal {
    /// WHAT failed, WHY, and HOW to get a move that works — the sentence the
    /// board renders in its error element. `NotOffered` never reaches a member
    /// (the uniform not-found page is its answer), so its sentence is for a log
    /// and for a caller that renders refusals generically.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MoveRefusal::NotOffered => f.write_str(
                "Nothing was moved: that board is not one you can move issues to. \
                 Pick a board from the Move to list.",
            ),
            MoveRefusal::EmptySelection => f.write_str(
                "Nothing was moved: no issue was ticked. Turn on select mode, tick the \
                 issues to move, then press Move.",
            ),
            // The HOW names a different board, never the picker: a member whose
            // only board is the one she is on reads "No other boards" where the
            // list would be, so advice to pick from it cannot be followed
            // (EXAMINE E6, F426).
            MoveRefusal::SameBoard => f.write_str(
                "Nothing was moved: those issues are already on this board. Pick a \
                 different board as their destination, or leave them where they are.",
            ),
            MoveRefusal::TooMany => write!(
                f,
                "Nothing was moved: one move carries at most {BULK_MOVE_MAX_ISSUES} issues. \
                 Tick {BULK_MOVE_MAX_ISSUES} or fewer and move the rest in a second batch."
            ),
            MoveRefusal::IssueGone => f.write_str(
                "Nothing was moved: one of the ticked issues is no longer on this board. \
                 Reload the board and tick again.",
            ),
            MoveRefusal::NumbersExhausted { target_board } => write!(
                f,
                "Nothing was moved: the board {target_board} has no issue numbers left \
                 for a batch this size. Move fewer issues, or choose another board."
            ),
        }
    }
}

impl std::error::Error for MoveRefusal {}

/// The ticked issues of one move: at least one number, each number once, in
/// ascending order (L4).
///
/// The field is private and no `Deserialize` is derived, so the ONLY way to a
/// selection is [`BulkMoveSelection::try_new`] — a form body cannot become one
/// by deserialization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BulkMoveSelection {
    numbers: Vec<i32>,
}

impl BulkMoveSelection {
    /// Fold the submitted numbers into a selection, or refuse.
    ///
    /// Repeats fold to one FIRST and the cap is read against the folded set: a
    /// form that submits one issue twice has ticked one issue, not two. An
    /// empty list is [`MoveRefusal::EmptySelection`]; more than
    /// [`BULK_MOVE_MAX_ISSUES`] distinct numbers is [`MoveRefusal::TooMany`].
    pub fn try_new(numbers: &[i32]) -> Result<Self, MoveRefusal> {
        let mut folded: Vec<i32> = numbers.to_vec();
        folded.sort_unstable();
        folded.dedup();
        if folded.is_empty() {
            return Err(MoveRefusal::EmptySelection);
        }
        if folded.len() > BULK_MOVE_MAX_ISSUES {
            return Err(MoveRefusal::TooMany);
        }
        Ok(Self { numbers: folded })
    }

    /// The ticked numbers, ascending and distinct.
    pub fn numbers(&self) -> &[i32] {
        &self.numbers
    }

    /// How many issues this move carries. Never zero.
    pub fn len(&self) -> usize {
        self.numbers.len()
    }

    /// Always `false` — a selection is non-empty by construction. Present
    /// because clippy pairs it with [`BulkMoveSelection::len`].
    pub fn is_empty(&self) -> bool {
        self.numbers.is_empty()
    }
}

/// One issue as it sits on the board it is leaving, resolved by the store
/// inside the move's own transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceIssue {
    pub issue_id: uuid::Uuid,
    /// Its number on the source board.
    pub number: i32,
    /// The key it carries on the source board (e.g. `WEB-3`) — what a holder
    /// of a stale reference has in hand (K10).
    pub key: String,
    /// The slug of the lane it sits in: `issues.state`, the `fk_issues_lane`
    /// referent.
    pub lane_slug: String,
    /// The LABEL of that lane — the only thing the placement rule compares
    /// (D13: label equality, never slug equality).
    pub lane_label: String,
}

/// One lane of the TARGET board, as `Store::list_project_lanes` answers it.
/// Position is carried because the rule needs it, both for the first-lane
/// fallback and for the duplicate-label tiebreak; the row order is never
/// trusted for either.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneRow {
    pub slug: String,
    pub label: String,
    pub position: i32,
}

/// Which rule placed a moved issue, carrying the slug it placed it in. The
/// slug always comes from a row [`map_lane`] was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LanePlacement {
    /// The target lane whose label is byte-equal to the label of the lane the
    /// issue left.
    SameNamed(String),
    /// The target's lowest-position lane, because no label matched.
    FirstLane(String),
}

impl LanePlacement {
    /// The lane slug the issue's `state` becomes.
    pub fn slug(&self) -> &str {
        match self {
            LanePlacement::SameNamed(slug) | LanePlacement::FirstLane(slug) => slug,
        }
    }
}

/// One planned move: everything the writer needs for one issue, decided
/// before any write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedMove {
    pub issue_id: uuid::Uuid,
    /// The key it carried on the board it left.
    pub old_key: String,
    /// Its number on the board it left — the number half of the key it leaves
    /// behind (K15). Carried on the row rather than re-derived by the writer:
    /// taking it back out of `old_key` would parse a key the planner has
    /// already minted, and pairing the plan with the source rows by position
    /// would align two lists that nothing forces to stay aligned.
    pub old_number: i32,
    /// The lane it left — the `from_state` of the announcement, and the old
    /// side of the status row when the lane changes.
    pub old_lane_slug: String,
    /// Its number on the target board, taken from the allocated block.
    pub new_number: i32,
    /// Its key on the target board.
    pub new_key: String,
    pub placement: LanePlacement,
}

/// The whole batch's plan, in source-number order (L3). Built only by
/// [`plan_bulk_move`] and never empty, because a selection is never empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BulkMovePlan {
    rows: Vec<PlannedMove>,
}

impl BulkMovePlan {
    /// One row per ticked issue, lowest source number first.
    pub fn rows(&self) -> &[PlannedMove] {
        &self.rows
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Always `false` — a plan is built from a non-empty selection.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// Where a moved issue lands on the target board (L2, D13).
///
/// The target lane whose LABEL is byte-equal to `source_label`, taking the
/// lowest position when two target lanes carry that label — labels have no
/// unique constraint, so the tiebreak is what keeps the rule a function —
/// otherwise the target lane with the lowest position. Different case,
/// different spacing or a renamed lane therefore falls back to the first lane.
///
/// `None` only for a target with NO lane at all, which is unreachable for a
/// live board (creation seeds three and a delete refuses the last, K4); the
/// caller turns it into a refusal rather than inventing a lane.
pub fn map_lane(source_label: &str, target_lanes: &[LaneRow]) -> Option<LanePlacement> {
    let lowest_by_position = |rows: &mut dyn Iterator<Item = &LaneRow>| -> Option<String> {
        rows.min_by_key(|row| row.position)
            .map(|row| row.slug.clone())
    };
    let matched = lowest_by_position(
        &mut target_lanes
            .iter()
            .filter(|row| row.label.as_bytes() == source_label.as_bytes()),
    );
    if let Some(slug) = matched {
        return Some(LanePlacement::SameNamed(slug));
    }
    lowest_by_position(&mut target_lanes.iter()).map(LanePlacement::FirstLane)
}

/// Plan the whole batch, or refuse it whole (L1, L3, L5).
///
/// `base` is the first number of the block the target has already allocated
/// for this batch: the issues take `base .. base + N - 1` in ascending SOURCE
/// number order, so two issues of one batch never share a number and no moved
/// issue keeps the number it had (ADR-005). A ticked number that is not among
/// `source_rows` refuses the batch — no plan, so nothing partial can be
/// written (L5).
///
/// `target_board` is the target's display name, carried only so an exhausted
/// block can NAME the board it refused (B5); the plan itself never reads it.
pub fn plan_bulk_move(
    selection: &BulkMoveSelection,
    source_rows: &[SourceIssue],
    target_lanes: &[LaneRow],
    base: i32,
    target_prefix: &ProjectKey,
    target_board: &str,
) -> Result<BulkMovePlan, MoveRefusal> {
    let exhausted = || MoveRefusal::NumbersExhausted {
        target_board: target_board.to_string(),
    };
    let mut rows = Vec::with_capacity(selection.len());
    for (index, number) in selection.numbers().iter().enumerate() {
        // L5: every ticked issue must still be on the source board.
        let source = source_rows
            .iter()
            .find(|row| row.number == *number)
            .ok_or(MoveRefusal::IssueGone)?;
        // L1: the number comes from the allocated block, offset by the issue's
        // rank in the ascending selection. A block that would leave the
        // INTEGER range (K3) or reach a non-positive number refuses rather
        // than wrapping.
        let new_number = i32::try_from(index)
            .ok()
            .and_then(|offset| base.checked_add(offset))
            .ok_or_else(exhausted)?;
        let new_key = u32::try_from(new_number)
            .ok()
            .and_then(|number| IssueKey::try_new(target_prefix, number).ok())
            .ok_or_else(exhausted)?;
        // C2: the placement can only name a lane the target owns.
        let placement =
            map_lane(&source.lane_label, target_lanes).ok_or(MoveRefusal::NotOffered)?;
        rows.push(PlannedMove {
            issue_id: source.issue_id,
            old_key: source.key.clone(),
            old_number: source.number,
            old_lane_slug: source.lane_slug.clone(),
            new_number,
            new_key: new_key.to_string(),
            placement,
        });
    }
    Ok(BulkMovePlan { rows })
}

#[cfg(test)]
mod bulk_move_tests {
    //! The pure rules' own cases: the finite L4 constructor domain, and the
    //! generated properties binding L1, L2, L3 and L5.
    //!
    //! Every expected value is computed HERE from the generated input by the
    //! test's own arithmetic and its own byte comparison — never by calling the
    //! production rule a second time.

    use super::{
        map_lane, plan_bulk_move, BulkMovePlan, BulkMoveSelection, LanePlacement, LaneRow,
        MoveRefusal, SourceIssue, BULK_MOVE_MAX_ISSUES,
    };
    use crate::ProjectKey;
    use proptest::prelude::*;

    fn target_prefix() -> ProjectKey {
        ProjectKey::try_new("PLAT").expect("PLAT is a valid project key")
    }

    fn lane(slug: &str, label: &str, position: i32) -> LaneRow {
        LaneRow {
            slug: slug.to_string(),
            label: label.to_string(),
            position,
        }
    }

    fn source(number: i32, lane_slug: &str, lane_label: &str) -> SourceIssue {
        SourceIssue {
            issue_id: uuid::Uuid::now_v7(),
            number,
            key: format!("WEB-{number}"),
            lane_slug: lane_slug.to_string(),
            lane_label: lane_label.to_string(),
        }
    }

    // ============================================================= L4, finite
    //
    // The constructor's domain splits into five closed cases; the broad numeric
    // behaviour is covered by the ordering and block laws below.

    /// L4 case 1 (F100): an empty list refuses with `EmptySelection`.
    #[test]
    fn an_empty_selection_is_refused() {
        assert_eq!(
            BulkMoveSelection::try_new(&[]),
            Err(MoveRefusal::EmptySelection)
        );
    }

    /// L4 case 2 (F101): one number over the cap refuses with `TooMany`, and
    /// the cap itself is accepted — the bound is inclusive, which kills `>` →
    /// `>=` on the cap arm.
    #[test]
    fn a_selection_over_the_cap_is_refused_and_the_cap_itself_is_accepted() {
        let over_cap: Vec<i32> = (1..=(BULK_MOVE_MAX_ISSUES as i32 + 1)).collect();
        assert_eq!(over_cap.len(), 101);
        assert_eq!(
            BulkMoveSelection::try_new(&over_cap),
            Err(MoveRefusal::TooMany)
        );
        let at_cap: Vec<i32> = (1..=(BULK_MOVE_MAX_ISSUES as i32)).collect();
        assert_eq!(
            BulkMoveSelection::try_new(&at_cap)
                .expect("the cap itself is accepted")
                .len(),
            BULK_MOVE_MAX_ISSUES
        );
    }

    /// L4 case 3 (F102): the list `7` gives the selection `7`.
    #[test]
    fn one_number_gives_a_selection_of_one() {
        assert_eq!(
            BulkMoveSelection::try_new(&[7])
                .expect("one number is a selection")
                .numbers(),
            &[7]
        );
    }

    /// L4 case 4 (F103): the list `7 7` gives the selection `7` — a repeat
    /// folds to one, so no batch can hand two numbers to one issue.
    #[test]
    fn a_repeated_number_folds_to_one() {
        assert_eq!(
            BulkMoveSelection::try_new(&[7, 7])
                .expect("a repeat is not a refusal")
                .numbers(),
            &[7]
        );
    }

    /// L4 case 5 (F104): the list `9 7` gives the selection `7 9` — the
    /// selection is ascending whatever order the form submitted.
    #[test]
    fn a_descending_list_is_folded_ascending() {
        assert_eq!(
            BulkMoveSelection::try_new(&[9, 7])
                .expect("any order is a selection")
                .numbers(),
            &[7, 9]
        );
    }

    // ============================================================ L2, finite
    //
    // The design's four "must include" placement cases, pinned as readable
    // examples beside the property that generates them.

    /// An exact label match at a position OTHER than the lowest wins over the
    /// first lane (the falsifier: the first lane chosen while an exact label
    /// match exists).
    #[test]
    fn an_exact_label_match_away_from_the_first_lane_still_wins() {
        let lanes = vec![lane("triage", "Triage", 0), lane("todo", "Todo", 3)];
        assert_eq!(
            map_lane("Todo", &lanes),
            Some(LanePlacement::SameNamed("todo".to_string()))
        );
    }

    /// A label differing only in case or spacing is NOT the same name (K11),
    /// so it falls back to the lowest-position lane.
    #[test]
    fn a_near_miss_label_falls_back_to_the_first_lane() {
        let lanes = vec![lane("triage", "Triage", 0), lane("todo", "Todo", 3)];
        for near_miss in ["todo", "TODO", "To do", "Todo "] {
            assert_eq!(
                map_lane(near_miss, &lanes),
                Some(LanePlacement::FirstLane("triage".to_string())),
                "{near_miss:?} is not byte-equal to any target label"
            );
        }
    }

    /// Two target lanes sharing the matching label: the lowest position wins,
    /// which is what keeps label equality a function (the refuted alternative).
    #[test]
    fn the_lowest_position_breaks_a_duplicate_label_tie() {
        let lanes = vec![
            lane("review_2", "Review", 3),
            lane("triage", "Triage", 0),
            lane("review", "Review", 1),
        ];
        assert_eq!(
            map_lane("Review", &lanes),
            Some(LanePlacement::SameNamed("review".to_string()))
        );
    }

    /// A target with exactly one lane: everything lands there, by match or by
    /// fallback.
    #[test]
    fn a_single_lane_target_takes_everything() {
        let lanes = vec![lane("only", "Only", 7)];
        assert_eq!(
            map_lane("Only", &lanes),
            Some(LanePlacement::SameNamed("only".to_string()))
        );
        assert_eq!(
            map_lane("Anything else", &lanes),
            Some(LanePlacement::FirstLane("only".to_string()))
        );
    }

    /// A target with no lane at all answers nothing rather than inventing one.
    #[test]
    fn a_laneless_target_places_nothing() {
        assert_eq!(map_lane("Todo", &[]), None);
        let selection = BulkMoveSelection::try_new(&[1]).expect("one number");
        assert_eq!(
            plan_bulk_move(
                &selection,
                &[source(1, "todo", "Todo")],
                &[],
                5,
                &target_prefix(),
                "Platform"
            ),
            Err(MoveRefusal::NotOffered)
        );
    }

    // ============================================================ the generators

    /// The label pool: exact matches, case and spacing variants, and a label
    /// no target carries all occur, and two target lanes can share one label.
    const LABELS: [&str; 5] = ["Todo", "todo", "To do", "Review", "Done"];

    fn any_target_lanes() -> impl Strategy<Value = Vec<LaneRow>> {
        prop::collection::vec((0usize..LABELS.len(), 0i32..12), 1..=5).prop_map(|rows| {
            // Distinct slugs and distinct positions, as the schema guarantees
            // (UNIQUE (project_id, slug), UNIQUE (project_id, position));
            // labels are free to repeat, which is the point.
            let mut positions: Vec<i32> = Vec::new();
            rows.into_iter()
                .enumerate()
                .map(|(index, (label, position))| {
                    let mut position = position;
                    while positions.contains(&position) {
                        position += 1;
                    }
                    positions.push(position);
                    lane(&format!("lane_{index}"), LABELS[label], position)
                })
                .collect()
        })
    }

    /// 1 to 8 source issues with DISTINCT numbers from 1 to 64, in arbitrary
    /// input order, each sitting in a lane drawn from the same label pool.
    fn any_source_rows() -> impl Strategy<Value = Vec<SourceIssue>> {
        prop::collection::vec((1i32..=64, 0usize..LABELS.len()), 1..=8).prop_map(|rows| {
            let mut seen: Vec<i32> = Vec::new();
            rows.into_iter()
                .filter(|(number, _)| {
                    let fresh = !seen.contains(number);
                    if fresh {
                        seen.push(*number);
                    }
                    fresh
                })
                .map(|(number, label)| {
                    let label = LABELS[label];
                    source(number, &crate::lane_slug(label), label)
                })
                .collect()
        })
    }

    /// `(source rows, submitted numbers, base)`: the submitted list is drawn
    /// from the source numbers — in arbitrary order, with repeats — so the
    /// ordering and block laws see every shape a real form can post. The base
    /// runs from 1 to 1000, so a target whose counter has already passed the
    /// source numbers is covered.
    fn plan_input() -> impl Strategy<Value = (Vec<SourceIssue>, Vec<i32>, i32)> {
        any_source_rows().prop_flat_map(|rows| {
            let count = rows.len();
            (
                Just(rows),
                prop::collection::vec(0..count, 1..=8),
                1i32..=1000,
            )
                .prop_map(|(rows, picks, base)| {
                    let numbers = picks.into_iter().map(|at| rows[at].number).collect();
                    (rows, numbers, base)
                })
        })
    }

    fn plan_of(
        rows: &[SourceIssue],
        numbers: &[i32],
        lanes: &[LaneRow],
        base: i32,
    ) -> Result<BulkMovePlan, MoveRefusal> {
        let selection = BulkMoveSelection::try_new(numbers)?;
        plan_bulk_move(&selection, rows, lanes, base, &target_prefix(), "Platform")
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        /// L1 (F78-F80) — every planned number lies in the freshly allocated
        /// block `base ..= base + N - 1`, the block is used WHOLE, and no two
        /// issues of one batch share a number. The range is computed here from
        /// the base and the folded selection size, never by the production
        /// function. A plan that kept a source number, or handed `base` to two
        /// issues, fails here.
        #[test]
        fn every_planned_number_comes_from_the_allocated_block(
            (rows, numbers, base) in plan_input(),
            lanes in any_target_lanes(),
        ) {
            let plan = plan_of(&rows, &numbers, &lanes, base).expect("a contained selection plans");
            let mut distinct: Vec<i32> = numbers.clone();
            distinct.sort_unstable();
            distinct.dedup();
            let wanted: Vec<i32> = (base..base + distinct.len() as i32).collect();
            let planned: Vec<i32> = plan.rows().iter().map(|row| row.new_number).collect();
            prop_assert_eq!(&planned, &wanted);
            let mut seen = planned.clone();
            seen.sort_unstable();
            seen.dedup();
            prop_assert_eq!(seen.len(), planned.len(), "two issues share a number");
            // No moved issue keeps its source number unless the block happens
            // to contain it: the pairing, not the value, is what is pinned.
            for (row, planned) in plan.rows().iter().zip(&wanted) {
                prop_assert_eq!(row.new_key.clone(), format!("PLAT-{planned}"));
                prop_assert!(row.old_key.starts_with("WEB-"));
            }
        }

        /// L2 (F304-F306, F88) — the placement is the lowest-position target
        /// lane whose label is BYTE-equal to the label of the lane the issue
        /// left, else the lowest-position lane; the chosen slug is always a
        /// member of the target rows. The expected row is picked here from the
        /// generated rows by the test's own byte comparison and lowest-position
        /// rule. A case-insensitive match, a slug absent from the target rows,
        /// or the first lane chosen while an exact match exists, fails here.
        #[test]
        fn the_placement_is_the_byte_equal_label_else_the_first_lane(
            source_label in prop::sample::select(LABELS.to_vec()),
            lanes in any_target_lanes(),
        ) {
            let placement = map_lane(source_label, &lanes).expect("a non-empty target places");
            let exact: Option<&LaneRow> = lanes
                .iter()
                .filter(|row| row.label.as_bytes() == source_label.as_bytes())
                .min_by_key(|row| row.position);
            let first: &LaneRow = lanes
                .iter()
                .min_by_key(|row| row.position)
                .expect("a non-empty target has a lowest lane");
            match exact {
                Some(row) => prop_assert_eq!(
                    &placement,
                    &LanePlacement::SameNamed(row.slug.clone()),
                    "an exact label match must win, lowest position first"
                ),
                None => prop_assert_eq!(
                    &placement,
                    &LanePlacement::FirstLane(first.slug.clone()),
                    "with no byte-equal label the lowest-position lane takes it"
                ),
            }
            prop_assert!(
                lanes.iter().any(|row| row.slug == placement.slug()),
                "the placement names a lane the target does not own"
            );
        }

        /// L3 (F94-F95) — the plan preserves the source order: sorting the
        /// (old number, new number) pairs by either side gives the same
        /// sequence, whatever order the form submitted and however many
        /// repeats it carried. A plan whose numbers follow the SUBMITTED order
        /// fails here.
        #[test]
        fn a_lower_source_number_keeps_a_lower_target_number(
            (rows, numbers, base) in plan_input(),
            lanes in any_target_lanes(),
        ) {
            let plan = plan_of(&rows, &numbers, &lanes, base).expect("a contained selection plans");
            let by_old: Vec<(i32, i32)> = {
                let mut pairs: Vec<(i32, i32)> = plan
                    .rows()
                    .iter()
                    .map(|row| (old_number(&rows, row.issue_id), row.new_number))
                    .collect();
                pairs.sort_unstable();
                pairs
            };
            let by_new: Vec<(i32, i32)> = {
                let mut pairs: Vec<(i32, i32)> = by_old
                    .iter()
                    .map(|(old, new)| (*new, *old))
                    .collect();
                pairs.sort_unstable();
                pairs.into_iter().map(|(new, old)| (old, new)).collect()
            };
            prop_assert_eq!(by_old, by_new);
        }

        /// L5 (F108-F109) — all or nothing: the test computes the set
        /// difference between the selection and the source numbers and expects
        /// a refusal EXACTLY when it is non-empty. A plan that silently dropped
        /// the absent number and moved the rest fails here.
        #[test]
        fn a_selection_naming_an_absent_number_refuses_the_whole_batch(
            (rows, numbers, base) in plan_input(),
            absent in prop::option::of(65i32..=99),
            lanes in any_target_lanes(),
        ) {
            let mut submitted = numbers.clone();
            if let Some(absent) = absent {
                // The design's "only the last number is absent" case: the
                // generator's numbers are all 1..=64, so 65..=99 is outside the
                // source board by construction.
                submitted.push(absent);
            }
            let missing: Vec<i32> = {
                let mut folded = submitted.clone();
                folded.sort_unstable();
                folded.dedup();
                folded
                    .into_iter()
                    .filter(|number| !rows.iter().any(|row| row.number == *number))
                    .collect()
            };
            let planned = plan_of(&rows, &submitted, &lanes, base);
            if missing.is_empty() {
                prop_assert!(planned.is_ok(), "a contained selection must plan");
            } else {
                prop_assert_eq!(
                    planned,
                    Err(MoveRefusal::IssueGone),
                    "the batch names {:?}, which is not on the source board",
                    missing
                );
            }
        }
    }

    /// The source number of the issue a plan row moves — read from the
    /// generated rows, not from the row under test.
    fn old_number(rows: &[SourceIssue], issue_id: uuid::Uuid) -> i32 {
        rows.iter()
            .find(|row| row.issue_id == issue_id)
            .map(|row| row.number)
            .expect("a plan row names an issue the test generated")
    }
}
