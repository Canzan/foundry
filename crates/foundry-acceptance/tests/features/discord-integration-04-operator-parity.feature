# Feature: discord-integration, slice S4 (value: an operator runs Discord from
# the command line and sees it in the instance's own pages and signals) — the
# parity ADR-EIP-001 promises for a new kind: the `integrations` CLI connects
# Discord, checks it and creates a Discord route; the instance integrations page
# names Discord beside Slack and Matrix; the delivery counters carry
# kind="discord" (the brief's value graph S4 and impact closure for
# integrations_cli/mod.rs).
#
# Lane `@eip-metrics`: the command-line scenarios and the counters
# scenario run the real, prebuilt `foundry` binary (the in-process harness
# installs no metrics recorder and runs no CLI), so they need the warm binary
# the EIP operations slice needs (DEVOPS C-2) and stay out of the quickstart
# default lane, exactly as the Slack/Matrix operator scenarios do. The instance
# page scenario needs none of that and runs in the default lane. The binary
# must be WARM before the lane runs (`cargo build --release --bin foundry`
# first): building it inside the scenario makes the subprocess time out.
#
# Obligations of this slice:
#   - `foundry integrations discord connect` saves the connection the pages
#     save, reading the bot token from standard input, never from an argument;
#   - `foundry integrations discord test` checks the saved bot and posts
#     nothing, and says why nothing was posted; with `--channel` it posts one
#     test message to that channel (owner decision 2026-12-24, EXAMINE E24;
#     the words of the no-channel form: card t-1227);
#   - `foundry integrations workspace status` says whether the Discord
#     connection is lost, as it already says it for Slack (card t-1227);
#   - `foundry integrations discord test` fails and names the cause when the bot
#     is no longer in the saved server, in the words the connect command uses,
#     and keeps the OK answer for a working connection; each other cause the
#     check can reach — a revoked saved token, a saved server Discord says
#     nothing usable about — keeps its own words and offers no add-bot link, so
#     no operator is sent after the wrong repair;
#   - `foundry integrations route create --kind discord` saves a route the
#     project's page then lists;
#   - /admin/instance/integrations names Discord beside Slack and Matrix;
#   - /metrics carries the foundry_integration_* series for kind="discord",
#     over the closed sets of events and outcomes, with no new label.
#
# Copy: no new copy is asserted here. The CLI's "key: value" lines and the
# trailing "status: OK" are the shipped command contract (integrations_cli/mod.rs);
# the instance page is read for the kind's display name only, so the sentence
# that page will carry stays the instance-integration-setup feature's to fix.

