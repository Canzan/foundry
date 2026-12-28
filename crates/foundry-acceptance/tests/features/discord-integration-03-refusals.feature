# Feature: discord-integration, slice S3 (value: when Discord refuses, the lead
# and the admins are told what to fix, and nothing is lost) — the closed
# classifier table of ADR-EIP-008 d6 at the public port: a missing permission
# and a deleted channel pause the route; a revoked token and a removed bot lose
# the connection and mail the workspace admins; a request to slow down is
# honoured and the channel still holds one message.
#
# Lane: the default lane (the in-process Discord double; no container).
#
# Obligations of this slice, and the finite domain each covers:
#   - RouteRefused(BotMissingPermission): code 50001 and code 50013, the closed
#     pair d6 maps to it; the route reads the reason and Discord's own words
#     appear on no page;
#   - RouteRefused(ChannelNotFound): code 10003;
#   - Resume re-checks the channel (DestinationCheck::clears) and clears the
#     problem once the permission is back;
#   - ConnectionRefused: {401/40001 token revoked, 401/50014 token invalid,
#     404/10004 bot removed} — the three answers d6 maps to a lost connection;
#     the routes pause and each workspace admin gets exactly one email, one per
#     connected→lost change, whatever the number of deliveries in flight;
#   - the table's DEFAULT: an answer it does not name (an unknown code, or a
#     body that is not JSON) is transient — the delivery retries, the route is
#     not paused and the connection is not lost;
#   - a new token resumes the routes and delivers what waited;
#   - the 429 answer is retried after the seconds the body names, and because
#     both attempts carry the same nonce with enforce_nonce the channel holds
#     exactly one message (d5); its history says Discord asked Foundry to slow
#     down, never that Discord was silent (card t-1227, EXAMINE E21);
#   - a lost connection says so in its own block on the workspace integrations
#     page, not only in a dated Activity line (card t-1227, EXAMINE E19);
#   - a connection lost because the bot was taken out of the server says that
#     in Discord's own words, never Slack's (card t-1228).
#
# Copy: BotMissingPermission's words "The Foundry bot cannot post in this
# channel. Give it View Channel and Send Messages" are ADR-EIP-008 d6 verbatim.
# "Needs attention: …", "Paused: connection lost", "Delivering" and the email
# subject "Foundry lost its Discord connection for Canzan Labs" are the
# inherited K-9 / K-10 / R-10 wordings (RouteStatus, ConnectionLostNotice) with
# the kind's display name, not new copy. ChannelNotFound's words
# "{destination} was not found" are the shipped reason text. "the Foundry bot
# was removed from the Discord server" is card t-1228's wording for Discord's
# own answer to a bot taken out of the server; Slack's words for a removed
# Slack app are untouched.
#
# The "no raw vendor text" oracle: every refusal the double sends carries the
# marker "discord-raw-leak-sentinel" in its message field; the scenarios assert
# it appears on no page a person reads.

