# Architecture brief: discord\-test\-connection

## Paradigm

procedural

## Shared records

### Decisions

#### D1

```text
The door: POST /workspace/integrations/discord/test, workspace admins only (Caller::admin, uniform 404 otherwise), registered in the same session plus csrf_middleware layer as the other workspace doors, so the page's _csrf token guards it. It reads two Discord GET endpoints and writes nothing: no connection row, no audit record, no activity line.
```

#### D2

```text
The check: GET /users/@me for the saved bot token, then GET /guilds/{stored server id} for the bot still being in the server. Connection works needs both; that order makes the add-bot link available, because the link is built from the application id /users/@me answers.
```

#### D3

```text
The bot name in the works words is the username of GET /users/@me, carried as a new required field on BotIdentity beside application_id: an answer without it is not usable (ConnectRefusal::Unreachable), as a missing application id already is.
```

#### D4

```text
The server name in both the works words and the bot-not-in-server words is the label stored at connect, carried as a new field on SealedConnection from the column that query already reads. One source, the same name the page's connected line shows, and the only name available when Discord refuses to answer for that server.
```

#### D5

```text
The outcome carrier: a closed sum DiscordTestOutcome in a new module crates/foundry-app/src/integrations/handlers/discord_test.rs, with a pure total function from it to DiscordNotice {words, add_bot}. The add-bot link is a field of the bot-not-in-server variant alone, so no other words can carry it.
```

#### D6

```text
The two outcomes the promises do not name keep the Matrix door's sentences in Discord's words: Discord is not connected on this workspace. Nothing was posted. and This Foundry cannot open the saved Discord bot token, so the test did not run. Nothing was posted. The not-connected sentence is observed by the S2 acceptance oracle; the cannot-open-token sentence is observed by the door module's own test, because no public door can put a workspace in that state.
```

#### D7

```text
S1 answers every non-works outcome with the connect door's existing refusal words, so the door is total at every point; S2 replaces them with the ratified test words and adds the add-bot link. No outcome is ever unhandled.
```

#### D8

```text
Carriers: the decision is DiscordTestOutcome (handlers/discord_test.rs); the effects are DiscordBot over OutboundHttp (integrations/discord.rs); the errors are ConnectRefusal (integrations/discord.rs); the words are DiscordNotice (handlers/discord_setup.rs, renamed from ConnectRefused). The door keeps no per-process state: it reads the connection row on every call.
```

#### D9

```text
Cross-layer algebra. Domain: no new state; the legal states are the six outcomes of one test, none of which transitions anything. Application: the door's operations are read the connection, open the token, ask who the bot is, ask for the server; its observations are the notice words and the optional add-bot link; its outcomes are one success and five refusals, with no retry. Adapter: HTTP status to ConnectRefusal, where 401 or 403 on /users/@me is a refused token, 403 or 404 on /guilds/{id} is the bot not in the server, and any other answer without usable JSON is unreachable. Infrastructure: none; nothing is written, so there is no replay, partial write or recovery of state.
```

#### D10

```text
No formal model. No model for a Test connection posting nothing and reading the ratified words: there is no shared state, no multi-step protocol, no concurrency and no crash window; the outcome set is closed and finite, so a default-suite unit test over every arm plus the two acceptance oracles cover its transitions. Quint is on the path and is not needed here; TLC, Apalache and Agda are absent and no claim of this design needs them.
```

#### D11

```text
The control sits inside the Discord section of the integrations page, next to Disconnect Discord, and posts to the Discord test path, so a workspace with both Matrix and Discord connected offers two distinct Test connection controls that an oracle tells apart by section and form action.
```

#### D12

```text
Evidence for the cannot-open-token arm: the door module's own six-arm test, written by the crafter in crates/foundry-app/src/integrations/handlers/discord_test.rs beside the code it covers, as the Discord adapter already keeps its tests. It drives the pure step from an outcome to its notice over all six arms, and for the not-connected and cannot-open-token arms it also observes that the outcome is built before any bot exists, so no Discord call is made and no message can be sent: the outcome type carries no destination. It runs in the default suite with cargo test -p foundry-app --lib discord, which is already a verification command of S1 and S2. No page scenario can reach that arm, because replacing the secrets key re-seals every stored credential (crates/foundry-app/src/admin_cli.rs:687), so the acceptance oracles observe the other five arms and this test observes the sixth.
```

