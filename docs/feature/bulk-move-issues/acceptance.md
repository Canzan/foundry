# Acceptance brief: bulk\-move\-issues

## Slices

### S1

##### Covers

P1

```text
A member of both boards ticks three issues that sit in two different lists of the first board and submits that board's Move to form naming the second board
```

```text
She is sent to the second board, which shows three cards keyed under that board's prefix with the next three numbers it had not handed out, and no card on it keeps a key from the board she moved them from
```

```text
Her three issues are on the board she chose, under that board's own keys
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/bulk\-move\-issues\-01\-move\.feature \:\: The ticked issues arrive on the chosen board under that board\'s own key

```text
A mover that dropped a card into any list of the target board, including one that does not match the list the card left, still shows these three keys; only the landing-list test pins which list each card reaches
```

###### Obligations

None.

##### Covers

P1

```text
After that move, the member opens the board she moved the three issues off
```

```text
That board shows only the one card she did not tick, and none of the three ticked issues
```

```text
The issues she moved are no longer on the board she cleared, and the one she left alone is untouched
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/bulk\-move\-issues\-01\-move\.feature \:\: The moved issues are gone from the board they left

```text
A mover that sent the three issues to a board other than the one she picked still empties this board; only the arrival test names where they went
```

###### Obligations

None.

##### Covers

P1

```text
After that move, the member opens the board the issues arrived on and reads its two lists top to bottom
```

```text
The list whose name both boards share reads its two original cards, then the two moved issues in the order they had on the board they left; the list the other board did not have reads its two original cards, then the third moved issue
```

```text
Every moved issue sits in the list of the same name, or in the first list when that board has no such list, at the bottom and in the order she had them
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/bulk\-move\-issues\-01\-move\.feature \:\: Each moved issue lands in the list of the same name\, or else in the first list

```text
A mover that treated a list name differing only in case or spacing as the same name still lands these cards correctly, because both boards here name the shared list identically; the pure placement law covers near-miss names
```

###### Obligations


##### Covers

P1

```text
A ticked issue carries a title, a comment and an attached file before the move; after the move the member opens that issue at its new key
```

```text
The page reads the same title and still shows that comment and that file
```

```text
Nothing of the issue is lost on the way: she still reads what it says, what people wrote on it and the file attached to it
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/bulk\-move\-issues\-01\-move\.feature \:\: A moved issue arrives whole

```text
A mover that dropped a second comment or a second file still passes, because the issue here carries exactly one of each and the test reads the named pair
```

###### Obligations

None.

##### Covers

P1

```text
After that move, the member opens the change report of the board the issues arrived on
```

```text
The report holds one line per moved issue naming the board it came from and the key it carried there beside its new key, and shows a changed list only for the issue whose list the new board does not have
```

```text
Somebody holding an old key can read which board the issue came from and which key it carries now
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/bulk\-move\-issues\-01\-move\.feature \:\: The change report says which board each issue came from and under which key

```text
Wording a member cannot follow still passes, because the test reads that the old key and the old board name appear in the line, not that the sentence reads well
```

###### Obligations

None.

##### Covers

P1

```text
A member turns on select mode on a board and ticks cards that sit in different lists, before she moves anything
```

```text
The board shows plainly which cards are ticked and how many, so she can correct the selection before she moves it
```

```text
She can see and correct what she is about to move before she moves it
```

##### Disposition

NotTested

```text
The ticked state appears only after a real click, and no declared surface states how many cards are ticked: the select-mode toggle only hides and reveals the tick boxes, so a served page carries no ticked state and no count. This oracle drives the form through the values the page renders, so it can observe neither. Covering it needs either a declared element that names the selection and its size, or a browser-driven observation; neither is declared for this slice.
```

design owner

### S2

##### Covers

P2

```text
A member opens the board she works on, in a workspace that also holds a board owned by a team she is on no team of
```

```text
The Move to picker offers the other board of her own team, by that board's own stored address; it offers neither the board she is looking at nor the board she is on no team of, and the page does not name that board by name, address or card key anywhere
```

```text
She is only ever offered boards she can actually open, and learns nothing about the board that is not hers
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/bulk\-move\-issues\-02\-rights\.feature \:\: The picker offers only the boards she can open

```text
A picker built from a workspace-wide read that happens to hold only her boards in this fixture still passes; the offering law over arbitrary member lists is the page builder's own property test
```

###### Obligations

None.

##### Covers

P2

```text
She hand-crafts the move form at her own board, naming the board she was never offered
```

