# Architecture brief: bulk\-move\-issues

## Paradigm

procedural

## Shared records

### Decisions

#### D1

```text
Driving ports: the existing board page GET /team/{team_slug}/project/{project_slug} renders select mode and the Move to picker; one new POST /team/{team_slug}/project/{project_slug}/issues/move carries _csrf, one repeated issue field per ticked issue number and one target field whose value is the picker option {team_slug}/{project_slug}. A plain form post is the port, so the move is observable with scripts off.
```

#### D2

```text
Layers: adapter crates/foundry-app/src/issue_move.rs parses the form and renders the answer; application foundry_services::issues::move_issues_to_project gates rights and orchestrates; infrastructure foundry_store::issue_move::move_issues_to_project owns the one transaction and all SQL; domain crates/foundry-core/src/bulk_move.rs holds the pure carriers and the plan. Dependency direction app to services to store to Postgres, every layer onto the pure core.
```

#### D3

```text
Re-key: one atomic statement is both the allocator and the target liveness and exhaustion guard - UPDATE live_projects SET next_issue_number = next_issue_number + N WHERE id = target AND next_issue_number <= 2147483647 - N RETURNING next_issue_number - N. It returns base, and returning no row means the target is not live or would leave the INTEGER range, which refuses the whole move with nothing written. The batch takes base to base+N-1 in source number ascending order. UNIQUE (project_id, number) stays the schema guard. No source number travels with the issue.
```

#### D5

```text
Lock order, with no lock upgrade: the TARGET project needs no separate lock_live_project, because its allocating statement IS its liveness guard, exactly as insert_issue_with_outbox reads it (crates/foundry-store/src/lib.rs:1983-1988) - the UPDATE on live_projects takes FOR NO KEY UPDATE itself, so returning no row means gone or exhausted and the move refuses. Only the SOURCE project takes an explicit lock_live_project. The two live_projects row locks are still taken in ascending project uuid order, so when the target uuid sorts first the allocating UPDATE runs before the source guard: that keeps the order total for every pair of concurrent moves, including two movers moving in opposite directions, which is what makes a wait cycle unreachable. No row is ever held at FOR KEY SHARE and then written in the same transaction, so the mover never queues behind a project delete waiting on its own row.
```

#### D6

```text
One UPDATE per issue sets project_id, number, state to the mapped lane slug, position to the destination lane occupied count plus the batch index, and updated_at. The composite FK fk_issues_lane (project_id, state) is checked at statement end, so home and lane change together and no intermediate row names a lane the new project lacks.
```

#### D8

```text
Realtime: per moved issue one IssueUpdated outbox row mirroring the move_cards_to_destination payload with the new key, the mapped lane, from_state, and the added from_project_id and from_key. The target board updates live; the source board receives no removal event and shows the cards until a reload, an allowed degradation.
```

#### D9

```text
Carriers and owners: BulkMoveSelection (non-empty, de-duplicated, ascending numbers), LanePlacement (SameNamed or FirstLane, carrying which rule applied), BulkMovePlan (one row per issue: issue id, old key, new number, placement) and MoveRefusal (NotOffered, EmptySelection, SameBoard, TooMany, IssueGone, NumbersExhausted) live in crates/foundry-core/src/bulk_move.rs. BulkMoveContext (workspace, source project, target project, key prefixes, actor) lives in crates/foundry-store/src/issue_move.rs. Per-request state lives only in the handler; no shared mutable state.
```

#### D10

```text
Select mode carries no new CSS: the toggle button flips the hidden attribute on the per-card tick boxes and on the move form, exactly as the lane overflow menu does, so the content-hashed stylesheet keeps its name. The move form also carries one visible selection counter element, a span with a data-move-selected-count marker inside the form, server-rendered as 0 selected so it exists with scripts off; crates/foundry-app/static/js/board-select.js rewrites its text to N selected on every tick and reveals the ticked boxes, binding click only, because check-arch forbids a keydown listener in a board script. The ticked state is the checkbox checked attribute itself and the counter is derived from it, so nothing stores selection twice.
```

#### D11

```text
Layer algebra. Domain: states are a selection, the target lane rows and an allocated base; operations are BulkMoveSelection::try_new and plan_bulk_move; the observation is the plan rows. Application: outcomes are Moved with a count, Refused with a reason, or Internal; the observation is the answer the handler renders. Adapter: states are the board page with select mode and picker options; operations are the board GET and the move POST; observations are the rendered HTML and the 303 to the target board. Infrastructure: states are issue rows, next_issue_number, change events and outbox rows; the operation is the one transaction; the observation is all rows committed or none.
```

#### D12

```text
Refusals are decided on a pure description before any write: an unoffered or absent target, a same-board target, an empty or over-cap selection and an issue no longer on the source board all answer before the transaction opens or inside it before the first UPDATE, so a refused move leaves every row untouched. An addressing refusal renders the one uniform resource_not_found_page, so an unwritable board and a never-existed board read the same.
```

#### D13

```text
Lane mapping follows the owner rule exactly: the target lane whose label is byte-equal to the label of the lane the issue left, else the target lane with the lowest position. Different case, different spacing or a renamed lane therefore falls back to the first lane. Labels are not unique per project, so when two target lanes carry the same label the lowest position wins, which keeps the rule a function. The slug of the chosen row is what the issue state becomes, because slug is the fk_issues_lane referent. The lane rows are resolved INSIDE the store transaction, through the shared read_project_lanes owner extracted in crates/foundry-store/src/lanes.rs, so the mapping binds to the exact lane set fk_issues_lane checks and the bounded retry re-resolves it on a concurrent lane delete; list_project_lanes stays the single owner of that read and both the pool read and the in-transaction read go through it, so no static lane list and no second lane read exist.
```

#### D14

```text
Change history carries the origin: per moved issue one issue_change_events row with field project, old_value naming the source board and the old key (for example AUTH-9 on Sandbox) and new_value the new key, plus one row with field status only when the mapped lane differs from the lane the issue left. Both go through the shared record_issue_change writer with the target project_id; report.html renders any field value as text, so no template change is needed. Rows written before the move keep the project they were written under.
```

#### D15

```text
Every refusal answers in words, never with silence: a validation refusal (empty selection, over the cap, same board, exhausted numbers) re-renders the board with the form-error contract message stating that nothing was moved and why, and an addressing refusal (a target the mover cannot write or that does not exist) answers the one uniform not-found page, which states plainly that the board is not there and leaves both boards untouched. Non-enumerability and a plain refusal hold together because the uniform page is itself the refusal.
```

#### D16

```text
The whole issue travels because the row itself moves: one UPDATE changes project_id, number, state and position on the existing issues row, so title, description, author and timestamps are untouched. Comments (0004) and attachments (0005) key on issue_id and workspace_id with no project_id, so they follow with no write; issue_change_events keeps its rows and gains only the move rows. Nothing is copied and nothing is deleted, so no duplicate and no dropped child can exist.
```

#### D17

```text
Former keys get their own carrier: migration 0038 adds issue_former_keys (id, workspace_id, issue_id, key_prefix, number, created_at) with UNIQUE (workspace_id, key_prefix, number) and ON DELETE CASCADE on issue_id. The move transaction writes one row per moved issue, holding the key the issue is leaving behind, so a key is never silently reused and the row disappears with the issue. This one carrier serves both old-key search and the old-address pointer; no text parsing of change-event values is used for either.
```

#### D18

```text
One member-scoped read answers every former-key question: Store::find_issue_by_former_key(workspace_id, user_id, key_prefix, number) joins issue_former_keys to the issue, its CURRENT live project, that project team and team_memberships for the viewer, returning the current team slug, project slug, key prefix and number, or None. A viewer who is not a member of the issue current board gets None, exactly as a never-existed key does, so the pointer cannot enumerate boards. It is the one lookup both the board search and the old issue address call.
```

#### D19

```text
Board search finds a moved issue: crates/foundry-app/src/keyboard.rs search_issues keeps its current behaviour for this board own issues, and when the query parses as a key whose prefix is not this board prefix, or as a key of this board that no issue holds, it calls find_issue_by_former_key. A hit renders one pointer row carrying the issue CURRENT key and address with the words formerly plus the old key; a miss renders the same empty result as any other unmatched query.
```

#### D20

```text
The old issue address answers a pointer, not a 404: GET /team/{team_slug}/project/{project_slug}/issues/{issue_number} first resolves on that board as today; when no issue holds that number there, it calls find_issue_by_former_key with that board key prefix and answers a 303 to the issue address on its new board. A viewer the read refuses, and a number that was never used, both get the one uniform not-found page.
```

