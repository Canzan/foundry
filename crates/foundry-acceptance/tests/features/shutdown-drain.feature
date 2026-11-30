# Layer: a real foundry process, real HTTP, a real Postgres schema. The
# observations are a bounded wall-clock and a restart on the two ports the
# stopped process held — both singular facts about one process, with no broad
# input domain to generate over, so these are example-based (a property would
# repeat the same stimulus with no new assertion).
#
# Reuse: the running instance, and the reader's open live stream, are the
# existing operator-instance and subscribe steps; this feature adds only the
# stop signal, the bounded-end observation and the restart observation.
#
# @slow: each scenario starts a real process and then waits out a stop
# allowance, so the cost would dominate the fast loop. The feature's own tag
# selects it.

@shutdown-drain @real-io @slow
Feature: The operator can stop and restart Foundry while a reader watches a live stream
  An operator who restarts their instance must get it back. Foundry is asked
  to stop; it stops inside its stop allowance even while a reader holds a live
  stream open, and it lets go of both the application port and the metrics
  port. The next start then answers on the same two ports, instead of refusing
  because the old process still holds one of them.

  Background:
    Given a workspace "Acme Eng" exists with admin "devansh@acme.com"
    And a member "mei@acme.com" belongs to the team "Backend"
    And a project "Auth v2" with key prefix "AUTH" exists in the "Backend" team

  @walking_skeleton
  Scenario: A reader's open live stream does not keep the operator from restarting Foundry
    Given the operator's foundry instance is running
    And Mei has subscribed to events on "Auth v2"
    When the operator sends SIGTERM to the instance
    Then the instance ends within 12 seconds
    And Foundry starts again on the ports that instance used

  Scenario: A shorter stop allowance ends Foundry sooner
    Given the operator's foundry instance is running with a one second stop allowance
    And Mei has subscribed to events on "Auth v2"
    When the operator sends SIGTERM to the instance
    Then the instance ends within 5 seconds