### Constraints

#### K1

```text
FIXED by the owner on 2026-12-25: the four sentences read word for word as P1 and P2, the control sits beside Disconnect Discord, it shows only while Discord is connected, and the design follows the Matrix Test connection.
```

#### K2

```text
The control is absent unless the page renders the connected Discord line, so it is absent with no connection and absent in the K-19 state where this Foundry cannot read the saved connection (Disconnect stays there as the repair).
```

#### K3

```text
A test writes nothing and posts nothing: no message, no connection row, no audit record, no activity line, no rate-limit counter. Only GET /users/@me and GET /guilds/{server} are called.
```

#### K4

```text
Input bounds: the door takes no field of its own, only the session cookie and the double-submit _csrf token. The server id and the bot token come from the stored row; the authority declares no bound on either, and the stored server name is TEXT NOT NULL with no length bound (migration 0030_integrations.sql), so the works and bot-not-in-server words interpolate a name of any length, HTML-escaped by askama.
```

#### K5

```text
Out of scope, by the owner: no CLI form of Test connection and no change to the route-level Send test. The operator command foundry integrations discord test keeps its present output.
```

#### K6

```text
No page and no notice carries Discord's own words (ADR-EIP-001 d1): every sentence comes from Foundry's constants, and the acceptance double marks its refusal bodies with a raw-text sentinel that must appear nowhere on the page.
```

#### K7

```text
Test budget: both oracles run in the default lane with the in-process Discord double and no container, inside the per-test default budget and this feature's share of the 300 s default suite; the six-arm words test is a pure unit test. No derogation is requested.
```

#### K8

```text
The user approved on 2026-12-25 (option 1): the button placement beside Disconnect Discord, shown only while Discord is connected, and the four messages word for word as in P1 and P2. The design follows the Matrix Test connection (POST /workspace/integrations/matrix/test).
```

#### K9

```text
The user confirmed on 2026-12-25: (1) with no Discord connection the test reads 'Discord is not connected on this workspace. Nothing was posted.' and with a saved token this Foundry cannot open it reads 'This Foundry cannot open the saved Discord bot token, so the test did not run. Nothing was posted.'; (2) a rate-limited Discord (HTTP 429) reads 'Foundry could not reach Discord. Nothing was posted.'; (3) a saved token that now answers a person reads the rejected-token sentence of P2; (4) the server name in both sentences is the one stored at connect.
```

### Reuse

workspace\_discord\_connection

crates\/foundry\-services\/src\/lib\.rs\:447

Reuse

```text
Already the admin-gated read of the workspace's sealed Discord connection, added for exactly an admin's test of it and consumed today by the operator command; the door needs no new read.
```

discord\_bot

crates\/foundry\-app\/src\/integrations\/mod\.rs\:774

Reuse

```text
Opens the sealed token and binds the bot to the connection's server and bot user; returns None exactly in the state whose words say the token cannot be opened.
```

DiscordBot\:\:whoami

crates\/foundry\-app\/src\/integrations\/discord\.rs\:232

Extend

```text
It is the one parser of GET /users/@me and the token check the connect door already makes; the works words need the bot's name, so BotIdentity gains username. No second caller of that endpoint is created.
```

DiscordBot\:\:server

crates\/foundry\-app\/src\/integrations\/discord\.rs\:251

Reuse

```text
Already answers the bot-is-in-the-server question with 403 or 404 as not-in-server, which is the second half of the check and the arm that carries the add-bot link.
```

authorize\_url

crates\/foundry\-app\/src\/integrations\/discord\.rs\:86

Reuse

```text
The one builder of the add-bot link, asking for exactly the two permission bits; the test's bot-not-in-server words need the same link the connect refusal shows.
```

workspace\_page

