# Moving a handful of issues from one board to another, observed only through
# the real HTTP port: the board page's select-mode form (one tick box per card,
# named `issue` and carrying that card's number, plus the "Move to" picker whose
# option VALUE is the target board's own address), the two served boards, the
# target board's change report, and the moved issue's own page.
#
# FIXTURE RULE — the numbers make a re-key impossible to confuse with a kept
# number: Platform has already handed out PLAT-1 to PLAT-4, so the three moved
# issues must read PLAT-5, PLAT-6 and PLAT-7. A mover that kept the Web numbers
# would have to show PLAT-1, PLAT-2 and PLAT-3, which Platform already holds; a
# mover that restarted from one would collide the same way.
#
# FIXTURE RULE — lanes: Platform owns a Todo list whose label is byte-identical
# to the list WEB-1 and WEB-2 sit in, and owns no Done list at all, so ONE move
# exercises both the same-name landing and the fall back to the first list
# (Triage). Platform's Todo already holds two cards, so "append at the bottom"
# and "the cards already there keep their order" are both visible.
#
# Harness: the shared in-process axum router with the real session and
# double-submit CSRF layers over real Postgres, as every other board feature
# uses. Page scripts are not executed here, so the move is submitted as the same
# form the page itself serves: the tick values and the picker option value are
# read out of the served board and posted straight back, which is the move's real
# wire contract. Turning select mode on and ticking a card is script-driven and
# is NOT observed here — the selection and its size are recorded untested, with
# their owner, in the acceptance brief.

@bulk-move-01 @real-io @driving_port
Feature: Moving a handful of issues onto the board they belong on

  Background:
    Given a workspace "Acme" exists with a member "Mei" on team "Backend"
    And Mei also belongs to team "Infra"
    And team "Backend" has the "Web" board (key "WEB") with lists Backlog, Todo and Done
    And the "Web" board holds:
      | issue | list    |
      | WEB-1 | Todo    |
      | WEB-2 | Todo    |
      | WEB-3 | Done    |
      | WEB-4 | Backlog |
    And team "Infra" has the "Platform" board (key "PLAT") with lists Triage and Todo
    And the "Platform" board holds:
      | issue  | list   |
      | PLAT-1 | Todo   |
      | PLAT-2 | Todo   |
      | PLAT-3 | Triage |
      | PLAT-4 | Triage |
    And Mei is signed in

  Scenario: The ticked issues arrive on the chosen board under that board's own key
    When Mei ticks WEB-1, WEB-2 and WEB-3 and moves them to the "Platform" board
    Then Mei arrives on the "Platform" board
    And that board shows the cards PLAT-5, PLAT-6 and PLAT-7
    And no card on that board carries a WEB key

  Scenario: The moved issues are gone from the board they left
    Given Mei ticks WEB-1, WEB-2 and WEB-3 and moves them to the "Platform" board
    When Mei opens the "Web" board
    Then that board shows the card WEB-4 alone

  Scenario: Each moved issue lands in the list of the same name, or else in the first list
    Given Mei ticks WEB-1, WEB-2 and WEB-3 and moves them to the "Platform" board
    When Mei opens the "Platform" board
    Then the Todo list reads PLAT-1, PLAT-2, PLAT-5 then PLAT-6 top to bottom
    And the Triage list reads PLAT-3, PLAT-4 then PLAT-7 top to bottom

  Scenario: A moved issue arrives whole
    Given WEB-1 reads "Sign-in times out on submit", with the comment "Reproduced on staging" and the file "trace.txt"
    And Mei ticks WEB-1, WEB-2 and WEB-3 and moves them to the "Platform" board
    When Mei opens PLAT-5
    Then it still reads "Sign-in times out on submit"
    And it still carries the comment "Reproduced on staging"
    And it still carries the file "trace.txt"

  Scenario: The change report says which board each issue came from and under which key
    Given Mei ticks WEB-1, WEB-2 and WEB-3 and moves them to the "Platform" board
    When Mei opens the "Platform" board change report
    Then the report names where each issue came from:
      | issue  | was   | board |
      | PLAT-5 | WEB-1 | Web   |
      | PLAT-6 | WEB-2 | Web   |
      | PLAT-7 | WEB-3 | Web   |
    And PLAT-7 is the only moved issue the report shows in a new list

  # ---- A holder of the old key can still find the issue ---------------------
  # Three ways somebody comes back to an issue with the key it used to carry:
  # she searches for it, she reads the history of the board it left, or she
  # follows an old address. The first and the third are checked against a
  # control in the same scenario — a key no issue ever carried, and a number no
  # issue ever had — so "found the moved issue" can never be confused with
  # "answers anything to anything".

  Scenario: Searching the board they moved to by an old key finds the issue
    Given Mei ticks WEB-1, WEB-2 and WEB-3 and moves them to the "Platform" board
    When Mei searches the "Platform" board for "WEB-1"
    Then the search shows one pointer row at PLAT-5 naming WEB-1
    And searching the "Platform" board for "WEB-9" shows nothing instead

  Scenario: The board they moved off keeps its earlier history under the key it recorded
    Given Mei has renamed WEB-1 to "Sign-in times out on submit" before the move
    And Mei has renamed WEB-4 to "Tidy the staging banner" before the move
    And Mei ticks WEB-1, WEB-2 and WEB-3 and moves them to the "Platform" board
    When Mei opens the "Web" board change report
    Then the renaming to "Sign-in times out on submit" still reads under WEB-1
    And the renaming to "Tidy the staging banner" still reads under WEB-4

  @security
  Scenario: The old address points a reader at the new home, and tells everybody else nothing
    Given "Ravi" is a member of team "Backend" only
    And Mei ticks WEB-1, WEB-2 and WEB-3 and moves them to the "Platform" board
    When Mei opens the old address of WEB-1 on the "Web" board
    Then she is pointed at PLAT-5 on the "Platform" board
    And Ravi asking for the old address of WEB-1 on the "Web" board gets what a never-used number gets
