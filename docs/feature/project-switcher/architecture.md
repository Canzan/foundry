# Architecture brief: project\-switcher

## Paradigm

procedural

## Shared records

None.

## Slices

### S1

#### Targets

crates\/foundry\-app\/src\/project\_switcher\.rs

Create

```text
The cohesive owner of which other boards are reachable from a board: the pure total rule project_switcher_options, the thin async resolve_project_switcher, the ProjectSwitcherOption value and their default-suite unit and property tests.
```

crates\/foundry\-app\/src\/lib\.rs

Extend

```text
Declares the new module beside pub mod nav.
```

crates\/foundry\-app\/src\/projects\.rs

Extend

```text
show_board resolves the destinations beside the rail, and build_board_page materializes them into the view model; the existing module tests pass an empty list.
```

crates\/foundry\-app\/src\/views\.rs

Extend

```text
BoardPage gains the destination list field, following the nav carrier pattern.
```

crates\/foundry\-app\/templates\/board\.html

Extend

```text
Renders one nav.board-actions.project-switcher element whose anchors loop over the destinations, reusing the shipped styled row so the content-hashed stylesheet is untouched.
```

xtask\/src\/check\_arch\.rs

Extend

```text
Adds the member-scoped read owner law and names it in the gate summary line.
```

crates\/foundry\-acceptance\/tests\/features\/project\-switcher\.feature

#### Verification

```text
scripts/test-in-lima.sh env FOUNDRY_ACCEPTANCE_TAGS=project-switcher CARGO_BUILD_JOBS=4 cargo test -p foundry-acceptance --release --test acceptance
scripts/test-in-lima.sh env CARGO_BUILD_JOBS=4 cargo test -p foundry-app --lib project_switcher
scripts/test-in-lima.sh env CARGO_BUILD_JOBS=4 cargo xtask check-arch
scripts/test-in-lima.sh env FOUNDRY_ACCEPTANCE_TAGS=nav-quick-actions CARGO_BUILD_JOBS=4 cargo test -p foundry-acceptance --release --test acceptance
```

#### Supports

crates\/foundry\-acceptance\/src\/steps\/feature\_project\_switcher\.rs

crates\/foundry\-acceptance\/src\/lib\.rs

crates\/foundry\-acceptance\/tests\/acceptance\.rs

#### Public oracle

```text
A member of the Acme workspace who belongs to the team that owns the Default Project board and to the team that owns the Platform board, and not to the team that owns the Closed board, is signed in. She opens the Platform board and presses the destination named Default Project in the board switcher region of that page.
```

```text
The Default Project board answers 200 and names Default Project as its own board heading. The Platform board offered a destination for every board she can see except the one she was on - Default Project and not Platform - named the Closed board nowhere, and addressed each destination at that project own board.
```

```text
With the shipped first-project-only rail resolution and no switcher, the Platform board offers no destination named Default Project, so the press has nothing to open and the scenario fails on the missing destination, not on a setup, signin or seeding error.
```

##### Promises

P1

#### Prefactoring

None.

#### Records

##### Decisions

```text
Board page owns the project switcher: the shipped rail resolves Board to the workspace first project only (ADR-003) and its partial carries the glyph-and-word and mark-carrier laws, so the new affordance lands on the board page where the viewer already is, and sidebar.html and nav.rs stay untouched under their concurrent uncommitted work.
```

```text
New module owns the reachable-boards decision: crates/foundry-app/src/project_switcher.rs holds the pure total rule project_switcher_options and the thin async read resolve_project_switcher, beside nav.rs which owns the rail; no existing owner decides which other boards are reachable from a board, and views.rs owns template structs rather than domain rules.
```

```text
Domain layer states operations and observations: the state is the viewer member-scoped project rows plus the current board team and project slugs, the operation is project_switcher_options, the observation is the ordered destination list of word and address, and the rule is total and infallible so this layer has no error outcome.
```

```text
Application layer adds no route: show_board resolves the destinations from Store::list_projects_for_workspace with the session-resolved workspace and user ids, adds no route, form or authorization, and carries them on BoardPage.project_switcher; its outcomes are the resolved list or the empty list, never a refusal of the page.
```

```text
Adapter layer renders links not script: each destination is an anchor inside one nav.board-actions.project-switcher element of board.html, reusing the shipped board-actions and button secondary rules, so the content-hashed stylesheet keeps its name and the colour-token regions stay untouched.
```

```text
Failed read offers no destination: the list read degrades to an empty destination list and logs at error exactly as resolve_board_href does, the board still answers 200 with its columns, and no retry, cache or per-process state is introduced.
```

```text
Current board is never offered: promise P1 names any other project, the board heading already names where the viewer is, and leaving the current board out keeps the page free of a second aria-current so the shipped one-mark law keeps its population of .sidebar__nav .sidebar__item.
```