crates\/foundry\-app\/src\/integrations\/handlers\/workspace\.rs\:252

Reuse

```text
Already renders the page with an optional notice and an optional add-bot link, which is exactly what the test door answers; the Matrix test door returns through it too.
```

test\_matrix

crates\/foundry\-app\/src\/integrations\/handlers\/matrix\_setup\.rs\:106

Reuse

```text
Consulted owner, not a target: it is the shape the owner named. It is not extended, because one door holding two vendors' failure tables is what ADR-EIP-001 forbids; its module stays Matrix's.
```

DiscordNotice

crates\/foundry\-app\/src\/integrations\/handlers\/discord\_setup\.rs\:30

Reuse

```text
The {words, add_bot} pair the page takes; both Discord doors share this one carrier instead of a second type of the same shape.
```

refusal\_words

crates\/foundry\-app\/src\/integrations\/handlers\/discord\_setup\.rs\:146

Reuse

```text
The connect door's ratified refusal words; S1 answers its non-works outcomes with them so the door is total before S2 pins the test words.
```

SealedConnection

crates\/foundry\-store\/src\/integrations\/connections\.rs\:151

Extend

```text
The stored server name is the only name available in the bot-not-in-server arm; the one query already selects that table, so the row carries label instead of a second read of the whole workspace view.
```

DiscordTestOutcome

crates\/foundry\-app\/src\/integrations\/handlers\/discord\_test\.rs

CreateNew

```text
No candidate owns the test door's closed outcome set: matrix_setup owns Matrix's vendor table, discord_setup owns connect and its refusals, and routes owns the route-level Send test. A new door module keeps one concern per file.
```

### Impact

handler module

crates\/foundry\-app\/src\/integrations\/handlers\/discord\_test\.rs

Changed

```text
New door module: the outcome sum, its pure words function and the handler.
```

module registry and public path constant

crates\/foundry\-app\/src\/integrations\/handlers\/mod\.rs\:355

Changed

```text
Declares the new module, exports the handler and adds the test path constant beside the two Discord doors; the module doc gains the door's line.
```

router

crates\/foundry\-app\/src\/lib\.rs\:957

Changed

```text
One post route beside the Matrix test route, inside the same session and csrf layer.
```

template

crates\/foundry\-app\/templates\/integrations\/workspace\.html\:68

Changed

```text
The Discord section gains the Test connection form inside the connected arm, mirroring Matrix's form.
```

template context

crates\/foundry\-app\/src\/integrations\/handlers\/workspace\_page\.rs\:63

Changed

```text
Gains the discord test path field the form posts to.
```

page builder

crates\/foundry\-app\/src\/integrations\/handlers\/workspace\.rs\:305

Changed

```text
Fills that field from the new constant.
```

adapter

crates\/foundry\-app\/src\/integrations\/discord\.rs\:72

Changed

```text
BotIdentity gains username and whoami reads it, required like application_id.
```

notice carrier

crates\/foundry\-app\/src\/integrations\/handlers\/discord\_setup\.rs\:30

Migrated

```text
ConnectRefused becomes DiscordNotice, visible to the sibling door; its two uses in the connect path move with the name, behaviour unchanged.
```

store row and query

crates\/foundry\-store\/src\/integrations\/connections\.rs\:151

Changed

```text
SealedConnection gains label and the single query selects that column; it is the only construction site of the struct.
```

operator command

crates\/foundry\-app\/src\/integrations\_cli\.rs\:1060

UnchangedCompatible

```text
It reads BotIdentity.user_id and the connection's external_id only; a new struct field and a new row field compile and print unchanged, and the owner keeps the CLI out of scope.
```

store test

crates\/foundry\-store\/tests\/eip\_store\.rs\:3260

UnchangedCompatible

```text
It asserts the hand-written Debug output, which lists id and state and finishes non-exhaustively, so a new field does not change it.
```

database schema

crates\/foundry\-store\/migrations\/0030\_integrations\.sql\:35

UnchangedCompatible

```text
The label column already exists and is NOT NULL; no migration is added.
```

### Agreement

None.

### Not applicable

agreement

