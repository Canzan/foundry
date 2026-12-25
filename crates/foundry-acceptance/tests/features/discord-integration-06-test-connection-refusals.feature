# Feature: when the saved Discord bot fails its check, Test connection tells the
# workspace admin which thing is wrong, offers the add-bot link only where
# adding the bot is the repair, and posts nothing. The working outcome and the
# door's reach belong to the first value of this feature, whose own oracle reads
# them; here only the three sentences a failing check answers are read, word for
# word.
#
# Lane: the default lane. The Discord REST API is the in-process axum double
# (support::discord_api), so no container and no Docker is needed. Foundry
# reaches it only through FOUNDRY_DISCORD_API_BASE_URL, and the scenario admits
# exactly the double's own private address with FOUNDRY_OUTBOUND_ALLOW — public
# settings only, as discord-integration-01-connect uses them.
#
# Obligations of this slice, and the finite domain each covers:
#   - each failing outcome reads exactly its ratified sentence and no other
#     sentence this test can answer, and never the connect form's own words
#     ("Nothing was saved."): the outcome set is closed, so one example per arm
#     covers the whole domain and a generator would only repeat the same pairs;
#   - the add-bot link appears with the bot-not-in-server sentence and with no
#     other, asking for exactly View Channel and Send Messages for the
#     application the saved bot belongs to;
#   - a failing test posts nothing: Discord has accepted no message when the
#     page comes back;
#   - no page a person reads carries Discord's own words: every refusal body of
#     the double carries the raw-text sentinel, so these three arms are the
#     whole domain to check.
#
# Copy: the three sentences of the failing check are the wording the user
# ratified. "Canzan Labs HQ" is the server name Foundry stored at connect, so a
# door that answered with Discord's server id instead would fail the sentence.
# The workspace with nothing connected reads its own ratified sentence here too,
# because the link rule is read over every outcome a person can reach. The one
# outcome no page can reach is a saved token this Foundry cannot open: only a
# sealing-key change between the page render and the POST gets there, so the
# door's own closed-outcome words test keeps that sentence, as the Matrix test
# door does.

@discord-integration @di-06 @real-io
Feature: A workspace admin whose Discord bot fails its check reads why

  Background:
    Given the Canzan Labs workspace with these people
      | person      | workspace role | teams                        |
      | Priya Raman | admin          | Backend as lead, Ops as lead |
    And Identity Platform (AUTH) belongs to Backend and Homelab Ops (OPS) belongs to Ops
    And the Discord server "Canzan Labs HQ" is reachable with the bot's token

  @error @contract-shape:unbounded-preservation
  Scenario: A Discord test with nothing connected says so and offers no add-bot link
    When Priya chooses Test connection in the Discord section
    Then Priya reads "Discord is not connected on this workspace. Nothing was posted." and no other sentence the Discord test can answer
    And Priya is offered no add-bot link under the Discord test notice

  @error @contract-shape:unbounded-preservation
  Scenario Outline: A Discord test that cannot confirm the bot says why: <state>
    Given Priya has connected Canzan Labs to Discord with the bot's token
    And <state>
    When Priya chooses Test connection in the Discord section
    Then Priya reads "<sentence>" and no other sentence the Discord test can answer
    And Priya is offered <link> add-bot link under the Discord test notice
    And no Discord channel holds a message
    And no page Priya reads after the Discord test carries Discord's own words

    Examples: every answer a failing check can read, and the one that offers the add-bot link
      | state                                                             | sentence                                                                                    | link |
      | the bot's token has been revoked in Discord                       | Discord did not accept the saved bot token. Replace the token to fix it. Nothing was posted. | no   |
      | the Foundry bot is not in that Discord server                     | The bot is not in Canzan Labs HQ. Add it with the link below. Nothing was posted.            | an   |
      | the Discord server answers with something Foundry has no rule for | Foundry could not reach Discord. Nothing was posted.                                        | no   |
