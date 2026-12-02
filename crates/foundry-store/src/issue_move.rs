//! bulk-move-issues — the ONE cross-project issue mover.
//!
//! No shipped store function locks two projects, allocates a block of issue
//! numbers or changes an issue's home, so this is a new writer (the
//! `issue_delete` module is the precedent for a one-primitive module). The
//! in-board mover `lanes::Store::move_cards_to_destination` cannot do it: it
//! changes `state` and `position` only and never touches `project_id` or
//! `number`, so handing it a target lane slug leaves `project_id` at the source
//! and `fk_issues_lane (project_id, state)` aborts the statement.
//!
//! ONE transaction, in this exact order (architecture.md D3/D5/D6/D8/D14):
//!
//! 1. `lock_live_project` on BOTH projects, ordered by project uuid ASCENDING,
//!    before the first write (D5). The order is what makes a wait cycle between
//!    two concurrent moves of the same pair unreachable
//!    (`noLockCycleIsEverReached`), and the live-project guard is what keeps a
//!    write from landing under a project a queued delete is about to remove.
//! 2. Resolve the ticked rows of the SOURCE board `FOR UPDATE`, with the LABEL
//!    of the lane each one sits in (the placement rule compares labels, D13).
//! 3. Read the TARGET lane rows through the shared `read_project_lanes`, inside
//!    this transaction, so the mapping binds to the lane set the UPDATE will be
//!    checked against.
//! 4. Allocate a block of N numbers under the target's row lock, with a CHECKED
//!    add (K3) so a counter near the INTEGER ceiling refuses instead of
//!    wrapping. The allocation rides THIS transaction: a refusal decided after
//!    it rolls the counter back, so a refused move consumes no number.
//! 5. Plan the batch purely (`foundry_core::bulk_move::plan_bulk_move`). Any
//!    refusal returns here, before the first issue UPDATE — nothing written.
//! 6. Per issue, ONE UPDATE setting `project_id`, `number`, `state` and
//!    `position` together (D6): the composite FK is checked at statement end,
//!    so no intermediate row names a lane the new project lacks. Then one
//!    `project` change row (and one `status` row only when the lane changed,
//!    D14) through the shared `record_issue_change` writer, and one
//!    `IssueUpdated` outbox row through the shared announcement the in-board
//!    mover also emits (D8).
//! 7. Commit. Every row of the batch, or none (`aMoveIsAllOrNothing`).
//!
//! Bounded retry: exactly one, on the `fk_issues_lane` strand-guard — a lane of
//! the target deleted between step 3 and step 6 (Y1) — mirroring
//! `insert_issue_with_outbox`'s envelope. The fresh attempt re-reads the target
//! lane rows; a second failure is an honest store error with both boards
//! unchanged.

use crate::lanes::{
    announce_issue_updated, destination_landing_position, issue_change_error, read_project_lanes,
    IssueUpdatedAnnouncement, MovedFrom,
};
use crate::{Store, StoreError};
use foundry_core::bulk_move::{
    plan_bulk_move, BulkMoveSelection, LaneRow as TargetLane, MoveRefusal, SourceIssue,
};
use foundry_core::ProjectKey;

/// Everything the move needs that is NOT the selection, resolved by the
/// use case behind the membership gate before the transaction opens.
///
/// Both projects sit in `workspace_id`: the picker is workspace-scoped and
/// both boards are resolved under the acting workspace, so no move crosses a
/// workspace (K7).
#[derive(Debug, Clone)]
pub struct BulkMoveContext {
    pub workspace_id: uuid::Uuid,
    pub source_project_id: uuid::Uuid,
    /// What the source board is CALLED — the old side of the `project` change
    /// row reads `WEB-3 on Web`, so a holder of the old key can find the issue
    /// again (K10, D14).
    pub source_project_name: String,
    /// The source board's key prefix, which composes the old key.
    pub source_key_prefix: String,
    pub target_project_id: uuid::Uuid,
    /// What the target board is CALLED — the word the Move to picker offered,
    /// so an exhausted-numbers refusal can name the board it refused (B5).
    pub target_project_name: String,
    /// The target board's key prefix: the new key's one minting input.
    pub target_key_prefix: ProjectKey,
    /// Who moves — the actor of both change rows and of the announcement.
    pub actor_id: uuid::Uuid,
}

/// What one call did. `Refused` wrote NOTHING: no issue row, no number, no
/// change event and no outbox row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveOutcome {
    Moved { count: usize },
    Refused(MoveRefusal),
}

