# Feature: discord-integration, slice S1 (value: a workspace admin connects
# Discord) — the admin pastes a bot token and the server ID, Foundry checks
# both before it saves anything, and says what to do when either is wrong
# (ADR-EIP-008 d2: K-D1, K-D2, K-D3; the brief's value graph S1).
#
# Lane: the default lane. The Discord REST API is an in-process axum double
# (support::discord_api), so no container and no Docker is needed. Foundry
# reaches it only through FOUNDRY_DISCORD_API_BASE_URL (ADR-EIP-008 d7); the
# double sits on this machine's own private address and the scenario admits
# exactly that address with FOUNDRY_OUTBOUND_ALLOW, because the outbound
# address policy refuses loopback outright (ADR-EIP-006 d6). Public settings
# only: no production code path is added for the test.
#
# Obligations of this slice, and the finite domain each covers:
#   - connect succeeds and shows the server name;
#   - the three refusals, a closed set (ADR-EIP-008 d2): K-D1 the token is not
#     accepted, K-D2 the token is a person's not a bot's, K-D3 the bot is not
#     in that server — and nothing is saved by any of them;
#   - the add-bot link carries the application id and permissions=3072, the
#     exact bits discord_can_post reads;
#   - disconnect (GET asks, POST confirms) forgets the token;
#   - the two Discord doors answer the uniform not-found page to anyone who is
#     not a workspace admin (the closed set of doors: POST the connection, GET
#     the disconnect question);
#   - Discord is offered only when Foundry can seal (key mode Direct|Sealed).
#
# Copy: K-D1 "Discord did not accept this token", K-D3 "The bot is not in that
# server. Add it with the link below" and K-D4 are ADR-EIP-008 d2/d3 verbatim.
# COPY RATIFIED BY THE USER ON 2026-12-22 (ADR-EIP-008, "Copy"). Names and
# dates below are this file's fixtures (Priya, Tomás, the 21 Oct 2026 test clock):
#   - the connected line "<Discord server name> by <workspace owner>", here
#     "Canzan Labs HQ by Priya Raman". The owner comes from the delivered
#     workspace-owner feature, whose public door the Given uses;
#   - K-D2 "That token belongs to a person, not a bot. Create a bot in your
#     Discord application and use its token.";
#   - the saved-token stamp "saved <date>" (Matrix's wording, kind-free);
#   - the disconnect question "Disconnect Discord? Foundry forgets the bot's
#     token." and the activity lines "<date> · <admin who acted> connected
#     Discord (<server name>)" / "… disconnected Discord (<server name>)".
#
# Page seams this slice pins (DELIVER may move them together with the steps):
# the Discord connection line [data-connection="discord"], the connect form
# posting to /workspace/integrations/discord with the fields `server_id` and
# `bot_token`, and the saved-token stamp [data-token-saved] inside it.