```text
No shared contract changes hands. The form, the route, the handler, the template context, the adapter struct and the store row all change in one deployable and one commit; the Discord REST shape Foundry reads is unchanged (the same two GET calls the connect door already makes), and no persisted or wire datum outlives its producer's version.
```

contract_tests

```text
No party can change apart: there is no second deployable, owner or release schedule, and nothing is written. The Discord side is exercised through the in-process double the existing Discord oracles already use, and the adapter's own status-to-refusal table is covered by the connect oracles.
```

### Boundaries

```text
HTTP POST /workspace/integrations/discord/test on the running Foundry server, reached from the Test connection control in the Discord section of GET /workspace/integrations; the handler is crates/foundry-app/src/integrations/handlers/discord_test.rs
```

#### Driven ports

```text
Discord REST API through OutboundHttp: GET /users/@me and GET /guilds/{server} (DiscordBot in crates/foundry-app/src/integrations/discord.rs)
```

```text
the workspace's sealed Discord connection, read admin-gated through Services::workspace_discord_connection
```

```text
the sealing box that opens the stored bot token (Integrations::discord_bot)
```

```text
foundry-app handler to foundry-services to foundry-store; the handler reaches Discord only through the adapter in integrations/discord.rs, which reaches the network only through OutboundHttp and its address policy. No store or adapter code knows the door.
```

#### Failures

##### B1

```text
Discord refuses the saved bot token (401 or 403 on GET /users/@me), or answers a person and not a bot
```

Refusal

```text
The page reads: Discord did not accept the saved bot token. Replace the token to fix it. Nothing was posted. No link, nothing posted, nothing written.
```

##### B2

```text
The bot is no longer in the stored server (403 or 404 on GET /guilds/{server})
```

Refusal

```text
The page reads: The bot is not in {server name}. Add it with the link below. Nothing was posted. followed by the add-bot link for the stored application.
```

##### B3

```text
Discord gives no usable answer: unreachable, a status the adapter has no rule for, a non-JSON body, or an address the outbound policy refuses
```

Refusal

```text
The page reads: Foundry could not reach Discord. Nothing was posted.
```

##### B4

```text
The workspace has no live Discord connection when the POST arrives
```

Refusal

```text
The page reads: Discord is not connected on this workspace. Nothing was posted.
```

##### B5

```text
This Foundry cannot open the stored bot token (the sealing key changed or is gone)
```

Refusal

```text
The page reads: This Foundry cannot open the saved Discord bot token, so the test did not run. Nothing was posted. Disconnect and Replace token stay as the repairs.
```

##### B6

```text
The caller is signed in but not a workspace admin, or the store read fails
```

Refusal

```text
The uniform not-found page for a non-admin, the sign-in redirect for a signed-out visitor, and the shipped internal-error answer for a store failure; no notice and no page state change.
```

### Observations

```text
The notice the workspace integrations page shows after a Test connection, read as the page's status paragraph
```

String

```text
Which call failed beyond the four named arms: a rate-limited Discord (429) and a Discord that answers nothing both read as could not reach Discord, as the connect door already answers; and it cannot distinguish a server renamed in Discord from one still named as Foundry stored it.
```

```text
The add-bot link under the notice, as the page's add-bot anchor
```

Option of URL

```text
Whether the application the link installs still exists on Discord's side; the link is built from the stored application id and is never checked.
```

```text
The Discord double's ledger of accepted messages for the scenario
```

count of posted messages

```text
A message sent to an address outside the configured Discord base URL; the outbound address policy admits only that address, so no such path exists.
```

### Equality

the notice and the add\-bot link

```text
Two test outcomes are the same exactly when they give the same sentence and the same optional add-bot link. Nothing else of the outcome is observable: the door writes no row and returns the page, so two outcomes agreeing on those two values are indistinguishable to the admin.
```

### Constructors

DiscordTestOutcome\:\:Works

Works \{ bot\_name\: String\, server\_name\: String \} \-\> DiscordTestOutcome

DiscordTestOutcome\:\:NotInServer