impl Store {
    /// Move the ticked issues of one board onto another, or refuse the whole
    /// batch. See the module docs for the transaction's order.
    ///
    /// The bounded single retry fires on exactly the `fk_issues_lane`
    /// strand-guard (a target lane deleted mid-move), re-resolving the target
    /// lane rows in a fresh transaction — the same envelope
    /// `insert_issue_with_outbox` uses for the same race.
    pub async fn move_issues_to_project(
        &self,
        ctx: &BulkMoveContext,
        selection: &BulkMoveSelection,
    ) -> Result<MoveOutcome, StoreError> {
        match self.move_issues_attempt(ctx, selection).await {
            Err(StoreError::Sqlx(err)) if crate::is_lane_fk_violation(&err) => {
                self.move_issues_attempt(ctx, selection).await
            }
            outcome => outcome,
        }
    }

    /// ONE attempt of the cross-project move. Every refusal arm returns before
    /// the first issue UPDATE, and the implicit rollback on drop leaves the
    /// counter, both boards, the history and the outbox exactly as they were.
    async fn move_issues_attempt(
        &self,
        ctx: &BulkMoveContext,
        selection: &BulkMoveSelection,
    ) -> Result<MoveOutcome, StoreError> {
        // A target that IS the source is a refusal, not a self-deadlock: the
        // use case decides it first, and this is the writer's own guard.
        if ctx.source_project_id == ctx.target_project_id {
            return Ok(MoveOutcome::Refused(MoveRefusal::SameBoard));
        }
        let mut tx = self.pool().begin().await?;

        // 1. Both live-project guards, in ASCENDING project uuid order (D5).
        //    Taking them in request order (source then target) is the mutant
        //    that makes two concurrent moves of one pair deadlock.
        let (first, second) = if ctx.source_project_id < ctx.target_project_id {
            (ctx.source_project_id, ctx.target_project_id)
        } else {
            (ctx.target_project_id, ctx.source_project_id)
        };
        if !crate::project_lifecycle::lock_live_project(&mut tx, first).await? {
            return Ok(MoveOutcome::Refused(MoveRefusal::NotOffered));
        }
        if !crate::project_lifecycle::lock_live_project(&mut tx, second).await? {
            return Ok(MoveOutcome::Refused(MoveRefusal::NotOffered));
        }

        // 2. The ticked rows, locked, with the LABEL of the lane each sits in.
        //    Scoped by project AND workspace: a number is unique only inside
        //    its project (store-natural-key-scoped).
        let numbers: Vec<i32> = selection.numbers().to_vec();
        let rows: Vec<(uuid::Uuid, i32, String, String)> = sqlx::query_as(
            "SELECT i.id, i.number, i.state, l.label
               FROM issues i
               JOIN lanes l ON l.project_id = i.project_id AND l.slug = i.state
              WHERE i.project_id = $1 AND i.workspace_id = $2 AND i.number = ANY($3)
              ORDER BY i.number ASC
                FOR UPDATE OF i",
        )
        .bind(ctx.source_project_id)
        .bind(ctx.workspace_id)
        .bind(&numbers)
        .fetch_all(&mut *tx)
        .await?;
        let source_prefix = &ctx.source_key_prefix;
        let source_issues: Vec<SourceIssue> = rows
            .into_iter()
            .map(|(issue_id, number, lane_slug, lane_label)| SourceIssue {
                issue_id,
                number,
                key: format!("{source_prefix}-{number}"),
                lane_slug,
                lane_label,
            })
            .collect();

        // 3. The target's lane rows, in board order, read HERE so the mapping
        //    binds to the set the UPDATE is checked against. Never a static
        //    list (D13).
        let target_lanes: Vec<TargetLane> = read_project_lanes(&mut *tx, ctx.target_project_id)
            .await?
            .into_iter()
            .map(|row| TargetLane {
                slug: row.slug,
                label: row.label,
                position: row.position,
            })
            .collect();

        // 4. The block, under the target's row lock the guard above already
        //    holds. A checked add refuses a counter that cannot carry the
        //    batch (K3, B5) instead of letting Postgres wrap or raise.
        let batch = i32::try_from(selection.len()).ok();
        let (allocated,): (i32,) =
            sqlx::query_as("SELECT next_issue_number FROM live_projects WHERE id = $1")
                .bind(ctx.target_project_id)
                .fetch_one(&mut *tx)
                .await?;
        let Some(after) = batch.and_then(|batch| allocated.checked_add(batch)) else {
            return Ok(MoveOutcome::Refused(MoveRefusal::NumbersExhausted {
                target_board: ctx.target_project_name.clone(),
            }));
        };
        sqlx::query("UPDATE live_projects SET next_issue_number = $2 WHERE id = $1")
            .bind(ctx.target_project_id)
            .bind(after)
            .execute(&mut *tx)
            .await?;

        // 5. The pure plan. A refusal here returns before the first issue
        //    UPDATE; the rollback also returns the counter, so a refused move
        //    consumes no number.
        let plan = match plan_bulk_move(
            selection,
            &source_issues,
            &target_lanes,
            allocated,
            &ctx.target_key_prefix,
            &ctx.target_project_name,
        ) {
            Ok(plan) => plan,
            Err(refusal) => return Ok(MoveOutcome::Refused(refusal)),
        };
        if plan.is_empty() {
            // Unreachable through `BulkMoveSelection` (claim C1), and refused
            // here all the same: an empty plan announcing a move is the one
            // thing a bypassing caller could ask for.
            return Ok(MoveOutcome::Refused(MoveRefusal::EmptySelection));
        }

        // 6. Per issue: the home-and-lane UPDATE, the history, the
        //    announcement. Positions start at each landing lane's occupied
        //    count and run contiguously in batch order (L6), so the cards
        //    already there keep their rendered order.
        let mut landing: Vec<(String, i32)> = Vec::new();
        for row in plan.rows() {
            let lane_slug = row.placement.slug();
            let position = match take_next_position(&mut landing, lane_slug) {
                Some(position) => position,
                None => {
                    let occupied =
                        destination_landing_position(&mut tx, ctx.target_project_id, lane_slug)
                            .await?;
                    landing.push((lane_slug.to_string(), occupied + 1));
                    occupied
                }
            };
            // ONE statement sets home, number, lane and slot together (D6).
            // The whole issue travels because the ROW moves: title,
            // description, author and timestamps are untouched, and comments,
            // attachments and change events key on issue_id, so they follow
            // with no write (D16, K9).
            sqlx::query(
                "UPDATE issues
                    SET project_id = $1, number = $2, state = $3, position = $4,
                        updated_at = now()
                  WHERE id = $5 AND project_id = $6",
            )
            .bind(ctx.target_project_id)
            .bind(row.new_number)
            .bind(lane_slug)
            .bind(position)
            .bind(row.issue_id)
            .bind(ctx.source_project_id)
            .execute(&mut *tx)
            .await?;

            // The origin row, written under the TARGET project so the board it
            // arrived on shows it (D14). `report.html` renders any field value
            // as text, so no template change is needed.
            let came_from = format!("{} on {}", row.old_key, ctx.source_project_name);
            self.record_issue_change(
                &mut tx,
                ctx.workspace_id,
                ctx.target_project_id,
                row.issue_id,
                ctx.actor_id,
                "project",
                Some(&came_from),
                &row.new_key,
            )
            .await
            .map_err(issue_change_error)?;
            // A status row ONLY when the lane actually changed: an issue that
            // landed in the lane of the same name did not change lane at all.
            if row.old_lane_slug != lane_slug {
                self.record_issue_change(
                    &mut tx,
                    ctx.workspace_id,
                    ctx.target_project_id,
                    row.issue_id,
                    ctx.actor_id,
                    "status",
                    Some(&row.old_lane_slug),
                    lane_slug,
                )
                .await
                .map_err(issue_change_error)?;
            }

            announce_issue_updated(
                &mut tx,
                &IssueUpdatedAnnouncement {
                    issue_id: row.issue_id,
                    project_id: ctx.target_project_id,
                    workspace_id: ctx.workspace_id,
                    number: row.new_number,
                    key: &row.new_key,
                    state: lane_slug,
                    from_state: &row.old_lane_slug,
                    actor_id: ctx.actor_id,
                    moved_from: Some(MovedFrom {
                        project_id: ctx.source_project_id,
                        key: &row.old_key,
                    }),
                },
            )
            .await?;
        }

        // 7. Commit: every row of the batch, or none.
        tx.commit().await?;
        Ok(MoveOutcome::Moved { count: plan.len() })
    }
}

