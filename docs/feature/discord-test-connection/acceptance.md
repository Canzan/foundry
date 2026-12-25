# Acceptance brief: discord\-test\-connection

## Slices

None.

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