NotInServer \{ server\_name\: String\, add\_bot\: String \} \-\> DiscordTestOutcome

discord\_test\:\:notice

fn notice\(DiscordTestOutcome\) \-\> DiscordNotice \{ words\: String\, add\_bot\: Option\<String\> \}

### Laws

#### L1

```text
A Test connection posts nothing: for every outcome of the door, Discord has accepted no message when the page comes back.
```

Invariant

Application

crates\/foundry\-app\/src\/integrations\/handlers\/discord\_test\.rs

##### Treatment

Finite

###### Cases

```text
the saved bot answers and is in the server
```

```text
Discord refuses the saved token
```

```text
the bot is no longer in the server
```

```text
Discord answers nothing Foundry can use
```

```text
Discord is not connected on the workspace
```

```text
this Foundry cannot open the saved token
```

```text
The outcome set is closed and finite, so one example per arm covers it exhaustively; a generator would only repeat the same six pairs.
```

##### Evidence

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-05\-test\-connection\.feature

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-06\-test\-connection\-refusals\.feature

crates\/foundry\-app\/src\/integrations\/handlers\/discord\_test\.rs

#### L2

```text
Each outcome reads exactly its ratified sentence, and the add-bot link appears with the bot-not-in-server sentence and with no other.
```

Invariant

Application

crates\/foundry\-app\/src\/integrations\/handlers\/discord\_test\.rs

##### Treatment

Finite

###### Cases

```text
works names the bot and the server and ends Nothing was posted.
```

```text
refused token asks for a replacement and carries no link
```

```text
bot not in the server names the stored server and carries the add-bot link
```

```text
no usable answer reads could not reach Discord and carries no link
```

```text
not connected and cannot-open-token carry no link
```

```text
Six outcomes, six sentences: a table over the sum type is exhaustive, and the pairing of link to sentence is a property of the variant, not of a range of inputs.
```

##### Evidence

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-05\-test\-connection\.feature

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-06\-test\-connection\-refusals\.feature

crates\/foundry\-app\/src\/integrations\/handlers\/discord\_test\.rs

#### L3

```text
No sentence the door shows carries Discord's own words.
```

Invariant

Adapter

crates\/foundry\-app\/src\/integrations\/discord\.rs

##### Treatment

Finite

###### Cases

```text
the refused-token arm
```

```text
the bot-not-in-server arm
```

```text
the no-usable-answer arm
```

```text
Every refusal body of the double carries the raw-text sentinel, so the three refusal arms are the whole domain to check.
```

##### Evidence

None.

### Refuted

None.

### Claims

#### C1

```text
The add-bot link can reach the page only together with the bot-not-in-server sentence.
```

```text
A link offered beside the wrong sentence tells an admin to reinstall the bot when the real fault is the token, or shows a link built from an application id the page has not just confirmed.
```

crates\/foundry\-app\/src\/integrations\/handlers\/discord\_test\.rs

```text
the result of GET /users/@me and GET /guilds/{server} for the saved connection
```

DiscordTestOutcome\:\:NotInServer\, the only variant holding an add\_bot field

discord\_test\:\:notice\, then workspace\_page

```text
the add-bot anchor under the notice on the workspace integrations page
```

```text
workspace_page takes the notice and the link as two independent arguments, so a future caller could pair a link with other words; the door is the single writer of the pair, and Rust blocks it only on the typed paths that go through the sum (no cast, no deserialization and no outside writer builds a DiscordNotice).
```

### States

Excluded

```text
A Test connection that posts a message: the door calls only two GET endpoints, and the outcome type carries no destination and no message, so no send path exists through it.
```

architect

Excluded

```text
An add-bot link beside any sentence but the bot-not-in-server one: only that variant of the outcome sum holds a link.
```

architect

Admitted

```text
A rate-limited Discord (429) reads as Foundry could not reach Discord. Nothing was posted. The ratified copy has no rate-limit sentence and the connect door answers the same way.
```

product owner

Admitted

```text
A saved token that now answers a person and not a bot reads as the refused-token sentence: the repair, replacing the token, is the same, and K-D2 belongs to the connect form where a token is entered.
```

