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
Bot no longer in the saved server. With the stand-in Discord answering 404 code 10004 Unknown Guild for the saved server (harness setting bot-removed), the same test command for workspace Canzan Labs as priya.raman@example.org printed nothing at all on stdout, no "status: OK" line, and on stderr: "foundry integrations discord test: The bot is not in that server. Add it with the link below" then "foundry integrations discord test: add the bot with https://discord.com/oauth2/authorize?client_id=4100000000444555666&scope=bot&permissions=3072"; exit 4. The run was repeated immediately and gave the identical two stderr lines, identical empty stdout and exit 4.

```

```text
What the command asked Discord during those failing runs. The stand-in Discord request log shows, for each bot-removed test run, the pair: GET /api/v10/users/@me answered HTTP 200 (a bot: Foundry), then GET /api/v10/guilds/4100000000111222333 answered HTTP 404 code 10004 (Unknown Guild) - entries 12/13, 14/15 and 16/17 of the log. No message was posted during those runs: the log holds no POST /channels/.../messages between them. So the failure came from asking Discord about the saved server, not from an earlier unrelated stop.

```

### E2

met

#### Observations

```text
Bot no longer in the saved server. With the stand-in Discord answering 404 code 10004 Unknown Guild for the saved server (harness setting bot-removed), the same test command for workspace Canzan Labs as priya.raman@example.org printed nothing at all on stdout, no "status: OK" line, and on stderr: "foundry integrations discord test: The bot is not in that server. Add it with the link below" then "foundry integrations discord test: add the bot with https://discord.com/oauth2/authorize?client_id=4100000000444555666&scope=bot&permissions=3072"; exit 4. The run was repeated immediately and gave the identical two stderr lines, identical empty stdout and exit 4.

```

### E3

met

#### Observations

```text
Bot no longer in the saved server. With the stand-in Discord answering 404 code 10004 Unknown Guild for the saved server (harness setting bot-removed), the same test command for workspace Canzan Labs as priya.raman@example.org printed nothing at all on stdout, no "status: OK" line, and on stderr: "foundry integrations discord test: The bot is not in that server. Add it with the link below" then "foundry integrations discord test: add the bot with https://discord.com/oauth2/authorize?client_id=4100000000444555666&scope=bot&permissions=3072"; exit 4. The run was repeated immediately and gave the identical two stderr lines, identical empty stdout and exit 4.

```

```text
The connect command's words for the same situation. With the stand-in still answering Unknown Guild for the saved server, the connect command (bot token on standard input, server 4100000000111222333, workspace Canzan Labs, as priya.raman@example.org) printed on stderr: "foundry integrations discord connect: The bot is not in that server. Add it with the link below" then "foundry integrations discord connect: add the bot with https://discord.com/oauth2/authorize?client_id=4100000000444555666&scope=bot&permissions=3072"; stdout empty; exit 4. The sentence and the add-bot link are the same as the test command's, with only the command name at the start differing.

```

```text
The workspace page's words for the same situation. On the workspace integrations page the Discord block carries a "Test connection" button whose form posts to /workspace/integrations/discord/test. Pressing it as the workspace admin Priya while the stand-in answered Unknown Guild for the saved server produced the page sentence: "The bot is not in Canzan Labs HQ. Add it with the link below. Nothing was posted.", and the page then showed the link "Add the Foundry bot to your server" pointing at the same https://discord.com/oauth2/authorize?client_id=4100000000444555666&scope=bot&permissions=3072. Same cause and same fix as both commands; the page names the saved server by its saved name and adds that nothing was posted.

```

### E4

met

#### Observations

```text
Working connection, no channel flag. With the stand-in Discord answering, the operator command "foundry integrations discord test" for workspace Canzan Labs as priya.raman@example.org printed on stdout: "server: 4100000000111222333", "bot: 4100000000999888777", "posted: nothing", "status: OK"; stderr was empty; exit 0. The same run repeated later in the same session, after the stand-in was set back to answering, printed the identical four lines and exit 0.

```

```text
What the command asked Discord during those failing runs. The stand-in Discord request log shows, for each bot-removed test run, the pair: GET /api/v10/users/@me answered HTTP 200 (a bot: Foundry), then GET /api/v10/guilds/4100000000111222333 answered HTTP 404 code 10004 (Unknown Guild) - entries 12/13, 14/15 and 16/17 of the log. No message was posted during those runs: the log holds no POST /channels/.../messages between them. So the failure came from asking Discord about the saved server, not from an earlier unrelated stop.

```

### E5

met

#### Observations

```text
Rejected token still gets the token cause. With the stand-in answering HTTP 401 code 40001 to every call (harness setting token-revoked), the same test command printed on stderr only: "foundry integrations discord test: Discord did not accept this token"; stdout empty; exit 4. It did not name a missing membership. The request log shows one GET /api/v10/users/@me answered HTTP 401 code 40001, and no guild call after it.

```

```text
Discord refusing the send gets its own cause, not the membership cause. With the stand-in answering HTTP 429 retry_after 600 to every send and HTTP 200 to the other calls (harness setting slow-down), the test command without a channel still printed "server:", "bot:", "posted: nothing", "status: OK", exit 0, because it posts nothing. The same command with a channel (the saved text channel C0DEVLOG00000000001) printed "server:" and "bot:" on stdout and on stderr: "foundry integrations discord test: the test message was not delivered: Discord did not answer"; exit 4. The request log confirms the send: POST /api/v10/channels/C0DEVLOG00000000001/messages answered HTTP 429 retry_after 600.0. The missing-membership words were not used.

```

```text
Capture limit for a Discord that gives no answer at all. The public harness can set the stand-in Discord to answering, token-revoked, bot-removed, no-permission, channel-gone or slow-down; every one of those answers the request. It offers no setting that makes the stand-in Discord stop answering or refuse the connection, and the address Foundry calls is fixed by the started state. So a true no-connection failure of the test command could not be produced from the user side in this examination; the nearest observed case is the HTTP 429 send above, which the command reports as "Discord did not answer".

```
