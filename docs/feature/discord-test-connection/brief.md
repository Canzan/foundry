# Product brief: discord\-test\-connection

## Request

```text
add a "Test connection" button like matrix has
```

## Work

M

```text
A workspace admin checks that the saved Discord bot still works, from the workspace integrations page, without posting anything
```

### Rework

None.

## Promises

### P1

Outcome

```text
On the workspace integrations page a connected Discord offers Test connection beside Disconnect Discord; choosing it checks the saved bot token and that the bot is still in the server, posts nothing, and reads: Connection works. Foundry reached Discord and the bot answered as {bot name} in {server name}. Nothing was posted.
```

#### Amendment

None.

### P2

Outcome

```text
When the check fails, Test connection posts nothing and says why: a token Discord rejects reads 'Discord did not accept the saved bot token. Replace the token to fix it. Nothing was posted.'; a bot no longer in the server reads 'The bot is not in {server name}. Add it with the link below. Nothing was posted.' followed by the add-bot link; a Discord that does not answer reads 'Foundry could not reach Discord. Nothing was posted.'
```

#### Amendment

None.

## Scope

None.

```text
A CLI form of Test connection, and any change to the route-level Send test.
```

## Decisions

```text
The user approved on 2026-12-25 (option 1): the button placement beside Disconnect Discord, shown only while Discord is connected, and the four messages word for word as in P1 and P2. The design follows the Matrix Test connection (POST /workspace/integrations/matrix/test).
```

#### Status

Confirmed


```text
The user confirmed on 2026-12-25: (1) with no Discord connection the test reads 'Discord is not connected on this workspace. Nothing was posted.' and with a saved token this Foundry cannot open it reads 'This Foundry cannot open the saved Discord bot token, so the test did not run. Nothing was posted.'; (2) a rate-limited Discord (HTTP 429) reads 'Foundry could not reach Discord. Nothing was posted.'; (3) a saved token that now answers a person reads the rejected-token sentence of P2; (4) the server name in both sentences is the one stored at connect.
```

#### Status

Confirmed


```text
The user decided on 2026-12-25: the examiner's finding that 'foundry integrations discord test' prints 'status: OK' and exits 0 when the bot is not in the saved server (a defect present since v0.29.0) stays outside this Request, whose scope excludes the command-line form; it is fixed next in its own bugfix. The command-line refusal wording (no 'Replace the token to fix it.') and its --help behaviour go with that bugfix.
```

#### Status

Confirmed


## Journey

None.

## Slices

### S1

```text
A workspace admin with a working Discord connection chooses Test connection and reads that the connection works, naming the bot and the server; nothing is posted
```

#### Promises

P1

#### Depends on

None.

#### Slice work

None.

### S2

```text
A workspace admin whose saved Discord bot fails its check chooses Test connection and reads why (token rejected, bot not in the server with the add-bot link, or Discord not answering); nothing is posted
```

#### Promises

P2

#### Depends on

None.

#### Slice work

None.
