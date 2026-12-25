# Acceptance brief: discord\-test\-connection

## Slices

### S1

##### Covers

P1

```text
A workspace admin whose workspace is connected to the Discord server Foundry stored as Canzan Labs HQ opens the workspace integrations page.
```

```text
The Discord section offers a Test connection control immediately beside Disconnect Discord, and that control starts the check at the Discord test door.
```

```text
The admin can start the check of the saved bot from the same place where she would disconnect Discord.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-05\-test\-connection\.feature

A connected Discord offers Test connection beside Disconnect Discord

```text
The two controls are next to each other in the section yet read apart by a screen reader or wrapped onto two rows in a narrow window: the scenario reads the order of the section's controls, not the rendered layout.
```

###### Obligations

None.

##### Covers

P1

```text
Priya, a workspace admin whose workspace is connected to the Discord server Foundry stored as Canzan Labs HQ with the bot's token, chooses Test connection in the Discord section of the workspace integrations page.
```

```text
The page comes back reading: Connection works. Foundry reached Discord and the bot answered as Foundry in Canzan Labs HQ. Nothing was posted. The bot name is the one Discord answered for the saved token on this check and the server name is the one stored at connect, each held to the step that set it up; Discord accepted no message, and nothing else about the workspace moved.
```

```text
The admin reads that the saved bot still works, which bot answered and which server it is in, and that the check posted nothing.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-05\-test\-connection\.feature

Test connection reads that the Discord bot answers\, names the server\, and posts nothing

```text
Somebody renames the server in Discord after the connection was made and the sentence keeps the stored name: the owner accepted that on 2026-12-25, so the scenario holds the words to the stored name.
```

###### Obligations





##### Covers

P1

```text
With that same connection, Priya chooses Test connection once in each of three states: Discord refuses the saved bot token, the bot is no longer in the stored server, and Discord answers something Foundry has no rule for.
```

```text
Each state answers Priya on her workspace integrations page, Discord accepts no message, no page she reads carries Discord's own words, and the workspace's Discord connection is still there naming Canzan Labs HQ.
```

```text
A check that cannot confirm the bot still answers the admin on her own page, posts nothing to the server, keeps the connection, and never shows her Discord's own words.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-05\-test\-connection\.feature

A Discord test that cannot confirm the bot posts nothing either

```text
Each state reads the connect door's existing refusal words instead of its own ratified sentence: this slice asserts no refusal sentence, and the failing-check value's oracle reads all three word for word.
```

###### Obligations









##### Covers

P1

```text
The saved bot fails its check: Discord refuses the token, or the bot is no longer in the stored server, or Discord gives no usable answer.
```

```text
Each state reads its own ratified sentence and no other, and the add-bot link appears with the bot-not-in-server sentence and with no other sentence.
```

```text
An admin whose check fails reads which of the three things is wrong, and is offered the add-bot link only when the bot must be added again.
```

##### Disposition

NotTested

```text
This slice answers every outcome that is not the working one with the connect door's existing refusal words and carries no add-bot link, so no expected sentence of those arms is declared for it; the ratified refusal sentences and the link pairing are the next value's own delta and its oracle reads each of them.
```

the acceptance designer of the failing\-check value of discord\-test\-connection

##### Covers

P1

```text
The new Discord test door reads the workspace's saved Discord connection while every other workspace door keeps reading its own workspace.
```

```text
Every foundry-app door still scopes each tenant-scoped store read by the resolved acting workspace and never by a workspace id taken from request input; the law runs over the whole crate, the new module included.
```

```text
Nobody can read or test another workspace's Discord connection through the new door.
```

##### Disposition

Tested

xtask\/src\/check\_arch\.rs\:458

LAYER 1e tenant\-scoping over every foundry\-app source file

```text
The door scopes its read by the acting workspace yet shows the notice to a member who is not an admin: the admin gate is the door's own uniform not-found answer, not this law.
```

###### Obligations


##### Covers

P1

```text
A workspace admin whose workspace has no Discord connection opens the workspace integrations page.
```

```text
The Discord section offers no Test connection control at all, and the workspace still has no Discord connection.
```

```text
Nobody is offered a check of a bot that was never saved.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-05\-test\-connection\.feature

A workspace with no Discord connection is offered no Test connection

```text
The control is rendered but hidden by styling: the scenario reads the section's controls, so a control that is present and merely invisible fails it, while one that is absent passes.
```

###### Obligations

None.

##### Covers

P1

```text
A workspace admin whose workspace has no Discord connection reaches the Discord test door.
```