product owner

Admitted

```text
The server name in both sentences is the name stored at connect, so a server renamed in Discord reads under its old name until an admin reconnects.
```

product owner

Unknown

```text
Whether an admin ever reaches the cannot-open-token sentence: the control is absent in that state, so only a sealing-key change between the page render and the POST reaches it, and no scenario covers that race (the Matrix door has the same gap).
```

acceptance designer

### Models

None.

### Closure

```text
Discord Test connection door
```

Safety

Pass

DesignedNotBuilt

```text
The door reaches Discord only through two GET calls and an outcome type that carries no destination and no message, and only the bot-not-in-server variant carries a link; nothing is written on any arm. Unbuilt, so unobserved.
```

##### Evidence

None.

```text
Discord Test connection door
```

Inhabitation

Pass

DesignedNotBuilt

```text
A works notice is built from admitted input that already exists: a saved connection whose token Discord accepts and whose server answers, giving the username and the stored label the sentence needs. No construction cycle: the connection is created by the connect door, which this door only reads.
```

##### Evidence

None.

```text
Discord Test connection door
```

PublicReachability

Pass

DesignedNotBuilt

```text
GET /workspace/integrations renders the control in the Discord connected arm, whose form posts the page CSRF token to POST /workspace/integrations/discord/test (router crates/foundry-app/src/lib.rs, handler crates/foundry-app/src/integrations/handlers/discord_test.rs), and the answer is the same page carrying the notice.
```

##### Evidence

None.

```text
Discord Test connection door
```

Liveness

Blocked

DesignedNotBuilt

```text
No liveness claim: the door is one synchronous request and answer, bounded by the outbound HTTP client's own timeout, with no queue, retry, lease or background step whose progress could be claimed. No temporal property was checked, so the axis stays unchecked rather than passed.
```

##### Evidence

None.

### Risks

#### Y1

Stressor

```text
Negating the assumption that the saved connection is still readable when the POST arrives (the sealing key changed, or another admin disconnected, between render and POST)
```

```text
Nothing is posted and nothing is written; the page still answers with its notice
```

```text
The not-connected or cannot-open-token sentence instead of a verdict about Discord
```

```text
A panic, a blank page, a works sentence, or a sentence naming a server the row no longer holds
```

```text
The race is unobserved by either oracle, as it is for the Matrix door
```

acceptance designer

#### Y2

Stressor

```text
Negating the assumption that Discord answers quickly: it accepts the connection and never replies
```

```text
Nothing is posted; the refusal sentence is the unreachable one
```

```text
The admin waits for the outbound client's timeout before the page comes back
```

```text
An unbounded wait, a second attempt, or a works sentence on a timed-out call
```

```text
The page offers no progress or cancel while the call is out; the wait is whatever the shared outbound client allows
```

product owner

#### Y3

Stressor

```text
Negating the assumption that the stored server name still matches Discord: the server was renamed after connect
```

```text
The verdict itself, which depends on the two calls and not on the name
```

```text
The sentence names the server as Foundry stored it
```

```text
A name invented from the server id, or an empty name
```

```text
A renamed server reads stale until the admin reconnects
```

product owner

#### Y4

SinglePointOfFailure

```text
The instance sealing key: without it the stored token cannot be opened, so no test can run for any workspace
```

```text
No posting and no writing
```

```text
The cannot-open-token sentence, with Disconnect and Replace token as the repairs
```

```text
Reporting a connection as working, or as refused by Discord, when Discord was never asked
```

```text
The door depends on the instance key state the boot probe reports; the obligation to repair the key stays with the instance operator
```

instance operator

#### Y5

Bypass

```text
The page builder takes the notice and the add-bot link as two independent arguments, so the pairing is held by the door and not by a type at the page boundary
```

```text
The pairing on every shipped path: the door is the one writer of both
```

```text
A future caller pairing a link with other words
```

```text
Shipping a second writer of that pair without bringing the pairing into one value
```

```text
The claim about the link is construction-centralised, not proved by the compiler
```

architect

#### Y6

Stressor

