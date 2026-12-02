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

##### Covers

P1

```text
After the move she searches the board the issues arrived on for the key one of them used to carry, and then for a key no issue ever carried
```

```text
The first search answers exactly one row, under the key that issue carries now, naming the key she searched for and carrying the issue's current address; the second answers the same empty result any unmatched search gets
```

```text
Holding only the old key she finds the issue under its new key and can open it, while a key that never existed still finds nothing
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/bulk\-move\-issues\-01\-move\.feature \:\: Searching the board they moved to by an old key finds the issue

```text
A search that also answers the pointer row on the board the issue left, or for a viewer who is on no team of the board it arrived on, would still pass here; only the arrival board and its own member are searched
```

###### Obligations

None.

##### Covers

P1

```text
A ticked issue is renamed through the shipped issue form before the move; afterwards she opens the change report of the board it left
```

```text
The renaming recorded before the move still reads under the key the issue carried on that board when it happened, and not under the key it carries on the board it moved to
```

```text
The history of the board she cleared still reads as what happened there, under the names those issues had at the time
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/bulk\-move\-issues\-01\-move\.feature \:\: The board they moved off keeps its earlier history under the key it recorded

```text
A report that keeps the old key on earlier rows while the move's own row stopped naming the source board and the old key would still pass here; that row is read by the arrival board's report observation
```

###### Obligations


##### Covers

P1

```text
After the move she asks for the address the issue used to live at, and a reader who is on no team of the board it moved to asks for that same address and for a number nobody ever used
```

```text
She is sent on to the issue's new address; the other reader gets the uniform not-found answer, byte for byte what the never-used number answers him
```

```text
An old link still takes the people who can open the issue to it, and tells everybody else nothing at all
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/bulk\-move\-issues\-01\-move\.feature \:\: The old address points a reader at the new home\, and tells everybody else nothing

```text
A pointer that also fires for a key the issue has since taken back, sending an address to itself, would still pass here; this follows one move in one direction
```

###### Obligations

None.

##### Covers

P1

```text
An issue she does not tick is renamed through the shipped issue form before the move; afterwards she opens the change report of the board nothing moved off that issue
```

```text
The renaming of the issue that stayed still reads under the key it has always carried, exactly as it did before the move
```

```text
A move she made to other issues never renames the history of the ones she left alone
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/bulk\-move\-issues\-01\-move\.feature \:\: The board they moved off keeps its earlier history under the key it recorded

```text
A report that reads every row under the key its issue holds today would still pass for this issue, because it never left; the moved issue's row in the same scenario is what separates the two readings
```

###### Obligations


##### Covers

P1

```text
Generated sets of former keys over two boards and two viewers, with each viewer's membership of each board present or absent, are asked for by current keys, by former keys and by keys no issue ever left, including a key one issue left twice
```

```text
A former key answers exactly the issue that left it when the viewer asking can open that issue's current board, and answers nothing for every other viewer and for every key no issue ever left, with the expected answer built by the test's own lookup
```

```text
An old key leads the people who can open the issue to it and leads everybody else nowhere, so following one never says which boards hold what
```

##### Disposition

Tested

crates\/foundry\-store\/tests\/issue\_former\_keys\.rs\:\:a\_former\_key\_resolves\_to\_exactly\_the\_issue\_that\_left\_it

```text
A read that answers correctly while neither the search page nor the old address ever calls it would still satisfy this property; the served pointer row and the old-address answer are observed publicly in the move oracle
```

###### Obligations





##### Covers

P1

```text
History rows written before this feature existed, carrying no key of their own, are given one by the upgrade and then read in the report
```

```text
Each such row reads under the key its issue holds today, which for an issue that never moved is the key it had when the row was written
```

```text
The history that was already there keeps reading the way it always did after the upgrade
```

##### Disposition

Tested

crates\/foundry\-store\/tests\/issue\_former\_keys\.rs\:\:a\_row\_backfilled\_by\_the\_migration\_reads\_under\_the\_key\_its\_issue\_holds\_today

```text
An upgrade that fills the keys in correctly and then lets the report compose the key from the issue's current board again would still pass here; the moved-issue rows of the public report observations are what catch that
```

###### Obligations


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


##### Covers

P2

```text
She submits the move form at her own board with an issue ticked and that same board named as the target
```

```text
The refusal says the issues are already on this board, and says nothing about picking a board from the Move to list
```

