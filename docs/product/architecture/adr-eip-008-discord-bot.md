# ADR-EIP-008: Discord is a per-workspace bot token on Discord's REST API, posting to text and announcement channels, with a pure permission check and no gateway

## Status

Proposed (2026-12-22, discord-integration DESIGN). Builds on ADR-EIP-001 (one channel contract),
ADR-EIP-002 (durable after-commit delivery), ADR-EIP-004 (secrets at rest) and ADR-EIP-006
(outbound address policy). The user chose these 3 points in DESIGN on 2026-12-22:

- OD-D1: a bot token per workspace, not one app per instance and not a webhook URL.
- OD-D2: text and announcement channels only.
- OD-D3: the permission law is model-checked in Quint and property-tested.

## Context

- ADR-EIP-001 promises that a new kind is "one encoder, one classifier and one adapter pair"; routes,
  history, retries, pause and resume do not change. Discord is the first kind added after that promise.
- Discord's REST API (`https://discord.com/api/v10`) accepts a bot token (`Authorization: Bot …`) on
  every endpoint Foundry needs. The bot token comes from the application's settings in Discord's
  developer portal, not from an OAuth exchange. The admin adds the bot to their server with
  `https://discord.com/oauth2/authorize?client_id=…&scope=bot&permissions=…`, which needs no redirect
  address. So a standalone Foundry needs no public URL for Discord (AGENTS.md, deployment independence).
- Discord has no endpoint that answers "can this bot post here?". The answer comes from Discord's
  documented `compute_permissions`: base role permissions, then the `@everyone` overwrite, then the
  role overwrites combined, then the member overwrite. ADMINISTRATOR and the server owner pass everything.
- `allowed_mentions: {"parse": []}` suppresses every mention. Content holds up to 2000 characters. An
  embed title holds up to 256, a description up to 4096, and all embeds together up to 6000.
- `nonce` (up to 25 characters) with `enforce_nonce: true` returns the existing message for a repeated
  nonce from the same author "in the past few minutes". The window is not stated.
- 429 answers carry `retry_after` (seconds, a float) and `global`. Error codes: 10003 Unknown Channel,
  10004 Unknown Guild, 50001 Missing Access, 50013 Missing Permissions, 40001/HTTP 401 invalid token.
- The Create Message docs (read 2026-12-22) no longer state the old rule that a bot must identify with
  the gateway once before it can send. Foundry opens no gateway connection (see R-D1).

## Options considered

- **Connection model (OD-D1).** (a) **A bot token for each workspace (chosen)**, the Matrix shape:
  no instance setup, no callback URL, and one bot for each workspace, so a server is bound to one
  workspace by construction. (b) One application for each instance with "Add to Discord": fewer steps
  for each workspace, but every workspace shares one bot, so Foundry would need a server-to-workspace
  binding and an install return address. (c) A webhook URL for each route: no bot, no channel list,
  and the URL is a bearer secret.
- **Library.** `serenity` or `twilight` bring the gateway, a cache and a large dependency graph. v1 needs
  6 REST calls. **A thin client on the existing `OutboundHttp` (chosen)**, as for Matrix.
- **The "can post" check.** (a) Learn only from the first refused send. That is cheap, but the route
  form cannot warn and Resume cannot re-check (D-8). (b) **A pure permission function over facts read
  through the read-only catalogue (chosen)**: it can be property-tested and model-checked.
- **Message shape.** (a) One embed: the title links to the issue. Rejected in self-check: Discord
  suppresses embeds unless the bot also has EMBED_LINKS, so a route that passed the VIEW and SEND check
  could post an empty message. (b) **Plain `content` only (chosen)**: it needs only the two permissions
  the check covers. (c) A link button (component, style 5): rejected, because it is not needed in v1.

## Decision

1. **Kind.** `ChannelKind::Discord`, wire name `discord`, display name "Discord". It is a connected kind
   (`CONNECTED_KINDS`) and a metered kind (`METERED_KINDS`). One migration widens the three
   `kind IN (…)` checks of `0030_integrations.sql` (`integration_connections`, `integration_routes`,
   `integration_audit_events`) to add `'discord'`. `PENDING_KINDS` in the worker adds `"discord"`.
   - `chat_kind` ("Matrix, else Slack") and `stored_kind` ("unknown reads as Slack") in foundry-app make
     a third chat kind unrepresentable: a submitted Discord route would be handled as Slack. Both return
     `Option<ChannelKind>`. An unknown submitted kind gets the uniform 404, and an unknown stored kind
     shows as "Unknown kind" with no Send test. `ConnectionLostNotice.kind` stops defaulting to Slack.
   - Rolling upgrade: an older replica shows a Discord route as Slack until it is replaced. Its worker
     never claims a Discord delivery (`PENDING_KINDS`), so nothing is sent wrongly. Accepted.