```text
Quint covers the five render claims: the claims are state-free projections over the sets the board gate itself decides, so quint verify on the Apalache backend and quint run --invariant check docs/feature/project-switcher/design/project_switcher.qnt with one mutant per invariant; no TLA+ or TLC because no fairness or temporal claim exists, and no Agda because no type-level proof is owed.
```

```text
Order stays outside the model: the model carrier is a set, so the shipped ORDER BY p.name sequence cannot be stated there and the native property test owns that law instead.
```

```text
One extra read per board render: the rail resolves its own href inside NavContext::board_for, so the switcher issues its own member-scoped read rather than editing nav.rs under concurrent uncommitted work; it is the same cheap indexed query the page already issues once.
```

```text
Zero destinations still render the region: a board page always carries its nav.board-actions.project-switcher element with its aria-label and, when the viewer has no other visible board, the single text No other boards instead of links - never an anonymous empty strip and never an omitted element. E1 promises a findable labelled control, and an absent region would make an empty switcher and a forgotten switcher the same observation, including under the failed-read degradation where the board still answers 200. Public falsifier: for a viewer whose only visible board is the one she is on, a board page with no project-switcher element, or one carrying neither a link nor that text, fails the empty case while a page that never renders the switcher at all would pass it.
```

##### Constraints

```text
No input is stored or validated: the slice reads the session-resolved workspace and user ids only, never a path or query id (ADR-002), and writes nothing, so no bound or range applies to a stored value.
```

```text
Authority sets no project-count bound: every visible project becomes a destination, so the header row grows with the list; this is a deliberately wider design than any fixed count, with no pagination, truncation or overflow affordance.
```

```text
Offered order is the shipped name order: destinations keep the ORDER BY p.name sequence of list_projects_for_workspace, so no new ordering is invented, as ADR-003 already requires of the rail.
```

```text
Only the board page gains the switcher: the brief scopes the affordance to a project board page, so the change report and issue detail pages of the same route family keep no switcher in this slice.
```

```text
Default test budgets apply with no derogation: the pure rule unit and property tests run in the default suite and the feature tag runs in the existing real-io acceptance lane, so no infrastructure suite and no extra budget is requested.
```

##### Reuse

list\_projects\_for\_workspace

crates\/foundry\-store\/src\/lib\.rs\:1075

Reuse

```text
The single owner of which boards a viewer may be offered: tenant-scoped by workspace and member-scoped by user, ordered by name, and already the source for the dashboard list and the rail href after the fix-hide-unreachable-boards incident. Signature, filter and ordering stay unchanged; the switcher becomes its third consumer.
```

project\_switcher\_options

crates\/foundry\-app\/src\/project\_switcher\.rs\:1

CreateNew

```text
No existing owner decides which other boards are reachable from a board. nav.rs:320 board_href_for_first_project owns the opposite rule - ADR-003 resolves one href to the first project only - and its carrier NavContext holds a single href, so it cannot express a destination list without changing the rail law and editing files under concurrent uncommitted work. views.rs owns template structs rather than domain rules, and projects.rs owns the route. A sibling module beside nav.rs gives the decision one cohesive owner with its own data.
```

show\_board

crates\/foundry\-app\/src\/projects\.rs\:238

Extend

```text
The sole handler of the board route family and the only place that already assembles board page chrome from session-scoped reads (nav, csrf, can_manage), so the destination resolution attaches at an existing seam with no new route.
```

build\_board\_page

crates\/foundry\-app\/src\/projects\.rs\:871

Extend

```text
The shipped view-model builder, kept separate from rendering so it is unit-testable without a running server; the destination list is one more field it materializes.
```

BoardPage

crates\/foundry\-app\/src\/views\.rs\:665

Extend

```text
The board page template struct already carries a projected carrier for the shared rail (nav: NavContext); the destination list follows that pattern as one more field rather than a second view model.
```

board\-actions

crates\/foundry\-app\/templates\/board\.html\:5

Extend

```text
Markup belongs in the template, not in format! strings (the shipped render contract), and the project-header region already hosts the styled nav.board-actions row, whose rules the switcher reuses so no stylesheet or content-hashed asset changes.
```

pub mod nav

crates\/foundry\-app\/src\/lib\.rs\:34

Extend

```text
The crate module list is the only discovery mechanism for a new module; the declaration sits beside pub mod nav.
```

check\_arch

xtask\/src\/check\_arch\.rs\:182

Extend

```text
The shipped architecture gate already owns laws of this class (rail-member, mark-carrier, project-lifecycle-live-reads), so the member-scoped read owner law is one more layer there rather than a new tool or a second gate.
```

##### Impact

implementation module

crates\/foundry\-app\/src\/project\_switcher\.rs\:1

Changed

```text
Created: the pure total rule, the thin async read and their unit and property tests.
```

route handler

crates\/foundry\-app\/src\/projects\.rs\:238

