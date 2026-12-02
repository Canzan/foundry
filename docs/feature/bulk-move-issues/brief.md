# Product brief: bulk\-move\-issues

## Request

```text
Add a bulk move issue that will allow someone to move tasks from one board to another board. Owner decisions: moved issues land in the target board's same-named lane when one exists, otherwise its first lane; selection is a select mode on the board (tick issues across lanes, then Move to... with a project picker). Forced by the model: issues are renumbered under the target project's key prefix; the mover needs rights on both boards.
```

## Work

M

```text
Bulk move issues across boards
```

### Rework

None.

## Promises

### P1

Outcome

```text
From a board's select mode, a member moves the ticked issues to another board they can open; the issues leave this board, appear on the target board re-keyed under its prefix, and land in the target's same-named lane or else its first lane
```

### P2

Outcome

```text
A board the mover cannot write to is never offered as a move target, and a move that would exceed the mover's rights changes nothing
```

## Scope

```text
Board select mode, a Move to picker of writable target boards, the cross-project move with re-keying and lane mapping, and the change-history record of the move
```

```text
Moving issues within one board (drag already exists), merging or splitting projects, bulk edits other than move, and undo
```

## Decisions

```text
A move carries the whole issue: title, description, comments and attachments travel with it; nothing is dropped or duplicated.
```

#### Status

Confirmed


```text
A moved issue records its origin: its history names the source board and the old key (e.g. was AUTH-9 on Sandbox), so a holder of the old key can find it.
```

#### Status

Confirmed


```text
Same-named lane means exact name equality with the lane the issue left; any other case (different case, spacing, renamed) falls back to the target's first lane.
```

#### Status

Confirmed


```text
Moved issues append to the end of the target lane, keeping the relative order they held on the source board.
```

#### Status

Confirmed


```text
A refused move tells the member plainly that nothing was moved; silence is not a refusal.
```

#### Status

Confirmed


```text
Old-key reachability, refined after EXAMINE: searching for a moved issue's former key finds the issue under its new key; the source board's change report keeps its pre-move rows under the key the issue had then (history is never relabeled); and the old issue address answers a pointer to the new home for a viewer who can open the issue's current board, while any other viewer keeps the uniform not-found.
```

#### Status

Confirmed


```text
Refusal copy names the real cause: moving issues to the board they are already on is refused as exactly that, never as advice to pick a different board from a list that may be empty. The uniform not-found for unoffered targets stays: through the real pages an unwritable board is never offered, so the clear-refusal promise binds the reachable refusals.
```

#### Status

Confirmed


## Journey

```text
The three issues leave her board and appear on Platform, re-keyed, in the matching or first lane
```

```text
relieved
```

## Slices

### S1

```text
Selected issues move to the chosen board, re-keyed, into the matching or first lane
```

#### Promises

P1

#### Depends on

None.

#### Slice work

None.

### S2

```text
Unwritable boards are not offered and an over-reach move changes nothing
```

#### Promises

P2

#### Depends on

None.

#### Slice work

None.