#### D21

```text
History is never relabeled: the source change report relabeled pre-move rows because it composes the key from p.key_prefix of the issue CURRENT project (crates/foundry-store/src/lib.rs:2434). Migration 0038 adds issue_change_events.issue_key, written by record_issue_change at write time and backfilled for existing rows from the key their issue holds today, and the report reads e.issue_key instead of composing it. A pre-move row therefore keeps the key the issue had when the row was written, and the move own row keeps naming the source board and the old key in its old value.
```

#### D22

```text
The same-board refusal names its own cause: MoveRefusal::SameBoard renders as the issues being already on this board, with no sentence about choosing another board and no reference to the picker list, which may be empty. The other validation refusals keep naming their own cause, and the unoffered-target answer stays the uniform not-found page.
```

### Constraints

#### K1

```text
The mover must be a team member of both projects teams inside the resolved acting workspace. Membership is the write right in this repository (issue-card-delete D2); foundry_services resolve_member_project is the one gate and it runs for the source and for the target.
```

#### K2

```text
Batch bound: the Request states no bound on the number of ticked issues. Deviation, narrower by design: one POST accepts 1 to 100 issue numbers, so one transaction holds a bounded set of row locks; 0 or more than 100 is a refusal that writes nothing.
```

#### K3

```text
issues.number is INTEGER with UNIQUE (project_id, number); projects.next_issue_number is INTEGER. The allocating statement carries its own range guard, AND next_issue_number <= 2147483647 - N, so a target that would leave the INTEGER range returns no row and the move refuses with NumbersExhausted instead of wrapping.
```

#### K4

```text
Lane facts: lanes.slug matches ^[a-z][a-z0-9_]*, UNIQUE (project_id, slug); label is 1 to 64 characters with no unique constraint; a live project always has at least one lane, so the first-lane fallback is total.
```

#### K5

```text
Target addresses come only from Store::list_projects_for_workspace, the one member-scoped project list; check-arch member-scoped-read-owner forbids a workspace-wide project read under crates/foundry-app/src outside instance_admin.rs. The picker therefore cannot offer a board the mover is not a member of.
```

#### K6

```text
Every new store query that filters on a slug, a key prefix or an issue number also compares workspace_id, team_id or project_id to a bound parameter in the same disjunct (check-arch store-natural-key-scoped).
```

#### K7

```text
The picker is workspace-scoped: both boards sit in the resolved acting workspace, so no move crosses a workspace. A hand-crafted POST naming a foreign board answers the uniform not-found page.
```

#### K8

```text
Out of scope by authority: moving inside one board, merging or splitting projects, bulk edits other than move, and undo. A moved issue returns only by a second move.
```

#### K9

```text
Comments and attachments carry issue_id and workspace_id but no project_id, so they follow the issue with no write. issue_change_events carries project_id, so only the rows this move writes name the target project.
```

#### K10

```text
A moved issue records its origin: its history names the source board and the old key (e.g. was AUTH-9 on Sandbox), so a holder of the old key can find it.
```

#### K11

```text
Same-named lane means exact name equality with the lane the issue left; any other case (different case, spacing, renamed) falls back to the target's first lane.
```

#### K12

```text
Moved issues append to the end of the target lane, keeping the relative order they held on the source board.
```

#### K13

```text
A refused move tells the member plainly that nothing was moved; silence is not a refusal.
```

#### K14

```text
A move carries the whole issue: title, description, comments and attachments travel with it; nothing is dropped or duplicated.
```

#### K15

```text
Old-key reachability, refined after EXAMINE: searching for a moved issue's former key finds the issue under its new key; the source board's change report keeps its pre-move rows under the key the issue had then (history is never relabeled); and the old issue address answers a pointer to the new home for a viewer who can open the issue's current board, while any other viewer keeps the uniform not-found.
```

#### K16

```text
Refusal copy names the real cause: moving issues to the board they are already on is refused as exactly that, never as advice to pick a different board from a list that may be empty. The uniform not-found for unoffered targets stays: through the real pages an unwritable board is never offered, so the clear-refusal promise binds the reachable refusals.
```

### Reuse

None.

### Impact

None.

### Agreement

None.

### Not applicable

None.

### Boundaries

```text
HTTP: GET /team/{team_slug}/project/{project_slug} renders select mode, the tick boxes and the Move to picker; POST /team/{team_slug}/project/{project_slug}/issues/move with _csrf, repeated issue numbers and one target board address performs the move
```

#### Driven ports

```text
Store::list_projects_for_workspace (member-scoped target offering)
```

```text
Store::list_project_lanes (target lane rows for the mapping)
```

```text
foundry_store::issue_move::move_issues_to_project (one transaction: both project locks, row resolution, block allocation, issue updates, change events, outbox)
```

```text
the outbox table consumed by foundry-realtime and foundry-integrations
```

```text
crates/foundry-app depends on crates/foundry-services depends on crates/foundry-store depends on Postgres; every layer depends on the pure crates/foundry-core, which depends on nothing. Templates read view-model structs only; SQL exists only in foundry-store.
```

#### Failures

##### B1

```text
The target board is absent, not a member board of the mover, or not live
```

Refusal

```text
The one uniform resource_not_found_page, byte-identical to a never-existed board; no row written
```

##### B2

```text
A ticked issue is no longer on the source board (deleted or already moved) when the transaction resolves the rows
```

Refusal

```text
The same uniform not-found answer; the whole batch is refused and no issue, change event or outbox row is written
```

##### B3

```text
The selection is empty, holds more than 100 numbers, or names the current board as the target
```

Refusal

```text
The board page re-rendered with the form-error contract message; no row written
```

##### B4

```text
A lane of the target is deleted while the move runs, so the mapped slug no longer exists and fk_issues_lane aborts the statement
```

Retry

```text
One retry in a fresh transaction re-resolving the target lane rows, mirroring insert_issue_with_outbox; a second failure is an honest 500 with both boards unchanged
```

##### B5

```text
The target project counter plus the batch size would leave the INTEGER range
```

Refusal

```text
A refusal naming the exhausted board; no number allocated
```

##### B6

```text
The connection or the process dies between the first UPDATE and the commit
```

Indeterminate

```text
Postgres rolls the transaction back; the request fails and both boards, the counter, the history and the outbox are unchanged
```

##### B7

```text
A former key is queried by a viewer who cannot open the board the issue now lives on, or a key that no issue ever left
```

Refusal

```text
The same empty search result and the same uniform not-found page in both cases, so neither answer tells the viewer that a board exists
```

### Observations

```text
The cards a board page shows, each with its key and its lane, in rendered board order
```

rendered HTML

```text
which placement rule chose the lane, the absolute position values, and the issue uuid behind a key
```

```text
The change-history rows of one issue, each as field, old value and new value
```

rendered history list

```text
which transaction wrote a row and which project_id the row carries
```

```text
The option values of the Move to picker on a board page
```

rendered option values

```text
a board absent from the workspace from a board the mover is not a member of
```

```text
The answer to a move POST: status, location and body
```

HTTP response

```text
an unwritable target from a never-existed target
```

### Equality

the four public observations

```text
Two board states are equal when both boards show the same keys in the same lanes and rendered order, every issue shows the same history rows, the picker offers the same option values and every move POST gets the same answer. Equality ignores issue uuids, absolute position integers, outbox row ids and the project_id stored on a change row.
```

### Constructors

BulkMoveSelection\:\:try\_new

fn try\_new\(numbers\: \&\[i32\]\) \-\> Result\<BulkMoveSelection\, MoveRefusal\>

LanePlacement

enum LanePlacement \{ SameNamed\(LaneSlug\)\, FirstLane\(LaneSlug\) \}

plan\_bulk\_move

fn plan\_bulk\_move\(selection\: \&BulkMoveSelection\, source\_rows\: \&\[SourceIssue\]\, target\_lanes\: \&\[LaneRow\]\, base\: i32\, target\_prefix\: \&ProjectKey\) \-\> Result\<BulkMovePlan\, MoveRefusal\>

Store\:\:move\_issues\_to\_project

async fn move\_issues\_to\_project\(\&self\, ctx\: \&BulkMoveContext\, selection\: \&BulkMoveSelection\) \-\> Result\<MoveOutcome\, StoreError\>

move\_issues\_to\_project

