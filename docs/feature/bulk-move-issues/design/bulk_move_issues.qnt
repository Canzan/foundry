// Bulk move of selected issues from one board to another board.
//
// Claims modelled here: re-keying never collides with a number the target
// already gave out, a moved issue always sits in a lane its NEW project owns,
// a batch is all-or-nothing, only a member of BOTH boards ever moves an issue,
// and the two-project lock order can reach no wait cycle.
//
// Atom -> runtime symbol mapping and what the model does not cover are
// recorded in the design facts, not here.
module bulk_move_issues {
  // ----------------------------------------------------------- constants
  val projects = Set("p1", "p2")
  val movers = Set("m1", "m2")
  val noMover = "none"
  val noProject = "none"

  // Total lock order over projects (the runtime orders by project uuid).
  val rank: str -> int = Map("p1" -> 1, "p2" -> 2)

  // Board order per project. Both boards own a "backlog" lane (the same-named
  // case); each owns one lane the other lacks (the first-lane fallback case).
  val laneRows: str -> List[str] = Map(
    "p1" -> List("backlog", "review"),
    "p2" -> List("backlog", "done")
  )

  // m1 may write both boards; m2 may write p1 only (the over-reach case).
  val memberOf: str -> Set[str] = Map(
    "m1" -> Set("p1", "p2"),
    "m2" -> Set("p1")
  )

  type Issue = { home: str, number: int, lane: str }

  // ----------------------------------------------------------- state
  var issues: str -> Issue
  var nextNumber: str -> int
  var lockOwner: str -> str       // project -> holder, or noMover
  var held: str -> Set[str]       // mover -> projects it holds
  var waitingFor: str -> str      // mover -> project it waits for, or noProject
  var reqSrc: str -> str          // mover -> requested source board
  var reqTgt: str -> str          // mover -> requested target board
  var selection: str -> Set[str]  // mover -> the requested batch
  var active: str -> bool         // mover -> a batch is in flight
  var movedInBatch: str -> Set[str]  // mover -> what its batch actually moved
  var movedBy: str -> str         // issue -> mover that last moved it
  var movedFrom: str -> str       // issue -> board it was moved out of

  val everyIssueId = Set("i1", "i2", "i3", "i4")

