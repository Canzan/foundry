// ADR-WO-001: the owner of one workspace, across every operation that
// changes its memberships.
//
// Runtime mapping:
//   role[u]          <-> workspace_memberships.role for (workspace, u); "none" = no row
//   owner            <-> the set of rows with workspace_memberships.is_owner = true
//   addMember        <-> invite accept / doctor add (role member or admin, never owner)
//   setRole          <-> Store::set_workspace_role (guards LastAdmin, IsOwner)
//   remove           <-> Store::remove_workspace_member (guards LastAdmin, IsOwner)
//   transfer         <-> Store::set_workspace_owner (guard: target is an admin)
//
// Each action is one transaction. The design serialises them on the workspace
// row (SELECT ... FOR UPDATE) and the target membership row, so atomic actions
// are a faithful model of the interleavings (ADR-WO-001 decision 4).
module workspace_owner {
  type Role = str
  val NONE = "none"
  val MEMBER = "member"
  val ADMIN = "admin"
  val USERS: Set[str] = Set("a", "b", "c")
  val ROLES: Set[Role] = Set(NONE, MEMBER, ADMIN)

  var role: str -> Role
  var owner: Set[str]

  pure def admins(r: str -> Role): Set[str] = USERS.filter(u => r.get(u) == ADMIN)

  // The migration: any membership with at least one admin; the owner is one
  // admin (the earliest; which one does not matter to the laws).
  action init = {
    nondet ra = ROLES.oneOf()
    nondet rb = ROLES.oneOf()
    nondet rc = ROLES.oneOf()
    val r = Map("a" -> ra, "b" -> rb, "c" -> rc)
    all {
      admins(r).size() > 0,
      nondet first = admins(r).oneOf()
      all { role' = r, owner' = Set(first) },
    }
  }

  action addMember(u: str, r: Role): bool = all {
    role.get(u) == NONE, r != NONE,
    role' = role.set(u, r), owner' = owner,
  }

  // Refused (nothing written) when it would leave no admin (LastAdmin) or
  // demote the owner (IsOwner).
  action setRole(u: str, r: Role): bool = all {
    role.get(u) != NONE, r != NONE,
    not(r == MEMBER and role.get(u) == ADMIN and admins(role).size() == 1),
    not(r == MEMBER and owner.contains(u)),
    role' = role.set(u, r), owner' = owner,
  }

  action remove(u: str): bool = all {
    role.get(u) != NONE,
    not(role.get(u) == ADMIN and admins(role).size() == 1),
    not(owner.contains(u)),
    role' = role.set(u, NONE), owner' = owner,
  }

  // Refused unless the target is an admin of the workspace.
  action transfer(u: str): bool = all {
    role.get(u) == ADMIN,
    role' = role, owner' = Set(u),
  }

  action step = {
    nondet u = USERS.oneOf()
    nondet r = ROLES.oneOf()
    any { addMember(u, r), setRole(u, r), remove(u), transfer(u) }
  }

  // L1: exactly one owner.
  val exactlyOneOwner: bool = owner.size() == 1
  // L2: the owner is an admin of the workspace.
  val ownerIsAdmin: bool = owner.forall(u => role.get(u) == ADMIN)
  val lawsHold: bool = exactlyOneOwner and ownerIsAdmin

  // ---- Inductive check, exhaustive over the finite domain ----
  // Every state that satisfies the laws, every action and argument: an
  // allowed step (its guard holds) leads to a state that satisfies the laws.
  pure def inv(r: str -> Role, o: Set[str]): bool =
    o.size() == 1 and o.forall(u => r.get(u) == ADMIN)

  val ROLE_MAPS: Set[str -> Role] =
    tuples(ROLES, ROLES, ROLES).map(t => Map("a" -> t._1, "b" -> t._2, "c" -> t._3))

  pure def addOk(r: str -> Role, u: str, x: Role): bool = r.get(u) == NONE and x != NONE
  pure def setOk(r: str -> Role, o: Set[str], u: str, x: Role): bool =
    r.get(u) != NONE and x != NONE
      and not(x == MEMBER and r.get(u) == ADMIN and admins(r).size() == 1)
      and not(x == MEMBER and o.contains(u))
  pure def removeOk(r: str -> Role, o: Set[str], u: str): bool =
    r.get(u) != NONE and not(r.get(u) == ADMIN and admins(r).size() == 1) and not(o.contains(u))
  pure def transferOk(r: str -> Role, u: str): bool = r.get(u) == ADMIN

  val inductive: bool =
    ROLE_MAPS.forall(r => USERS.forall(own => inv(r, Set(own)) implies
      USERS.forall(u => ROLES.forall(x =>
        and {
          addOk(r, u, x) implies inv(r.set(u, x), Set(own)),
          setOk(r, Set(own), u, x) implies inv(r.set(u, x), Set(own)),
          removeOk(r, Set(own), u) implies inv(r.set(u, NONE), Set(own)),
          transferOk(r, u) implies inv(r, Set(u)),
        }))))

  // Mutant: setRole without the IsOwner guard must break the check.
  pure def setNoOwnerGuard(r: str -> Role, u: str, x: Role): bool =
    r.get(u) != NONE and x != NONE
      and not(x == MEMBER and r.get(u) == ADMIN and admins(r).size() == 1)
  val mutantCaught: bool =
    ROLE_MAPS.exists(r => USERS.exists(own => inv(r, Set(own)) and
      USERS.exists(u => ROLES.exists(x =>
        setNoOwnerGuard(r, u, x) and not(inv(r.set(u, x), Set(own)))))))

  val proofHolds: bool = inductive and mutantCaught
}