Changed

```text
Resolves the destination list beside the rail and passes it to the view-model builder.
```

view\-model builder

crates\/foundry\-app\/src\/projects\.rs\:871

Changed

```text
Materializes the new BoardPage field from the resolved destinations.
```

template struct

crates\/foundry\-app\/src\/views\.rs\:665

Changed

```text
Gains the destination list field the template loops over.
```

crate module list

crates\/foundry\-app\/src\/lib\.rs\:34

Changed

```text
Declares the new module; without the declaration nothing compiles it.
```

page template

crates\/foundry\-app\/templates\/board\.html\:4

Changed

```text
Renders one nav.board-actions.project-switcher element whose anchors loop over the destination list.
```

architecture gate

xtask\/src\/check\_arch\.rs\:182

Changed

```text
Gains the member-scoped read owner law and names it in the gate summary line.
```

existing unit tests

crates\/foundry\-app\/src\/projects\.rs\:966

Migrated

```text
The module local render_board helper builds BoardPage, so a required new field makes every existing board render test pass an empty destination list.
```

acceptance oracle

crates\/foundry\-acceptance\/tests\/features\/project\-switcher\.feature\:1

Changed

```text
The feature file the acceptance designer authors for this slice.
```

acceptance support

crates\/foundry\-acceptance\/src\/steps\/feature\_project\_switcher\.rs\:1

Changed

```text
The step module for that feature file.
```

acceptance module list

crates\/foundry\-acceptance\/src\/lib\.rs\:12

Changed

```text
Declares the new step module; step registration is not discovered.
```

acceptance force\-link

crates\/foundry\-acceptance\/tests\/acceptance\.rs\:122

Changed

```text
Force-links the new step module so its inventory registrations survive linking.
```

sidebar rail resolution

crates\/foundry\-app\/src\/nav\.rs\:336

UnchangedCompatible

```text
ADR-003 keeps its first-project-only rule and NavContext keeps its single href field; the switcher reads the store itself.
```

sidebar partial

crates\/foundry\-app\/templates\/partials\/sidebar\.html\:47

UnchangedCompatible

```text
Not edited: its rail-member and mark-carrier laws keep their population, and the concurrent uncommitted work on that file in the main checkout is left alone.
```

navigation oracle

crates\/foundry\-acceptance\/src\/steps\/feature\_navigation\_bar\.rs\:75

UnchangedCompatible

```text
Its population is the selector .sidebar__nav .sidebar__item; the switcher joins neither class and carries no aria-current, so exactly one primary item stays marked.
```

page frame oracle

crates\/foundry\-acceptance\/src\/steps\/feature\_ui\_page\_frame\.rs\:3416

UnchangedCompatible

```text
It selects nav.board-actions a.report-link, which only the first board nav carries.
```

stylesheet

crates\/foundry\-app\/static\/css\/foundry\.241c0712\.css\:503

UnchangedCompatible

```text
The switcher reuses .board-actions and .board-actions a.button, so the content-hashed filename keeps its sha256 prefix and no colour-token region changes.
```

crate manifest

crates\/foundry\-app\/Cargo\.toml\:115

UnchangedCompatible

```text
proptest 1 is already a dev-dependency of this crate, so no dependency, lockfile or build metadata changes.
```

##### Agreement

the board address \/team\/\{team\_slug\}\/project\/\{project\_slug\}

crates\/foundry\-app\/src\/nav\.rs\:320

Producer

UnchangedCompatible

```text
The rail href keeps the same shape from the same stored slugs.
```

the board address \/team\/\{team\_slug\}\/project\/\{project\_slug\}

crates\/foundry\-app\/src\/signin\.rs\:413

Producer

UnchangedCompatible

```text
The dashboard project cards keep the same shape from the same rows.
```

the board address \/team\/\{team\_slug\}\/project\/\{project\_slug\}

crates\/foundry\-app\/src\/project\_switcher\.rs\:1

Producer

UnchangedCompatible

```text
A new producer of the unchanged shape, built from the row stored slugs and never from a display name.
```

the board address \/team\/\{team\_slug\}\/project\/\{project\_slug\}

crates\/foundry\-app\/src\/projects\.rs\:238

Consumer

UnchangedCompatible

```text
The route and its team-scoped gate parse the same two path segments; no route, parameter or gate changes.
```

the BoardPage fields board\.html reads

crates\/foundry\-app\/src\/views\.rs\:665

Producer

Migrated

```text
Gains the destination list field.
```

the BoardPage fields board\.html reads

crates\/foundry\-app\/templates\/board\.html\:4

Consumer

Migrated

```text
Loops over the new field; Askama compiles the pairing, and both sides change in the same commit.
```

the list\_projects\_for\_workspace row tuple \(team\_slug\, project\_slug\, name\, key\_prefix\)

crates\/foundry\-store\/src\/lib\.rs\:1075

