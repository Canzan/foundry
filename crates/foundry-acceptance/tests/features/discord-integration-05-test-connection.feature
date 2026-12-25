# Feature: a workspace admin checks that the saved Discord bot still works,
# from the workspace integrations page, without posting anything. With Discord
# connected the page offers Test connection beside Disconnect Discord; choosing
# it asks Discord who the bot is and whether it is still in the stored server,
# and reads the ratified sentence.
#
# Lane: the default lane. The Discord REST API is the in-process axum double
# (support::discord_api), so no container and no Docker is needed. Foundry
# reaches it only through FOUNDRY_DISCORD_API_BASE_URL, and the scenario admits
# exactly the double's own private address with FOUNDRY_OUTBOUND_ALLOW — public
# settings only, as discord-integration-01-connect uses them.
#
# Obligations of this slice, and the finite domain each covers:
#   - the control: a connected Discord offers Test connection beside Disconnect
#     Discord, the placement the user ratified;
#   - the working outcome reads its ratified sentence, naming the bot Discord
#     answered for the saved token and the server stored at connect, and nothing
#     about the workspace moves;
#   - a test posts nothing in every outcome a person can reach here: the working
#     one and the three that cannot confirm the bot (the saved token refused,
#     the bot no longer in the server, an answer Foundry cannot use). The two
#     remaining outcomes — no Discord connection at all, and a saved token this
#     Foundry cannot open — leave no control on the page to choose, so no
#     scenario reaches them;
#   - no page a person reads carries Discord's own words: every refusal body of
#     the double carries the raw-text sentinel, so the three failing arms are
#     the whole domain to check.
#
# The failing arms say only that nothing was posted and nothing was lost. The
# sentences they read belong to the second value of this feature, whose own
# oracle reads them word for word; here the door is only total.
#
# Copy: "Connection works. Foundry reached Discord and the bot answered as
# {bot name} in {server name}. Nothing was posted." is the wording the user
# ratified on 2026-12-25. In the sentence below "Foundry" is the bot username
# the double answers for the saved token and "Canzan Labs HQ" is the server name
# the connect step stored; the step after it holds the notice to both fixtures
# and to the two calls that read them, so the sentence cannot pass with a name
# the door made up.

@discord-integration @di-05 @real-io
Feature: A workspace admin checks that the saved Discord bot still works

  Background:
    Given the Canzan Labs workspace with these people
      | person      | workspace role | teams                        |
      | Priya Raman | admin          | Backend as lead, Ops as lead |
    And Identity Platform (AUTH) belongs to Backend and Homelab Ops (OPS) belongs to Ops
    And the Discord server "Canzan Labs HQ" is reachable with the bot's token

  @driving_port @contract-shape:unbounded-preservation
  Scenario: A connected Discord offers Test connection beside Disconnect Discord
    Given Priya has connected Canzan Labs to Discord with the bot's token
    When Priya opens the workspace integrations page
    Then Priya is offered Test connection beside Disconnect Discord in the Discord section

  @driving_port @contract-shape:unbounded-preservation
  Scenario: Test connection reads that the Discord bot answers, names the server, and posts nothing
    Given Priya has connected Canzan Labs to Discord with the bot's token
    When Priya chooses Test connection in the Discord section
    Then Priya reads "Connection works. Foundry reached Discord and the bot answered as Foundry in Canzan Labs HQ. Nothing was posted."
    And the bot and the server in that notice are the ones Discord answered for the saved token and Foundry stored at connect
    And no Discord channel holds a message
    And nothing changed for Canzan Labs

  @error @contract-shape:unbounded-preservation
  Scenario Outline: A Discord test that cannot confirm the bot posts nothing either
    Given Priya has connected Canzan Labs to Discord with the bot's token
    And <state>
    When Priya chooses Test connection in the Discord section
    Then the Discord test answers Priya with the workspace integrations page
    And no Discord channel holds a message
    And no page Priya reads after the Discord test carries Discord's own words
    And Canzan Labs' Discord stays connected

    Examples: every answer this test can get instead of a bot that still works
      | state                                                             |
      | the bot's token has been revoked in Discord                       |
      | the Foundry bot is not in that Discord server                     |
      | the Discord server answers with something Foundry has no rule for |