```text
The answer is the uniform not-found answer, byte for byte what the same form gets when it names a board that never existed; her board still holds both its cards in their list, the other board still holds its one card, and neither board has gained a line in its change report
```

```text
A board that is not hers answers exactly like a board that does not exist, and nothing anywhere has moved
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/bulk\-move\-issues\-02\-rights\.feature \:\: A move aimed at a board she cannot open is answered like a board that never existed

```text
A refusal decided after the transaction had already opened and then rolled back still looks identical here; this reads the two boards and their reports, not whether a number was consumed on the way
```

###### Obligations

None.

##### Covers

P2

```text
She submits the move form the three ways her board must refuse: with nothing ticked, naming the board she is already on, and ticking more issues than one move takes
```

```text
Each answer keeps her on her own board and carries a message instead of forwarding her on as though it had worked; her board still holds both its cards in their list, the board she aimed at still holds no card, and nothing is written in its change report
```

```text
A move her board will not make tells her so, and leaves both boards exactly as they were
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/bulk\-move\-issues\-02\-rights\.feature \:\: A refused move says so and moves nothing

```text
A message that does not say what went wrong, or that names the wrong cause, still passes: this reads that a message is there and that she is still on her board, not the wording of the sentence
```

###### Obligations

None.

##### Covers

P2

```text
The member whose only board is the one he is looking at opens it
```

```text
No Move to picker is offered at all, and the page names neither of the other boards of the workspace by name, address or card key
```