Producer

UnchangedCompatible

```text
Query, filter, ordering and tuple shape are unchanged.
```

the list\_projects\_for\_workspace row tuple \(team\_slug\, project\_slug\, name\, key\_prefix\)

crates\/foundry\-app\/src\/nav\.rs\:343

Consumer

UnchangedCompatible

```text
Keeps reading the first row only.
```

the list\_projects\_for\_workspace row tuple \(team\_slug\, project\_slug\, name\, key\_prefix\)

crates\/foundry\-app\/src\/signin\.rs\:413

Consumer

UnchangedCompatible

```text
Keeps reading every row for the dashboard list.
```

the list\_projects\_for\_workspace row tuple \(team\_slug\, project\_slug\, name\, key\_prefix\)

crates\/foundry\-app\/src\/project\_switcher\.rs\:1

Consumer

UnchangedCompatible

```text
A new consumer reading every row, using the first two fields as the address and the third as the word.
```

##### Not applicable

contract_tests

```text
Every party of the three touched contracts lives in the one foundry deployable and changes in the same commit: the BoardPage pairing is compile-checked by Askama, the board address and the row tuple are unchanged, and the slice persists, transmits and versions nothing that outlives a release. The board page HTML is observed by the acceptance oracle through the real driving port, which is where a producer-to-consumer mismatch would show.
```

prefactoring

```text
No behaviour-preserving move is needed first: show_board already assembles page chrome from session-scoped reads, build_board_page is already separated from rendering, and board.html already hosts the styled nav.board-actions row, so the switcher attaches at three existing seams. The one candidate move, lifting the project-row read out of NavContext::board_for so a single read feeds both the rail href and the switcher, is deliberately refused: it would edit nav.rs and the rail carrier while the main checkout holds uncommitted work on that file, and it would buy one cheap indexed query already issued once per render.
```

##### Boundaries

```text
HTTP GET /team/{team_slug}/project/{project_slug} on the running application with the viewer session cookie, handled by show_board at crates/foundry-app/src/projects.rs:238
```

###### Driven ports

```text
Store::list_projects_for_workspace(workspace_id, user_id) at crates/foundry-store/src/lib.rs:1075 - the member-scoped project rows
```

```text
Askama render of crates/foundry-app/templates/board.html through views::BoardPage
```

```text
board.html reads views::BoardPage, which projects::build_board_page fills from project_switcher::project_switcher_options; the pure rule depends on nothing, the async resolve_project_switcher reaches the store through AppState, and neither foundry-store, foundry-core nor nav.rs depends on project_switcher.
```

###### Failures

####### B1

```text
The member-scoped project read errors.
```

Indeterminate

```text
The board page answers 200 with its columns and offers no destination; the failure is logged at error with the read name, exactly as the rail href degradation does.
```

####### B2

```text
A destination is pressed after the viewer lost access to that team, or the project was deleted.
```

Refusal

```text
The shipped uniform resource-not-found page, with no requested slug echoed, so a foreign reach and a missing one stay byte-identical.
```

####### B3

```text
The board page render fails.
```

Refusal

```text
The shipped clean 500 full page, or the 500 error fragment for an htmx request, through the existing render-500 seam; never a half-emitted page.
```

##### Observations

```text
The destinations the served board page offers in its project-switcher region, in document order: each one word and the address it carries.
```

ordered list of \(word\, address\)

```text
project ids, key prefixes, team display names, lane and issue content, styling, which team row admitted the viewer, and two projects that carry the same name
```

```text
The HTTP status and the board heading of the page reached by following one offered destination.
```

\(status code\, heading text\)

```text
whether the board was reached from the switcher or by typing the address, and which of the viewer teams admitted it
```

##### Equality

the offered destinations of a rendered board page

```text
Two rendered switchers are equal when they offer the same words at the same addresses in the same order. Attribute order, class names, whitespace and surrounding markup do not distinguish them, and no identifier beyond the two address segments is observable.
```

##### Constructors

ProjectSwitcherOption

struct ProjectSwitcherOption \{ name\: String\, href\: String \}

project\_switcher\_options

fn project\_switcher\_options\(rows\: \&\[\(String\, String\, String\, String\)\]\, current\: \(\&str\, \&str\)\) \-\> Vec\<ProjectSwitcherOption\>

resolve\_project\_switcher

async fn resolve\_project\_switcher\(state\: \&AppState\, workspace\_id\: Uuid\, user\_id\: Uuid\, current\: \(\&str\, \&str\)\) \-\> Vec\<ProjectSwitcherOption\>

##### Laws

###### L1

```text
Every board the viewer can open other than the one they are on is offered exactly once.
```

Invariant

Domain

crates\/foundry\-app\/src\/project\_switcher\.rs project\_switcher\_options

###### Treatment

Broad

###### Generator