async fn move\_issues\_to\_project\(store\: \&Store\, principal\: \&Principal\, source\: \(\&str\, \&str\)\, target\: \(\&str\, \&str\)\, numbers\: \&\[i32\]\) \-\> Result\<MovedBatch\, ServiceError\>

### Laws

#### L1

```text
Every planned number lies in the freshly allocated block base to base+N-1 and the plan gives two issues of one batch two different numbers, so no moved issue takes a number the target already gave out.
```

Invariant

Domain

crates\/foundry\-core\/src\/bulk\_move\.rs plan\_bulk\_move

##### Treatment

Broad

###### Generator

```text
1 to 8 source issues with distinct numbers from 1 to 64 and lane slugs from the source lane set; 1 to 5 target lanes; base from 1 to 1000
```

8 issues\, 5 target lanes\, 256 cases

proptest deterministic default seed\; a failure replays from the printed seed and its shrunk case is pinned as a regression example

###### Must include

```text
a single-issue selection
```

```text
a selection whose source numbers are the lowest and the highest in the project
```

```text
a target whose counter already passed the source numbers
```

flat rows\, no nesting

```text
proptest shrinks the row list and the numbers; the shrunk case is kept as an example test
```

```text
the planned numbers collected and compared with the range base to base+N-1 computed in the test, not by the production function
```

```text
a plan that keeps a source number, or hands base to two issues
```

##### Evidence

docs\/feature\/bulk\-move\-issues\/design\/bulk\_move\_issues\.qnt

docs\/feature\/bulk\-move\-issues\/design\/verification\-receipt\.md

#### L2

```text
The placement of a moved issue is the target lane whose label is byte-equal to the label of the lane it left, taking the lowest position when two target lanes share that label, and otherwise the target lane with the lowest position; the chosen row is always a member of the target lane rows and its slug becomes the issue state.
```

Invariant

Domain

crates\/foundry\-core\/src\/bulk\_move\.rs map\_lane

##### Treatment

Broad

###### Generator

```text
a source lane label and 1 to 5 target lane rows with distinct slugs and distinct positions, labels drawn from a small pool so exact matches, case variants and duplicates all occur
```

5 target lanes\, 256 cases

proptest deterministic default seed\; a failure replays from the printed seed and its shrunk case is pinned as a regression example

###### Must include

```text
an exact label match at a position other than the lowest
```

```text
a label that differs only in case or spacing
```

```text
two target lanes sharing the matching label
```

```text
a target with exactly one lane
```

flat rows\, no nesting

```text
proptest shrinks the lane list and the labels; the shrunk case is kept as an example test
```

```text
the test picks the expected row from the generated rows by its own byte comparison and lowest-position rule, then compares slugs
```

```text
a case variant treated as the same name, a placement naming a slug absent from the target rows, or the first lane chosen while an exact label match exists
```

##### Evidence

docs\/feature\/bulk\-move\-issues\/design\/bulk\_move\_issues\.qnt

docs\/feature\/bulk\-move\-issues\/design\/verification\-receipt\.md

#### L3

```text
The plan preserves the source order: if one ticked issue had a lower number than another on the source board, its new number is lower on the target board too.
```

Invariant

Domain

crates\/foundry\-core\/src\/bulk\_move\.rs plan\_bulk\_move

##### Treatment

Broad

###### Generator

```text
1 to 8 source issues with distinct numbers from 1 to 64, in arbitrary input order
```

8 issues\, 256 cases

proptest deterministic default seed\; a failure replays from the printed seed and its shrunk case is pinned as a regression example

###### Must include

```text
a selection submitted in descending order
```

```text
a selection with repeated numbers
```

flat rows\, no nesting

```text
proptest shrinks the number list; the shrunk case is kept as an example test
```

```text
the pairs of old and new numbers sorted independently in the test and compared
```

```text
a plan whose numbers follow the submitted order instead of the source number order
```

##### Evidence

docs\/feature\/bulk\-move\-issues\/design\/bulk\_move\_issues\.qnt

#### L4

```text
A selection is non-empty, de-duplicated and ascending by construction: try_new refuses an empty list and a list above the cap, and folds a repeated number to one.
```

Invariant

Domain

crates\/foundry\-core\/src\/bulk\_move\.rs BulkMoveSelection\:\:try\_new

##### Treatment

Finite

###### Cases

```text
an empty list refuses with EmptySelection
```

```text
a list of 101 numbers refuses with TooMany
```

```text
the list 7 gives the selection 7
```

```text
the list 7 7 gives the selection 7
```

```text
the list 9 7 gives the selection 7 9
```

```text
the domain of the constructor splits into these five closed cases; the broad numeric behaviour is covered by the ordering and block laws
```

##### Evidence

None.

#### L5

```text
A batch is all or nothing: a selection naming a number that is not on the source board yields a refusal and no plan, so no issue moves, no change event is written and no outbox row is announced.
```

Invariant

Application

crates\/foundry\-core\/src\/bulk\_move\.rs plan\_bulk\_move and foundry\_store\:\:issue\_move\:\:move\_issues\_to\_project

##### Treatment

Broad

###### Generator

```text
1 to 8 source rows and a selection of 1 to 8 numbers, some runs fully contained in the source rows and some runs naming one absent number
```

8 rows\, 8 numbers\, 256 cases

proptest deterministic default seed\; a failure replays from the printed seed and its shrunk case is pinned as a regression example

###### Must include

```text
a selection where only the last number is absent
```

```text
a selection fully contained in the source rows
```

flat rows\, no nesting

```text
proptest shrinks the selection; the shrunk case is kept as an example test
```

```text
the test computes the set difference between the selection and the source numbers and expects a refusal exactly when it is non-empty
```

```text
a plan that silently drops the absent number and moves the rest
```

##### Evidence

docs\/feature\/bulk\-move\-issues\/design\/bulk\_move\_issues\.qnt

docs\/feature\/bulk\-move\-issues\/design\/verification\-receipt\.md

#### L6

```text
Moved cards land at the bottom of the mapped lane: their positions start at the destination lane occupied count and run contiguously in batch order, so the board order of the cards already there is unchanged.
```

Invariant

Infrastructure

crates\/foundry\-store\/src\/issue\_move\.rs move\_issues\_to\_project

##### Treatment

Finite

###### Cases

```text
an empty target lane takes the batch at positions 0 upward
```

```text
a target lane holding two cards takes a two-issue batch at positions 2 and 3, and the two cards already there keep their rendered order
```

```text
the position arithmetic has two closed cases, empty and occupied, and the board-order observation is public in the acceptance oracle
```

##### Evidence

None.

#### L7

```text
The Move to picker offers exactly the boards of the acting workspace the mover is a member of, other than the current board, and every offered address is the stored team and project slug pair.
```

Invariant

Application

crates\/foundry\-app\/src\/projects\.rs move\_target\_options

##### Treatment

Broad

###### Generator

```text
0 to 8 member-scoped rows of team slug, project slug, name and key prefix, always including the current board, with duplicate names allowed
```

8 rows\, 256 cases

proptest deterministic default seed\; a failure replays from the printed seed and its shrunk case is pinned as a regression example

###### Must include

```text
only the current board in the rows
```

```text
two rows sharing a project name under different teams
```

flat rows\, no nesting

```text
proptest shrinks the row list; the shrunk case is kept as an example test
```

```text
the test builds the expected option set from the generated rows by removing the current pair and compares it with the rendered values
```

```text
an option for the current board, an option for a row the read did not return, or an address built from a display name
```

##### Evidence

None.

#### L8

```text
A former key resolves to exactly the issue that left it, for a viewer who can open its current board, and to nothing for every other viewer and every key no issue ever left.
```

Invariant

Application

crates\/foundry\-store\/src\/issue\_move\.rs find\_issue\_by\_former\_key

##### Treatment

Broad

###### Generator

```text
0 to 6 former-key rows over 2 boards and 2 viewers, with membership of each board present or absent, plus queried keys that are current keys, former keys and never-used keys
```

6 rows\, 256 cases

proptest deterministic default seed\; a failure replays from the printed seed and its shrunk case is pinned as a regression example

###### Must include

```text
a former key of an issue whose current board the viewer cannot open
```

```text
a key no issue ever held
```

```text
a key moved twice, so two former-key rows point at one issue
```

flat rows\, no nesting

```text
proptest shrinks the row list and the queried key; the shrunk case is kept as an example test
```

```text
the test builds the expected answer from the generated rows and memberships by its own lookup and compares it with the read result, including the None cases
```

