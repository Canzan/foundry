# Product brief: discord\-cli\-test\-server\-check

## Request

```text
foundry integrations discord test prints 'status: OK' and exits 0 when the bot is not in the saved server: it asks Discord only GET /users/@me and never checks the saved server (examiner finding on discord-test-connection, 2026-12-25; the user chose a separate bugfix).
```

## Work

S

```text
An operator who checks Discord from the command line learns that the bot is not in the saved server, instead of reading OK for a broken connection.
```

### Rework

None.

## Promises

### P1

Outcome

```text
foundry integrations discord test fails and names the cause when the bot is not in the saved Discord server, as the connect command and the workspace page do, and keeps status: OK for a working connection.
```

#### Amendment

None.

## Scope

None.

## Decisions

None.

## Journey

None.

## Slices

### S1

```text
An operator runs foundry integrations discord test on a workspace whose saved Discord server the bot is no longer in, and the command says so and fails, instead of printing status: OK.
```

#### Promises

P1

#### Depends on

None.

#### Slice work

None.
