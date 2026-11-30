// project-switcher promise P1 — WHICH BOARDS ARE ONE PRESS AWAY FROM A BOARD.
//
// Built from brief.md promise P1 only (a public product fact: from any project
// board, the viewer can open the board of any other project in the workspace
// that they can see, including the default project) plus the shipped facts the
// design reads: the board gate is TEAM-scoped (foundry_services::board::
// board_view -> Store::is_team_member), the one list of boards a viewer may be
// offered is the member-scoped Store::list_projects_for_workspace, and a board
// address is /team/{team_slug}/project/{project_slug} built from the STORED
// slugs (never re-derived from a display name, the renamed-project defect).
//
// THE LAW IS A RELATION BETWEEN TWO SETS, not a property of one page: what the
// gate ADMITS and what the board page OFFERS. The shipped rail resolves Board
// to the workspace's FIRST project only (ADR-003), so from a second project's
// board the admitted set is larger than the offered set by every project but
// one — the observed defect, and the reason the law is stated in both
// directions plus a self-exclusion.
//
// A state of this module is ONE rendered board page: who the viewer is was
// already decided by the gate, so `current` is always a board the viewer can
// open, and `readOk` is whether the switcher's own list read answered.
module projectSwitcher {
  // A project, by the two slugs that address its board and the slug its
  // DISPLAY NAME would produce. `renamed` is the project whose name has since
  // diverged from its URL identity; it exists so an address re-derived from a
  // name is a representable wrong answer rather than an invisible one.
  type Proj = { team: str, slug: str, nameSlug: str }

  // A board address, as the pair the route family is built from.
  type Href = { team: str, slug: str }

  // One offered destination of the switcher: the project it names and the
  // address it carries.
  type Offer = { proj: Proj, href: Href }

  pure val defaultProject: Proj = { team: "general", slug: "sandbox", nameSlug: "sandbox" }
  pure val renamed: Proj = { team: "general", slug: "auth-v2", nameSlug: "authentication" }
  pure val sibling: Proj = { team: "platform", slug: "infra", nameSlug: "infra" }
  // A project of a team the viewer does NOT belong to: the workspace holds it,
  // the team-scoped board gate refuses it. It is in `allProjects` and may be
  // outside `visible`, which is what makes an unscoped read a wrong answer.
  pure val closed: Proj = { team: "closed", slug: "secret", nameSlug: "secret" }

  pure val allProjects: Set[Proj] = Set(defaultProject, renamed, sibling, closed)

  pure def addressOf(p: Proj): Href = { team: p.team, slug: p.slug }
  pure def offerFor(p: Proj): Offer = { proj: p, href: addressOf(p) }

  // What the switcher's own list read answers: the member-scoped rows, or
  // nothing at all when that read failed (the rail's shipped degradation —
  // never a stale or guessed list).
  pure def listRead(vis: Set[Proj], ok: bool): Set[Proj] = if (ok) vis else Set()

  // THE RULE UNDER TEST: offer every board the read answered except the board
  // the viewer is already on, each at its own stored address.
  pure def switcher(vis: Set[Proj], cur: Proj, ok: bool): Set[Offer] =
    listRead(vis, ok).exclude(Set(cur)).map(p => offerFor(p))

  // The board the viewer is on. The gate admitted it, so it is always one of
  // the boards the viewer can open.
  var current: Proj
  // The boards the viewer can open: the team-scoped gate's own answer, which
  // the switcher must not contradict in either direction.
  var visible: Set[Proj]
  // Whether the switcher's list read answered.
  var readOk: bool
  // The destinations the rendered board page offers.
  var offered: Set[Offer]

  action renderBoardPage(cur: Proj, vis: Set[Proj], ok: bool): bool = all {
    current' = cur,
    visible' = vis,
    readOk' = ok,
    offered' = switcher(vis, cur, ok),
  }

  // One arrival on one board page. Every state of this module is a rendered
  // page, so every invariant below reads a document the viewer could be
  // looking at.
  action arrive: bool =
    nondet cur = oneOf(allProjects)
    nondet vis = oneOf(powerset(allProjects).filter(s => s.contains(cur)))
    nondet ok = oneOf(Set(true, false))
    renderBoardPage(cur, vis, ok)

  action init = arrive
  action step = arrive

  val projectsOffered: Set[Proj] = offered.map(o => o.proj)

  // P1, as four refusals plus the degradation, each read against the GATE's
  // own sets rather than against the rule that produced the page.

  // Reachability: no board the viewer can open is more than one press away.
  // This is the direction ADR-003's first-project-only rail breaks.
  val everyOtherOpenableBoardIsOnePressAway: bool =
    not(readOk) or visible.exclude(Set(current)).subseteq(projectsOffered)

  // Safety: nothing is offered that the viewer cannot open, so no offered
  // destination answers not-found (the fix-hide-unreachable-boards incident).
  val everyOfferedBoardIsOneTheViewerCanOpen: bool = projectsOffered.subseteq(visible)

  // No destination leads back to the board the viewer is already on.
  val noOfferLeadsBackToTheCurrentBoard: bool = not(projectsOffered.contains(current))

  // Every address is its own project's stored board address, never one
  // re-derived from a display name.
  val everyAddressIsItsOwnStoredBoard: bool =
    offered.forall(o => o.href == { team: o.proj.team, slug: o.proj.slug })

  // A list read that did not answer offers no board at all: an empty switcher,
  // never a stale or guessed destination.
  val aFailedListReadOffersNoBoard: bool = readOk or offered == Set()
}
