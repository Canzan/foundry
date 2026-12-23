// ADR-EIP-008 decision 3: can the Foundry bot post in one Discord channel?
//
// Models Discord's documented permission resolution (docs.discord.com,
// topics/permissions, compute_permissions) for the two bits Foundry reads,
// VIEW_CHANNEL and SEND_MESSAGES, plus ADMINISTRATOR.
//
// Runtime mapping (foundry-integrations, module discord_permissions):
//   base       <-> PermissionFacts.base  (@everyone role | the bot's roles)
//   isOwner    <-> PermissionFacts.is_owner
//   everyoneOw <-> PermissionFacts.everyone_overwrite
//   rolesOw    <-> PermissionFacts.roles_overwrite (deny and allow of the
//                  bot's roles' overwrites, each already OR-ed together)
//   memberOw   <-> PermissionFacts.member_overwrite
//   canPost    <-> discord_can_post(&PermissionFacts) -> bool
//
// Representation limit: overwrites range over {VIEW, SEND} only. Discord
// ignores ADMINISTRATOR in a channel overwrite, so leaving it out loses no
// reachable state. Combining several role overwrites is a set union, so one
// combined pair covers any number of roles.
module discord_permissions {
  type Perm = str
  val VIEW = "view"
  val SEND = "send"
  val ADMIN = "admin"
  val ALL: Set[Perm] = Set(VIEW, SEND, ADMIN)
  val CHANNEL_PERMS: Set[Perm] = Set(VIEW, SEND)

  type Overwrite = { allow: Set[Perm], deny: Set[Perm] }

  pure def apply(p: Set[Perm], ow: Overwrite): Set[Perm] =
    p.exclude(ow.deny).union(ow.allow)

  pure def effective(base: Set[Perm], isOwner: bool, everyoneOw: Overwrite,
                     rolesOw: Overwrite, memberOw: Overwrite): Set[Perm] =
    if (isOwner or base.contains(ADMIN)) ALL
    else apply(apply(apply(base, everyoneOw), rolesOw), memberOw)

  pure def canPost(base: Set[Perm], isOwner: bool, everyoneOw: Overwrite,
                   rolesOw: Overwrite, memberOw: Overwrite): bool =
    val e = effective(base, isOwner, everyoneOw, rolesOw, memberOw)
    e.contains(VIEW) and e.contains(SEND)

  val OVERWRITES: Set[Overwrite] =
    CHANNEL_PERMS.powerset().map(a => CHANNEL_PERMS.powerset().map(d => { allow: a, deny: d })).flatten()

  // L1: the guild owner and ADMINISTRATOR pass every overwrite.
  val adminBypass: bool =
    OVERWRITES.forall(e => OVERWRITES.forall(r => OVERWRITES.forall(m =>
      canPost(Set(ADMIN), false, e, r, m) and canPost(Set(), true, e, r, m))))

  // L2: without admin, a member overwrite that denies SEND or VIEW (and does
  // not also allow it) always blocks posting, whatever the roles say.
  val memberDenyWins: bool =
    ALL.exclude(Set(ADMIN)).powerset().forall(b =>
      OVERWRITES.forall(e => OVERWRITES.forall(r => OVERWRITES.forall(m =>
        (m.deny.contains(SEND) and not(m.allow.contains(SEND)))
          implies not(canPost(b, false, e, r, m))))))

  // L3: without admin, a member overwrite that allows VIEW and SEND always
  // permits posting, whatever the base and the other overwrites say.
  val memberAllowWins: bool =
    ALL.exclude(Set(ADMIN)).powerset().forall(b =>
      OVERWRITES.forall(e => OVERWRITES.forall(r =>
        CHANNEL_PERMS.powerset().forall(d =>
          canPost(b, false, e, r, { allow: CHANNEL_PERMS, deny: d })))))

  // L4: a role overwrite's allow beats the @everyone overwrite's deny when
  // the member overwrite is empty.
  val roleAllowBeatsEveryoneDeny: bool =
    ALL.exclude(Set(ADMIN)).powerset().forall(b =>
      CHANNEL_PERMS.powerset().forall(ed =>
        canPost(b, false, { allow: Set(), deny: ed },
                { allow: CHANNEL_PERMS, deny: Set() }, { allow: Set(), deny: Set() })))

  // L5: no VIEW in the effective set means no posting (Discord: denying
  // VIEW_CHANNEL implicitly denies the rest).
  val viewGates: bool =
    ALL.powerset().forall(b => Set(true, false).forall(o =>
      OVERWRITES.forall(e => OVERWRITES.forall(r => OVERWRITES.forall(m =>
        not(effective(b, o, e, r, m).contains(VIEW)) implies not(canPost(b, o, e, r, m)))))))

  // Mutant check: a wrong order (member overwrite applied before role
  // overwrites) must break L2, or L2 has no teeth.
  pure def wrongOrder(base: Set[Perm], memberOw: Overwrite, rolesOw: Overwrite): bool =
    val e = apply(apply(base, memberOw), rolesOw)
    e.contains(VIEW) and e.contains(SEND)
  val mutantCaught: bool =
    OVERWRITES.exists(r => OVERWRITES.exists(m =>
      m.deny.contains(SEND) and not(m.allow.contains(SEND))
        and wrongOrder(CHANNEL_PERMS, m, r)))

  val allLaws: bool =
    adminBypass and memberDenyWins and memberAllowWins
      and roleAllowBeatsEveryoneDeny and viewGates and mutantCaught

  var checked: bool
  action init = checked' = allLaws
  action step = checked' = checked
  val lawsHold = checked
}
