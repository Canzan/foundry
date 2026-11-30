# Feature: project-switcher — from the board she is looking at, a viewer opens
# the board of any other project she can see, including the default project.
#
# Driving port: HTTP GET /team/{team}/project/{project} on the running
# application with the viewer's real session cookie, through the in-process
# harness and a real per-scenario Postgres (@real-io). Every observation is read
# off the served page: the one named region of links the board offers for
# changing project, the word and the address of each destination in document
# order, the heading of the page a pressed destination opens, and the columns
# that page keeps.
#
# The "Website" board was renamed after it was created, so its own address keeps
# the word it was created with. That one fixture fact makes the offered list
# distinguish the promise from two near-misses that would otherwise read the
# same: a switcher that builds each address from the board's display name, and
# one that offers the boards in address order instead of by name.
#
# What a destination is NOT offered for, and who may enter a board, is the
# team-scoped gate that already ships: a board of a team the viewer is not on is
# offered nowhere and refuses her at its own address.

@project-switcher @real-io @driving_port
Feature: A viewer opens another project's board from the board she is on
  Wherever she is working, the viewer leaves the board she is on for any other
  board she can see — the default project included — in one press, without a
  typed address, a project id or help from someone else. The board she is on is
  never offered back to her, and a board she cannot open is never offered at
  all.

  Background:
    Given a workspace "Acme" exists with admin "Ada" and display name "Ada Lovelace"
    And the "Acme" workspace has these project boards
      | board           | address                               |
      | Default Project | /team/general/project/default-project |
      | Website         | /team/general/project/alpha-site      |
      | Platform        | /team/platform/project/platform       |
      | Closed          | /team/closed/project/closed           |
    And a member "Mei" who is not an instance admin is signed in
    And Mei can open the project boards "Default Project", "Website" and "Platform"

  Scenario: Every other board she can open is offered on the board she is on
    When Mei opens the "Platform" project board
    Then the board switcher is one named group of links
    And the board switcher offers these destinations in this order
      | board           | opens                                 |
      | Default Project | /team/general/project/default-project |
      | Website         | /team/general/project/alpha-site      |

  Scenario: She reaches the default project's board from another project's board
    Given Mei is looking at the "Platform" project board
    When Mei presses the "Default Project" destination in the board switcher
    Then she lands on the project board headed "Default Project"
    And the board shows its own columns
    And the board switcher offers these destinations in this order
      | board    | opens                            |
      | Platform | /team/platform/project/platform  |
      | Website  | /team/general/project/alpha-site |

  Scenario: A board she cannot open refuses her at its own address
    When Mei reaches the "Closed" project board by its own address
    Then the "Closed" board is refused and its contents are not shown

  Scenario: A viewer whose only board is the one she is on is offered nowhere else
    Given a member "Sam" who is not an instance admin is signed in
    And Sam can open the project board "Closed"
    When Sam opens the "Closed" project board
    Then the board switcher is there and says there are no other boards
    And the board shows its own columns
