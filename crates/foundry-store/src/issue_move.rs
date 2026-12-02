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
//! 1. `lock_live_project` on the SOURCE project, before the first write. The
//!    TARGET's guard is the block allocation of step 4 — an
//!    `UPDATE live_projects … WHERE id = target`, which is both exclusive and
//!    the write guard, exactly as `insert_issue_with_outbox`'s allocation is
//!    for the project it writes into. A second, SHARED guard on the target
//!    would be a lock this transaction later upgrades, which is the
//!    lost-update window (review finding F1). No wait cycle follows from the
//!    asymmetry (`noLockCycleIsEverReached`): the source's FOR KEY SHARE does
//!    not conflict with the allocation's FOR NO KEY UPDATE, so two concurrent
//!    moves of one pair in opposite directions cannot each hold what the other
//!    wants.
//! 2. Resolve the ticked rows of the SOURCE board `FOR UPDATE`, with the LABEL
//!    of the lane each one sits in (the placement rule compares labels, D13).
//! 3. Read the TARGET lane rows through the shared `read_project_lanes`, inside
//!    this transaction, so the mapping binds to the lane set the UPDATE will be
//!    checked against.
//! 4. Allocate a block of N numbers in ONE atomic statement (D3), with the K3
//!    ceiling in its own WHERE so a counter that cannot carry the batch
//!    refuses instead of wrapping. The allocation rides THIS transaction: a
//!    refusal decided after it rolls the counter back, so a refused move
//!    consumes no number.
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

        // 1. The two `live_projects` row acquisitions, in ASCENDING project
        //    uuid order (D5) — the order, not the kind, is what makes a wait
        //    cycle between two concurrent moves of one pair unreachable
        //    (`noLockCycleIsEverReached`). Two opposite-direction movers
        //    (A→B and B→A) taking the rows in request order would each hold
        //    what the other wants.
        //
        //    The SOURCE is acquired by the explicit `lock_live_project`
        //    guard. The TARGET is acquired by its own ALLOCATING UPDATE: that
        //    statement is both the block allocation (D3) and the target's
        //    live-project write guard, exactly as `insert_issue_with_outbox`'s
        //    allocation is for the project it writes into, and it is exclusive
        //    where `lock_live_project`'s FOR KEY SHARE is only shared. A
        //    second, SHARED guard on the target would be a lock this
        //    transaction later upgrades — the lost-update window review
        //    finding F1 names.
        //
        //    Both outcomes are read AFTER both acquisitions, so neither
        //    refusal can skip the other's lock, and neither is a write this
        //    transaction keeps: a refusal returns before the first issue
        //    UPDATE and the rollback returns the counter.
        let batch = match i32::try_from(selection.len()) {
            Ok(batch) => batch,
            // Unreachable while BULK_MOVE_MAX_ISSUES bounds the selection at
            // 100; a selection that cannot even be counted in i32 is refused,
            // never truncated.
            Err(_) => {
                return Ok(MoveOutcome::Refused(MoveRefusal::NumbersExhausted {
                    target_board: ctx.target_project_name.clone(),
                }))
            }
        };
        let (source_is_live, allocated) = if ctx.target_project_id < ctx.source_project_id {
            let allocated = self.allocate_number_block(&mut tx, ctx, batch).await?;
            let live =
                crate::project_lifecycle::lock_live_project(&mut tx, ctx.source_project_id).await?;
            (live, allocated)
        } else {
            let live =
                crate::project_lifecycle::lock_live_project(&mut tx, ctx.source_project_id).await?;
            let allocated = self.allocate_number_block(&mut tx, ctx, batch).await?;
            (live, allocated)
        };
        if !source_is_live {
            return Ok(MoveOutcome::Refused(MoveRefusal::NotOffered));
        }
        let Some(allocated) = allocated else {
            return Ok(MoveOutcome::Refused(self.why_no_block(&mut tx, ctx).await?));
        };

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

        // 4. The block was allocated by step 1, which is where the target's
        //    row acquisition belongs; `allocated` is its base.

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

            // Two statements about the pointer table, and both are about the
            // SAME constraint: `UNIQUE (workspace_id, key_prefix, number)`,
            // one old key names at most one issue.
            //
            // Each statement names a DIFFERENT key, and in one workspace a
            // board's key prefix is its own, so the key the issue TAKES
            // (`PLAT-7`) is never the key it LEAVES (`WEB-3`) and the two
            // cannot collide with each other.
            //
            // (a) The key the issue TAKES must name the LIVE issue, not a
            //     pointer: a reader of `PLAT-7` has to land on the card that
            //     holds `PLAT-7` today, with no redirect in front of it. So a
            //     former-key row sitting on the number just allocated goes.
            sqlx::query(
                "DELETE FROM issue_former_keys
                  WHERE workspace_id = $1 AND key_prefix = $2 AND number = $3",
            )
            .bind(ctx.workspace_id)
            .bind(ctx.target_key_prefix.as_str())
            .bind(row.new_number)
            .execute(&mut *tx)
            .await?;

            // (b) The key the issue LEAVES BEHIND (K15). Written here, inside
            //     the move's own transaction and after its guards, so a
            //     rolled-back move leaves no pointer and a committed one always
            //     leaves exactly one: a member holding `WEB-3` reaches the
            //     issue through this row alone, in search and at the old
            //     address.
            //
            //     ONE idempotent statement, because the key being left may
            //     ALREADY carry a pointer. A board's counter only ever grows
            //     under the application, but a database whose counter moved
            //     backwards behind it (a restore, a hand repair) hands `WEB-3`
            //     out a second time: the first holder left the pointer when it
            //     moved, and the second holder is now leaving the same key. A
            //     plain INSERT raises 23505 there and turns a legal move into a
            //     500 (the former DELETE guarded only the key being TAKEN, and
            //     these are different keys). The upsert repoints the row at the
            //     issue that is leaving NOW — the one a reader of `WEB-3` must
            //     reach, since the earlier holder no longer answers to it
            //     either — and the batch commits. On that conflict the row
            //     keeps its original `id` (the fresh v7 id bound below is
            //     discarded) while `created_at` advances to this transaction's
            //     `now()`, so `id` order does not track the latest write;
            //     nothing reads either column (find_issue_by_former_key reads
            //     neither).
            sqlx::query(
                "INSERT INTO issue_former_keys
                      (id, workspace_id, issue_id, key_prefix, number)
                  VALUES ($1, $2, $3, $4, $5)
                      ON CONFLICT (workspace_id, key_prefix, number)
                      DO UPDATE SET issue_id = EXCLUDED.issue_id,
                                    created_at = EXCLUDED.created_at",
            )
            .bind(uuid::Uuid::now_v7())
            .bind(ctx.workspace_id)
            .bind(row.issue_id)
            .bind(&ctx.source_key_prefix)
            .bind(row.old_number)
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
        //    (The allocation above is the target's liveness guard, so there is
        //    no separate target lock to release.)
        tx.commit().await?;
        Ok(MoveOutcome::Moved { count: plan.len() })
    }
}