```text
a hit for a viewer who is not a member of the issue current board, a hit for a never-used key, or the oldest instead of the actual issue when a key was left twice
```

##### Evidence

None.

#### L9

```text
A change row renders under the key its issue held when the row was written, so a move never relabels earlier history: the key comes from issue_change_events.issue_key, never from the issue current project.
```

Invariant

Infrastructure

crates\/foundry\-store\/src\/lib\.rs list\_project\_changes

##### Treatment

Finite

###### Cases

```text
an issue that never moved renders every row under its only key
```

```text
a moved issue renders its pre-move rows under the old key in the source board report and its post-move rows under the new key in the target board report
```

```text
a row backfilled by the former-key migration renders under the key its issue holds today, which is the key it had then for an issue that never moved
```

```text
the carrier has three closed cases, never moved, moved, and backfilled, and the public observation is the rendered report
```

##### Evidence

None.

### Refuted

```text
The same-named target lane can be found by label equality alone, with no tiebreak.
```

```text
Label has no unique constraint per project (0015_project_lanes.sql declares UNIQUE (project_id, slug) only), so label equality can answer with two lanes; the rule needs the lowest-position tiebreak to stay a function, and the slug of the chosen row is what the issue state becomes.
```

```text
A target holding lanes (slug review, label Review) at position 1 and (slug review_2, label Review) at position 3 answers one source label with two lanes; the rule takes position 1.
```

```text
Re-keying can keep the source number when the target holds no issue with that number.
```

```text
next_issue_number is the only allocator; a kept number is never reserved, so a later create on the target hands the same number out again and UNIQUE (project_id, number) aborts that create.
```

```text
Move WEB-7 into a target whose counter stands at 3: the target shows PLAT-7, and the seventh issue filed there later claims PLAT-7 too.
```

```text
The cross-project move can reuse Store::move_cards_to_destination.
```

```text
That writer moves cards inside ONE project; it changes state and position only and never touches project_id or number, and it reads the key prefix of the single project it was given.
```

```text
Calling it with a target lane slug leaves project_id at the source, so fk_issues_lane (project_id, state) rejects the slug and the statement aborts.
```

### Claims

#### C1

```text
A move with no ticked issue, or with a repeated issue, is not representable: BulkMoveSelection is the only input of plan_bulk_move and its smart constructor refuses an empty list and folds repeats.
```

```text
A no-op or duplicate-bearing POST would allocate numbers, write change history and announce a move that did not happen.
```

crates\/foundry\-core\/src\/bulk\_move\.rs

```text
the repeated issue form fields of the move POST, each parsed as i32
```

BulkMoveSelection\:\:try\_new

plan\_bulk\_move\, then foundry\_store\:\:issue\_move\:\:move\_issues\_to\_project

```text
the POST answers the form-error contract message and both boards are unchanged
```

```text
Rust blocks this while the inner field stays private and no Deserialize is derived on the carrier; a crafter who makes the field public, or SQL written outside foundry-store, bypasses it, so the store writer also refuses an empty plan
```

#### C2

```text
A placement naming a lane the target does not own is not representable: LanePlacement is built only by map_lane from the target lane rows and the store writer takes LanePlacement, not a free string.
```

```text
A card would carry a state no lane of its new project owns, which the board cannot render and which fk_issues_lane aborts mid-transaction.
```

crates\/foundry\-core\/src\/bulk\_move\.rs

```text
the source lane slug and the target lane rows read by Store::list_project_lanes
```

map\_lane

foundry\_store\:\:issue\_move\:\:move\_issues\_to\_project

```text
every moved card appears in a lane the target board renders
```

```text
the composite FK fk_issues_lane stays the last line of defence for SQL written outside this writer; a lane deleted between the read and the UPDATE is caught by the FK and the bounded retry, not by the type
```

### States

Admitted

```text
A selection of 1 to 100 issues ticked across any lanes of the source board.
```

crates\/foundry\-core\/src\/bulk\_move\.rs

Admitted

```text
A source lane whose slug the target owns, and a source lane the target lacks, in the same batch.
```

crates\/foundry\-core\/src\/bulk\_move\.rs

Admitted

```text
A target board with exactly one lane, and a target whose counter already passed the source numbers.
```

crates\/foundry\-store\/src\/issue\_move\.rs

Excluded

```text
An empty or repeated-number selection: the smart constructor refuses it.
```

crates\/foundry\-core\/src\/bulk\_move\.rs

Excluded

```text
A moved issue carrying a state no lane of its new project owns: only LanePlacement reaches the writer, and fk_issues_lane is the last guard.
```

crates\/foundry\-store\/src\/issue\_move\.rs

Excluded

```text
A moved issue keeping its source number, or two issues of one batch sharing a number.
```

crates\/foundry\-store\/src\/issue\_move\.rs

Excluded

```text
A move whose target is the current board, or a target the mover is not a member of.
```

crates\/foundry\-services\/src\/issues\.rs

Unknown

```text
Whether the source board live view should drop the moved cards without a reload.
```

product owner

Unknown

```text
Whether the change rows written before a move should follow the issue into the target project report.
```

product owner

Unknown

```text
Whether 100 issues is the right batch bound, and whether a move should be undoable.
```

product owner

Unknown

```text
Whether a former key should stay reachable forever or expire, and whether an issue moved repeatedly should list every former key in its history header.
```

product owner

Unknown

```text
E2 attachment observation: no design surface renders an attachment list on the board or in the report, so that an attachment travelled with its issue is observable only through the issue page download; declared for the capture owner, with no design change proposed.
```

acceptance designer

### Models

Quint

docs\/feature\/bulk\-move\-issues\/design\/bulk\_move\_issues\.qnt

##### Properties

everyIssueNumberIsUniqueInItsProject

Invariant

```text
No two issues of one project ever hold the same number, including after a move and a concurrent create on the target.
```

UNIQUE \(project\_id\, number\) with the block allocation in move\_issues\_to\_project

crates\/foundry\-store\/src\/issue\_move\.rs

everyIssueSitsInALaneOfItsOwnProject

Invariant

```text
Every issue state is a lane slug its own project owns, at every reachable state.
```

map\_lane plus fk\_issues\_lane

crates\/foundry\-core\/src\/bulk\_move\.rs

aMoveIsAllOrNothing

Invariant

```text
A batch that reports a move has every ticked issue on the target; otherwise it moved nothing.
```

the one transaction of move\_issues\_to\_project

crates\/foundry\-store\/src\/issue\_move\.rs

onlyAMemberOfBothBoardsEverMovesAnIssue

Invariant

```text
Every moved issue was moved by a mover holding membership of the source board and of the target board.
```

resolve\_member\_project called for both boards

crates\/foundry\-services\/src\/issues\.rs\:569

noLockCycleIsEverReached

Invariant

```text
No state has two movers each waiting for a project the other holds, so two concurrent moves of the same pair cannot deadlock.
```

the two live\_projects row locks of one move\, taken in ascending project uuid order\: lock\_live\_project on the source and the allocating UPDATE on the target\, with no row locked shared and then written

crates\/foundry\-store\/src\/issue\_move\.rs

##### Atoms

State

issues

the issues rows \(project\_id\, number\, state\)

crates\/foundry\-store\/migrations\/0001\_init\.sql\:64

None.

State

nextNumber

live\_projects\.next\_issue\_number

crates\/foundry\-store\/src\/lib\.rs\:1990

None.

State

lockOwner

which mover holds a live\_projects row\: FOR KEY SHARE through lock\_live\_project on the source project\, FOR NO KEY UPDATE through the allocating UPDATE on the target project

crates\/foundry\-store\/src\/issue\_move\.rs

```text
one lock acquisition per step; a wait is a state, not a blocking call
```

State

selection

the repeated issue fields of the move POST\, carried as BulkMoveSelection

crates\/foundry\-core\/src\/bulk\_move\.rs

None.

State

movedBy

model\-only\: no runtime symbol records who moved an issue beyond the change\-event actor

docs\/feature\/bulk\-move\-issues\/design\/bulk\_move\_issues\.qnt

None.

Action

commitMove

one call of move\_issues\_to\_project that commits

crates\/foundry\-store\/src\/issue\_move\.rs

```text
one transaction: both locks held, block allocated, every issue updated, events and outbox written, commit
```

Action

fileIssue

one concurrent insert\_issue\_with\_outbox on the target board

crates\/foundry\-store\/src\/lib\.rs\:1918

```text
one transaction allocating one number
```

