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
