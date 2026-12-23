# Feature: discord-integration, slice S2 (value: a lead routes a project to a
# Discord channel and the team sees its issues there) — the walking skeleton of
# the Discord kind: token and server ID → connection → route form → the
# permission check over the server's channels → route saved → an issue filed on
# the board → the outbox → one POST to Discord → the route's history
# (the brief's Constructive chain; ADR-EIP-008 d3, d5, d6).
#
# It EXTENDS the external-integration-plugins walking skeleton for the new kind
# rather than adding a second one: the same board doors, the same outbox, the
# same history; only the vendor leg is new, and the vendor is a double, as
# Slack's is. Real in this lane: the production router in process, real
# Postgres, real HTTP to the Discord double. No container, no Docker.
#
# Obligations of this slice, and the finite domain each covers:
#   - the route form lists exactly the channels the bot can post in: the two
#     ADMITTED types (text 0, announcement 5) in full, and voice (2) and forum
#     (15) as two REPRESENTATIVES of the refused complement — Discord's type
#     list is open and grows, so no acceptance scenario can close it. The
#     overwrite cases that decide posting are covered whole: nothing
#     overwritten, an @everyone Send deny with a bot-role Send allow, a member
#     Send deny, and an @everyone View deny (ADR-EIP-008 d3);
#   - the ADMINISTRATOR bypass: a bot role carrying it posts wherever, whatever
#     every overwrite denies. One public example lives here; the law over all
#     role/overwrite combinations stays with the Quint model (F1) and the unit
#     property P-D2, which this oracle does not duplicate;
#   - a non-text, non-announcement channel submitted directly is refused with
#     K-D4 and no route is saved;
#   - Send test posts exactly one message;
#   - a new issue posts exactly one message whose JSON is the shape d5 fixes:
#     content only (no embeds), flags 4, allowed_mentions {"parse": []}, a
#     nonce with enforce_nonce, the bold headline, the detail line and
#     "Open in Foundry: <url>";
#   - no text a person writes can ping anyone (P-D1 at the public port), over
#     the finite list of titles below, each within 2000 characters;
#   - the route's history reads Delivered;
#   - the events a route carries are the inherited ones (announced_to): a lane
#     change is delivered, a comment edit is not.
#
# Copy: the two message lines are the inherited D-3 content (the same words
# Slack and Matrix send, kind-free). "Open in Foundry: <url>" and the angle
# brackets are ADR-EIP-008 d5 verbatim. K-D4 "Foundry posts to text and
# announcement channels only" is d3 verbatim. No other copy is asserted here.
#
# NotTested in this oracle, with its owner:
#   - preview-equals-message (the route form's preview and the message built
#     from one encoder): unit property, crafter;
#   - the metered events and outcomes as closed sets: inherited from
#     external-integration-plugins, and read for Discord in slice S4;
#   - the 24-hour give-up and the boot probe: inherited behaviour, neither
#     changed by this kind.