@discord-integration @di-04 @real-io
Feature: An operator runs Discord from the command line and sees it in the instance's signals

  Background:
    Given the Canzan Labs workspace with these people
      | person       | workspace role | teams                         |
      | Priya Raman  | admin          | Backend as lead, Ops as lead  |
      | Lena Park    | member         | Backend as lead               |
      | Sam Okafor   | member         | Backend as member             |
    And Identity Platform (AUTH) belongs to Backend and Homelab Ops (OPS) belongs to Ops
    And the next issue filed in Identity Platform becomes AUTH-12
    And it is 14:02 on 21 Oct 2026
    And the Discord server "Canzan Labs HQ" is reachable with the bot's token

  @eip-metrics @driving_port @contract-shape:bounded-change
  Scenario: The operator connects Discord from the command line
    When the operator connects Discord from the command line
    Then the command succeeds and reports the server "Canzan Labs HQ"
    And the command's output carries no token
    When Priya opens the workspace integrations page
    Then Priya reads "Canzan Labs HQ"

  @eip-metrics @error @contract-shape:unbounded-preservation
  Scenario: The command line refuses a token Discord does not accept
    When the operator connects Discord from the command line with a token Discord does not accept
    Then the command fails and says the token was not accepted
    And Canzan Labs has no Discord connection

  @eip-metrics @driving_port @di-fu-test-words @contract-shape:unbounded-preservation
  Scenario: The operator checks the Discord connection from the command line
    Given the operator has connected Discord from the command line
    When the operator tests the Discord connection from the command line
    Then the command succeeds and reports that nothing was posted because no channel was given
    And no Discord channel holds a message

  # Card t-1227: an operator who reads the status must see a lost Discord
  # connection, as they already see a lost Slack one.
  @eip-metrics @driving_port @di-fu-status-none @contract-shape:bounded-change
  Scenario: The operator reads the status before Discord is connected
    Given Canzan Labs has no Discord connection yet
    When the operator reads the workspace integrations status from the command line
    Then the status says the Discord connection is not lost

  @eip-metrics @driving_port @di-fu-status-healthy @contract-shape:bounded-change
  Scenario: The operator reads that the Discord connection is not lost
    Given the operator has connected Discord from the command line
    When the operator reads the workspace integrations status from the command line
    Then the status names the Discord server "Canzan Labs HQ" and says the connection is not lost

  @eip-metrics @error @driving_port @di-fu-status-lost @contract-shape:bounded-change
  Scenario: The operator reads that the Discord connection is lost
    Given the operator has connected Discord from the command line
    And Lena has routed New issue on Identity Platform to the Discord channel #dev-log
    And the bot's token has been revoked in Discord
    And Sam has filed "Rotate LLDAP bind password" in Identity Platform
    And Lena's Discord route to #dev-log reads "Paused: connection lost"
    When the operator reads the workspace integrations status from the command line
    Then the status says the Discord connection is lost

  @eip-metrics @error @driving_port @contract-shape:unbounded-preservation
  Scenario: The command line check fails when the bot is no longer in the saved Discord server
    Given the operator has connected Discord from the command line
    And the Foundry bot is not in that Discord server
    When the operator tests the Discord connection from the command line
    Then the command fails and says the Foundry bot is not in the saved Discord server
    And the command prints the add-bot link for the saved Discord bot's application
    And the command says that nothing was posted
    And the command asked Discord about the saved server
    And no Discord channel holds a message

  @eip-metrics @error @driving_port @contract-shape:unbounded-preservation
  Scenario: The command line check still names a revoked bot token as the cause
    Given the operator has connected Discord from the command line
    And the bot's token has been revoked in Discord
    When the operator tests the Discord connection from the command line
    Then the command fails and says the saved bot token was not accepted and how to replace it
    And the command says that nothing was posted
    And the command says nothing about the bot being missing from the Discord server
    And no Discord channel holds a message

  @eip-metrics @error @driving_port @contract-shape:unbounded-preservation
  Scenario: The command line check says the saved Discord server could not be read
    Given the operator has connected Discord from the command line
    And Discord answers Foundry's question about the saved Discord server with something Foundry has no rule for
    When the operator tests the Discord connection from the command line
    Then the command fails and says Foundry could not reach Discord
    And the command says that nothing was posted
    And the command says nothing about the bot being missing from the Discord server
    And no Discord channel holds a message

  @driving_port
  Scenario: The command line explains the Discord test command
    When the operator asks the command line for help with the Discord test
    Then the command succeeds and shows how to test the Discord connection
    And the command asks for nothing it does not need to show help

  @eip-metrics @driving_port @contract-shape:bounded-change
  Scenario: The operator sends a Discord test message from the command line
    Given the operator has connected Discord from the command line
    When the operator sends a Discord test message to #dev-log from the command line
    Then the command succeeds and reports that it posted to #dev-log
    And #dev-log holds exactly 1 Discord message
    And #dev-log shows a Discord message reading "Test message from Foundry. Routes to this channel will post here."

  @eip-metrics @driving_port @contract-shape:bounded-change
  Scenario: The operator creates a Discord route from the command line
    Given the operator has connected Discord from the command line
    When the operator creates a Discord route from Identity Platform to #dev-log from the command line
    Then the command succeeds and reports the route to #dev-log
    And Identity Platform's integrations page lists the Discord route to #dev-log

  @driving_port @contract-shape:unbounded-preservation
  Scenario: The instance integrations page names Discord beside Slack and Matrix
    Given Priya Raman is this Foundry's instance admin
    When Priya opens the instance integrations page
    Then the instance integrations page names Slack, Matrix and Discord

  @eip-metrics @kpi @contract-shape:bounded-change
  Scenario: The operator's delivery counters count a Discord delivery
    Given Foundry runs as the operator's process with the Foundry Slack app set up
    And the operator has connected Discord from the command line
    And Lena has routed New issue on Identity Platform to the Discord channel #dev-log
    When Sam files "Rotate LLDAP bind password" in Identity Platform
    Then the operator's delivery counters show one Discord New issue delivered
    And the delivery counters name no channel, room, project, workspace, address or person