```text
lists of 0 to 8 member-scoped rows (team_slug, project_slug, name, key_prefix) over a small slug and name alphabet, with the current pair drawn from the generated list
```

8 rows per case\, 256 cases

proptest deterministic default seed\; a failure replays from the printed seed and its shrunk case is pinned as a regression example

###### Must include

```text
a list whose only row is the current project
```

```text
two rows on different teams
```

```text
a row whose name-derived slug differs from its project slug
```

```text
two rows carrying the same name
```

flat rows\, no nesting

```text
proptest shrinks the row list and the current index toward the shortest list that still omits, duplicates or mis-addresses a reachable board
```

```text
the expected words and addresses are computed in the test from the generated rows minus the current pair, never by calling the production rule
```

```text
a rule that offers only the first row, the shipped ADR-003 rail resolution, leaves every other visible board unoffered
```

###### Evidence

docs\/feature\/project\-switcher\/design\/project\_switcher\.qnt

docs\/feature\/project\-switcher\/design\/verification\-receipt\.md

###### L2

```text
No destination is offered that is not one of the rows the member-scoped read answered.
```

Invariant

Domain

crates\/foundry\-app\/src\/project\_switcher\.rs project\_switcher\_options

###### Treatment

Broad

###### Generator

```text
lists of 0 to 8 member-scoped rows (team_slug, project_slug, name, key_prefix) over a small slug and name alphabet, with the current pair drawn from the generated list
```

8 rows per case\, 256 cases

proptest deterministic default seed\; a failure replays from the printed seed and its shrunk case is pinned as a regression example

###### Must include

```text
a list whose only row is the current project
```

```text
two rows on different teams
```

```text
a row whose name-derived slug differs from its project slug
```

```text
two rows carrying the same name
```

flat rows\, no nesting

```text
proptest shrinks the row list and the current index toward the shortest list that still omits, duplicates or mis-addresses a reachable board
```

```text
every offered address is matched back against the generated rows by its two address segments
```

```text
destinations built from the workspace-wide list_projects_for_instance rows offer a board the team-scoped gate answers not-found, the shipped fix-hide-unreachable-boards incident
```

###### Evidence

docs\/feature\/project\-switcher\/design\/project\_switcher\.qnt

docs\/feature\/project\-switcher\/design\/verification\-receipt\.md

###### L3

```text
No destination addresses the board the viewer is already on.
```

Invariant

Domain

crates\/foundry\-app\/src\/project\_switcher\.rs project\_switcher\_options

###### Treatment

Broad

###### Generator

```text
lists of 0 to 8 member-scoped rows (team_slug, project_slug, name, key_prefix) over a small slug and name alphabet, with the current pair drawn from the generated list
```

8 rows per case\, 256 cases

proptest deterministic default seed\; a failure replays from the printed seed and its shrunk case is pinned as a regression example

###### Must include

```text
a list whose only row is the current project
```

```text
two rows on different teams
```

```text
a row whose name-derived slug differs from its project slug
```

```text
two rows carrying the same name
```

flat rows\, no nesting

```text
proptest shrinks the row list and the current index toward the shortest list that still omits, duplicates or mis-addresses a reachable board
```

```text
the current pair is compared against each offered address by its two segments
```

```text
a rule that forgets the exclusion offers the current board, so a destination reloads the page the viewer is looking at
```

###### Evidence

docs\/feature\/project\-switcher\/design\/project\_switcher\.qnt

docs\/feature\/project\-switcher\/design\/verification\-receipt\.md

###### L4

```text
Every destination address is its own project stored team and project slug pair, never one derived from a display name.
```

Invariant

Adapter

crates\/foundry\-app\/src\/project\_switcher\.rs project\_switcher\_options

###### Treatment

Broad

###### Generator

```text
lists of 0 to 8 member-scoped rows (team_slug, project_slug, name, key_prefix) over a small slug and name alphabet, with the current pair drawn from the generated list
```

8 rows per case\, 256 cases

proptest deterministic default seed\; a failure replays from the printed seed and its shrunk case is pinned as a regression example

###### Must include

```text
a list whose only row is the current project
```

```text
two rows on different teams
```

```text
a row whose name-derived slug differs from its project slug
```

```text
two rows carrying the same name
```

flat rows\, no nesting

```text
proptest shrinks the row list and the current index toward the shortest list that still omits, duplicates or mis-addresses a reachable board
```

```text
each address is rebuilt in the test from the row two slug fields and compared, with a row whose name-derived slug differs from its slug always present
```

```text
an address built with slugify(name) answers not-found for a project renamed after creation
```

###### Evidence

docs\/feature\/project\-switcher\/design\/project\_switcher\.qnt

docs\/feature\/project\-switcher\/design\/verification\-receipt\.md

###### L5

```text
A list read that does not answer offers no destination, and the board page still answers 200 with its columns.
```

Invariant

Infrastructure