##### Assumptions

```text
Two boards, two movers and at most one concurrent single-issue create; no network, process or storage failure is modelled.
```

```text
Each action is atomic: a commit writes every row of a batch or none, which is what the single transaction buys.
```

```text
The lane set and the membership of each board are constant while a move runs; a lane deleted mid-move is handled by the design bounded retry, outside the model.
```

```text
Numbers are unbounded integers; the INTEGER range and the 100-issue cap are outside the model.
```

```text
Locks are taken one at a time in the total project order, which is how the runtime orders lock_live_project by project uuid.
```

##### Mutants

###### N6

```text
The plan keeps each source number instead of taking one from the allocated block.
```

###### Kills

everyIssueNumberIsUniqueInItsProject

###### N7

```text
map_lane returns the source lane unconditionally instead of falling back to the first lane.
```

###### Kills

everyIssueSitsInALaneOfItsOwnProject

###### N8

```text
The commit moves only the lowest-numbered ticked issue while still reporting the whole batch.
```

###### Kills

aMoveIsAllOrNothing

###### N9

```text
The commit drops the target-side membership guard.
```

###### Kills

onlyAMemberOfBothBoardsEverMovesAnIssue

###### N10

```text
Locks are taken in request order (source then target) instead of the total project order.
```

###### Kills

noLockCycleIsEverReached

### Closure

```text
the bulk move of ticked issues from one board to another
```

Safety

Pass

DesignedNotBuilt

```text
Five Quint invariants executed by simulation with no violation, each killed by its own mutant: number uniqueness per project under a concurrent create, every issue in a lane its own project owns, all-or-nothing batches, membership of both boards for every move, and no lock wait cycle. Three of the five also completed the symbolic pass.
```

##### Evidence

docs\/feature\/bulk\-move\-issues\/design\/bulk\_move\_issues\.qnt

docs\/feature\/bulk\-move\-issues\/design\/verification\-receipt\.md

```text
the bulk move of ticked issues from one board to another
```

Inhabitation

Pass

DesignedNotBuilt

```text
An intended move is constructible from admitted input: repeated issue fields to BulkMoveSelection::try_new, with the target lane rows to plan_bulk_move, into Store::move_issues_to_project, and the model reaches commitMove in its traces.
```

##### Evidence

docs\/feature\/bulk\-move\-issues\/design\/bulk\_move\_issues\.qnt

```text
the bulk move of ticked issues from one board to another
```

PublicReachability

Pass

DesignedNotBuilt

```text
Acyclic path from the public port: POST /team/{team_slug}/project/{project_slug}/issues/move at crates/foundry-app/src/issue_move.rs (Create) to foundry_services::issues::move_issues_to_project at crates/foundry-services/src/issues.rs (Extend) to foundry_store::issue_move::move_issues_to_project at crates/foundry-store/src/issue_move.rs (Create), observed back through GET /team/{team_slug}/project/{project_slug} at crates/foundry-app/src/projects.rs:238 and the issue history page.
```

##### Evidence

docs\/feature\/bulk\-move\-issues\/design\/verification\-receipt\.md

```text
the bulk move of ticked issues from one board to another
```

Liveness

Pass

DesignedNotBuilt

```text
No liveness claim: the move is one bounded synchronous transaction the mover request completes, so no eventual-progress promise and no fairness assumption exist. The one progress hazard, two concurrent moves of the same pair waiting on each other, is excluded as the safety invariant noLockCycleIsEverReached, killed by its mutant.
```

##### Evidence

docs\/feature\/bulk\-move\-issues\/design\/verification\-receipt\.md

### Risks

#### Y1

Stressor

```text
Negates the constant-lane-set assumption: a lane of the target is deleted while the move runs.
```

```text
Nothing half-applied; the batch either lands in lanes the target owns or not at all.
```

```text
One retry re-resolving the target lane rows, then an honest 500 and an unchanged pair of boards.
```

```text
A card stranded with a state no lane owns, or part of the batch committed.
```

```text
The composite FK fk_issues_lane plus one transaction.
```

crates\/foundry\-store\/src\/issue\_move\.rs

#### Y2

Stressor

```text
Negates the constant-membership assumption: the mover loses membership of the target between the picker render and the POST.
```

```text
The server re-resolves both boards, so a stale offer cannot move anything.
```

```text
The uniform not-found answer on a stale option.
```

```text
A move executed on the strength of a rendered option.
```

```text
The server-side gate, never the rendered picker.
```

crates\/foundry\-services\/src\/issues\.rs

#### Y3

Stressor

```text
Negates the atomic-commit assumption: the process dies between the first UPDATE and the commit.
```

```text
Postgres rolls back; boards, counter, history and outbox are untouched.
```

```text
A failed request the mover can repeat.
```

```text
Issues visible on both boards, or numbers consumed with no issue holding them.
```

```text
One transaction with the allocation inside it.
```

crates\/foundry\-store\/src\/issue\_move\.rs

#### Y4

SinglePointOfFailure

```text
live_projects.next_issue_number is the one allocator of every board: a 100-issue move holds that row lock for the whole transaction, queueing every create and move on the target.
```

```text
Number uniqueness and the key format.
```

```text
Serialised waits on that board while a batch commits.
```

```text
A batch large enough to hold the allocator indefinitely, or an allocation outside the lock.
```

```text
The 100-issue cap plus the block allocation in one statement.
```

crates\/foundry\-store\/src\/issue\_move\.rs

#### Y5

Bypass

```text
Outside writers: the admin CLI, raw SQL or a future API route could UPDATE issues.project_id directly, skipping the re-key, the history row and the announcement.
```

```text
The one-writer rule: issues, change events and outbox stay foundry-store only.
```

```text
Nothing: such a write is a defect, not a degradation.
```

```text
A second cross-project mover outside crates/foundry-store/src/issue_move.rs.
```

```text
check-arch project-lifecycle-write-guard and store-natural-key-scoped over the new writer.
```

xtask\/src\/check\_arch\.rs

#### Y6

Bypass

```text
Consumers deserialize the outbox payload by field name, so EventPayload silently ignores from_project_id and a source-board listener keeps a card that has left.
```

```text
The target board updates live and the data is correct on any reload.
```

```text
A stale card on the source board until that page reloads.
```

```text
Announcing the move as a deletion, which would tell integrations the issue is gone.
```

```text
The reload path, and the product Unknown about live source-board removal.
```

product owner

#### Y7

Stressor

```text
Second stressor set, not used to derive the design: the mover double-submits the move form, so two identical POSTs race.
```

```text
The second POST finds the issues no longer on the source board and refuses the whole batch.
```

```text
The uniform not-found answer for the loser.
```

```text
A second block allocation or a second history row for the same issues.
```

```text
The source-home guard inside the transaction, under the row locks.
```

crates\/foundry\-store\/src\/issue\_move\.rs

#### Y8

Stressor

```text
Second stressor set: the target counter sits near the INTEGER ceiling, or a hand-crafted POST names a board of another workspace.
```

```text
A checked add refuses the allocation, and both boards resolve under the acting workspace only.
```

```text
A refusal naming the exhausted board; the uniform not-found answer for a foreign board.
```

```text
A wrapped or negative number, and any cross-workspace move.
```

```text
The checked add plus ActingWorkspace scoping.
```

crates\/foundry\-app\/src\/issue\_move\.rs

#### Y9

Stressor

```text
Negates the one-move assumption: an issue is moved A to B to A, so two former-key rows exist and one of them names the board the issue is on again.
```

```text
The read answers the issue current home, whichever row matched.
```

```text
The old address of a key the issue holds again resolves on the board itself, before the former-key branch runs.
```

```text
A pointer that redirects an address to itself, or a former-key row kept for a key the issue holds again.
```

```text
The board resolve runs first and the move deletes the former-key row whose key the issue takes back.
```

crates\/foundry\-store\/src\/issue\_move\.rs

### Architectural tests

#### T1

```text
Every foundry-store writer of issues holds lock_live_project on its transaction before its first write, and every query filtering on a slug, key prefix or number also compares workspace_id, team_id or project_id; the new cross-project writer holds both project locks.
```

xtask\/src\/check\_arch\.rs

```text
scripts/test-in-lima.sh env CARGO_BUILD_JOBS=4 cargo xtask check-arch
```

#### T2

```text
No source under crates/foundry-app/src outside instance_admin.rs names a workspace-wide project read, no app or api source carries a static lane list, and no board script registers a keydown listener, so the picker stays member-scoped, the mapping stays lane-row driven and board-select.js stays click-only.
```

