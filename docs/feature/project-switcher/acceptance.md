# Acceptance brief: project\-switcher

## Slices

None.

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

None.