```text
The door answers her on the workspace integrations page, Discord accepts no message, and the workspace still has no Discord connection.
```

```text
An admin with nothing connected is answered on her own page and nothing is posted to Discord.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-05\-test\-connection\.feature

A test with no Discord connection answers on the page and posts nothing

```text
The page answers with the connect door's existing refusal words instead of the ratified not-connected sentence: this slice declares no sentence for that arm, and the failing-check value's oracle reads the ratified copy.
```

###### Obligations



##### Covers

P1

```text
A member of the workspace who is not an admin submits a Discord connection test for the workspace.
```

```text
She gets the same not-found page any unknown address gets, Discord accepts no message, and the workspace's Discord connection is still there naming Canzan Labs HQ.
```

```text
Only a workspace admin can test the workspace's Discord bot; a member learns nothing about it and changes nothing.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-05\-test\-connection\.feature

Only a workspace admin reaches the Discord test door

```text
A signed-out visitor is sent to sign in rather than answered the not-found page: the scenario reads the two members of this workspace who may not test it, as the other two Discord doors are read.
```

###### Obligations

None.

##### Covers

P1

```text
The sealing key changes between the page render and the test, so this Foundry can no longer open the saved bot token when the test arrives.
```

```text
The page reads This Foundry cannot open the saved Discord bot token, so the test did not run. Nothing was posted., and nothing is posted.
```

```text
An admin whose Foundry can no longer open the saved token is told the test did not run, and nothing is posted.
```

##### Disposition

NotTested

```text
The design states it: the control is absent in that state, so only a sealing-key change between the page render and the POST reaches this outcome, and no scenario covers that race (the Matrix test door has the same gap). The door's own closed six-outcome words test covers the sentence.
```

the acceptance designer of discord\-test\-connection

### S2

##### Covers

P2

```text
Priya, a workspace admin whose workspace is connected to Discord with the saved bot token, chooses Test connection in the Discord section after Discord has stopped accepting that token.
```

```text
The page comes back reading: Discord did not accept the saved bot token. Replace the token to fix it. Nothing was posted. - that sentence and no other sentence this test can answer, none of the connect form's own words, no add-bot link anywhere on the page, no message accepted by Discord, and none of Discord's own words.
```

```text
The admin reads that the saved token is the thing to replace, is not sent after another repair, and knows the check posted nothing.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-06\-test\-connection\-refusals\.feature

A Discord test that cannot confirm the bot says why\: the bot\'s token has been revoked in Discord

```text
A saved token that now answers a person reads this same sentence: the owner accepted that on 2026-12-25 because the repair is the same, so no scenario separates the two.
```

###### Obligations







##### Covers

P2

```text
With that same saved connection, Priya chooses Test connection after the Foundry bot has been taken out of the stored Discord server.
```

```text
The page comes back reading: The bot is not in Canzan Labs HQ. Add it with the link below. Nothing was posted. - with the server name stored at connect and none of Discord's ids, and the Discord section offers the add-bot link for the saved bot's application asking for exactly View Channel and Send Messages; no other sentence of this test, no message accepted by Discord, and none of Discord's own words.
```

```text
The admin reads which server the bot is missing from and can add it again from the link on that page, knowing nothing was posted.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-06\-test\-connection\-refusals\.feature

A Discord test that cannot confirm the bot says why\: the Foundry bot is not in that Discord server

```text
Somebody renames the server in Discord after the connection was made and the sentence keeps the stored name: the owner accepted that on 2026-12-25, so the scenario holds the words to the stored name.
```

###### Obligations







##### Covers

P2

```text
With that same saved connection, Priya chooses Test connection while Discord answers something Foundry has no rule for.
```

```text
The page comes back reading: Foundry could not reach Discord. Nothing was posted. - with nothing said about the token or the bot's membership, no add-bot link anywhere on the page, no message accepted by Discord, and none of Discord's own words.
```

```text
The admin reads that Discord did not answer, is not told to replace a token that may still be good, and knows nothing was posted.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-06\-test\-connection\-refusals\.feature

A Discord test that cannot confirm the bot says why\: the Discord server answers with something Foundry has no rule for

```text
A rate-limited Discord reads this same sentence although Discord did answer: the owner accepted that on 2026-12-25, so no scenario separates the two.
```

###### Obligations







##### Covers

P2

```text
A workspace admin whose workspace has no Discord connection chooses Test connection at the Discord test door.
```

```text
The page comes back reading: Discord is not connected on this workspace. Nothing was posted. - that sentence and no other sentence this test can answer, none of the connect form's own words, and no add-bot link anywhere on the page.
```

```text
An admin with nothing connected reads that there is no bot to check, and is not invited to install a bot she never saved.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-06\-test\-connection\-refusals\.feature

