# Acceptance brief: project\-switcher

## Slices

### S1

##### Covers

P1

```text
A member of the Acme workspace who can open three of its four boards opens one of them, which is neither the default board nor the first one by name.
```

```text
That board page carries one named group of links, and it offers exactly the two other boards she can open - each read by its own board name and each addressed at its own board - in the order she reads the names. The board she is on and the board she cannot open are offered nowhere.
```

```text
Without being told where to look, she sees which other boards she can go to from the board she is working on, and recognises each one by its name.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/project\-switcher\.feature \:\: Every other board she can open is offered on the board she is on

```text
A switcher that is named and offers exactly these destinations but sits where a person scanning the board never notices it, or that cannot be reached by keyboard or on a narrow screen - this test reads the served page, not its prominence or its reach.
```

###### Obligations






##### Covers

P1

```text
Looking at a project board that is not the default one, she presses the destination named after the default project.
```

```text
She lands on the default project board: the page is headed with that board name and shows that board own columns, and the group of links on it now offers the two other boards she can open and not the one she has just reached.
```

```text
She gets back to the default project board in one press from wherever she was working, and the page she lands on tells her she is there.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/project\-switcher\.feature \:\: She reaches the default project\'s board from another project\'s board

```text
A landing board that keeps something of the board she left - a filter, a cached card or a column that is not its own - or that the browser back button returns her to in some other state; this test reads the page the press opens, once.
```

###### Obligations



##### Covers

P1

```text
She reaches the address of a board owned by a team she does not belong to, the one board the switcher never offers her.
```

```text
The board is refused: none of its work is shown and the refusal does not name it.
```

```text
A board that is not hers stays closed to her, whether she is offered it or reaches its address another way.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/project\-switcher\.feature \:\: A board she cannot open refuses her at its own address

```text
A refusal that is right for this member at this moment but differs for another viewer role, or for a membership withdrawn after the page was served; this test reads one member, once.
```

###### Obligations


##### Covers

P1

```text
A member whose only board is the one she is looking at opens that board.
```

```text
The board answers with its own columns, and the named place where boards are changed is still there and says in words that there are no other boards, holding no destination at all.
```

```text
A viewer with one board reads that there is nowhere else to go, instead of an empty strip she cannot tell from a page that forgot to offer her anything.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/project\-switcher\.feature \:\: A viewer whose only board is the one she is on is offered nowhere else

```text
A region that says there are no other boards to a viewer who in fact has one, since this scenario gives her only the board she is on; the scenario that offers two destinations reads that case.
```

###### Obligations



##### Covers

P1

```text
The read that answers which boards the viewer can see fails outright, and then answers only the board she is on.
```

```text
In both cases no destination is offered at all, and the read failing is never turned into a refusal of the board page.
```

```text
If her list of boards cannot be read she keeps her board and its work and is offered nowhere to go, instead of meeting an error.
```

##### Disposition

Tested

crates\/foundry\-app\/src\/project\_switcher\.rs\:\:a\_read\_that\_did\_not\_answer\_offers\_no\_destination

```text
A degraded page that offers nothing and says nothing about it, which these two cases do not read; the served-page empty case reads that the named region still says there are no other boards.
```

###### Obligations



##### Covers

P1

```text
Over up to eight boards a viewer can see on several teams - including a list whose only entry is the board she is on, a board whose address her display name would not produce, and two boards carrying the same name - the rule that decides what a board offers is asked for every generated case.
```

```text
Every board she can see other than the one she is on is offered exactly once, in every case.
```

```text
No board she can open is missing from the switcher and none is offered twice, whatever her workspace holds.
```

##### Disposition

Tested

crates\/foundry\-app\/src\/project\_switcher\.rs\:\:every\_other\_openable\_board\_is\_one\_press\_away

```text
A rule that offers the right boards from the rows it is handed while the page hands it rows that are not the ones she can see; the served board page scenario reads that.
```

###### Obligations






##### Covers

P1

```text
The same generated cases are asked of the rule, and each offered address is matched back against the boards the read answered.
```

```text
Nothing is offered that was not one of the boards the read answered.
```

```text
She is never offered a board that would refuse her when she presses it.
```

##### Disposition

Tested

crates\/foundry\-app\/src\/project\_switcher\.rs\:\:every\_offered\_board\_is\_one\_the\_viewer\_can\_open

```text
A rule that offers only answered boards while the page reads a wider list than the one she may open; the single-owner source rule and the served-page refusal scenario read that.
```

###### Obligations






##### Covers

P1

```text
The same generated cases are asked of the rule, with the board she is on drawn from the list each time, and every offered address is compared with it.
```

```text
The board she is on is offered in no case.
```

```text
No press takes her back to the page she is already reading.
```

##### Disposition

Tested

crates\/foundry\-app\/src\/project\_switcher\.rs\:\:no\_offer\_leads\_back\_to\_the\_current\_board

```text
A rule that leaves out the board it is told she is on while the page tells it the wrong one; the served-page scenarios read which board she is actually on.
```

###### Obligations






##### Covers

P1

```text
The same generated cases are asked of the rule, and each offered address is rebuilt in the test from that board own two stored words, with a board whose address her display name would not produce always present.
```

```text
Every offered address is the stored team and board pair of its own board, never one built from a display name.
```

```text
Every destination opens the board it names, including a board renamed after it was created.
```

##### Disposition

Tested