xtask\/src\/check\_arch\.rs

```text
scripts/test-in-lima.sh env CARGO_BUILD_JOBS=4 cargo xtask check-arch
```

### Contract tests

#### T3

```text
The IssueUpdated row the move writes decodes in the realtime consumer: the added from_project_id and from_key are ignored, schema_version stays 1, and the card the target board receives carries the new key and the mapped lane.
```

the IssueUpdated outbox payload

crates\/foundry\-store\/src\/issue\_move\.rs

crates\/foundry\-realtime\/src\/lib\.rs\:67

```text
the real payload row read from outbox and decoded by EventPayload yields the new key, the mapped lane and from_state, with no decode error
```

crates\/foundry\-store\/tests\/issue\_move\_outbox\.rs

```text
scripts/test-in-lima.sh env CARGO_BUILD_JOBS=4 cargo test -p foundry-store --test issue_move_outbox
```

## Slices

### S1

#### Targets

crates\/foundry\-core\/src\/bulk\_move\.rs

Create

```text
BulkMoveSelection, LanePlacement, BulkMovePlan, MoveRefusal and the pure plan_bulk_move and map_lane.
```

crates\/foundry\-core\/src\/lib\.rs

Extend

```text
Declares the bulk_move module.
```

crates\/foundry\-store\/src\/issue\_move\.rs

Create

```text
The one transaction: both project locks in uuid order, row resolution FOR UPDATE, block allocation, one UPDATE per issue, change events, outbox rows, bounded retry.
```

crates\/foundry\-store\/src\/lib\.rs

Extend

```text
Declares pub mod issue_move.
```

crates\/foundry\-store\/src\/lanes\.rs

Extend

```text
Extract the destination position and emit helper the in-board mover already owns, so the new writer shares it instead of copying it.
```

crates\/foundry\-services\/src\/issues\.rs

Extend

```text
move_issues_to_project: resolve both boards through the membership gate, read the target lanes, call the store writer.
```

crates\/foundry\-app\/src\/issue\_move\.rs

Create

```text
POST handler: CSRF, form parse into the selection carrier, answer rendering.
```

crates\/foundry\-app\/src\/lib\.rs

Extend

```text
Registers the move route and the module.
```

crates\/foundry\-app\/src\/projects\.rs

Extend

```text
The board page builds the select-mode context and the move target options from the member-scoped list.
```

crates\/foundry\-app\/src\/views\.rs

Extend

```text
BoardPage gains the select-mode and move-target fields.
```

crates\/foundry\-app\/templates\/board\.html

Extend

```text
Select-mode toggle plus the move form holding the picker and the submit.
```

crates\/foundry\-app\/templates\/partials\/board\_columns\.html

Extend

```text
Columns render inside the move form.
```

crates\/foundry\-app\/templates\/partials\/issue\_card\.html

Extend

```text
Each card carries a hidden tick box named issue with its number.
```

crates\/foundry\-app\/static\/js\/board\-select\.js

Create

```text
Click-only toggle flipping the hidden attribute; no keydown listener.
```

xtask\/src\/check\_arch\.rs

Extend

```text
pre-paint gold table gains board-select.js among the deferred head scripts
```

crates\/foundry\-app\/templates\/base\.html

Extend

```text
the document shell loads board-select.js with defer, so it stays off the render-blocking path
```

crates\/foundry\-store\/migrations\/0039\_issue\_former\_keys\.sql

Create

```text
issue_former_keys table plus issue_change_events.issue_key with its backfill
```

crates\/foundry\-app\/src\/keyboard\.rs

Extend

```text
board search resolves a key no issue on this board holds through the former-key read
```

crates\/foundry\-app\/src\/comments\.rs

Extend

```text
The old issue address is registered to comments::show_issue, so the pointer to the new home lives there
```

crates\/foundry\-app\/templates\/partials\/search\_results\.html

Extend

```text
The search result fragment renders the former-key pointer row
```

crates\/foundry\-store\/tests\/issue\_former\_keys\.rs

Create

```text
Store-level tests of the former-key read and the history carrier
```

crates\/foundry\-acceptance\/tests\/features\/bulk\-move\-issues\-01\-move\.feature

#### Verification

```text
scripts/test-in-lima.sh env FOUNDRY_ACCEPTANCE_TAGS=bulk-move-01 CARGO_BUILD_JOBS=4 cargo test -p foundry-acceptance --release --test acceptance
scripts/test-in-lima.sh env CARGO_BUILD_JOBS=4 cargo test -p foundry-core --lib bulk_move
scripts/test-in-lima.sh env CARGO_BUILD_JOBS=4 cargo test -p foundry-store --test issue_move
scripts/test-in-lima.sh env CARGO_BUILD_JOBS=4 cargo xtask check-arch
scripts/test-in-lima.sh env FOUNDRY_ACCEPTANCE_TAGS=blm CARGO_BUILD_JOBS=4 cargo test -p foundry-acceptance --release --test acceptance
scripts/test-in-lima.sh env CARGO_BUILD_JOBS=4 cargo test -p foundry-store --release --test issue_former_keys
scripts/test-in-lima.sh env FOUNDRY_ACCEPTANCE_TAGS=issue-change-history CARGO_BUILD_JOBS=4 cargo test -p foundry-acceptance --release --test acceptance
scripts/test-in-lima.sh env CARGO_BUILD_JOBS=4 cargo test -p foundry-app --lib
```

#### Supports

crates\/foundry\-acceptance\/src\/steps\/feature\_bulk\_move\_issues\.rs

crates\/foundry\-acceptance\/src\/lib\.rs

crates\/foundry\-acceptance\/tests\/acceptance\.rs

#### Public oracle

```text
Signed in as a member of both the Web board and the Platform board, GET /team/web-team/project/web, read the Move to picker option value for Platform, then POST /team/web-team/project/web/issues/move with _csrf, issue=1, issue=2, issue=3 and that target value, where WEB-1 and WEB-2 sit in a lane whose label Platform also carries and WEB-3 sits in a lane no Platform label matches.
```

```text
A 303 to the Platform board. The Platform board shows three cards keyed with the Platform prefix and the next three free numbers in source number order, the first two in the Platform lane whose label is byte-equal to the label of the lane they left and the third in Platform first lane, each appended at the bottom of its lane with the cards already there keeping their order. The Web board shows none of the three. Each moved issue change history shows one project row naming the source board and the old key, with the new key as its new value, and the re-laned issue also shows one status row.
```

```text
A Platform card that kept a Web number, two moved issues sharing a number, a card in a lane Platform does not own, a card placed by a case-insensitive or slug match instead of byte-equal labels, only part of the ticked set moved, or a missing project history row.
```

##### Promises

P1

#### Prefactoring

```text
L4 extract: lift the destination position arithmetic and the per-card IssueUpdated plus change-event emit out of Store::move_cards_to_destination into a private helper of foundry-store, called by the in-board mover unchanged, so the new cross-project writer shares it instead of copying it (it makes the new writer a thin caller).
```

```text
The lane-delete MOVE fate behaviour: the same cards, positions, status events and outbox rows as today.
```

crates\/foundry\-acceptance\/tests\/features\/board\-lane\-management\.feature

##### Verification

```text
scripts/test-in-lima.sh env FOUNDRY_ACCEPTANCE_TAGS=blm CARGO_BUILD_JOBS=4 cargo test -p foundry-acceptance --release --test acceptance
```

#### Records

##### Decisions

None.

##### Constraints

None.

##### Reuse

move\_cards\_to\_destination

crates\/foundry\-store\/src\/lanes\.rs\:303

Reuse

```text
Its emit shape (one IssueUpdated payload plus one record_issue_change row per card, positions from the destination occupied count) is the template the new cross-project writer follows; it cannot move an issue itself because it never changes project_id or number.
```

insert\_issue\_with\_outbox

crates\/foundry\-store\/src\/lib\.rs\:1918

Reuse

```text
Supplies the number allocation rule (UPDATE live_projects RETURNING next_issue_number - 1 under the row lock, which is also the live-project write guard) and the bounded one-retry envelope on a lane FK violation; the move allocates a block of N the same way.
```

record\_issue\_change

crates\/foundry\-store\/src\/lib\.rs\:2338

Reuse

```text
The one change-event writer; the move writes its project row and its conditional status row through it, on its own transaction.
```

list\_project\_lanes

crates\/foundry\-store\/src\/lanes\.rs\:116