A Discord test with nothing connected says so and offers no add\-bot link

```text
The page answers the sentence yet asks Discord something first: the door reads the saved connection before anything else, and the first value's oracle reads that this arm posts nothing.
```

###### Obligations



##### Covers

P2

```text
The Discord test door is changed to answer the ratified failing-check sentences while every other workspace door keeps reading its own workspace.
```

```text
Every foundry-app door still scopes each tenant-scoped store read by the resolved acting workspace and never by a workspace id taken from request input; the law runs over the whole crate, the changed module included.
```

```text
Nobody can read or test another workspace's Discord connection through the door that now carries the new words.
```

##### Disposition

Tested

xtask\/src\/check\_arch\.rs\:458

LAYER 1e tenant\-scoping over every foundry\-app source file

```text
The door changes only its words and reads the same connection row, so the law would pass even if the words were wrong: the three scenarios above read the words.
```

###### Obligations


##### Covers

P2

```text
The sealing key changes between the page render and the test, so this Foundry can no longer open the saved bot token when the test arrives.
```

```text
The outcome reads: This Foundry cannot open the saved Discord bot token, so the test did not run. Nothing was posted. - with no add-bot link, and it is built before any bot exists, so no call reaches Discord and no message can be sent.
```

```text
An admin whose Foundry can no longer open the saved token is told the test did not run and that nothing was posted, and is not sent after the add-bot link.
```

##### Disposition

Tested

crates\/foundry\-app\/src\/integrations\/handlers\/discord\_test\.rs

the door\'s own six\-arm test from each outcome to the notice it reads

```text
The test is the crafter's to write and does not exist before craft: the design declares it as the evidence of this arm, run by cargo test -p foundry-app --lib discord, because no page scenario reaches the arm - replacing the secrets key re-seals every stored credential - so the record reads covered only once craft has written it.
```

###### Obligations





## Expectations

### Rows

#### E1

##### Promises

P1

```text
With Discord connected, the workspace integrations page shows a Test connection control immediately beside Disconnect Discord, so a user can start the check from the same place where they would disconnect.
```

```text
A user cannot see from the page alone whether the control is absent or inert when Discord is not connected, nor whether the visual adjacency survives a narrow window, a long server name, or a screen reader's reading order.
```

None.

None.

None.

#### E2

##### Promises

P1

```text
Choosing Test connection on a working connection gives the user the single reply: Connection works. Foundry reached Discord and the bot answered as {bot name} in {server name}. Nothing was posted. - with the real bot name and the real server name filled in, not placeholders or identifiers.
```

```text
The user cannot tell from the reply whether the two names were read back from Discord during this check or replayed from what Foundry stored when the connection was made, so a renamed bot or renamed server would look identical.
```

None.

None.

None.

#### E3

##### Promises

P1

```text
A successful Test connection leaves no trace in Discord: no message, embed, reaction, or thread appears in any channel of the server as a result of the check.
```

```text
What a user sees in Discord covers only the channels they can read at the moment they look; a post to a private or hidden channel, a direct message to the owner, or an entry only visible in the server audit log would not show up.
```

None.

None.

None.

#### E4

##### Promises

P2

```text
When Discord rejects the saved bot token, Test connection tells the user exactly: Discord did not accept the saved bot token. Replace the token to fix it. Nothing was posted. - and names no other cause.
```

```text
The user cannot see whether the saved token is still kept, cleared, or quietly marked unusable after this reply, nor whether the page still presents the connection as connected while the token is known to be rejected.
```

None.

None.

None.

#### E5

##### Promises

P2

```text
When the bot is no longer in the server, Test connection tells the user exactly: The bot is not in {server name}. Add it with the link below. Nothing was posted. - with the real server name, and shows the add-bot link directly after that text so the user can act on it.
```

```text
A user reading the page cannot tell whether the offered link targets this same server with the permissions Foundry needs, or whether following it actually restores the connection; that is only visible after leaving Foundry for Discord.
```

None.

None.

None.

#### E6

##### Promises

P2

```text
When Discord does not answer, Test connection tells the user exactly: Foundry could not reach Discord. Nothing was posted. - and does not blame the token or the bot's membership.
```

```text
The user cannot see how long the check waits before giving this answer, whether the page stays usable while it waits, or whether a slow but eventually successful Discord is reported as unreachable.
```

None.

None.

None.

#### E7

##### Promises

P2