```text
Second stressor walk over the finished design, from assumptions not used to derive it: two admins press Test connection at the same moment; the workspace is disconnected in another tab between render and POST; Discord answers 429; the stored server name is very long or carries markup
```

```text
In all four, nothing is posted and nothing is written, and each admin reads a sentence from the closed set
```

```text
Two concurrent tests make two independent pairs of GET calls; the disconnected case reads the not-connected sentence; the 429 reads as could not reach Discord; a long or marked-up name is interpolated and HTML-escaped by the template
```

```text
A shared counter or cached verdict between the two admins, a rate-limit answer presented as a working connection, and unescaped markup on the page
```

```text
The 429 wording is admitted copy, not a modelled arm; the walk is a design walkthrough, not an executed check
```

product owner

### Architectural tests

#### T1

```text
Keep the existing general law that a foundry-app door scopes every tenant-scoped store read by the resolved acting workspace and never by a workspace id taken from request input: the new door reads only the session principal, so the law must still pass over the whole crate, this module included.
```

xtask\/src\/check\_arch\.rs\:458

```text
scripts/test-in-lima.sh bash -c 'CARGO_BUILD_JOBS=4 cargo run -q -p xtask -- check-arch'
```

### Contract tests

None.

## Slices

### S1

#### Targets

crates\/foundry\-app\/src\/integrations\/handlers\/discord\_test\.rs

Create

```text
The door: the closed outcome sum, its pure words function and the handler that reads the connection, opens the token, asks Discord who the bot is and whether it is still in the server.
```

crates\/foundry\-app\/src\/integrations\/handlers\/mod\.rs

Extend

```text
Declare the module, export the handler, add the test path constant beside the Discord doors and name the door in the module doc.
```

crates\/foundry\-app\/src\/lib\.rs

Extend

```text
One post route for the test path, in the same session and CSRF layer as the other workspace doors.
```

crates\/foundry\-app\/templates\/integrations\/workspace\.html

Extend

```text
The Test connection form inside the Discord connected arm, beside Disconnect Discord, carrying the page CSRF token.
```

crates\/foundry\-app\/src\/integrations\/handlers\/workspace\_page\.rs

Extend

```text
The template context gains the Discord test path.
```

crates\/foundry\-app\/src\/integrations\/handlers\/workspace\.rs

Extend

```text
Fill the new field from the path constant.
```

crates\/foundry\-app\/src\/integrations\/discord\.rs

Extend

```text
BotIdentity gains the bot's username, read by whoami and required as the application id already is.
```

crates\/foundry\-store\/src\/integrations\/connections\.rs

Extend

```text
SealedConnection gains the stored label and the one query selects that column, so the door has the server name on every arm.
```

crates\/foundry\-app\/src\/integrations\/handlers\/discord\_setup\.rs

Extend

```text
Rename ConnectRefused to DiscordNotice so both Discord doors share one notice carrier (the prefactoring move of this slice).
```

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-05\-test\-connection\.feature

#### Verification

```text
scripts/test-in-lima.sh bash -c 'CARGO_BUILD_JOBS=4 cargo test -p foundry-app --lib discord'
scripts/test-in-lima.sh bash -c 'CARGO_BUILD_JOBS=4 FOUNDRY_ACCEPTANCE_TAGS=di-05 cargo test -p foundry-acceptance --release --test acceptance'
scripts/test-in-lima.sh bash -c 'CARGO_BUILD_JOBS=4 cargo run -q -p xtask -- check-arch'
```

#### Supports

crates\/foundry\-acceptance\/src\/steps\/feature\_discord\_integration\.rs

crates\/foundry\-acceptance\/src\/support\/discord\_api\.rs

None.

None.

#### Public oracle

```text
Priya, a workspace admin whose workspace is connected to the Discord server Foundry stored as Canzan Labs HQ with the bot's token, opens the workspace integrations page and chooses Test connection in the Discord section (the form posts the page's CSRF token to the Discord test path).
```