Reuse

```text
The target lane rows in board order come from this read, so the mapping never names a static lane list.
```

list\_projects\_for\_workspace

crates\/foundry\-store\/src\/lib\.rs\:1075

Reuse

```text
The one member-scoped project list; the Move to picker is built from it alone, which is what keeps an unwritable board off the offer.
```

bulk\_move

crates\/foundry\-core\/src\/bulk\_move\.rs\:1

CreateNew

```text
No existing owner holds a selection carrier, a lane placement choice or a block re-key plan; foundry-core is the pure crate every layer already depends on and has proptest as a dev dependency.
```

issue\_move

crates\/foundry\-store\/src\/issue\_move\.rs\:1

CreateNew

```text
The cross-project transaction is a new writer: no shipped store function locks two projects, allocates a block or changes an issue home; issue_delete.rs is the precedent for a one-primitive module.
```

resolve\_member\_project

crates\/foundry\-services\/src\/issues\.rs\:569

Reuse

```text
The membership gate; the move calls it once for the source and once for the target, so membership stays the single write right.
```

build\_board\_page

crates\/foundry\-app\/src\/projects\.rs\:871

Extend

```text
The board view model gains the select-mode toggle and the move target options; the page builder is the one place that already assembles that context.
```

lane\_slug

crates\/foundry\-core\/src\/lib\.rs\:375

Extend

```text
The pure crate gains the bulk_move module declaration beside the shipped lane and name rules; lane_slug stays the one slug minting rule the mapping relies on.
```

move\_issues

crates\/foundry\-app\/src\/issue\_move\.rs\:1

CreateNew

```text
No shipped handler owns a bulk form post over issues; issues.rs and lanes.rs own single-issue and lane posts, so a new handler module keeps one responsibility per file.
```

submit\_create

crates\/foundry\-app\/src\/lib\.rs\:609

Extend

```text
The one router; the move route is registered beside the shipped project posts.
```

BoardPage

crates\/foundry\-app\/src\/views\.rs\:665

Extend

```text
The one board view model; it gains the select-mode and move-target fields rather than a second page struct.
```

board\-actions

crates\/foundry\-app\/templates\/board\.html\:5

Extend

```text
Reuses the shipped board-actions row and button secondary rules for the toggle and the picker, so the content-hashed stylesheet keeps its name.
```

column

crates\/foundry\-app\/templates\/partials\/board\_columns\.html\:45

Extend

```text
The one columns partial both the full page and the out-of-band refresh render, so the tick boxes appear identically on both.
```

issue\-card

crates\/foundry\-app\/templates\/partials\/issue\_card\.html\:1

Extend

```text
The one card partial; the tick box belongs inside the card markup every surface shares.
```

board\-select

crates\/foundry\-app\/static\/js\/board\-select\.js\:1

CreateNew

```text
board-dnd.js and board-lane-dnd.js own drag and lane posts; the select-mode toggle is a separate click-only script, and no shipped script reveals hidden controls.
```

check\_pre\_paint\_scripts\_are\_render\_blocking

xtask\/src\/check\_arch\.rs\:1950

Extend

```text
The one owner of the head-script law; its gold table is where a new deferred script is declared, not a second check.
```

stylesheet

crates\/foundry\-app\/templates\/base\.html\:73

Extend

```text
The one document shell that loads every page script; board-select.js joins the deferred list beside the shipped board scripts.
```

issue\_former\_keys

crates\/foundry\-store\/migrations\/0039\_issue\_former\_keys\.sql\:1

CreateNew

```text
No shipped table or column holds a key an issue left; change-event text is prose, not a key index, and parsing it would make search depend on copy.
```

search\_issues

crates\/foundry\-app\/src\/keyboard\.rs\:218

Extend

```text
The one board search handler and its pure filter_matches; the former-key branch joins it rather than adding a second search surface.
```

show\_issue

crates\/foundry\-app\/src\/comments\.rs\:58

Extend

```text
The one handler the old issue address resolves to; its member-issue resolve becomes resolve_member_issue_or_pointer rather than a second route answering the same address.
```

search

crates\/foundry\-app\/templates\/partials\/search\_results\.html\:1

Extend

```text
The one search result fragment; the pointer row joins it instead of a second result surface.
```

find\_issue\_by\_former\_key

crates\/foundry\-store\/tests\/issue\_former\_keys\.rs\:1

CreateNew

```text
No shipped store test covers a former key or the history carrier; the two new laws need their own store-level test file.
```

##### Impact

store module

crates\/foundry\-store\/src\/issue\_move\.rs\:1

Changed

```text
New one-transaction cross-project mover.
```

crate module list

crates\/foundry\-store\/src\/lib\.rs\:1

Changed

```text
Declares pub mod issue_move.
```

domain module

crates\/foundry\-core\/src\/bulk\_move\.rs\:1

Changed

```text
New carriers and the pure plan.
```

use case

crates\/foundry\-services\/src\/issues\.rs\:504

Changed

```text
Adds move_issues_to_project beside delete_issue, reusing the same resolve preamble.
```

route handler

crates\/foundry\-app\/src\/issue\_move\.rs\:1

Changed

```text
New POST handler for the move form.
```

router and module list

crates\/foundry\-app\/src\/lib\.rs\:609

Changed

```text
Registers the move route and the new module.
```

view\-model struct

crates\/foundry\-app\/src\/views\.rs\:665

Migrated

```text
BoardPage gains the select-mode and move-target fields its template reads.
```

page template

crates\/foundry\-app\/templates\/board\.html\:4

Migrated

```text
Carries the select-mode toggle and the move form with the picker.
```

columns partial

crates\/foundry\-app\/templates\/partials\/board\_columns\.html\:45

Migrated

```text
Each card renders a hidden tick box inside the move form, and the out-of-band refresh renders the same markup.
```

card partial

crates\/foundry\-app\/templates\/partials\/issue\_card\.html\:1

Migrated

```text
Holds the tick box keyed by the issue number.
```

static script

crates\/foundry\-app\/static\/js\/board\-select\.js\:1

Changed

```text
Click-only toggle that flips the hidden attribute; no keydown listener.
```

existing in\-board mover

crates\/foundry\-store\/src\/lanes\.rs\:303

UnchangedCompatible

```text
Keeps its behaviour; only the shared position and emit helper it already owns is extracted.
```

crate module list

crates\/foundry\-core\/src\/lib\.rs\:375

Changed

```text
Declares the bulk_move module.
```

board page builder

crates\/foundry\-app\/src\/projects\.rs\:871

Changed

```text
Builds the select-mode context and the move target options.
```

architecture gate

xtask\/src\/check\_arch\.rs\:1950

Changed

```text
The pre-paint gold table pins the shipped head on both sides and names board-select.js as deferred.
```

document shell template

crates\/foundry\-app\/templates\/base\.html\:73

Changed

```text
Loads board-select.js with defer.
```

migration

crates\/foundry\-store\/migrations\/0039\_issue\_former\_keys\.sql\:1

Changed

```text
Adds the former-key table and the change-row key column with its backfill.
```

search handler

crates\/foundry\-app\/src\/keyboard\.rs\:218

Changed

```text
Former-key branch and the pointer row.
```

issue address handler

crates\/foundry\-app\/src\/comments\.rs\:58

Changed

```text
Answers a 303 pointer where it answered a bare not-found.
```

change report query

crates\/foundry\-store\/src\/lib\.rs\:2434

Migrated

```text
Reads e.issue_key instead of composing the key from the issue current project.
```

search result fragment

crates\/foundry\-app\/templates\/partials\/search\_results\.html\:1

Migrated

```text
Renders the former-key pointer row beside ordinary matches.
```

store test

crates\/foundry\-store\/tests\/issue\_former\_keys\.rs\:1

Changed

```text
New store-level tests for the former-key read and the history carrier.
```

##### Agreement

the IssueUpdated outbox payload \(issue\_id\, project\_id\, workspace\_id\, number\, key\, state\, from\_state\, author\_id\)

crates\/foundry\-store\/src\/lanes\.rs\:332

Producer

UnchangedCompatible

```text
The in-board mover keeps its payload exactly.
```

the IssueUpdated outbox payload \(issue\_id\, project\_id\, workspace\_id\, number\, key\, state\, from\_state\, author\_id\)

crates\/foundry\-store\/src\/issue\_move\.rs\:1

Producer

Migrated

```text
Adds from_project_id and from_key beside the shipped fields; project_id, number and key name the new home.
```