  action init = all {
    issues' = Map(
      "i1" -> { home: "p1", number: 1, lane: "backlog" },
      "i2" -> { home: "p1", number: 2, lane: "review" },
      "i3" -> { home: "p2", number: 1, lane: "done" }
    ),
    nextNumber' = Map("p1" -> 3, "p2" -> 2),
    lockOwner' = Map("p1" -> noMover, "p2" -> noMover),
    held' = Map("m1" -> Set(), "m2" -> Set()),
    waitingFor' = Map("m1" -> noProject, "m2" -> noProject),
    reqSrc' = Map("m1" -> noProject, "m2" -> noProject),
    reqTgt' = Map("m1" -> noProject, "m2" -> noProject),
    selection' = Map("m1" -> Set(), "m2" -> Set()),
    active' = Map("m1" -> false, "m2" -> false),
    movedInBatch' = Map("m1" -> Set(), "m2" -> Set()),
    movedBy' = everyIssueId.mapBy(i => noMover),
    movedFrom' = everyIssueId.mapBy(i => noProject),
  }

  // ----------------------------------------------------------- pure core
  // The two locks a move needs, in the total order.
  pure def lockPlan(src: str, tgt: str): List[str] =
    if (rank.get(src) < rank.get(tgt)) List(src, tgt) else List(tgt, src)

  pure def nextWanted(plan: List[str], heldSet: Set[str]): str =
    if (not(heldSet.contains(plan[0]))) plan[0]
    else if (not(heldSet.contains(plan[1]))) plan[1]
    else noProject

  pure def laneOwned(project: str, lane: str): bool =
    laneRows.get(project).indices().exists(k => laneRows.get(project)[k] == lane)

  // Same-named lane when the target owns it, else the target's first lane.
  pure def mapLane(tgt: str, srcLane: str): str =
    if (laneOwned(tgt, srcLane)) srcLane else laneRows.get(tgt)[0]

  // One freshly allocated block: base .. base+|sel|-1, handed out in the
  // source board's own number order.
  pure def plannedNumber(sel: Set[str], iss: str -> Issue, base: int, i: str): int =
    base + sel.filter(j => iss.get(j).number < iss.get(i).number).size()

  pure def moved(iss: str -> Issue, sel: Set[str], tgt: str, base: int): str -> Issue =
    iss.keys().mapBy(i =>
      if (sel.contains(i))
        { home: tgt,
          number: plannedNumber(sel, iss, base, i),
          lane: mapLane(tgt, iss.get(i).lane) }
      else iss.get(i))

  // ----------------------------------------------------------- actions
  // A member ticks issues on a board and presses Move to. No rights are
  // checked here: an over-reach request is admitted and refused at commit.
  action requestMove(m: str, src: str, tgt: str): bool = all {
    not(active.get(m)),
    held.get(m) == Set(),
    src != tgt,
    nondet sel = issues.keys().filter(i => issues.get(i).home == src).powerset().oneOf()
    all {
      sel != Set(),
      selection' = selection.set(m, sel),
    },
    active' = active.set(m, true),
    reqSrc' = reqSrc.set(m, src),
    reqTgt' = reqTgt.set(m, tgt),
    movedInBatch' = movedInBatch.set(m, Set()),
    issues' = issues,
    nextNumber' = nextNumber,
    lockOwner' = lockOwner,
    held' = held,
    waitingFor' = waitingFor,
    movedBy' = movedBy,
    movedFrom' = movedFrom,
  }

  // Take the next lock in the total order, or wait for it.
  action lockStep(m: str): bool = all {
    active.get(m),
    val want = nextWanted(lockPlan(reqSrc.get(m), reqTgt.get(m)), held.get(m))
    all {
      want != noProject,
      if (lockOwner.get(want) == noMover)
        all {
          lockOwner' = lockOwner.set(want, m),
          held' = held.set(m, held.get(m).union(Set(want))),
          waitingFor' = waitingFor.set(m, noProject),
        }
      else
        all {
          lockOwner' = lockOwner,
          held' = held,
          waitingFor' = waitingFor.set(m, want),
        },
    },
    issues' = issues,
    nextNumber' = nextNumber,
    reqSrc' = reqSrc,
    reqTgt' = reqTgt,
    selection' = selection,
    active' = active,
    movedInBatch' = movedInBatch,
    movedBy' = movedBy,
    movedFrom' = movedFrom,
  }

  def bothLocks(m: str): bool =
    active.get(m) and held.get(m).size() == 2

  // Commit: rights on both boards, every ticked issue still on the source
  // board. One allocated block, one lane mapping, all issues at once.
  action commitMove(m: str): bool = all {
    bothLocks(m),
    memberOf.get(m).contains(reqSrc.get(m)),
    memberOf.get(m).contains(reqTgt.get(m)),
    selection.get(m).forall(i => issues.get(i).home == reqSrc.get(m)),
    val sel = selection.get(m)
    val tgt = reqTgt.get(m)
    val base = nextNumber.get(tgt)
    all {
      issues' = moved(issues, sel, tgt, base),
      nextNumber' = nextNumber.set(tgt, base + sel.size()),
      movedInBatch' = movedInBatch.set(m, sel),
      movedBy' = movedBy.keys().mapBy(i => if (sel.contains(i)) m else movedBy.get(i)),
      movedFrom' = movedFrom.keys().mapBy(i =>
        if (sel.contains(i)) reqSrc.get(m) else movedFrom.get(i)),
    },
    lockOwner' = lockOwner.keys().mapBy(p =>
      if (held.get(m).contains(p)) noMover else lockOwner.get(p)),
    held' = held.set(m, Set()),
    waitingFor' = waitingFor.set(m, noProject),
    selection' = selection,
    active' = active.set(m, false),
    reqSrc' = reqSrc,
    reqTgt' = reqTgt,
  }

  // Refusal: missing rights, or an issue that another batch already moved.
  // Nothing is written; the locks go back.
  action refuseMove(m: str): bool = all {
    bothLocks(m),
    not(memberOf.get(m).contains(reqSrc.get(m)))
      or not(memberOf.get(m).contains(reqTgt.get(m)))
      or not(selection.get(m).forall(i => issues.get(i).home == reqSrc.get(m))),
    issues' = issues,
    nextNumber' = nextNumber,
    movedInBatch' = movedInBatch.set(m, Set()),
    movedBy' = movedBy,
    movedFrom' = movedFrom,
    lockOwner' = lockOwner.keys().mapBy(p =>
      if (held.get(m).contains(p)) noMover else lockOwner.get(p)),
    held' = held.set(m, Set()),
    waitingFor' = waitingFor.set(m, noProject),
    selection' = selection,
    active' = active.set(m, false),
    reqSrc' = reqSrc,
    reqTgt' = reqTgt,
  }

  // A concurrent single-issue create on a board: it takes the next number
  // under the same project row lock.
  action fileIssue(p: str): bool = all {
    not(issues.keys().contains("i4")),
    lockOwner.get(p) == noMover,
    issues' = issues.put("i4",
      { home: p, number: nextNumber.get(p), lane: laneRows.get(p)[0] }),
    nextNumber' = nextNumber.set(p, nextNumber.get(p) + 1),
    lockOwner' = lockOwner,
    held' = held,
    waitingFor' = waitingFor,
    reqSrc' = reqSrc,
    reqTgt' = reqTgt,
    selection' = selection,
    active' = active,
    movedInBatch' = movedInBatch,
    movedBy' = movedBy,
    movedFrom' = movedFrom,
  }

  action step = any {
    nondet m = movers.oneOf()
    nondet src = projects.oneOf()
    nondet tgt = projects.oneOf()
    requestMove(m, src, tgt),
    nondet m = movers.oneOf()
    lockStep(m),
    nondet m = movers.oneOf()
    commitMove(m),
    nondet m = movers.oneOf()
    refuseMove(m),
    nondet p = projects.oneOf()
    fileIssue(p),
  }

  // ----------------------------------------------------------- invariants
  val everyIssueNumberIsUniqueInItsProject =
    issues.keys().forall(a => issues.keys().forall(b =>
      a == b
        or issues.get(a).home != issues.get(b).home
        or issues.get(a).number != issues.get(b).number))

  val everyIssueSitsInALaneOfItsOwnProject =
    issues.keys().forall(i => laneOwned(issues.get(i).home, issues.get(i).lane))

  val aMoveIsAllOrNothing =
    movers.forall(m =>
      movedInBatch.get(m) == Set()
        or (movedInBatch.get(m) == selection.get(m)
            and selection.get(m).forall(i =>
              issues.get(i).home == reqTgt.get(m) and movedBy.get(i) != noMover)))

  val onlyAMemberOfBothBoardsEverMovesAnIssue =
    issues.keys().forall(i =>
      movedBy.get(i) == noMover
        or (memberOf.get(movedBy.get(i)).contains(movedFrom.get(i))
            and memberOf.get(movedBy.get(i)).contains(issues.get(i).home)))

  val noLockCycleIsEverReached =
    movers.forall(a => movers.forall(b =>
      a == b
        or not(held.get(b).contains(waitingFor.get(a))
               and held.get(a).contains(waitingFor.get(b)))))
}