# DISTILL 2026-12-23 scaffolded this feature RED: the whole feature is @pending,
# so every lane stays green. DELIVER removes the tag slice by slice.
@discord-integration @di-02 @real-io @pending
Feature: A team lead sends a project's events to a Discord channel

  Background:
    Given the Canzan Labs workspace with these people
      | person       | workspace role | teams                         |
      | Priya Raman  | admin          | Backend as lead, Ops as lead  |
      | Lena Park    | member         | Backend as lead               |
      | Sam Okafor   | member         | Backend as member             |
      | Marco        | member         |                               |
    And Identity Platform (AUTH) belongs to Backend and Homelab Ops (OPS) belongs to Ops
    And Identity Platform holds these issues
      | key    | title                              | lane        | filed by   |
      | AUTH-7 | Move Grafana sign-in to Keycloak   | In progress | Sam Okafor |
    And the next issue filed in Identity Platform becomes AUTH-12
    And it is 14:02 on 21 Oct 2026
    And the Discord server "Canzan Labs HQ" is reachable with the bot's token

  @driving_port @kpi @contract-shape:unbounded-preservation
  Scenario: A lead is offered only the Discord channels Foundry can post in
    Given Priya has connected Canzan Labs to Discord with the bot's token
    When Lena opens a new Discord route for Identity Platform
    Then the Discord channel picker offers these channels: #dev-log, #announcements and #releases
    And the Discord channel picker offers none of #locked, #hidden, #stand-up and #ideas

  # The bypass: the same two channels the scenario above refuses are offered
  # once the bot's role carries ADMINISTRATOR, so the picker's answer follows
  # the permission law and not a fixed list of channel names.
  @driving_port @contract-shape:unbounded-preservation
  Scenario: A bot with ADMINISTRATOR is offered the channels every overwrite denies
    Given Priya has connected Canzan Labs to Discord with the bot's token
    And the Foundry bot's role carries ADMINISTRATOR in that Discord server
    When Lena opens a new Discord route for Identity Platform
    Then the Discord channel picker offers these channels: #dev-log, #locked and #hidden
    And the Discord channel picker offers none of #stand-up and #ideas

  @error @contract-shape:unbounded-preservation
  Scenario Outline: A Discord channel Foundry does not post to is refused on save
    Given Priya has connected Canzan Labs to Discord with the bot's token
    And Lena is creating a Discord route from Identity Platform to <channel>
    When Lena saves the Discord route
    Then Lena reads "Foundry posts to text and announcement channels only"
    And Identity Platform still has no route

    Examples:
      | channel    |
      | #stand-up  |
      | #ideas     |

  @driving_port @contract-shape:bounded-change
  Scenario: A saved Discord route sends one test message and says where it posts
    Given Priya has connected Canzan Labs to Discord with the bot's token
    And Lena has routed New issue on Identity Platform to the Discord channel #dev-log
    When Lena chooses Send test on the Discord route to #dev-log
    Then #dev-log holds exactly 1 Discord message
    And #dev-log shows a Discord message reading "Test message from Foundry for Identity Platform (AUTH). This route will post here."

  @walking_skeleton @driving_port @kpi @contract-shape:bounded-change
  Scenario: A new issue appears in the Discord channel as one plain message
    Given Priya has connected Canzan Labs to Discord with the bot's token
    And Lena has routed New issue on Identity Platform to the Discord channel #dev-log
    When Sam files "Rotate LLDAP bind password" in Identity Platform
    Then #dev-log shows within 10 seconds a Discord message about AUTH-12
    And that message reads "AUTH-12 Rotate LLDAP bind password" in bold, then "New issue in Identity Platform by Sam Okafor · Backlog", then "Open in Foundry:" with the issue's address in angle brackets
    And that message carries no embed, suppresses link previews, mentions nobody, and carries the delivery's nonce once
    And #dev-log holds exactly 1 Discord message

  @error @kpi @contract-shape:bounded-change
  Scenario Outline: Text a person writes can never ping a Discord channel
    Given Priya has connected Canzan Labs to Discord with the bot's token
    And Lena has routed New issue on Identity Platform to the Discord channel #dev-log
    When Sam files "<title>" in Identity Platform
    Then #dev-log's Discord message carries that title with every @ defused and every markdown control escaped, within 2000 characters
    And that message mentions nobody

    Examples:
      | title                            |
      | @everyone                        |
      | @here                            |
      | <@123>                           |
      | **bold** [x](http://evil)        |
      | `code` ~~s~~ > quote             |

  @contract-shape:bounded-change
  Scenario: Every Discord delivery is in the route's history
    Given Priya has connected Canzan Labs to Discord with the bot's token
    And Lena has routed New issue on Identity Platform to the Discord channel #dev-log
    When Sam files "Rotate LLDAP bind password" in Identity Platform
    Then the history of the Discord route to #dev-log reads "New issue · AUTH-12 · Delivered"

  @contract-shape:bounded-change
  Scenario: A lane change reaches the Discord channel
    Given Priya has connected Canzan Labs to Discord with the bot's token
    And Lena has routed every chat event on Identity Platform to the Discord channel #dev-log
    When Sam moves AUTH-7 from In progress to Done
    Then #dev-log shows within 10 seconds a Discord message about AUTH-7

  @edge @contract-shape:bounded-change
  Scenario: A comment too long for Discord is cut to fit
    Given Priya has connected Canzan Labs to Discord with the bot's token
    And Lena has routed every chat event on Identity Platform to the Discord channel #dev-log
    When Lena comments 4000 characters of detail on AUTH-7
    Then #dev-log shows within 10 seconds a Discord message about AUTH-7
    And that message is within 2000 characters with the headline whole and the detail cut

  @edge @contract-shape:unbounded-preservation
  Scenario: Editing a comment sends nothing to Discord
    Given Priya has connected Canzan Labs to Discord with the bot's token
    And Lena has routed every chat event on Identity Platform to the Discord channel #dev-log
    And Lena has commented "Grafana login verified." on AUTH-7 and the Discord channel #dev-log has shown it
    When Lena edits that comment
    Then no further Discord message reaches #dev-log within 10 seconds
