# Feature: workspace-owner (ADR-WO-001, docs/feature/workspace-owner/
# architecture.md). Each workspace has one owner, an admin, set by the upgrade
# to the earliest admin and changed by any workspace admin. The Discord
# connected line "<server name> by <workspace owner>" is its first consumer.
#
# Lane: the default lane, real Postgres, the in-process app and the prebuilt
# `foundry` binary. No container, no browser, no fixed port, no sleep.
#
# Slices (the brief's value graph):
#   @wo-01 the owner exists and is protected;
#   @wo-02 a workspace admin changes the owner.
#
# Obligations, and the finite domain each covers. People are the five of the
# Background roster; roles are {admin, member}; the outcomes are the closed
# lists of WO d3/d4 (set_workspace_role: Changed | Unchanged | NotMember |
# LastAdmin | IsOwner; remove_workspace_member: Removed | NotMember |
# LastAdmin | IsOwner | LastLead; set_workspace_owner: Changed | Unchanged |
# NotAdmin).
#
# | # | Obligation (WO) | State |
# |---|---|---|
# | 1 | d1 backfill: the earliest admin of an upgraded workspace owns it | Tested — "The upgrade makes the workspace's earliest admin its owner" |
# | 2 | d2 creation: a new workspace's first admin owns it | Tested — "The first admin of a newly provisioned workspace owns it" |
# | 3 | d6 way in: the integrations page names the owner and links to the owner page | Tested — "A workspace admin reads who owns the workspace, and can change it" |
# | 4 | d6 door: a member gets the uniform 404 on both owner doors | Tested — "A member never reaches the workspace owner doors" |
# | 5 | d6 door: a signed-out visitor is turned away from both owner doors | Tested — "A signed-out visitor is sent to sign in from the workspace owner doors" (see the note on the authority below) |
# | 6 | d3/d6 demote the owner is refused, nothing written | Tested — "Making the owner a member is refused" |
# | 7 | d3 last-admin is answered before ownership | Tested — "When the owner is the only admin, the operator is told to make another admin first" |
# | 8 | d3 remove the owner is refused, membership kept | Tested — "Removing the owner from the workspace is refused" |
# | 9 | d5/R1 a workspace written past the store has no owner, and no error | Tested — "A workspace written straight into the database has no owner" |
# | 10 | d4/d6/d7 an admin hands the workspace to another admin | Tested — "The owner hands the workspace to another admin" |
# | 11 | R5 any admin may take ownership | Tested — "Any workspace admin can take ownership" |
# | 12 | d4 NotAdmin: a member cannot be made the owner, owner unchanged | Tested — "A member cannot be made the owner" |
# | 13 | d7 the page offers "Make owner" only on admins | Tested — "The workspace owner page offers Make owner only on the workspace's admins" |
# | 14 | d6 CLI set-owner: owner-changed, exit 0 | Tested — "The operator changes the owner from the command line" |
# | 15 | d6 CLI set-owner: owner-unchanged, exit 0 | Tested — "Making the same admin the owner again changes nothing" |
# | 16 | d6 CLI set-owner: not-an-admin, exit 4 | Tested — "The command line refuses a member as the owner" |
# | 17 | R3 two owner changes at once leave exactly one owner | Tested, SAMPLE-BOUNDED — "Two owner changes at the same moment leave exactly one owner". One pair of concurrent commands is a sample, not a proof: the store test P-WO2 (two concurrent `set_workspace_owner`, and one racing a demote of its target) is the stronger owner of this law. |
# | 18 | "exactly one owner" after every write (L1) | Tested through the operator's listing in obligations 1, 2, 10, 11, 17 |
#
# NotTested (each with its owner; DELIVER writes these as store tests in
# crates/foundry-store/tests/, P-WO1 in the brief):
#   - d2 the web provisioning flow's first admin owns the workspace. This
#     feature drives the operator's provisioning door only; the web flow
#     writes through its own store insert. Owner: DELIVER, P-WO1 (both
#     creation writers set the owner).
#   - d4 NotAdmin for a target who is not a member at all. The public doors
#     cover a member target; the non-member case is the same outcome from the
#     same guard. Owner: DELIVER, P-WO1.
#   - R2 the backfill leaves a workspace with no admin without an owner, and
#     the upgrade still succeeds. No public door creates such a workspace.
#     Owner: DELIVER, P-WO1 (migration test).
#
# Two notes on the authority, for the DESIGN owner:
#   - the DISTILL brief asked for the uniform 404 for a signed-out viewer of
#     the owner doors. The shipped session gate sends a signed-out visitor to
#     sign in from every page that needs a session, and the external-
#     integration-plugins authority states the uniform 404 is for people who
#     are signed in without the right. Obligation 5 follows the shipped gate.
#   - obligation 8 removes Priya, who is the only lead of Ops. The shipped
#     LastLead guard would refuse that removal with its own words, so the
#     scenario also pins WO d3's order: IsOwner is answered before LastLead.
#
# Copy is ADR-WO-001 d7, RATIFIED BY THE USER on 2026-12-22, verbatim:
# "<owner name> owns <workspace name>.", the button "Make owner", the refusal
# of a demote or a removal "<name> owns this workspace. Make another admin the
# owner first.", and the refusal of a non-admin target "Only a workspace admin
# can own the workspace.". The CLI words are d6 as amended: "owner: <addr>",
# "status: owner-changed" / "owner-unchanged" / "not-an-admin", and the
# `set-role` refusal "<addr> owns \"<workspace>\"; make another admin the
# owner first — status: owner" (the workspace name quoted, as the shipped
# set-role lines print it).
#
# Page seams this feature pins (DELIVER may move them with the steps): the
# owner doors GET and POST /workspace/owner, the POST field `user_id` beside
# `_csrf`, and the `workspace-owner: true|false` line of
# `foundry doctor list-users --workspace <name>`.