2. **Connection.** `POST /workspace/integrations/discord` (workspace admin): bot token and server ID.
   - `GET /users/@me` must answer a bot user (`bot: true`). 401 → K-D1 "Discord did not accept this
     token". Not a bot → K-D2.
   - `GET /guilds/{server}` must answer 200. 403 or 404 → K-D3 "The bot is not in that server. Add it
     with the link below". The page shows the authorize URL built from the bot's application id, with
     `permissions=3072` (VIEW_CHANNEL | SEND_MESSAGES, exactly the bits `discord_can_post` reads).
   - Stored: `external_id` = server ID, `bot_user_id`, `app_id` = application id, `label` = server name.
     The token is sealed (ADR-EIP-004). Sealing happens only in the connect handler (ADR-EIP-001 decision 6).
   - A new token replaces the old one and resumes lost routes. This is the Matrix behaviour.
   - Offered only when Foundry can seal (key mode `Direct` or `Sealed`), like Matrix (`DiscordOffer`).
3. **Destination catalogue (read-only).** It reads `GET /guilds/{server}` (owner and roles),
   `GET /guilds/{server}/members/{bot}` (the bot's roles) and `GET /guilds/{server}/channels`. It lists
   channels of type 0 (text) and 5 (announcement) only. For each channel, the pure
   `discord_can_post(&PermissionFacts) -> bool` in `foundry-integrations` decides `can_post`. `member`
   is `can_post`. `shared_with_another_organisation` and `encrypted` are `false`. Other channel types
   are refused on save with K-D4 "Foundry posts to text and announcement channels only".
   `check_destination` reads `GET /channels/{id}` and the same facts. The law is
   `docs/feature/discord-integration/design/discord_permissions.qnt` (receipt beside it).
4. **Enrolment.** No-ops, as for Slack. The admin adds the bot to the server, and channel access comes
   from roles. The route form tells the lead which permission is missing.
5. **Message (pure `encode_discord(&MessageLines) -> EncodedMessage`).** `content` only, no embed:
   the headline in bold, then the detail and the excerpt, each on its own line, then
   `Open in Foundry: <url>` (angle brackets stop Discord's link preview). The whole content is cut to
   2000 characters, and the excerpt is cut first. `allowed_mentions: {"parse": []}` and
   `flags: 4` (SUPPRESS_EMBEDS). User text is markdown-escaped (a backslash before each of
   `` \ * _ ~ ` | > # - [ ] ( ) < : ``), and every `@` is joined apart with U+2060 (the Matrix rule).
   So no text can mention, mask a link or fake a format. `MessageLines` does not separate user text from Foundry's own words (the headline joins the key and the title), so the escape applies to every line it is given: `AUTH-12` is sent as `AUTH\-12`, which Discord shows as `AUTH-12`. The `Open in Foundry: <url>` line is added after escaping (DISTILL review, 2026-12-22). The adapter adds `nonce` = the delivery
   id in decimal and `enforce_nonce: true`. The Send test uses a fresh random nonce recorded in no row.
6. **Classifier (pure `classify_discord(Option<DiscordAnswer>) -> ChannelOutcome`, closed list, unknown
   → transient):**

   | Answer | Outcome |
   |---|---|
   | 2xx | `Delivered` |
   | 429 | ~~`Transient(DiscordNoAnswer, retry_after)`~~ *Amended 2026-12-27:* `Transient(DiscordSlowDown, retry_after)`; body `retry_after` (seconds) first, else `Retry-After` |
   | 401, or code 40001 / 50014 | `ConnectionRefused(TokenRevoked)` |
   | code 10004 (Unknown Guild) | ~~`ConnectionRefused(AppRemoved)`~~ *Amended 2026-12-28 (card t-1228):* `ConnectionRefused(DiscordBotRemoved)`: the bot left or was removed from the server |
   | code 10003 (Unknown Channel) | `RouteRefused(ChannelNotFound)` |
   | code 50001 / 50013 | `RouteRefused(BotMissingPermission)` |
   | anything else, no answer, not JSON | `Transient(DiscordNoAnswer, None)`, bounded by the 24-hour give-up |

   New `ReasonCode`s: `DiscordNoAnswer` (the kind's `no_answer()`) and `BotMissingPermission`
   ("The Foundry bot cannot post in this channel. Give it View Channel and Send Messages").
   `DestinationCheck::clears(BotMissingPermission)` is `can_post`.
   *Amended 2026-12-27 (card t-1227):* a rate limit has its own reason, `DiscordSlowDown`
   ("Discord asked Foundry to slow down"), so that it no longer reads as no answer at all. It names
   the cause only: like `DiscordNoAnswer` it is a `Transient` outcome with the same `retry_after`, it
   does not set the sticky `slowed_down` flag, and the pacing of the destination and the delivery
   timing after a 429 are unchanged.
7. **HTTP.** All Discord calls go through `OutboundHttp` (ADR-EIP-006 decision 6): the address judge,
   no redirects, no proxy, timeouts of 5 s connect and 10 s total. There is no new client constructor,
   so check-arch `integrations-outbound-client-seam` is unchanged. The base URL is
   `FOUNDRY_DISCORD_API_BASE_URL`, default `https://discord.com/api/v10`. It is read with the other
   integration settings through `IntegrationSettings::from_lookup` (the `SLACK_API_BASE_URL` shape in
   `config.rs`), never with `std::env::var` in the adapter. The setting is operator-set, so it may be `http` or `https` (the admin-entered Matrix homeserver must be `https`; this is not that). So the acceptance harness can supply it
   through its settings lookup, and a scenario can never reach the real `discord.com` (DISTILL review
   finding 10, 2026-12-22).
8. **Probe.** `probe()` validates the base URL's shape at boot. Each connection is verified by
   `GET /users/@me` at connect and on token replacement.
9. **No gateway, no inbound.** Foundry opens no WebSocket to Discord and receives no Discord events in
   v1. A bot removed from the server shows as `ConnectionRefused(DiscordBotRemoved)` on the next send. Routes
   pause, and admins get the connection-lost mail (`ConnectionLostNotice`). This is the Slack path for a refusal.
   *Amended 2026-12-28 (card t-1228):* the reason is Discord's own, `DiscordBotRemoved`
   ("the Foundry bot was removed from the Discord server"), because `AppRemoved`'s shipped words name Slack and
   an admin of a Discord connection read them. Slack's words are unchanged. A connection stored lost under
   `app_removed` is read on a Discord connection as `DiscordBotRemoved` (`ReasonCode::on_channel`), so no stored
   name is migrated and nothing in the store changes.

## Copy (ratified by the user, 2026-12-22)

- Connected line: `<Discord server name> by <workspace owner>`, for example `Canzan Labs HQ by Priya Raman`. The server
  name is the one Foundry stores at connect (d2). A workspace has no owner today, so this line depends on the
  workspace-owner feature (see the brief, "Dependency").
- K-D1: `Discord did not accept this token`, the same words on the web page and in the CLI.
- K-D2: `That token belongs to a person, not a bot. Create a bot in your Discord application and use its token.`
- K-D3: `The bot is not in that server. Add it with the link below`.
- Saved-token stamp: `saved <date>`, the same as Matrix.
- Disconnect question: `Disconnect Discord? Foundry forgets the bot's token.`
- Activity lines: `<date> · <admin who acted> connected Discord (<server name>)` and `… disconnected Discord (<server name>)`.

## Consequences

- Positive: no new dependency, no new HTTP client, no instance setup, and the standalone deploy works.
- Positive: ADR-EIP-001's "one encoder, one classifier, one adapter" promise is tested. Every
  `match` on `ChannelKind` that the compiler flags is a known consumer (impact closure).
- Negative: 3 reads for each catalogue check, at route save and Resume only, never for each send.
- Negative: the admin must make a Discord application. The Connect form links to Discord's guide.
- Negative: the nonce window is "a few minutes". A retry after a longer lease expiry can post twice.
  The lease (45 s) and backoff keep most retries inside it. The rest is residue R-D2.

## Enforcement

- Exhaustive `match` on `ChannelKind`: compile-time.
- check-arch `integrations-pure-core`: unchanged allow-list. `discord_can_post`, `encode_discord` and
  `classify_discord` add no dependency.
- Proptests in `foundry-integrations/tests/core_properties.rs`. P-D1: `encode_discord`, for any user
  text, keeps `allowed_mentions.parse` empty, leaves no unescaped markdown control character from user
  text, puts no `@` next to a mention target, and stays within the field limits. P-D2:
  `discord_can_post` satisfies the 5 laws of the Quint model. P-D3: `classify_discord` is total and
  maps every code outside the table to `Transient`.
- Quint model `discord_permissions.qnt`, with a planted-mutant run that must fail.
- Acceptance against an in-process fake Discord REST server (`support/discord_api.rs`) through the
  existing `FaultProxy` and outbound test seam.
