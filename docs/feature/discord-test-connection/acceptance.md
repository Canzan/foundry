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
A workspace with no Discord connection, or one whose saved bot token this Foundry can no longer open, reaches the Discord test door.
```

```text
The page reads Discord is not connected on this workspace. Nothing was posted. in the first state and This Foundry cannot open the saved Discord bot token, so the test did not run. Nothing was posted. in the second, and nothing is posted in either.
```

```text
An admin in either state is told why the test did not run, and nothing is posted to Discord.
```

##### Disposition

NotTested

```text
Neither state puts a Test connection control on the page, because the control lives in the connected arm of the Discord section, so no scenario at the public port can choose it; the design states that neither outcome is observed by a slice oracle, as the Matrix test door's two are not, and the door's own closed six-outcome words test covers both.
```

the design owner of discord\-test\-connection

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

None.

## Charter

None.

## Examination

None.
