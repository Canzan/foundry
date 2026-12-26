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

#### E5

```text
the product owner (the user, 2026-12-25)
```

```text
2026-12-26T03:02:51Z
```

```text
The public examine harness has no control that makes the stand-in Discord stop answering, so the could-not-reach half of E5 cannot be reached from the outside; the revoked-token half was observed to hold. The user chose to waive the row instead of adding a harness state.
```

```text
crates/foundry-acceptance/tests/features/discord-integration-04-operator-parity.feature: 'The command line check says the saved Discord server could not be read' (Mood::ServerUnreadable) asserts the could-not-reach words and the absence of the bot-not-in-server words and add-bot link; 'The command line check still names a revoked bot token as the cause' covers the token half.
```

## Charter

None.

## Examination

### E1

met

#### Observations

```text
Bot removed from the saved server (the stand-in answers 404 code 10004 Unknown Guild for server 4100000000111222333), first run of "foundry integrations discord test --workspace Canzan Labs --as priya.raman@example.org": standard output was empty, with no "status: OK" line anywhere; standard error carried two lines, "foundry integrations discord test: The bot is not in that server. Add it with the link below" and "foundry integrations discord test: add the bot with https://discord.com/oauth2/authorize?client_id=4100000000444555666&scope=bot&permissions=3072"; exit: 4. That client_id is the saved bot application id the stand-in reports.
```

```text
A second, immediately repeated run of the same command in the same bot-removed condition produced identical standard error, an empty standard output and exit: 4. The failure answer is stable across repetition.
```

```text
Stand-in Discord request log after the two bot-removed test runs, read with discord-log: each run made GET /api/v10/users/@me answered HTTP 200 (a bot), then GET /api/v10/guilds/4100000000111222333 answered HTTP 404 code 10004 (Unknown Guild); entries 12 and 13, then 14 and 15. The command did ask Discord about the saved server. No POST /api/v10/channels/.../messages entry appeared for either run; the only message post in the whole log is entry 9, the issue delivery seeded before the test runs. Nothing was posted.
```

### E2

met

#### Observations

```text
Bot removed from the saved server (the stand-in answers 404 code 10004 Unknown Guild for server 4100000000111222333), first run of "foundry integrations discord test --workspace Canzan Labs --as priya.raman@example.org": standard output was empty, with no "status: OK" line anywhere; standard error carried two lines, "foundry integrations discord test: The bot is not in that server. Add it with the link below" and "foundry integrations discord test: add the bot with https://discord.com/oauth2/authorize?client_id=4100000000444555666&scope=bot&permissions=3072"; exit: 4. That client_id is the saved bot application id the stand-in reports.
```

```text
A second, immediately repeated run of the same command in the same bot-removed condition produced identical standard error, an empty standard output and exit: 4. The failure answer is stable across repetition.
```

### E3

met

#### Observations

```text
Bot removed from the saved server (the stand-in answers 404 code 10004 Unknown Guild for server 4100000000111222333), first run of "foundry integrations discord test --workspace Canzan Labs --as priya.raman@example.org": standard output was empty, with no "status: OK" line anywhere; standard error carried two lines, "foundry integrations discord test: The bot is not in that server. Add it with the link below" and "foundry integrations discord test: add the bot with https://discord.com/oauth2/authorize?client_id=4100000000444555666&scope=bot&permissions=3072"; exit: 4. That client_id is the saved bot application id the stand-in reports.
```

```text
Connect command in the same bot-removed condition: "printf %s probe-discord-bot-token-7f3a9c | foundry integrations discord connect --workspace Canzan Labs --server 4100000000111222333 --as priya.raman@example.org" printed on standard error "foundry integrations discord connect: The bot is not in that server. Add it with the link below" and "foundry integrations discord connect: add the bot with https://discord.com/oauth2/authorize?client_id=4100000000444555666&scope=bot&permissions=3072", with empty standard output and exit: 4. Apart from the command name in the prefix, the sentence and the link are the same text the test command printed.
```

```text
Workspace page in the same bot-removed condition: posting the pages Test connection form (POST /workspace/integrations/discord/test) as Priya returned HTTP 200 and the page then read "The bot is not in Canzan Labs HQ. Add it with the link below. Nothing was posted." and offered the link "Add the Foundry bot to your server" to https://discord.com/oauth2/authorize?client_id=4100000000444555666&scope=bot&permissions=3072, the same URL the command prints. The page names the saved server (Canzan Labs HQ) where the command says "that server", and the page adds the sentence "Nothing was posted.", which the command does not print.
```

### E4

met

#### Observations

```text
Working connection (stand-in Discord answering), state discord-connected: running "foundry integrations discord test --workspace Canzan Labs --as priya.raman@example.org" with no --channel printed on standard output exactly: "server: 4100000000111222333", "bot: 4100000000999888777", "posted: nothing", "status: OK"; standard error was empty; exit: 0.
```

```text
The same working-connection run repeated at the end of the session, after the four failing runs and after the stand-in was set back to answering: identical standard output ("server:", "bot:", "posted: nothing", "status: OK"), empty standard error, exit: 0. The success answer is stable across repetition.
```

### E5

not_examined

#### Observations

```text
Saved token rejected (stand-in answers 401 code 40001 to every call): "foundry integrations discord test --workspace Canzan Labs --as priya.raman@example.org" printed on standard error only "foundry integrations discord test: Discord did not accept this token", with empty standard output and exit: 4. The missing-membership sentence and the add-bot link did not appear, so the token cause is still reported as its own cause. The log shows the run stopped at GET /api/v10/users/@me answered HTTP 401 code 40001 (entry 20) and asked nothing further.
```

```text
Discord unreachable could not be produced from the public surface. The only controls the public harness offers are discord-posting answering|token-revoked|bot-removed|no-permission|channel-gone|slow-down, and its own description says slow-down answers 429 with retry_after 600 only to sends while every other call is answered 200. In slow-down the no-channel test posts nothing, so it printed "server:", "bot:", "posted: nothing", "status: OK" and exit: 0 (log entries 23 and 24 both HTTP 200). There is no public control that makes the stand-in Discord stop answering or refuse a connection, so no observation of the "Foundry could not reach Discord" cause of this command exists.
```

```text
unobservable
```

#### Waiver

None.
