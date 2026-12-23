# Feature: workspace-members-page (defect fix, 2026-12-22). The removal door
# POST /workspace/members/remove shipped with no page that links to it, so an
# admin could remove a member only with a hand-made request. The members page
# GET /workspace/members lists the workspace's members and carries a Remove
# button for each member but the owner, whom the store refuses to remove
# (ADR-WO-001 d3). The removal answers with the page again and a notice: 200
# when the member was removed, 409 with the shipped refusal when nothing
# changed. The page is offered in the sidebar to workspace admins only.
#
# Doors (ADR-002 as amended 2026-12-22): a signed-out visitor is sent to sign
# in; a signed-in member who is not an admin gets the uniform 404.
#
# Lane: the default lane, real Postgres, the in-process app. No browser.

@workspace-members-page @real-io
Feature: A workspace admin sees the workspace's members and removes one from the page

  Background:
    Given the Canzan Labs workspace with these people
      | person       | workspace role | teams                         |
      | Priya Raman  | admin          | Backend as lead, Ops as lead  |
      | Lena Park    | member         | Backend as lead               |
      | Sam Okafor   | member         | Backend as member             |
      | Marco        | member         |                               |
      | Tomás Rivera | admin          |                               |
    And Identity Platform (AUTH) belongs to Backend and Homelab Ops (OPS) belongs to Ops

  @driving_port
  Scenario: An admin sees every member, with Remove on everyone but the owner
    Given Priya Raman owns Canzan Labs
    When Priya opens the workspace members page
    Then the members page lists Priya Raman, Lena Park, Sam Okafor, Marco and Tomás Rivera
    And the members page offers Remove on everyone but Priya Raman
    And the members page names Priya Raman the owner

  Scenario: An admin is not offered Remove on their own row
    Given Priya Raman owns Canzan Labs
    When Tomás opens the workspace members page
    Then the members page offers Remove on everyone but Priya Raman and Tomás Rivera

  @driving_port @kpi
  Scenario: An admin removes a member with the Remove button
    Given Priya Raman owns Canzan Labs
    When Tomás presses Remove on Sam Okafor's row
    Then the members page tells that Sam Okafor is no longer a member of Canzan Labs
    And Sam Okafor is no longer in Canzan Labs or on any of its teams, and nothing else changed

  @error
  Scenario: A removal the workspace refuses is shown on the members page
    Given Tomás Rivera owns Canzan Labs
    When Tomás presses Remove on Priya Raman's row
    Then Tomás is told "Priya Raman (priya@canzan.dev) is the last lead of Ops. Make someone else a lead first."
    And no one's membership changed

  @error
  Scenario: A member never reaches the workspace members page
    When Lena opens the workspace members page
    Then Lena gets the same not-found page any unknown address gets
    And Priya still finds the workspace members page

  @error
  Scenario: A signed-out visitor is sent to sign in from the workspace members page
    When a signed-out visitor opens the workspace members page
    Then the visitor is sent to sign in, as from any page that needs a session

  Scenario: The sidebar offers the members page to workspace admins only
    When Priya opens the workspace members page
    Then the sidebar offers "Members" to Priya and not to Lena