@discord-integration @di-01 @real-io
Feature: A workspace admin connects Foundry's Discord bot to the workspace's server

  Background:
    Given the Canzan Labs workspace with these people
      | person       | workspace role | teams                         |
      | Priya Raman  | admin          | Backend as lead, Ops as lead  |
      | Lena Park    | member         | Backend as lead               |
      | Sam Okafor   | member         | Backend as member             |
      | Marco        | member         |                               |
      | Tomás Rivera | admin          |                               |
    And Identity Platform (AUTH) belongs to Backend and Homelab Ops (OPS) belongs to Ops
    And the next issue filed in Identity Platform becomes AUTH-12
    And it is 14:02 on 21 Oct 2026
    And the Discord server "Canzan Labs HQ" is reachable with the bot's token

  @driving_port @kpi @contract-shape:bounded-change
  Scenario: A workspace admin connects the Discord bot and sees which server it joined
    When Priya connects Discord with the server ID and the bot's token
    Then the bot's token appears nowhere on the workspace integrations page
    And the workspace's integration activity gains the line "21 Oct 2026 · Priya Raman connected Discord (Canzan Labs HQ)"

  @driving_port @contract-shape:bounded-change
  Scenario: The Discord connection names the server and the workspace owner
    Given Priya Raman is the owner of the Canzan Labs workspace
    When Tomás connects Discord with the server ID and the bot's token
    Then the workspace's integration activity gains the line "21 Oct 2026 · Tomás Rivera connected Discord (Canzan Labs HQ)"
    When Tomás opens the workspace integrations page
    Then Tomás reads "Canzan Labs HQ by Priya Raman"

  @error @kpi @contract-shape:unbounded-preservation
  Scenario Outline: A Discord connection Foundry cannot check is not saved
    Given <state>
    When Priya connects Discord with the server ID and <token>
    Then Priya reads "<message>"
    And Canzan Labs has no Discord connection

    Examples:
      | state                                     | token                              | message                                                        |
      | the Discord server answers                | a token Discord does not accept    | Discord did not accept this token                              |
      | the Discord server answers                | a token that belongs to a person   | That token belongs to a person, not a bot. Create a bot in your Discord application and use its token. |
      | the Foundry bot is not in that Discord server | the bot's token                | The bot is not in that server. Add it with the link below      |

  @error @driving_port @contract-shape:unbounded-preservation
  Scenario: The add-bot link names Foundry's application and asks for exactly two permissions
    Given the Foundry bot is not in that Discord server
    When Priya connects Discord with the server ID and the bot's token
    Then Priya is offered an add-bot link for Foundry's Discord application asking only for View Channel and Send Messages
    And Canzan Labs has no Discord connection

  @contract-shape:bounded-change
  Scenario: Confirming the Discord disconnect forgets the bot's token
    Given Priya has connected Canzan Labs to Discord with the bot's token
    And Priya has opened the Discord disconnect question
    When Priya confirms the disconnect of Discord
    Then Priya is offered Connect Discord on the workspace integrations page
    And Foundry no longer holds the bot's token
    And the workspace's integration activity gains the line "21 Oct 2026 · Priya Raman disconnected Discord (Canzan Labs HQ)"

  @error @contract-shape:unbounded-preservation
  Scenario Outline: Only a workspace admin reaches the Discord doors
    Given Priya has connected Canzan Labs to Discord with the bot's token
    When <person> <door>
    Then <person> gets the same not-found page any unknown address gets
    And Canzan Labs' Discord stays connected

    Examples:
      | person | door                                      |
      | Lena   | submits a Discord connection for Canzan Labs |
      | Marco  | submits a Discord connection for Canzan Labs |
      | Lena   | opens the Discord disconnect question     |
      | Marco  | opens the Discord disconnect question     |

  @error @contract-shape:unbounded-preservation
  # Both rows in one scenario: a Foundry that can seal a credential offers the
  # door, one that cannot offers nothing. Without the first row the second is
  # true of a Foundry that has no Discord at all, and the scenario could not
  # fail for the reason it exists.
  Scenario Outline: Discord is offered only where Foundry can seal a bot token
    Given the instance has <key>
    When Priya opens the workspace integrations page
    Then Priya is offered <offer> Discord connect form
    And Canzan Labs has no Discord connection

    Examples: what the instance can do with a credential
      | key                          | offer |
      | the Foundry Slack app set up | a     |
      | no secrets key               | no    |

  # The server ID lives behind two Discord menus an admin may never have opened:
  # Developer Mode under User Settings > Advanced, then the server's own menu.
  # The form names each menu as Discord labels it, so she can follow it click
  # by click.
  Scenario: The Discord connect form says where in Discord the server ID is
    Given the instance has the Foundry Slack app set up
    When Priya opens the workspace integrations page
    Then the Discord steps tell Priya to turn on Developer Mode in User Settings, Advanced
    And the Discord steps tell Priya to right-click the server name and choose Copy Server Info, then Copy Server ID