```text
He is offered no board he could not move onto, and learns nothing about the boards that are not his
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/bulk\-move\-issues\-02\-rights\.feature \:\: A member whose only board is the one he is on is offered nothing

```text
A page that drops the picker and leaves a blank space where it was still passes here, because the words that should replace it have no element to read them at
```

###### Obligations

None.

##### Covers

P2

```text
A member whose only board is the one he is on looks at the place the Move to picker would be
```

```text
The page says in words that there is no other board to move to
```

```text
He reads why there is nothing to choose, instead of finding a blank space and guessing
```

##### Disposition

NotTested

```text
The design declares the empty-offer state but no element, marker or machine contract that carries it, and page wording is not pinned by an oracle. The absence of the picker is observed; the words that take its place have no locator to read them at. Covering it needs a declared marker on the empty-offer region, or a browser-driven reading.
```

design owner

##### Covers

P2

```text
Somebody is watching one of the two boards live while a refused move is submitted
```

```text
Nothing at all is announced to the watcher, because a refused move leaves no announcement behind
```

```text
A watcher's board never flickers a card that did not move
```

##### Disposition

NotTested

```text
The feature's declared equality places announcement rows outside its four public observations, and the announcement payload has its own declared contract-test command. This oracle reads both boards and both change reports on a fresh look, which catches any move that actually committed, but it opens no live stream.
```

declared contract test for the announcement payload

##### Covers

P1

```text
Generated selections of one to eight ticked issues are planned onto a target board whose counter stands anywhere, including one that has already run past the source numbers, and down to a single ticked issue
```

```text
Every number the plan hands out lies inside the block the target board has just reserved, and no two issues of one batch get the same number, with the expected range worked out by the test rather than by the planner
```

```text
No moved issue ever takes a number its new board already gave away, so two issues can never answer to one key
```

##### Disposition

Tested

crates\/foundry\-core\/src\/bulk\_move\.rs\:\:every\_planned\_number\_comes\_from\_the\_allocated\_block

```text
A planner that reserves the right block and then writes a different number onto the stored row would still satisfy this property; the keys the target board really shows are read publicly in the move oracle
```

###### Obligations





##### Covers

P1

```text
Generated source list names are mapped against one to five target lists whose names are drawn from a small pool, so exact matches at any position, names differing only in case or spacing, two target lists sharing the matching name, and a target with exactly one list all occur
```

```text
The chosen list is the target list whose name matches byte for byte, the earliest of them when two share that name, and otherwise the target's first list; the chosen list is always one the target really owns, and the test picks the expected row itself
```

```text
Where a moved issue lands is the same rule every time, and never a list its new board does not have
```

##### Disposition

Tested

crates\/foundry\-core\/src\/bulk\_move\.rs\:\:the\_placement\_is\_the\_byte\_equal\_label\_else\_the\_first\_lane

```text
A mapping that picks the right target list and then stores another list's slug on the issue would still satisfy this property; the list each card renders in is read publicly in the move oracle
```

###### Obligations






##### Covers

P1

```text
Generated selections of up to eight issues are submitted in arbitrary order, including descending order and with a number repeated
```

```text
Whenever one ticked issue had the lower number on the board it left, it has the lower number on the board it lands on, with the old and new pairs sorted independently by the test
```

```text
The order she had her issues in is the order they arrive in, whatever order she ticked them
```

##### Disposition

Tested

crates\/foundry\-core\/src\/bulk\_move\.rs\:\:a\_lower\_source\_number\_keeps\_a\_lower\_target\_number

```text
A plan that orders the numbers correctly while the writer commits them in another order would still satisfy this property; the rendered top-to-bottom order of the landing list is read publicly in the move oracle
```

###### Obligations




##### Covers

P1

```text
A selection is built from an empty list, from a list of 101 numbers, from a single number, from a number repeated twice, and from two numbers given highest first
```

```text
The empty list is refused as empty, the over-long list is refused as too many, a single number gives that one issue, a repeat folds to one issue, and the pair comes back lowest first
```

```text
A move with nothing ticked, or with more issues than one move takes, cannot even be asked for, and ticking the same card twice moves it once
```

##### Disposition

Tested

crates\/foundry\-core\/src\/bulk\_move\.rs \:\: the finite selection cases\, one per closed case of the constructor \(cargo test \-p foundry\-core \-\-lib bulk\_move\)

```text
A handler that never builds the selection carrier at all, and so never reaches these refusals, would still leave these cases green; the refusal a member actually gets is observed on her own board in the rights oracle
```

###### Obligations






##### Covers

P1

```text
Generated selections are planned against generated source rows, some runs fully contained in them and some naming one number that is not on the source board, including runs where only the last number is absent
```

```text
A selection naming any number that is not on the source board yields a refusal and no plan at all, exactly when the test's own set difference is non-empty, so nothing is numbered, recorded or announced
```

```text
A batch either moves whole or does not move: a card that has gone missing from under her never leaves the rest half-moved
```

##### Disposition

Tested

crates\/foundry\-core\/src\/bulk\_move\.rs\:\:a\_selection\_naming\_an\_absent\_number\_refuses\_the\_whole\_batch

```text
A pure plan that refuses correctly while the transaction still commits part of a batch would satisfy this property; the whole-or-nothing outcome is read on both boards in the move and rights oracles
```

###### Obligations




##### Covers

P1

```text
A batch is committed into a landing list that holds no cards at all
```

```text
The batch takes the positions from the very first one upward, in batch order, while a batch landing in a list that already holds cards starts after them and leaves their order alone
```

```text
Moved cards queue at the bottom of the list they land in, whether that list was empty or already busy
```

##### Disposition

Tested

crates\/foundry\-store\/tests\/issue\_move\.rs \:\: the empty landing list takes the batch from the first position upward \(cargo test \-p foundry\-store \-\-test issue\_move\)

```text
Positions that are right in the stored row while the board read renders them in another order would still pass here; the rendered top-to-bottom order is read publicly in the move oracle
```

###### Obligations


##### Covers

P2

```text
The offering is built from member-scoped rows that always include the board being looked at, from rows holding that board alone, and from rows where two boards of different teams share a name
```

```text
The offer is exactly the member's boards of the acting workspace other than the one being looked at, each named by its stored team and board address, with the expected set built by the test from the same rows
```

```text
She is offered every other board she can open and no board she cannot, even where two boards share a name
```

##### Disposition

Tested

crates\/foundry\-app\/src\/projects\.rs\:\:the\_offer\_is\_every\_other\_member\_board\_at\_its\_own\_address

```text
An offering computed correctly and then rendered into markup her browser could not submit would still pass here; the served picker and its option values are read publicly in the rights oracle
```

###### Obligations




##### Covers

P1

```text
The whole store layer is read, including the new cross-board mover, for writers that touch issues and for queries that filter on a board address, a key prefix or an issue number
```

```text
Every such writer holds its board lock before its first write, the new mover holds the lock of both boards, and every such query also compares the workspace, team or board it belongs to
```

```text
Two people moving between the same pair of boards at once cannot deadlock or wander into another workspace's issues
```

##### Disposition

Tested

cargo xtask check\-arch \:\: the issue\-writer lock rule and the scoped natural\-key rule

```text
A mover that holds both locks and scopes every query while still numbering or placing the issues wrongly would pass this rule; what it actually writes is read publicly in the move oracle
```

###### Obligations


##### Covers

P2

```text
Every source of the web and api layers is read for a workspace-wide board read outside the instance-admin surface, for a hard-coded list of board lists, and for a board script that listens for key presses
```

```text
No such read, no such hard-coded list and no such listener exists, so the offer can only come from the member-scoped list, the landing rule can only come from the target's own list rows, and the select-mode script stays click-only
```

```text
The boards she is offered can only be boards she belongs to, and no part of the move depends on a list of lists somebody typed in once
```

##### Disposition

Tested

cargo xtask check\-arch \:\: the member\-scoped read rule\, the no static lane list rule and the click\-only board script rule

```text
A page that reads only the member-scoped list and still renders an option for a board she is on no team of would pass this rule; the served picker is read publicly in the rights oracle
```

###### Obligations


##### Covers

P1

```text
The announcement row a committed move really wrote is read back and handed to the live consumer that reads announcements
```

```text
It decodes with no error, the two fields the move added are ignored rather than breaking it, its version is unchanged, and the card it carries names the new key and the landing list
```

```text
Somebody watching the target board sees the moved card arrive with the key and list it really has, and nothing watching the stream breaks because a move happened
```

##### Disposition

Tested

crates\/foundry\-store\/tests\/issue\_move\_outbox\.rs \:\: the announcement a move writes decodes in the live consumer \(cargo test \-p foundry\-store \-\-test issue\_move\_outbox\)

```text
An announcement that decodes cleanly but is never written at all for a committed move would pass here; what a watcher receives is not observed by this oracle, which reads the boards on a fresh look
```

###### Obligations


## Expectations

### Rows

#### E1

##### Promises

P1

```text
Select mode is findable and the selection is legible: from an open board a member can turn on select mode and tick several issue cards that sit in different lanes, and before any move the board shows plainly which cards are ticked and how many, so the member can correct the selection.
```

```text
The oracle drives select mode by a known control, so it cannot see whether a member who was not told finds select mode at all, whether the ticked state stays legible on a crowded board, or whether a tick survives scrolling, filtering and lane switching.
```

None.

None.

None.

#### E2

##### Promises

P1

```text
The move is complete and loses nothing: after the member confirms a move to the chosen board, every ticked issue has left the source board and is present on the target board, each one still carrying its title, description, comments and attachments, with no ticked issue missing, duplicated or left behind.
```

```text
The oracle inspects the fields it names on the two boards it looks at, so it cannot see unnamed content such as attachment bytes, labels, assignees, due dates or watchers, nor what a second member viewing the same boards during the move sees.
```

None.

None.

None.

#### E3

##### Promises

P1

```text
The re-key is visible and traceable: on the target board each moved issue shows a key under that board prefix (an issue shown as AUTH-9 now reads as, for example, OPS-17), and the issue itself tells a reader it came from the source board under its old key, so somebody holding the old key can still find it.
```

```text
The oracle reads the new key and the history entry it wrote, so it cannot see whether an outside reference still reaches the issue (a bookmark, a link or mention in another issue, or a search for the old key), nor whether the history wording is understandable to a member.
```

None.

None.

None.

#### E4

##### Promises

P1

```text
Where each issue lands is predictable and visible: a moved issue appears in the target lane that has the same name as the lane it left, and when the target board has no lane of that name it appears in the first lane of the target board; the member can see where every moved issue landed.
```

```text
The oracle uses fixture lane names, so it cannot see how near-miss names are treated (case, spacing, renamed or translated lanes), the position of the issue inside the lane, or whether the member can tell a same-name landing from a first-lane fallback.
```

None.

None.

None.

#### E5

##### Promises

P2

```text
The target picker can be trusted: it lists only boards the member can open and write to, a board the member cannot write to is absent from the list rather than offered and then refused, and a target picked from that list accepts the move.
```

```text
The oracle checks a fixed set of boards, so it cannot show that no writable board is wrongly hidden, that the reason a board is absent is permission and not an unrelated fault, or what happens when rights change between opening the picker and confirming the move.
```

None.

None.

None.

#### E6

##### Promises

P2

```text
A refused move changes nothing: when a move would exceed the rights of the member, the member is told clearly that it did not happen, and both boards stay exactly as before, with no issue moved, no part of the selection moved, no issue re-keyed and no comment or attachment lost.
```

```text
The oracle compares the two boards after the refusal, so it cannot see effects outside them, such as notifications already sent, history or audit entries written, or a selection moved and then put back, and it cannot judge whether the refusal tells the member what to do next.
```

None.

None.

None.

## Charter

None.

## Examination

None.