crates\/foundry\-app\/src\/project\_switcher\.rs resolve\_project\_switcher

###### Treatment

Finite

###### Cases

```text
the read returns an error: the board page answers 200 with its columns and offers no destination
```

```text
the read answers only the current project row: the board page answers 200 and offers no destination
```

```text
the domain at this seam is closed: the read either answered its rows or it did not, so two examples exhaust it
```

###### Evidence

docs\/feature\/project\-switcher\/design\/project\_switcher\.qnt

docs\/feature\/project\-switcher\/design\/verification\-receipt\.md

###### L6

```text
The destinations appear in the same relative order as the rows the read answered, which is the shipped name order.
```

Invariant

Application

crates\/foundry\-app\/src\/project\_switcher\.rs project\_switcher\_options

###### Treatment

Broad

###### Generator

```text
lists of 0 to 8 member-scoped rows (team_slug, project_slug, name, key_prefix) over a small slug and name alphabet, with the current pair drawn from the generated list
```

8 rows per case\, 256 cases

proptest deterministic default seed\; a failure replays from the printed seed and its shrunk case is pinned as a regression example

###### Must include

```text
a list whose only row is the current project
```

```text
two rows on different teams
```

```text
a row whose name-derived slug differs from its project slug
```

```text
two rows carrying the same name
```

flat rows\, no nesting

```text
proptest shrinks the row list and the current index toward the shortest list that still omits, duplicates or mis-addresses a reachable board
```

```text
the offered words are compared against the generated row names with the current row removed, as a sequence
```

```text
a rule that collects destinations into a set or sorts them by slug puts a later name before an earlier one
```

###### Evidence

None.

##### Refuted

```text
The switcher offers every project of the workspace.
```

```text
Law scope, not a missing guard: the board gate is team-scoped (board_view then is_team_member), so the workspace project set is strictly wider than the set of boards a viewer can open. The carrier for the offered set must therefore be the member-scoped read, not the workspace.
```

```text
A viewer on team general only, in a workspace that also holds project infra on team platform: the offered infra destination answers the uniform not-found page, which is the shipped fix-hide-unreachable-boards incident reproduced on a new surface.
```

```text
The rail resolved Board href can supply the switcher destinations.
```

```text
Carrier, not scope: ADR-003 resolves that href to the workspace first project only and NavContext holds one href string, so the carrier cannot express a destination list at all.
```

```text
From the auth-v2 board with sandbox and infra both visible, the rail href names sandbox alone, so infra stays unreachable - the model mutant that routes the rule through that resolution violates everyOtherOpenableBoardIsOnePressAway.
```

##### Claims

###### C1

```text
A destination cannot be built without an address: ProjectSwitcherOption has two required String fields and no constructor that omits the href, and Rust refuses a literal that leaves either field out.
```

```text
A destination with an empty or guessed address is a dead link on the one affordance the viewer is given for leaving the board.
```

crates\/foundry\-app\/src\/project\_switcher\.rs

```text
the member-scoped rows (team_slug, project_slug, name, key_prefix) and the current board slug pair
```

project\_switcher\_options

crates\/foundry\-app\/src\/views\.rs BoardPage\.project\_switcher\, rendered by crates\/foundry\-app\/templates\/board\.html

```text
the destinations of the served board page
```

```text
Rust refuses a missing field but not a wrong string: a hand-built ProjectSwitcherOption literal or a format! address anywhere in foundry-app is still representable, and the Askama template is text, so a literal address typed into the switcher region compiles. The check-arch owner law and the acceptance oracle are what keep the producer single; mainstream Rust types centralise the construction, they do not prove the address right.
```

##### States

Admitted

```text
a viewer whose only visible project is the board they are on: the page renders with no destination
```

crates\/foundry\-app\/src\/project\_switcher\.rs

Admitted

```text
a viewer with several visible projects across several teams: every other one is a destination, in name order
```

crates\/foundry\-app\/src\/project\_switcher\.rs

Admitted

```text
a member-scoped read that does not answer: the page renders 200 with no destination and the failure is logged
```

crates\/foundry\-app\/src\/project\_switcher\.rs

Excluded

```text
a destination addressing a board the team-scoped gate answers not-found
```

crates\/foundry\-app\/src\/project\_switcher\.rs

Excluded

```text
a destination addressing the board the viewer is already on
```

crates\/foundry\-app\/src\/project\_switcher\.rs

Excluded

```text
a second aria-current page mark on the board document
```

crates\/foundry\-app\/templates\/board\.html

Unknown

```text
how the header reads for a viewer who can see dozens of projects: every one is rendered, with no overflow, grouping or search affordance
```

product owner

Unknown

```text
whether the sibling board-family pages, the change report and the issue detail, need the same affordance
```

product owner

Unknown

```text
whether a viewer wants the current board named in the switcher region as well as in the board heading
```