@workspace-owner @real-io
Feature: Every workspace has one owner, an admin, and any admin can hand it over

  Background:
    Given the Canzan Labs workspace with these people
      | person       | workspace role | teams                         |
      | Priya Raman  | admin          | Backend as lead, Ops as lead  |
      | Lena Park    | member         | Backend as lead               |
      | Sam Okafor   | member         | Backend as member             |
      | Marco        | member         |                               |
      | Tomás Rivera | admin          |                               |
    And Identity Platform (AUTH) belongs to Backend and Homelab Ops (OPS) belongs to Ops

  @wo-01 @driving_port @kpi
  Scenario: The upgrade makes the workspace's earliest admin its owner
    Given an older Canzan Labs install whose admins joined in a known order
    When the operator upgrades Foundry to the workspace-owner release
    Then the upgraded install names Priya Raman the owner of Canzan Labs

  @wo-01 @driving_port
  Scenario: The first admin of a newly provisioned workspace owns it
    Given Priya Raman is this Foundry's instance admin
    When the operator provisions the workspace "Globex" for a first admin
    Then the first admin of Globex owns it
    And exactly one person owns Globex

  @wo-01 @driving_port @kpi
  Scenario: A workspace admin reads who owns the workspace, and can change it
    Given Priya Raman owns Canzan Labs
    When Priya opens the workspace integrations page
    Then Priya reads "Priya Raman owns Canzan Labs."
    And Priya is offered a "Change" link to the workspace owner page

  @wo-01 @error
  Scenario Outline: A member never reaches the workspace owner doors
    Given Priya Raman owns Canzan Labs
    When Lena <door>
    Then Lena gets the same not-found page any unknown address gets
    And Priya still finds the workspace owner page

    Examples:
      | door                                  |
      | opens the workspace owner page        |
      | submits an owner change for Canzan Labs |

  @wo-01 @error
  Scenario Outline: A signed-out visitor is sent to sign in from the workspace owner doors
    Given Priya Raman owns Canzan Labs
    When a signed-out visitor <door>
    Then the visitor is sent to sign in, as from any page that needs a session
    And Priya still finds the workspace owner page

    Examples:
      | door                                  |
      | opens the workspace owner page        |
      | submits an owner change for Canzan Labs |

  @wo-01 @error @kpi
  Scenario: Making the owner a member is refused
    Given Priya Raman owns Canzan Labs
    When the operator makes Priya Raman a member of Canzan Labs
    Then the command line refuses with 'owns "Canzan Labs"; make another admin the owner first — status: owner' and exits 4
    And Priya Raman is still a workspace admin
    And Priya Raman still owns Canzan Labs

  @wo-01 @error
  Scenario: When the owner is the only admin, the operator is told to make another admin first
    Given Priya Raman owns Canzan Labs
    And Tomás Rivera is no longer a workspace admin
    When the operator makes Priya Raman a member of Canzan Labs
    Then the command line refuses with 'is the only admin of "Canzan Labs"; make another member an admin first — status: last-admin' and exits 4
    And that refusal says nothing about ownership
    And Priya Raman still owns Canzan Labs

  @wo-01 @error @kpi
  Scenario: Removing the owner from the workspace is refused
    Given Priya Raman owns Canzan Labs
    When Tomás removes Priya Raman from Canzan Labs
    Then Tomás is told "Priya Raman owns this workspace. Make another admin the owner first."
    And Priya Raman is still in Canzan Labs
    And Priya Raman still owns Canzan Labs

  @wo-01 @error
  Scenario: A workspace written straight into the database has no owner
    Given Canzan Labs was written straight into the database, with no owner
    When Priya opens the workspace integrations page
    Then Priya reads no owner line on the workspace integrations page
    And the operator's listing names no owner for Canzan Labs

  @wo-02 @driving_port @kpi
  Scenario: The owner hands the workspace to another admin
    Given Priya Raman owns Canzan Labs
    When Priya presses "Make owner" on Tomás Rivera's row
    Then Priya reads "Tomás Rivera owns Canzan Labs."
    And exactly one person owns Canzan Labs: Tomás Rivera

  @wo-02 @driving_port
  Scenario: Any workspace admin can take ownership
    Given Priya Raman owns Canzan Labs
    When Tomás presses "Make owner" on Tomás Rivera's row
    Then Tomás reads "Tomás Rivera owns Canzan Labs."
    And exactly one person owns Canzan Labs: Tomás Rivera

  @wo-02 @error @kpi
  Scenario: A member cannot be made the owner
    Given Priya Raman owns Canzan Labs
    When Priya submits an owner change naming Lena Park
    Then Priya is told "Only a workspace admin can own the workspace."
    And exactly one person owns Canzan Labs: Priya Raman

  @wo-02 @driving_port
  Scenario: The workspace owner page offers Make owner only on the workspace's admins
    Given Priya Raman owns Canzan Labs
    When Priya opens the workspace owner page
    Then the people offered "Make owner" are exactly Tomás Rivera

  @wo-02 @driving_port
  Scenario: The operator changes the owner from the command line
    Given Priya Raman owns Canzan Labs
    When the operator makes Tomás Rivera the owner of Canzan Labs
    Then the command line prints "status: owner-changed" and exits 0
    And the command line names the new owner tomas.rivera@canzan.dev
    And exactly one person owns Canzan Labs: Tomás Rivera

  @wo-02
  Scenario: Making the same admin the owner again changes nothing
    Given Tomás Rivera owns Canzan Labs
    When the operator makes Tomás Rivera the owner of Canzan Labs
    Then the command line prints "status: owner-unchanged" and exits 0
    And exactly one person owns Canzan Labs: Tomás Rivera

  @wo-02 @error
  Scenario: The command line refuses a member as the owner
    Given Priya Raman owns Canzan Labs
    When the operator makes Lena Park the owner of Canzan Labs
    Then the command line refuses with 'status: not-an-admin' and exits 4
    And exactly one person owns Canzan Labs: Priya Raman

  @wo-02 @error
  Scenario: Two owner changes at the same moment leave exactly one owner
    Given Priya Raman owns Canzan Labs
    And Sam Okafor is also a workspace admin
    When Tomás Rivera and Sam Okafor are made the owner of Canzan Labs at the same moment
    Then exactly one person owns Canzan Labs, either Tomás Rivera or Sam Okafor
    And both commands exit 0