```text
She reads what she actually did instead of being sent back to a list that may hold nothing she can use
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/bulk\-move\-issues\-02\-rights\.feature \:\: Being refused for the board she is already on says exactly that

```text
Copy that uses the word already in a sentence about something else, or that is clumsy to read, would still pass: this reads the cause word and the absence of the list advice, not the whole sentence
```

###### Obligations

None.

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

### E1

met

#### Observations

```text
E1 select mode, browser probe on the Sandbox board (examine-foundry browser Priya): before select mode the board exposes no tick controls; a visible labelled button "Select issues" (pressed=false) sits in the landmark "Move issues to another board". Clicking it sets pressed=true and reveals checkboxes named "Select GEN-2/GEN-1/GEN-3/GEN-5" (Backlog) and "Select GEN-4" (In-Progress). The counter span.board-move__count reads "0 selected" (x=399 y=250, 15px, ink rgb(18,22,20) on rgb(251,251,249)) and after ticking GEN-3 and GEN-4, two cards in different lanes, it reads "2 selected". The board step then reports "dialog: none open", so a tick does not open the card edit dialog; clicking the same tick again is accepted, so the member can correct the selection.
```

### E2

unmet

#### Observations

```text
E2 completeness, HTTP probe. Before the move AUTH-1 carried title "Rotate the signing key", description "Rotate RSA key before 2027-01." and one comment "Ops asked for a window on Friday."; AUTH-2 carried title, description "Sessions older than 30 days must end.", one comment and its own earlier history. POST .../identity-platform/issues/move target=general/sandbox issue=1 issue=2 issue=3 answered 200 at final-url the Sandbox board. After it the Identity Platform board shows all three lanes empty (none of the three left behind) and Sandbox shows exactly three new cards GEN-3, GEN-4, GEN-5, distinct keys, no duplicate. GEN-3 page shows the same title, the same description and the same comment; GEN-4 shows title, description, comment and its pre-move history rows (rank, status, description). GEN-5, which had no description or comment, shows "Nothing written down yet." and "No comments yet." as before.
```

```text
E2 attachment survival not observable. The issue page offers only a multipart form (POST .../issues/4/attachments, field file [file]). The probe surface has no upload: examine-foundry post is urlencoded and answered 400 Bad Request for both file=<path> and file=@<path>, and the browser steps have no file chooser. So no moved issue ever carried an attachment and the survival of attachment bytes, names or counts across a move is unobserved. Prerequisite: a public upload path in the probe surface; owner: the evidence-capture owner.
```

observation_gap

### E3

unmet

#### Observations

```text
E3 re-key and origin on the new side. Sandbox carries key prefix GEN; the three moved issues read GEN-3, GEN-4, GEN-5 (the next three free numbers, in source number order AUTH-1, AUTH-2, AUTH-3). Each issue page opens its history with one plain-language row, for example "Priya Raman changed project AUTH-1 on Identity Platform -> GEN-3", and the Sandbox change report lists the same three rows (field project, old "AUTH-3 on Identity Platform", new "GEN-5"). A reader on the target side is told the source board and the old key.
```

```text
E3 the old key reaches nothing. Search is a real surface: GET team/general/project/sandbox/search?q=Rotate returns "GEN-3 Rotate the signing key" and ?q=GEN-3 returns the same card. Searching the old key returns an empty result list on both boards: ?q=AUTH-1 on the target board and ?q=AUTH-1 on the source board both list no issue. A bookmark of the old issue URL, GET team/backend/project/identity-platform/issues/1, answers the uniform 404 "Not found - The requested resource does not exist or is not available." with no pointer to GEN-3. The source board change report relabels the pre-move rows with the new keys (GEN-3, GEN-4), so the string AUTH-1 appears nowhere on the source side. Somebody holding only AUTH-1 cannot reach the issue.
```

oracle_gap

### E4

met

#### Observations

```text
E4 same-named lane landing, proven outside the first lane. AUTH-2 sat in Identity Platform "In-Progress" and landed in Sandbox "In-Progress", the second lane, not the first; AUTH-4 sat in "Done" and landed in Sandbox "Done", the third lane. AUTH-1 and AUTH-3 sat in Backlog and landed in Sandbox Backlog appended at the bottom: the lane read GEN-2, GEN-1 before the move and GEN-2, GEN-1, GEN-3, GEN-5 after, so the cards already there kept their order and the arrivals follow source number order. A same-named landing writes no status row (GEN-3 and GEN-5 history show only the project row).
```

```text
E4 first-lane fallback. The Sandbox "Done" lane was emptied and then deleted through the public lane menu (browser: Lane actions for Done -> Delete list -> Delete lane), after which the board step reports only "column Backlog" and "column In-Progress". AUTH-5 "Fallback check" sat in Identity Platform "Done", a name Sandbox no longer carries. After POST issues/move target=general/sandbox issue=5 the card reads GEN-7 and sits in Backlog, the first lane of Sandbox, appended at the bottom (GEN-6, GEN-2, GEN-1, GEN-3, GEN-5, GEN-7). Its page shows "Priya Raman moved status Done -> Backlog" above the project row, and the Sandbox change report lists that status row, so the member sees where it landed and can tell this fallback from a same-named landing, which writes no such row.
```

### E5

met

#### Observations

```text
E5 picker contents follow write rights, and a picked target is accepted. In one state, two viewers: Priya (member of both teams) opens the Identity Platform board and the move form offers exactly one target, "target one of: general/sandbox", labelled Sandbox. Lena (team Backend only) opens the same URL: the page reads "No other boards", the move form carries no target field at all, and the string Sandbox appears nowhere on her page, not as an option, a link or a name. The only variable between the two captures is team membership. Priya then posted the picker value general/sandbox and the move was accepted (200, final-url the Sandbox board, three cards moved).
```

### E6

unmet

#### Observations

```text
E6 a refused move changes nothing. Lena POSTed .../identity-platform/issues/move with target=general/sandbox (a board she cannot write) and with target=no-team/no-project; both answered 404 and both captures are byte-identical (cmp) to the POST against a never-existed board path, so a refusal reveals nothing. Her same-board POST target=backend/identity-platform answered 422 and re-rendered her board with "Nothing was moved: those issues are already on this board." After the three refusals the Identity Platform board still showed AUTH-3, AUTH-1 in Backlog and AUTH-2 in In-Progress, Sandbox still showed only GEN-2, GEN-1, both change reports read "No changes yet." and "No status changes yet.", and the mail double held the same 2 messages (two old workspace invitations) as before, so no issue, no re-key, no history row and no outbox row was written.
```

```text
E6 the refused member is not told the move did not happen. The only answer a member gets when the move exceeds her rights is the uniform page "Not found - The requested resource does not exist or is not available.": it names no move, no selection and no next step, does not re-render her board, and is byte-identical to a never-existed address, so it does not say that her move was refused. The one refusal that does speak, the same-board 422, tells her to "Choose a different board in the Move to list" while the same page reads "No other boards" and renders no list, so its advice cannot be followed.
```

oracle_gap