product owner

##### Models

Quint

docs\/feature\/project\-switcher\/design\/project\_switcher\.qnt

###### Properties

everyOtherOpenableBoardIsOnePressAway

Invariant

```text
When the read answered, every board the viewer can open except the current one is in the offered set.
```

project\_switcher\_options

crates\/foundry\-app\/src\/project\_switcher\.rs

everyOfferedBoardIsOneTheViewerCanOpen

Invariant

```text
The projects of the offered set are a subset of the boards the viewer can open.
```

project\_switcher\_options

crates\/foundry\-app\/src\/project\_switcher\.rs

noOfferLeadsBackToTheCurrentBoard

Invariant

```text
The current board is not among the projects of the offered set.
```

project\_switcher\_options

crates\/foundry\-app\/src\/project\_switcher\.rs

everyAddressIsItsOwnStoredBoard

Invariant

```text
Each offered address is the stored team and project slug pair of its own project.
```

ProjectSwitcherOption\.href

crates\/foundry\-app\/src\/project\_switcher\.rs

aFailedListReadOffersNoBoard

Invariant

```text
When the read did not answer, the offered set is empty.
```

resolve\_project\_switcher

crates\/foundry\-app\/src\/project\_switcher\.rs

###### Atoms

State

visible

the rows of Store\:\:list\_projects\_for\_workspace\(workspace\_id\, user\_id\)

crates\/foundry\-store\/src\/lib\.rs\:1075

None.

State

current

the \(team\_slug\, project\_slug\) pair show\_board resolved from the request path

crates\/foundry\-app\/src\/projects\.rs\:240

None.

State

readOk

whether that read answered\, at the degradation site of resolve\_project\_switcher

crates\/foundry\-app\/src\/project\_switcher\.rs

None.

State

offered

BoardPage\.project\_switcher as rendered

crates\/foundry\-app\/src\/views\.rs\:665

None.

Constant

allProjects

model\-only\: no runtime symbol holds the workspace project universe

docs\/feature\/project\-switcher\/design\/project\_switcher\.qnt

None.

Action

arrive

one show\_board render

crates\/foundry\-app\/src\/projects\.rs\:238

```text
one HTTP GET render: the member-scoped read and the page render both happen inside it and the model collapses them into a single step, so it claims nothing about a change between them
```

###### Assumptions

```text
the board gate already admitted the current board, so the viewer can open it
```

```text
the member-scoped read rows are exactly the boards the team-scoped gate admits, which is what fix-hide-unreachable-boards established
```

```text
a board address is the stored (team_slug, project_slug) pair of a row
```

```text
the list read either answers its rows or answers nothing at all
```

```text
one state is one rendered board page: the model carries no ordering, no markup and no concurrency
```

###### Mutants

######## N1

```text
The rule offers only the default project, the shipped ADR-003 first-project-only rail resolution; killed by a counterexample where a second visible board is left unoffered.
```

###### Kills

everyOtherOpenableBoardIsOnePressAway

######## N2

```text
The rule offers the workspace project universe instead of the member-scoped rows; killed by a counterexample offering a board of a team the viewer is not on.
```

###### Kills

everyOfferedBoardIsOneTheViewerCanOpen

######## N3

```text
The rule drops the exclusion of the current board; killed by a counterexample offering the board the viewer is on.
```

###### Kills

noOfferLeadsBackToTheCurrentBoard

######## N4

```text
The rule addresses each board with the slug its display name would produce; killed by a counterexample on the renamed project.
```

###### Kills

everyAddressIsItsOwnStoredBoard

######## N5

```text
The rule ignores the failed read and offers the rows anyway; killed by a counterexample offering destinations while the read did not answer.
```

###### Kills

aFailedListReadOffersNoBoard

##### Closure

```text
the board page project-switcher destinations
```

Safety

Pass

DesignedNotBuilt

```text
The three exclusions - a board the viewer cannot open, the current board, an address derived from a display name - hold as invariants under quint verify on the Apalache backend and quint run --invariant, each killed by its own mutant. No production code exists yet.
```

###### Evidence

docs\/feature\/project\-switcher\/design\/project\_switcher\.qnt

docs\/feature\/project\-switcher\/design\/verification\-receipt\.md

```text
the board page project-switcher destinations
```

Inhabitation

Pass

DesignedNotBuilt

```text
An intended non-empty destination list is constructible from admitted input: three member-scoped rows on two teams with the middle row current yield two destinations through project_switcher_options; the model carries a non-empty offered set in every non-degraded state with two openable boards.
```

###### Evidence

docs\/feature\/project\-switcher\/design\/project\_switcher\.qnt

docs\/feature\/project\-switcher\/design\/verification\-receipt\.md

```text
the board page project-switcher destinations
```

PublicReachability

Pass

DesignedNotBuilt