crates\/foundry\-app\/src\/project\_switcher\.rs\:\:every\_address\_is\_its\_own\_stored\_board

```text
An address that the rule builds correctly and something rewrites on its way to the page; the served-page scenario reads the addresses the page actually carries.
```

###### Obligations






##### Covers

P1

```text
The same generated cases are asked of the rule, and the offered words are compared, as a sequence, with the answered boards minus the one she is on.
```

```text
The destinations keep the order of the boards the read answered, which is their name order.
```

```text
She meets the boards in the order she reads their names, so she can find the one she wants.
```

##### Disposition

Tested

crates\/foundry\-app\/src\/project\_switcher\.rs\:\:the\_offered\_order\_is\_the\_answered\_order

```text
An order the rule keeps and the page re-sorts; the ordered table on the served board page reads that.
```

###### Obligations






##### Covers

P1

```text
The sources of the application are enumerated and every surface that may offer a board is checked for a workspace-wide project read, on the shipped tree, on a clean staged tree, on a staged tree where such a read was planted in a board-offering surface, and on a tree that cannot be read.
```

```text
Only the instance-admin surface may name such a read: the shipped and clean trees pass, the planted surface is refused by name, and a tree that cannot be read is itself a violation.
```

```text
No surface can grow later that offers her a board she may not open - the fault this feature would otherwise repeat on a new page.
```

##### Disposition

Tested

xtask\/src\/check\_arch\.rs\:\:member\_scoped\_read\_owner\_refuses\_the\_read\_in\_a\_board\_offering\_surface

```text
A board-offering surface built from rows fetched through some further helper the rule does not name, since the rule reads the named reads; the served-page refusal and offered-list scenarios read the consequence for the viewer.
```

###### Obligations


## Expectations

### Rows

#### E1

##### Promises

P1

```text
On a project board page the viewer finds a visible, labelled control for changing project, without prior knowledge, a typed URL, a project id, or help from someone else.
```

```text
The oracle can confirm the control is present and named on the page, but it does not see whether a person scanning the board actually notices it (placement, prominence, wording), nor that it is reachable by keyboard or on a narrow screen.
```

None.

None.

None.

#### E2

##### Promises

P1

```text
The control lists the other workspace projects the viewer can see by their human-readable names, including the default project, so the viewer recognises the project they want without decoding ids.
```

```text
The oracle sees a small fixture workspace: it does not see list behaviour at realistic project counts (ordering, truncation, scrolling, projects with similar or duplicate names), nor that the names shown match the names the app uses elsewhere.
```

None.

None.

None.

#### E3

##### Promises

P1

```text
Choosing another project from the control lands the viewer on that project's own board, showing that project's items, and the page then identifies the chosen project as the current one.
```

```text
The oracle checks the landing page for one chosen project: it does not see whether leftover state of the previous board (filters, columns, cached cards) is still shown, nor what a reload or the browser back button lands on afterwards.
```

None.

None.

None.

#### E4

##### Promises

P1

```text
Switching works from any project board as the starting point, not only from the default or first project, and the viewer can also return to the default project's board this way.
```

```text
Observations start from one or two chosen boards: the oracle does not see every start point, the case of arriving directly on a non-default board by link, or repeated switching back and forth.
```

None.

None.

None.

#### E5

##### Promises

P1

```text
The control offers no project the viewer cannot open, and a viewer who reaches such a board directly is refused instead of being shown its contents.
```

```text
The oracle can check that one unauthorised project is absent from the list and refused: it does not see permission changes during a session, other viewer roles, or whether the refusal still discloses the project's name or existence.
```

None.

None.

None.

## Charter

None.

## Examination

### E1

not_examined

```text
No board page was ever rendered: the probe harness failed to build the candidate (rsync of the worktree .git aborted), so no observation exists of a visible, labelled project-changing control (O2, O3). The public projection carries no board template (O4). Prerequisite: a bootable probe instance. Owner: evidence-capture (harness/host). Remedy: make examine-foundry sync a git-worktree candidate, or run the examination against a checkout whose .git is a directory; then re-probe browser <viewer> go <board> look.
```

### E2

not_examined

```text
No destination list was observed. The subject never started, so the human-readable names of other visible projects, and the presence of the default project among them, were never captured (O2, O3); no public document lists them (O4). Same prerequisite, owner and remedy as E1; then re-probe the board page of a viewer on two teams (Priya) and read its switcher destinations.
```

### E3

not_examined

```text
No landing was observed. With no running instance, choosing a destination, the answered status, the heading identifying the chosen project and that project's own items were all uncapturable (O2, O3). Same prerequisite, owner and remedy as E1; then re-probe browser go <board A>, click <project B>, look, and compare the landed heading and items with get <board B>.
```

### E4

not_examined

```text
No start point was observed. Switching from a non-default board and returning to the default project's board could not be attempted, because no board of any project was reachable (O2, O3). Same prerequisite, owner and remedy as E1; then re-probe both directions between the two boards a two-team viewer can see.
```

### E5

not_examined

```text
The negative case, probed first by design, was also uncapturable. Requests as Lena (team Backend only) and as Tomas (on no team) for another team's board returned only 'no probe instance is running' (O2), so neither the absence of an unopenable project from the destination list nor the refusal of a direct visit was observed (O3, O4). Same prerequisite, owner and remedy as E1; then re-probe get <restricted viewer> <other team board> for its refusal and read that viewer's switcher destinations.
```
