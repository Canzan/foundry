# Acceptance brief: shutdown\-drain

## Slices

### S1

##### Covers

P1

```text
The operator stops Foundry while a reader holds a live stream open
```

```text
Foundry ends by itself inside its stop allowance, which is ten seconds unless the operator shortens it
```

```text
The operator gets the machine back at once instead of a Foundry that keeps running for hours after they stopped it
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/shutdown\-drain\.feature \:\: A reader\'s open live stream does not keep the operator from restarting Foundry

```text
Foundry ends in time because it drops the reader's open stream immediately, rather than letting the stream finish inside the allowance
```

###### Obligations

None.

##### Covers

P1

```text
The operator starts Foundry again as soon as the stopped instance has ended
```

```text
The new Foundry takes the same application port and the same metrics port and answers on both of them
```

```text
The restart gives the operator a working instance, instead of a refusal that one of the two ports is still in use
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/shutdown\-drain\.feature \:\: A reader\'s open live stream does not keep the operator from restarting Foundry

```text
The restarted Foundry answers the health question on both ports but can no longer serve a live stream to a reader
```

###### Obligations

None.

##### Covers

P1

```text
The operator sets a one second stop allowance, then stops Foundry while a reader holds a live stream open
```

```text
Foundry ends about a second later, well inside five seconds
```

```text
The operator can make their own restarts quick, and a long allowance is never forced on them
```

##### Disposition

Tested

crates\/foundry\-acceptance\/tests\/features\/shutdown\-drain\.feature \:\: A shorter stop allowance ends Foundry sooner

```text
Foundry ignores the allowance entirely and always ends immediately, giving open streams no time at all
```

###### Obligations

None.

##### Covers

P1

```text
The operator runs the restart script, which reports that it reaped the stale Foundry processes
```

```text
The script reports reaped processes only when they have really gone, and never starts Foundry while one of the two ports is still held
```

```text
The operator can trust the restart message, instead of reading it and then getting an address-in-use refusal
```

##### Disposition

NotTested

```text
The message is shell behaviour of the restart script, outside the public port this oracle drives, and the repository has no shell-test convention to observe a script message through.
```

crafter

##### Covers

P1

```text
The operator looks for the setting that changes the stop allowance
```

```text
The operator text names the setting and its ten second default
```

```text
The operator can shorten or lengthen the allowance without reading the source
```

##### Disposition

NotTested

```text
Operator prose is not pinned by a public oracle: a test over documentation wording passes while the behaviour is broken. The behaviour behind the setting is observed by the shorter-allowance test; publishing the text belongs to craft.
```

crafter

## Expectations

### Rows

#### E1

##### Promises

P1

```text
A developer keeps a browser tab open on a realtime (SSE) stream, then stops foundry with Ctrl-C or SIGTERM. The foundry process is gone within a short bounded wait of seconds, not minutes or hours. It never stays alive to drain while the stream is open.
```

```text
The oracle sees one open stream from one client in a quiet environment. It does not see many concurrent streams, a client that stops reading or goes half-open, in-flight non-stream requests at the same moment, or whether the cut stream loses work the user cared about.
```

None.

None.

None.

#### E2

##### Promises

P1

```text
After that exit, every port the old foundry held, the HTTP port and the metrics port, is free. A ./run.sh started immediately after binds both ports and serves requests. The start never fails with 'Address already in use'.
```

```text
The oracle sees the ports of one local run on an idle machine. It does not see sockets held in TIME_WAIT under load, a port taken by a different program or another foundry instance, or a helper process or container that keeps a port open after the main process exits.
```

None.

None.

None.

#### E3

##### Promises

P1

```text
run.sh tells the truth about what it stopped. It does not print 'stale Foundry processes reaped', or any other success message, while a foundry process is still alive. If it cannot stop the old server, it says so and does not report a clean restart.
```

```text
The oracle sees the message text on the normal path. It does not see a process that resists every signal, a foundry owned by a different user, or the same claim made by stop.sh and restart.sh.
```

None.

None.

None.

#### E4

##### Promises

P1

```text
A browser tab that streamed from the old server recovers against the new server after the restart. Its realtime stream comes back without a manual reload, and the tab does not keep the old process alive.
```

```text
The oracle sees a scripted client, not a real browser with many tabs. It does not see reconnect delay over minutes, a long network loss, or whether events sent during the restart gap are lost.
```

no

None.

None.

## Charter

None.

## Examination

None.