impl Store {
    /// Allocate a block of `batch` numbers on the target, in ONE atomic
    /// statement (D3), and answer its base — or `None` when the target is not
    /// a live board or its counter cannot carry the batch.
    ///
    /// The read, the ceiling check and the write are a single `UPDATE`, so the
    /// counter is the allocator for a move exactly as it is for a create: a
    /// concurrent create can neither hand out a number this batch holds nor
    /// lose its own bump to a stale write-back. Two statements, with only
    /// `lock_live_project`'s SHARED FOR KEY SHARE between them, admitted the
    /// lost update review finding F1 names.
    ///
    /// The K3 ceiling (B5) rides in the WHERE rather than in a Rust
    /// `checked_add`, so the arithmetic that decides and the arithmetic that
    /// writes are the same one, and `i32::MAX` is BOUND rather than
    /// transcribed: the bound keeps one owner.
    ///
    /// Through `live_projects`, this statement is also the target's write
    /// guard (project-lifecycle DDD-7): it queues behind a held project delete
    /// and, once that delete commits, finds no live row.
    async fn allocate_number_block(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        ctx: &BulkMoveContext,
        batch: i32,
    ) -> Result<Option<i32>, StoreError> {
        let allocated: Option<(i32,)> = sqlx::query_as(
            "UPDATE live_projects
                SET next_issue_number = next_issue_number + $2
              WHERE id = $1 AND next_issue_number <= $3 - $2
              RETURNING next_issue_number - $2",
        )
        .bind(ctx.target_project_id)
        .bind(batch)
        .bind(i32::MAX)
        .fetch_optional(&mut **tx)
        .await?;
        Ok(allocated.map(|(base,)| base))
    }