/// The next free slot of a landing lane this batch has already measured, and
/// bump it. `None` means the lane has not been measured yet, so the caller
/// reads its occupied count once and starts there.
fn take_next_position(landing: &mut [(String, i32)], lane_slug: &str) -> Option<i32> {
    landing
        .iter_mut()
        .find(|(slug, _)| slug == lane_slug)
        .map(|(_, next)| {
            let position = *next;
            *next += 1;
            position
        })
}

#[cfg(test)]
mod landing_slot_tests {
    //! The batch's per-lane slot counter — the one piece of the writer that is
    //! pure. The positions themselves are observed against a real Postgres in
    //! `tests/issue_move.rs` (L6) and on the served board by the oracle.

    use super::take_next_position;

    /// Two issues landing in one lane take consecutive slots; a lane the batch
    /// has not measured yet answers `None` so its occupied count is read once.
    #[test]
    fn a_measured_lane_hands_out_consecutive_slots() {
        let mut landing = vec![("todo".to_string(), 2)];
        assert_eq!(take_next_position(&mut landing, "todo"), Some(2));
        assert_eq!(take_next_position(&mut landing, "todo"), Some(3));
        assert_eq!(take_next_position(&mut landing, "triage"), None);
        assert_eq!(landing, vec![("todo".to_string(), 4)]);
    }
}