the IssueUpdated outbox payload \(issue\_id\, project\_id\, workspace\_id\, number\, key\, state\, from\_state\, author\_id\)

crates\/foundry\-realtime\/src\/lib\.rs\:67

Consumer

UnchangedCompatible

```text
EventPayload ignores fields it does not declare, so schema_version stays 1 and the listener needs no change.
```

the issue\_change\_events row shape \(field\, old\_value\, new\_value\)

crates\/foundry\-store\/src\/lib\.rs\:2338

Producer

UnchangedCompatible

```text
The move writes through the shipped writer; only a new field value, project, appears.
```

the issue\_change\_events row shape \(field\, old\_value\, new\_value\)

crates\/foundry\-app\/templates\/report\.html\:6

Consumer

UnchangedCompatible

```text
The report renders field, old and new as text, so the project row needs no template change.
```

the BoardPage fields board\.html reads

crates\/foundry\-app\/src\/views\.rs\:665

Producer

Migrated

```text
Adds the select-mode and move-target fields.
```

the BoardPage fields board\.html reads

crates\/foundry\-app\/templates\/board\.html\:4

Consumer

Migrated

```text
Reads the new fields; the out-of-band columns refresh renders the same partial.
```

the issue\_change\_events row shape \(field\, old\_value\, new\_value\)

crates\/foundry\-store\/src\/lib\.rs\:2434

Consumer

Migrated

```text
The project change report reads the new issue_key column instead of composing the key from the issue current project.
```

##### Not applicable

None.

##### Boundaries

None.

##### Observations

None.

##### Equality

None.

##### Constructors

None.

##### Laws

None.

##### Refuted

None.

##### Claims

None.

##### States

None.

##### Models

None.

##### Closure

None.

##### Risks

None.

##### Architectural tests

None.

##### Contract tests

None.

### S2

#### Targets

crates\/foundry\-services\/src\/issues\.rs

Extend

```text
Both-sides membership gate decided before the transaction opens; every addressing refusal is NotFound.
```

crates\/foundry\-app\/src\/issue\_move\.rs

Extend

```text
Refusal mapping: NotFound to the uniform page, validation refusals to the form-error contract.
```

crates\/foundry\-app\/src\/projects\.rs

Extend

```text
The offer excludes the current board and says in words when there is no other board.
```

crates\/foundry\-core\/src\/bulk\_move\.rs

Extend

```text
The MoveRefusal reasons the gate and the handler carry.
```

crates\/foundry\-app\/templates\/board\.html

Extend

```text
Renders the empty-offer state in place of the picker.
```

crates\/foundry\-acceptance\/tests\/features\/bulk\-move\-issues\-02\-rights\.feature

#### Verification

```text
scripts/test-in-lima.sh env FOUNDRY_ACCEPTANCE_TAGS=bulk-move-02 CARGO_BUILD_JOBS=4 cargo test -p foundry-acceptance --release --test acceptance
scripts/test-in-lima.sh env CARGO_BUILD_JOBS=4 cargo test -p foundry-app --lib move_target_options
scripts/test-in-lima.sh env CARGO_BUILD_JOBS=4 cargo test -p foundry-services --lib move_issues
scripts/test-in-lima.sh env CARGO_BUILD_JOBS=4 cargo xtask check-arch
```

#### Supports

crates\/foundry\-acceptance\/src\/steps\/feature\_bulk\_move\_issues\.rs

crates\/foundry\-acceptance\/src\/lib\.rs

crates\/foundry\-acceptance\/tests\/acceptance\.rs

#### Public oracle

```text
Signed in as a member of the Web board only, GET /team/web-team/project/web and read the Move to picker; then POST /team/web-team/project/web/issues/move with _csrf, issue=1 and target=platform-team/platform, the board the mover cannot write; then POST the same form with target=web-team/web.
```

```text
The picker offers no Platform option and the page names no Platform board anywhere. The first POST answers the same uniform not-found page a never-existed board gets, byte for byte. The second POST answers the form-error contract message for a same-board target. WEB-1 is still on the Web board in its lane, Platform has no new card, no change-history row exists for either attempt, and no outbox row was written.
```

```text
An offered option for a board the mover cannot write, a refusal that names the target or differs from the never-existed answer, or any issue, history or outbox row written by a refused POST.
```

##### Promises

P2

#### Prefactoring

None.

#### Records

##### Decisions

None.

##### Constraints

None.

##### Reuse

build\_board\_page

crates\/foundry\-app\/src\/projects\.rs\:871

Extend

```text
The one builder of the board context; its target offering, created in S1, gains the exclusion of the current board and the empty-offer copy, still fed by the member-scoped list alone.
```

resource\_not\_found\_page

crates\/foundry\-app\/src\/projects\.rs\:238

Reuse

```text
The one uniform refusal page; an unwritable target answers exactly it, so a reach cannot enumerate boards.
```

project\_switcher\_options

crates\/foundry\-app\/src\/project\_switcher\.rs\:1

Reuse

```text
Consulted owner of the same member-scoped offering rule (ADR-004); the move picker follows it instead of inventing a second visibility rule.
```

delete\_issue

crates\/foundry\-services\/src\/issues\.rs\:504

Extend

```text
The use-case module whose resolve preamble already makes a foreign, absent or gone issue indistinguishable; the move gate follows it for both boards.
```

move\_issues

crates\/foundry\-app\/src\/issue\_move\.rs\:1

CreateNew

```text
S1 creates this handler and S2 adds its refusal arms; the module does not exist yet, so there is no shipped owner to extend and no other handler owns a bulk form post.
```

MoveRefusal

crates\/foundry\-core\/src\/bulk\_move\.rs\:1

CreateNew

```text
S1 creates this module and S2 adds the refusal reasons to it; no shipped type carries a move refusal, and the reasons belong with the carriers that produce them.
```

board\-actions

crates\/foundry\-app\/templates\/board\.html\:5

Extend

```text
The picker region renders its no-other-board state in words, as the shipped switcher does.
```

##### Impact

use case gate

crates\/foundry\-services\/src\/issues\.rs\:504

Changed

```text
Both boards are re-resolved through the membership gate before any write, so a stale or hand-crafted target refuses.
```

route handler

crates\/foundry\-app\/src\/issue\_move\.rs\:1

Changed

```text
Maps NotFound to the uniform page and the validation refusals to the form-error contract.
```

board page builder

crates\/foundry\-app\/src\/projects\.rs\:871

Changed

```text
Excludes the current board from the offer and renders the no-other-board state in words.
```

domain refusal reasons

crates\/foundry\-core\/src\/bulk\_move\.rs\:1

Changed

```text
MoveRefusal carries NotOffered, SameBoard, EmptySelection, TooMany, IssueGone and NumbersExhausted.
```

member\-scoped read

crates\/foundry\-store\/src\/lib\.rs\:1075

UnchangedCompatible

```text
The picker consumes the shipped row tuple unchanged.
```

page template

crates\/foundry\-app\/templates\/board\.html\:5

Migrated

```text
Renders the empty-offer state in place of the picker.
```

##### Agreement

the list\_projects\_for\_workspace row tuple \(team\_slug\, project\_slug\, name\, key\_prefix\)

crates\/foundry\-store\/src\/lib\.rs\:1075

Producer

UnchangedCompatible

```text
No column added or reordered.
```

the list\_projects\_for\_workspace row tuple \(team\_slug\, project\_slug\, name\, key\_prefix\)

crates\/foundry\-app\/src\/projects\.rs\:871

Consumer

UnchangedCompatible

```text
The picker reads the same four fields the switcher reads.
```

the list\_projects\_for\_workspace row tuple \(team\_slug\, project\_slug\, name\, key\_prefix\)

crates\/foundry\-app\/src\/nav\.rs\:343

Consumer

UnchangedCompatible

```text
The rail keeps reading it unchanged.
```

##### Not applicable

prefactoring

```text
The slice only adds a gate arm, a refusal mapping and an exclusion to the offering S1 creates; no shipped structure needs a preserving move first, and S1 already lifted the one shared store helper.
```

##### Boundaries

None.

##### Observations

None.

##### Equality

None.

##### Constructors

None.

##### Laws

None.

##### Refuted

None.

##### Claims

None.

##### States

None.

##### Models

None.

##### Closure

None.

##### Risks

None.

##### Architectural tests

None.

##### Contract tests

None.

## ADRs

- 005 Cross\-board move re\-keys from a fresh block — Proposed
