# Acceptance brief: discord\-cli\-test\-server\-check

## Slices

### S1

##### Covers

P1

```text
An operator checks the Discord connection from the command line for a workspace whose saved Discord server the bot is no longer in, and does not ask for a test message.
```

```text
The check fails with no OK answer, says the bot is not in that server in the words the connect command uses, and then offers the add-bot link for the saved bot's application; Discord is asked about the saved server, and nothing is posted. A connection whose bot is still in the server keeps the OK answer with nothing posted.
```

```text
The operator learns that the bot left the saved Discord server and how to add it again, instead of reading OK for a connection that cannot post.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-04\-operator\-parity\.feature

The command line check fails when the bot is no longer in the saved Discord server

```text
the check names the bot-not-in-server cause from the wrong answer, such as a saved server whose name Discord changed; the two scenarios beside it hold the other causes to their own words, so a check that answers every refusal this way now fails.
```

###### Obligations

None.

##### Covers

P1

```text
An operator checks the Discord connection from the command line after the saved bot token was revoked in Discord.
```

```text
The check fails and says the token was not accepted, says nothing about the bot being missing from the server, offers no add-bot link, and posts nothing.
```

```text
The operator whose token died reads that the token was refused, and is not sent to add a bot that is already in the server.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-04\-operator\-parity\.feature

The command line check still names a revoked bot token as the cause

```text
the check reads the revoked token from who the bot is and never asks about the saved server, which the membership scenario beside it fails on.
```

###### Obligations

None.

##### Covers

P1

```text
An operator checks the Discord connection from the command line while Discord still says who the bot is but answers nothing usable about the saved server.
```

```text
The check fails and says Foundry could not reach Discord, in Foundry's own words and never Discord's; it says nothing about the bot being missing from the server, offers no add-bot link, and posts nothing.
```

```text
The operator reads that Foundry could not read the saved server, instead of being told the bot left it or that all is well.
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-04\-operator\-parity\.feature

The command line check says the saved Discord server could not be read

```text
the check treats an answer it cannot read as a cause it could reach, such as a refused network address, which reads the same words to the operator.
```

###### Obligations

None.

## Expectations

### Rows

#### E1

##### Promises

P1

```text
When the saved Discord bot is not a member of the saved Discord server, 'foundry integrations discord test' reports a failure the user can see: it does not print 'status: OK' and it does not exit with success.
```

```text
The oracle sees the failed outcome, not why the command failed: a run that stops earlier for an unrelated reason (an unreachable stand-in, a configuration error) produces the same non-OK output and exit code, so the oracle cannot show that the result came from asking Discord about the saved server.
```

None.

None.

None.

#### E2

##### Promises

P1

```text
In that same run the command tells the user the cause in words: the printed text says that the bot is not in the saved Discord server, instead of a general error or an empty failure.
```

```text
The oracle compares text it captured; it does not see whether that text reaches the stream the user reads, or whether a user who did not write the product understands the sentence without more help.
```

None.

None.

None.

#### E3

##### Promises

P1

```text
The cause the test command gives for this case agrees with the cause the connect command and the workspace page give for the same situation, so a user who meets the problem on one surface recognizes it on the others.
```

```text
The oracle can compare only the surfaces it runs in the same check; it does not see the workspace page as a user sees it, and it does not see a later change that moves one surface's wording away from the others.
```

None.

None.

None.

#### E4

##### Promises

P1

```text
With a working Discord connection (the saved token is accepted and the bot is in the saved server), 'foundry integrations discord test' still prints 'status: OK' and exits with success, as before this change.
```

```text
The oracle observes a small number of good configurations through a stand-in Discord; it does not see every working installation, so it cannot show that an unusual but valid server or a bot with fewer permissions still reports OK.
```

None.

None.

None.

#### E5

##### Promises

P1

```text
The new membership cause does not replace the causes the command already reports: when the saved token is rejected, or Discord cannot be reached, the command still names that cause and not the missing-membership cause.
```

```text
The oracle sees the cases it sets up; it does not see a real Discord that answers with an error the product did not plan for, which could be reported as a missing membership.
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