```text
Every failing Test connection also leaves no trace in Discord: in the rejected-token, bot-removed, and no-answer cases alike, nothing is posted to the server.
```

```text
For the bot-removed and no-answer cases a user has no reliable way to observe Discord's own state at all, so absence of a post is inferred from a server the bot cannot read or a service that is not answering.
```

None.

None.

None.

### Waivers

#### E6

```text
the product owner (the user, 2026-12-25)
```

```text
2026-12-25T23:41:33Z
```

```text
The public examine harness has no state in which the stand-in Discord stops answering, so a user cannot reach the could-not-reach sentence from the outside. The user chose to waive the row instead of adding a harness state.
```

```text
crates/foundry-acceptance/tests/features/discord-integration-06-test-connection-refusals.feature (the no-usable-answer example of the refusal outline reads 'Foundry could not reach Discord. Nothing was posted.' exclusively, with nothing posted) and the six-arm words test in crates/foundry-app/src/integrations/handlers/discord_test.rs (cargo test -p foundry-app --lib discord).
```

## Charter

None.

## Examination

### E1

met

#### Observations

```text
Page capture, state discord-connected, GET workspace/integrations as Priya (workspace admin, Discord connected to Canzan Labs HQ): the Discord section reads "Canzan Labs HQ by Priya Raman  Disconnect Discord" immediately followed by the control "Test connection", which is the submit button of the form POST /workspace/integrations/discord/test. No other control stands between them; Disconnect Discord is the link /workspace/integrations/discord/disconnect.
```

### E2

met

#### Observations

```text
POST workspace/integrations/discord/test as Priya with the stand-in Discord answering: HTTP 200, and the page carries the single notice "Connection works. Foundry reached Discord and the bot answered as Foundry in Canzan Labs HQ. Nothing was posted." The bot name Foundry and the server name Canzan Labs HQ are words, not identifiers; the stored server id 4100000000111222333 appears nowhere on the page. The Discord ledger for that submission shows GET /api/v10/users/@me -> 200 (a bot: Foundry) and GET /api/v10/guilds/4100000000111222333 -> 200 (Canzan Labs HQ), so the bot name was read back from Discord during this check.
```

### E3

met

#### Observations

```text
Discord ledger before and after the six page tests: the stand-in had received 9 requests before them, of which number 9 was the pre-existing route delivery POST /api/v10/channels/C0DEVLOG00000000001/messages from the seeded state. The six Test connection submissions produced only requests 10 to 20, every one of them a GET (/users/@me, /guilds/4100000000111222333, /guilds/4100000000111222333/members/4100000000999888777). No POST, and no call to any channel, message, reaction or thread endpoint, was made by any Test connection, successful or failing.
```

```text
POST workspace/integrations/discord/test as Priya with the stand-in Discord answering: HTTP 200, and the page carries the single notice "Connection works. Foundry reached Discord and the bot answered as Foundry in Canzan Labs HQ. Nothing was posted." The bot name Foundry and the server name Canzan Labs HQ are words, not identifiers; the stored server id 4100000000111222333 appears nowhere on the page. The Discord ledger for that submission shows GET /api/v10/users/@me -> 200 (a bot: Foundry) and GET /api/v10/guilds/4100000000111222333 -> 200 (Canzan Labs HQ), so the bot name was read back from Discord during this check.
```

### E4

met

#### Observations

```text
POST workspace/integrations/discord/test with the stand-in answering 401 code 40001 to the saved token (discord-posting token-revoked): the page carries the single notice "Discord did not accept the saved bot token. Replace the token to fix it. Nothing was posted." and names no other cause; the ledger shows GET /api/v10/users/@me -> 401 code 40001 and nothing else for that submission. The raw-text sentinel discord-raw-leak-sentinel appears nowhere on the page, and no add-bot link is shown.
```

```text
Discord ledger before and after the six page tests: the stand-in had received 9 requests before them, of which number 9 was the pre-existing route delivery POST /api/v10/channels/C0DEVLOG00000000001/messages from the seeded state. The six Test connection submissions produced only requests 10 to 20, every one of them a GET (/users/@me, /guilds/4100000000111222333, /guilds/4100000000111222333/members/4100000000999888777). No POST, and no call to any channel, message, reaction or thread endpoint, was made by any Test connection, successful or failing.
```

### E5

met

#### Observations