    /// Why the one-statement allocation returned no row: the target is not a
    /// live board, or it is live and its counter cannot carry the batch.
    ///
    /// Read on the refusal path ONLY, inside the same transaction and before
    /// any write, so the happy path stays one statement. The distinction is
    /// load-bearing: a deleted or absent target must answer the uniform
    /// not-found page, which names nothing, while a full board is named in
    /// words (B5, D15).
    async fn why_no_block(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        ctx: &BulkMoveContext,
    ) -> Result<MoveRefusal, StoreError> {
        let live: Option<(i32,)> =
            sqlx::query_as("SELECT next_issue_number FROM live_projects WHERE id = $1")
                .bind(ctx.target_project_id)
                .fetch_optional(&mut **tx)
                .await?;
        Ok(match live {
            None => MoveRefusal::NotOffered,
            Some(_) => MoveRefusal::NumbersExhausted {
                target_board: ctx.target_project_name.clone(),
            },
        })
    }
}

/// Where an issue that LEFT a key lives now (K16): the board it is on today and
/// the number it carries there, with the title a search row renders.
///
/// Answered only to a member of that board's team, so the pointer can never
/// tell a reader that an issue exists somewhere she cannot open it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormerKeyHome {
    pub team_slug: String,
    pub project_slug: String,
    /// The key prefix of the board the issue is on NOW — with `number`, the key
    /// it answers to today.
    pub key_prefix: String,
    pub number: i32,
    pub title: String,
}

impl FormerKeyHome {
    /// The key the issue carries today, e.g. `PLAT-5`.
    pub fn key(&self) -> String {
        format!("{}-{}", self.key_prefix, self.number)
    }

    /// The address the issue answers to today — the one the old address points
    /// at and the one a pointer search row carries.
    pub fn address(&self) -> String {
        format!(
            "/team/{team}/project/{project}/issues/{number}",
            team = self.team_slug,
            project = self.project_slug,
            number = self.number
        )
    }
}

impl Store {
    /// The issue that left `{key_prefix}-{number}` behind, as the acting member
    /// can see it (K16, law L8).
    ///
    /// `None` in every case that is not "exactly one issue left this key behind
    /// and the asking member is on the team of the board it is on now":
    ///
    /// - a key no issue ever left (F442) — nothing is recorded for it;
    /// - a key whose issue sits on a board the asker is on no team of (F441) —
    ///   the membership join drops the row, so a refused reader is answered
    ///   exactly as a never-used key is, and the pointer is no way of asking
    ///   which boards hold which issues;
    /// - a key whose issue has been deleted — the pointer row cascaded with it;
    /// - a key whose board is no longer live — `live_projects` drops it.
    ///
    /// An issue that has moved twice has left TWO keys behind, and each one
    /// resolves to that one issue at its present home (F443): the read keys on
    /// the key that was left, never on the issue's current one.
    ///
    /// `workspace_id` comes from the caller's RESOLVED acting workspace, never
    /// from the path: `{key_prefix}-{number}` is unique only inside a workspace
    /// (store-natural-key-scoped).
    pub async fn find_issue_by_former_key(
        &self,
        workspace_id: uuid::Uuid,
        user_id: uuid::Uuid,
        key_prefix: &str,
        number: i32,
    ) -> Result<Option<FormerKeyHome>, StoreError> {
        let row: Option<(String, String, String, i32, String)> = sqlx::query_as(
            "SELECT t.slug, p.slug, p.key_prefix, i.number, i.title
               FROM issue_former_keys f
               JOIN issues i ON i.id = f.issue_id
               JOIN live_projects p ON p.id = i.project_id
               JOIN teams t ON t.id = p.team_id
               JOIN team_memberships tm ON tm.team_id = t.id AND tm.user_id = $2
              WHERE f.workspace_id = $1 AND f.key_prefix = $3 AND f.number = $4",
        )
        .bind(workspace_id)
        .bind(user_id)
        .bind(key_prefix)
        .bind(number)
        .fetch_optional(self.pool())
        .await?;
        Ok(row.map(
            |(team_slug, project_slug, key_prefix, number, title)| FormerKeyHome {
                team_slug,
                project_slug,
                key_prefix,
                number,
                title,
            },
        ))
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