@discord-integration @di-03 @real-io
Feature: A refused Discord send tells the lead what to fix, and loses nothing

  Background:
    Given the Canzan Labs workspace with these people
      | person       | workspace role | teams                         |
      | Priya Raman  | admin          | Backend as lead, Ops as lead  |
      | Lena Park    | member         | Backend as lead               |
      | Sam Okafor   | member         | Backend as member             |
      | Marco        | member         |                               |
    And Identity Platform (AUTH) belongs to Backend and Homelab Ops (OPS) belongs to Ops
    And the next issue filed in Identity Platform becomes AUTH-12
    And it is 14:02 on 21 Oct 2026
    And the Discord server "Canzan Labs HQ" is reachable with the bot's token
    And Priya has connected Canzan Labs to Discord with the bot's token
    And Lena has routed New issue on Identity Platform to the Discord channel #dev-log

  @error @kpi @contract-shape:bounded-change
  Scenario Outline: A channel the bot may not post in pauses the route and names the permission
    Given the Discord server will answer Foundry's next send with <answer>
    When Sam files "Rotate LLDAP bind password" in Identity Platform
    Then Lena's Discord route to #dev-log reads "Needs attention: The Foundry bot cannot post in this channel. Give it View Channel and Send Messages"
    And no page a person reads carries Discord's own words

    Examples:
      | answer                          |
      | the bot is missing access       |
      | the bot is missing permissions  |

  @error @contract-shape:bounded-change
  Scenario: A deleted Discord channel pauses the route and says so
    Given the Discord server will answer Foundry's next send with the channel is gone
    When Sam files "Rotate LLDAP bind password" in Identity Platform
    Then Lena's Discord route to #dev-log reads "Needs attention: #dev-log was not found"
    And no page a person reads carries Discord's own words

  @driving_port @contract-shape:bounded-change
  Scenario: Resume re-checks the channel and clears the problem once the permission is back
    Given the Discord server denies the Foundry bot Send in #dev-log
    And the Discord server will answer Foundry's next send with the bot is missing permissions
    And Sam has filed "Rotate LLDAP bind password" in Identity Platform
    And Lena's Discord route to #dev-log reads "Needs attention: The Foundry bot cannot post in this channel. Give it View Channel and Send Messages"
    And the Discord server gives the Foundry bot Send in #dev-log back
    When Lena resumes the Discord route to #dev-log
    Then Foundry read the Discord channel #dev-log again
    And Lena's Discord route to #dev-log reads "Delivering"

  # The other half of the same law: a Resume that re-checks and finds the
  # permission still missing keeps the problem, instead of clearing it because
  # a person pressed the button.
  @error @contract-shape:unbounded-preservation
  Scenario: Resume while the permission is still missing keeps the problem
    Given the Discord server denies the Foundry bot Send in #dev-log
    And the Discord server will answer Foundry's next send with the bot is missing permissions
    And Sam has filed "Rotate LLDAP bind password" in Identity Platform
    And Lena's Discord route to #dev-log reads "Needs attention: The Foundry bot cannot post in this channel. Give it View Channel and Send Messages"
    When Lena resumes the Discord route to #dev-log
    Then Foundry read the Discord channel #dev-log again
    And Lena's Discord route to #dev-log reads "Needs attention: The Foundry bot cannot post in this channel. Give it View Channel and Send Messages"

  @error @kpi @contract-shape:bounded-change
  Scenario Outline: A revoked token or a removed bot loses the connection and mails the admins
    Given <state>
    When Sam files "Rotate LLDAP bind password" in Identity Platform
    Then Lena's Discord route to #dev-log reads "Paused: connection lost"
    And Priya receives one email "Foundry lost its Discord connection for Canzan Labs" within 5 minutes

    Examples: every answer that means the credential or the bot is gone
      | state                                                     |
      | the bot's token has been revoked in Discord               |
      | the Foundry bot has been removed from the Discord server  |
      | the bot's token is no longer valid in Discord              |

  # The table's default: Foundry knows nothing about the destination or the
  # credential from this answer, so it holds the delivery and tries again.
  @error @contract-shape:bounded-change
  Scenario: An answer Foundry has no rule for is retried, and nothing is paused
    Given the Discord server answers with something Foundry has no rule for
    When Sam files "Rotate LLDAP bind password" in Identity Platform
    Then the history of the Discord route to #dev-log reads "New issue · AUTH-12 · Retrying"
    And Lena's Discord route to #dev-log is neither paused nor connection lost
    And no page a person reads carries Discord's own words

  # One email per connected→lost change, not one per delivery: two issues are
  # waiting when the token is revoked, and Priya still gets exactly one.
  @error @kpi @contract-shape:bounded-change
  Scenario: Two deliveries in flight still cost the admin one email
    Given the Discord server will answer Foundry's next send with a request to slow down for 30 seconds
    And Sam has filed "Rotate LLDAP bind password" in Identity Platform
    And Sam has filed "Retire the legacy LDAP bridge" in Identity Platform
    And the Discord server has refused one send to #dev-log
    And the bot's token has been revoked in Discord
    When 1 minute passes
    Then Lena's Discord route to #dev-log reads "Paused: connection lost"
    And Priya receives one email "Foundry lost its Discord connection for Canzan Labs" within 5 minutes

  @kpi @contract-shape:bounded-change
  Scenario: A new bot token resumes the Discord routes and delivers what waited
    Given the bot's token has been revoked in Discord
    And Sam has filed "Rotate LLDAP bind password" in Identity Platform
    And Lena's Discord route to #dev-log reads "Paused: connection lost"
    And the Discord server accepts the bot's token again
    When Priya connects Discord with the server ID and a new bot token
    Then Lena's Discord route to #dev-log reads "Delivering"
    And #dev-log shows within 10 seconds a Discord message about AUTH-12

  @error @kpi @contract-shape:bounded-change @di-fu-slow-down-words
  Scenario: A request to slow down is honoured, and the channel still holds one message
    Given the Discord server will answer Foundry's next send with a request to slow down for 30 seconds
    And Sam has filed "Rotate LLDAP bind password" in Identity Platform
    And the Discord server has refused one send to #dev-log
    When 1 minute passes
    Then the Discord server gave the answer it was set to give
    And #dev-log shows a Discord message about AUTH-12
    And #dev-log holds exactly 1 Discord message
    And the Discord server was asked twice to post AUTH-12's message, both times with the same nonce
    And the history of the Discord route to #dev-log reads "Delivered after 2 attempts (Discord asked Foundry to slow down)"

  # E19: the admin who reads the connection block alone must see that the
  # connection is gone. Before the token is revoked the block needs no
  # attention; after it, the block itself says what happened and the way back
  # (a new bot token) is still offered.
  @error @di-fu-lost-block @contract-shape:bounded-change
  Scenario: A lost Discord connection says so in its block on the workspace integrations page
    Given the Discord connection block needs no attention
    And the bot's token has been revoked in Discord
    And Sam has filed "Rotate LLDAP bind password" in Identity Platform
    And Lena's Discord route to #dev-log reads "Paused: connection lost"
    When Priya opens the workspace integrations page
    Then the Discord connection block needs attention and says Foundry lost the connection
    And the page still offers Priya a new bot token

  # A bot taken out of the server is Discord's own answer (404 / code 10004).
  # Before this card the block told the admin of a Discord connection that "the
  # Foundry app was removed from Slack", which names a product they never
  # touched and a fix they cannot make (card t-1228).
  @error @di-bw-removed-block @contract-shape:bounded-change
  Scenario: A bot taken out of the Discord server says so in Discord's own words
    Given the Foundry bot has been removed from the Discord server
    And Sam has filed "Rotate LLDAP bind password" in Identity Platform
    And Lena's Discord route to #dev-log reads "Paused: connection lost"
    When Priya opens the workspace integrations page
    Then the Discord connection block reads "Foundry lost its Discord connection for Canzan Labs: the Foundry bot was removed from the Discord server. Routes are paused."