```text
The page comes back reading: Connection works. Foundry reached Discord and the bot answered as Foundry in Canzan Labs HQ. Nothing was posted. The bot name is the one the Discord double answers for the saved token and the server name is the one the connect step stored, each taken from the step that set it up and not from the handler. Discord has accepted no message.
```

```text
The notice names another bot or another server, drops the words Nothing was posted., or does not appear; the Discord double's ledger holds any accepted message; or the Discord section shows no Test connection control while Discord is connected.
```

##### Promises

P1

#### Prefactoring

```text
L1 rename: ConnectRefused becomes DiscordNotice in crates/foundry-app/src/integrations/handlers/discord_setup.rs, with its two uses in the connect path, in its own commit before any behaviour change. It makes the follow-up change easier: the new test door then shares that one {words, add_bot} carrier instead of declaring a second type of the same shape, and the file still holds exactly one type.
```

```text
Every connect answer: the same sentences, the same add-bot link, the same page and status; no field, no call and no observation changes.
```

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-01\-connect\.feature

##### Verification

```text
scripts/test-in-lima.sh bash -c 'CARGO_BUILD_JOBS=4 FOUNDRY_ACCEPTANCE_TAGS=di-01 cargo test -p foundry-acceptance --release --test acceptance'
```

#### Records

None.

### S2

#### Targets

crates\/foundry\-app\/src\/integrations\/handlers\/discord\_test\.rs

Extend

```text
Replace S1's interim connect words with the ratified test sentences for the three refusals, and carry the add-bot link on the bot-not-in-server variant.
```

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-06\-test\-connection\-refusals\.feature

#### Verification

```text
scripts/test-in-lima.sh bash -c 'CARGO_BUILD_JOBS=4 cargo test -p foundry-app --lib discord'
scripts/test-in-lima.sh bash -c 'CARGO_BUILD_JOBS=4 FOUNDRY_ACCEPTANCE_TAGS=di-06 cargo test -p foundry-acceptance --release --test acceptance'
scripts/test-in-lima.sh bash -c 'CARGO_BUILD_JOBS=4 FOUNDRY_ACCEPTANCE_TAGS=di-01 cargo test -p foundry-acceptance --release --test acceptance'
```

#### Supports

crates\/foundry\-acceptance\/src\/steps\/feature\_discord\_integration\.rs

crates\/foundry\-acceptance\/src\/support\/discord\_api\.rs

None.

None.

#### Public oracle

```text
Priya, with that same working connection, chooses Test connection once in each of three scripted states: Discord refuses the saved token; the bot is no longer in the stored server; Discord answers something Foundry has no rule for.
```

```text
Each state reads its own sentence and nothing else: Discord did not accept the saved bot token. Replace the token to fix it. Nothing was posted. / The bot is not in Canzan Labs HQ. Add it with the link below. Nothing was posted. followed by the add-bot link for the stored application, asking for exactly view-channel and send-messages; / Foundry could not reach Discord. Nothing was posted. In all three Discord has accepted no message and the page carries none of Discord's own words.
```

```text
Any state reading another state's sentence or the connect door's Nothing was saved. wording; the add-bot link present under any sentence but the bot-not-in-server one, or missing under it; any accepted message in the double's ledger; the double's raw-text sentinel anywhere on the page; or the stored server name replaced by the server id.
```

##### Promises

P2

#### Prefactoring

None.

#### Records

##### Decisions

None.

##### Constraints

None.

##### Reuse

None.

##### Impact

None.

##### Agreement

None.

##### Not applicable

prefactoring

```text
The slice touches one file, crates/foundry-app/src/integrations/handlers/discord_test.rs, which S1 creates holding one type; there is nothing to split and no move that makes replacing the interim words easier. The multi-type files this feature touches elsewhere (workspace_page.rs, integrations/discord.rs, store connections.rs) are not touched by this slice.
```

##### Boundaries

None.

##### Observations

None.

##### Equality

None.

##### Constructors

None.

##### Laws

None.

##### Refuted

None.

##### Claims

None.

##### States

None.

##### Models

None.

##### Closure

None.

##### Risks

None.

##### Architectural tests

None.

##### Contract tests

None.

## ADRs

None.
