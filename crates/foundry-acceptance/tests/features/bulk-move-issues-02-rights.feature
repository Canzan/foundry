# Who may move issues onto which board, and what a refused move does — read
# only through the real HTTP port: the board page's "Move to" picker, the answer
# to the move form post, the two boards after it and their change reports.
#
# FIXTURE RULE — three boards and two people, so every rights question has a
# real answer rather than an absent one. Mei is on team Backend, which owns the
# Web board she works on and the Ops board she may move onto. Ravi is on team
# Infra, which owns the Platform board; Mei is on no team of his. The Platform
# board really exists and really holds a card, so an answer that hides it is
# hiding something real: this is what makes "the picker never offers it" and
# "a hand-crafted move to it reads like a board that never existed" worth
# asserting at all. Ravi is also the only person who can look at the Platform
# board, which is what makes "that board gained nothing" observable.
#
# NON-ENUMERABILITY — the refusal for a board she cannot open is compared BYTE
# FOR BYTE against the same form aimed at a board that never existed. Anything
# that differs (a named target, a different status, a different page) lets a
# member tell an existing board from an absent one, which is the leak these
# scenarios exist to close.
#
# WHAT IS NOT PINNED HERE — the wording of a refusal is not pinned, only that
# the answer carries the house error element with something in it: silence is
# the failure, not a particular sentence. The gap in the issue numbers a refused
# move may or may not leave behind is private and is not observed.
#
# Harness: the shared in-process axum router with the real session and
# double-submit CSRF layers over real Postgres, as every other board feature
# uses.

@bulk-move-02 @real-io @driving_port
Feature: Only the boards a member can open are hers to move onto

  Background:
    Given a workspace "Acme" exists with a member "Mei" on team "Backend"
    And "Ravi" belongs to team "Infra" and not to team "Backend"
    And team "Backend" has the "Web" board (key "WEB") with lists Backlog, Todo and Done
    And the "Web" board holds:
      | issue | list |
      | WEB-1 | Todo |
      | WEB-2 | Todo |
    And team "Backend" has the "Ops" board (key "OPS") with lists Triage and Todo
    And team "Infra" has the "Platform" board (key "PLAT") with lists Triage and Todo
    And the "Platform" board holds:
      | issue  | list |
      | PLAT-1 | Todo |
    And Mei is signed in

  @security
  Scenario: The picker offers only the boards she can open
    When Mei opens the "Web" board
    Then the Move to picker offers the "Ops" board
    # the board she is on, and the board she is on no team of
    And it does not offer the "Web" board
    And it does not offer the "Platform" board
    And the page names the "Platform" board nowhere

  @security @error
  Scenario: A move aimed at a board she cannot open is answered like a board that never existed
    When Mei posts a move of WEB-1 to the "Platform" board, which she was never offered
    Then the "Web" board answers her exactly as it answers a move to a board that never existed
    And the "Web" board still holds WEB-1 and WEB-2 in Todo top to bottom
    And the "Platform" board still holds PLAT-1 in Todo top to bottom
    And no change is written down on the "Web" board
    And no change is written down on the "Platform" board

  @error
  Scenario Outline: A refused move says so and moves nothing
    When Mei submits the "Web" board's move form with <selection> ticked, naming the "<target>" board
    Then the answer gives her a reason instead of silence
    And she is still looking at her own board
    And the "Web" board still holds WEB-1 and WEB-2 in Todo top to bottom
    And the "Ops" board still holds no cards
    And no change is written down on the "Web" board

    Examples: nothing ticked, the board she is already on, and more issues than one move takes
      | selection  | target |
      | nothing    | Ops    |
      | WEB-1      | Web    |
      | 101 issues | Ops    |

  # The one place this feature pins words rather than shape: a refusal she can
  # actually reach has to name what went wrong. The outline above holds the
  # shape (a message, not silence, and nothing moved); this holds the cause,
  # because a refusal that sends her back to a list she may have no entry in is
  # the failure a reader of the product reported.
  @error
  Scenario: Being refused for the board she is already on says exactly that
    When Mei submits the "Web" board's move form with WEB-1 ticked, naming the "Web" board
    Then the refusal names the board she is already on and never points her at the list

  @security
  Scenario: A member whose only board is the one he is on is offered nothing
    When Ravi opens the "Platform" board
    Then no Move to picker is offered at all
    And the page names the "Web" board nowhere
    And the page names the "Ops" board nowhere