```text
The chain is acyclic and buildable: the rows of Store::list_projects_for_workspace (crates/foundry-store/src/lib.rs:1075) reach project_switcher_options (crates/foundry-app/src/project_switcher.rs, to be created), then BoardPage.project_switcher (crates/foundry-app/src/views.rs:665), then crates/foundry-app/templates/board.html, observed by HTTP GET /team/{team_slug}/project/{project_slug} at crates/foundry-app/src/projects.rs:238. Every hop but the new module is an existing symbol.
```

###### Evidence

docs\/feature\/project\-switcher\/design\/project\_switcher\.qnt

docs\/feature\/project\-switcher\/design\/verification\-receipt\.md

```text
the board page project-switcher destinations
```

Liveness

Pass

DesignedNotBuilt

```text
No liveness claim applies: one synchronous render answers or degrades inside the request, and the slice has no queue, retry, background step, lock or eventual state, so nothing must eventually happen. The model carries no temporal property and no fairness assumption.
```

###### Evidence

docs\/feature\/project\-switcher\/design\/project\_switcher\.qnt

docs\/feature\/project\-switcher\/design\/verification\-receipt\.md

##### Risks

###### Y1

Stressor

```text
Negates the assumption that the list read answers: the member-scoped read errors or times out.
```

```text
The board page answers 200 with its heading and its columns.
```

```text
No destination is offered at all.
```

```text
A 500, a stale destination list, or an address built from anything but a stored row.
```

```text
While the read keeps failing the viewer can leave the board only by the rail Board item or the dashboard; nothing tells them the switcher is degraded rather than empty.
```

crates\/foundry\-app\/src\/project\_switcher\.rs

###### Y2

Stressor

```text
Negates the assumption that a workspace holds a handful of projects: the viewer can see dozens.
```

```text
Every visible board stays one press away.
```

```text
The switcher row wraps and the page header grows.
```

```text
The board columns becoming unreachable, or the page failing to render.
```

```text
No overflow, grouping, search or pagination affordance; the header cost grows linearly with the project count.
```

product owner

###### Y3

Stressor

```text
Negates the assumption that team membership holds still: the viewer is removed from a team between the render and the press.
```

```text
The team-scoped gate still decides who enters a board.
```

```text
The offered destination answers the shipped uniform not-found page with no slug echoed.
```

```text
The destination opening a board the gate would now refuse.
```

```text
The page is a snapshot and is never revalidated after render; the stale destination survives until the next load.
```

crates\/foundry\-app\/src\/projects\.rs\:238

###### Y4

Stressor

```text
Second stressor set, walked over the finished design: negates the assumption that a project slug outlives the render - a project is renamed, soft-deleted or restored after the page was served.
```

```text
Every destination keeps addressing its own stored slug pair, which a rename does not change.
```

```text
A destination to a project deleted after the render answers the uniform not-found page.
```

```text
An address re-derived from a display name, which a name-only rename would break.
```

```text
A destination can address a project that no longer exists; the viewer sees the uniform not-found page and must reload the board.
```

crates\/foundry\-app\/src\/project\_switcher\.rs

###### Y5

SinglePointOfFailure

```text
Store::list_projects_for_workspace now feeds three surfaces: the dashboard project list, the rail Board href and the switcher.
```

```text
One owner decides which boards may be offered, so the three surfaces cannot disagree.
```

```text
All three degrade together when that read fails.
```

```text
A second project-list query for any of the three surfaces.
```

```text
A wrong filter in that one query mis-offers boards on three surfaces at once; the store test crates/foundry-store/tests/list_projects_for_workspace.rs and the new check-arch owner law are its only guards.
```

crates\/foundry\-store\/src\/lib\.rs\:1075

###### Y6

Bypass

```text
The template is text and Rust refuses only a missing field: a literal address typed into the switcher region, or a hand-built ProjectSwitcherOption or format! address elsewhere in foundry-app, is representable and compiles.
```

```text
The single producer stays the only intended path.
```

```text
Nothing: the bypass has no legitimate use on this surface.
```

```text
A destination address that no stored row produced.
```

```text
No type refuses it; the acceptance oracle two-project scenario and the check-arch owner law are what catch it.
```

xtask\/src\/check\_arch\.rs

##### Architectural tests

###### T1

```text
The member-scoped read is the single owner of which boards may be offered: no production source under crates/foundry-app/src outside instance_admin.rs may name Store::list_projects_for_instance or any workspace-wide project read, so no surface that offers a board can be built from rows the team-scoped gate would refuse. The law is enumerated from the crate sources, so a surface added later is governed without editing the rule, and an unreadable source tree is itself the violation.
```

xtask\/src\/check\_arch\.rs

```text
scripts/test-in-lima.sh env CARGO_BUILD_JOBS=4 cargo xtask check-arch
```

##### Contract tests

None.

## ADRs

- 004 Board page offers every other visible board — Accepted