```text
POST workspace/integrations/discord/test with the stand-in answering 404 code 10004 Unknown Guild (discord-posting bot-removed): the page carries the single notice "The bot is not in Canzan Labs HQ. Add it with the link below. Nothing was posted.", with the stored server name and not its id, and the Discord section then offers the link "Add the Foundry bot to your server" -> https://discord.com/oauth2/authorize?client_id=4100000000444555666&scope=bot&permissions=3072 (the stored application id; permissions 3072 = 1024 view-channel + 2048 send-messages). That link is absent from all five other captures. The notice sits in the page notice area at the top and the link sits lower, at the end of the Discord section after the Replace token form, which is where the notice words "the link below" point.
```

```text
Discord ledger before and after the six page tests: the stand-in had received 9 requests before them, of which number 9 was the pre-existing route delivery POST /api/v10/channels/C0DEVLOG00000000001/messages from the seeded state. The six Test connection submissions produced only requests 10 to 20, every one of them a GET (/users/@me, /guilds/4100000000111222333, /guilds/4100000000111222333/members/4100000000999888777). No POST, and no call to any channel, message, reaction or thread endpoint, was made by any Test connection, successful or failing.
```

### E6

not_examined

#### Observations

```text
Public harness control refuses a non-answering Discord: 'nwdes examine probe --workspace W -- examine-foundry discord-posting not-answering' answered: examine-foundry: discord-posting takes answering, token-revoked, bot-removed, no-permission, channel-gone or slow-down, not not-answering. The same driver does offer 'slack-posting not-answering' for Slack, so the stand-in Discord that the public surface FOUNDRY_DISCORD_API_BASE_URL points at cannot be made to stop answering from the user side.
```

```text
No running page was reachable in this examination: 'nwdes examine probe --workspace W -- examine-foundry start discord-connected' was ended by the probe timeout (ProbeTimedOut: examine-foundry did not exit within 60 seconds), and every following driver call answered 'no probe instance is running'. The packet declares no suite, so no admitted path starts the server; the workspace integrations page and its Test connection control could not be loaded at all.
```

```text
The nearest reachable state is not the E6 stimulus: the driver's only Discord failure states are token-revoked, bot-removed, no-permission, channel-gone and slow-down. slow-down is a Discord that does answer (HTTP 429), so even if the page had loaded it could not show the behaviour of a Discord that does not answer, and the published CHANGELOG text for Test connection names no reachability control a user could use instead.
```

```text
unobservable
```

#### Waiver

```text
the product owner (the user, 2026-12-25)
```

```text
2026-12-25T23:41:33Z
```

```text
The public examine harness has no state in which the stand-in Discord stops answering, so a user cannot reach the could-not-reach sentence from the outside. The user chose to waive the row instead of adding a harness state.
```

```text
crates/foundry-acceptance/tests/features/discord-integration-06-test-connection-refusals.feature (the no-usable-answer example of the refusal outline reads 'Foundry could not reach Discord. Nothing was posted.' exclusively, with nothing posted) and the six-arm words test in crates/foundry-app/src/integrations/handlers/discord_test.rs (cargo test -p foundry-app --lib discord).
```

### E7

met

#### Observations

```text
Discord ledger before and after the six page tests: the stand-in had received 9 requests before them, of which number 9 was the pre-existing route delivery POST /api/v10/channels/C0DEVLOG00000000001/messages from the seeded state. The six Test connection submissions produced only requests 10 to 20, every one of them a GET (/users/@me, /guilds/4100000000111222333, /guilds/4100000000111222333/members/4100000000999888777). No POST, and no call to any channel, message, reaction or thread endpoint, was made by any Test connection, successful or failing.
```

```text
POST workspace/integrations/discord/test with the stand-in answering 401 code 40001 to the saved token (discord-posting token-revoked): the page carries the single notice "Discord did not accept the saved bot token. Replace the token to fix it. Nothing was posted." and names no other cause; the ledger shows GET /api/v10/users/@me -> 401 code 40001 and nothing else for that submission. The raw-text sentinel discord-raw-leak-sentinel appears nowhere on the page, and no add-bot link is shown.
```

```text
POST workspace/integrations/discord/test with the stand-in answering 404 code 10004 Unknown Guild (discord-posting bot-removed): the page carries the single notice "The bot is not in Canzan Labs HQ. Add it with the link below. Nothing was posted.", with the stored server name and not its id, and the Discord section then offers the link "Add the Foundry bot to your server" -> https://discord.com/oauth2/authorize?client_id=4100000000444555666&scope=bot&permissions=3072 (the stored application id; permissions 3072 = 1024 view-channel + 2048 send-messages). That link is absent from all five other captures. The notice sits in the page notice area at the top and the link sits lower, at the end of the Discord section after the Replace token form, which is where the notice words "the link below" point.
```
