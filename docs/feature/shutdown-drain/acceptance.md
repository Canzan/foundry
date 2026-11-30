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

### E1

met

#### Observations

```text
Probe F2, the stream-open case (my own fresh database, the candidate binary built from this checkout, app :3000 metrics :9090; first admin claimed through the public bootstrap link, then a project page reached as that signed-in user). I held one realtime stream open: GET /team/examine-name/project/examine-name/events answered 200 with Content-Type text/event-stream and ss showed the matching established connection on :3000 (127.0.0.1:49048). With that stream still open I sent SIGTERM. The process ended 10004 ms later with exit code 0 (detected by waitpid on my own child, so no zombie artifact this time). One second after that, ss showed no listener on :3000 or :9090. My streaming client was cut 10002 ms after the signal (IncompleteRead, 0 further bytes). The server public log says: "shutdown signal received" at 03:51:34.086 and then at 03:51:44.087 "stop allowance expired with work still in flight (an open realtime stream never ends by itself) - ending now and releasing the application and metrics listeners", event shutdown.allowance_expired, grace_seconds 10. So with a stream open it uses the whole 10 s allowance and then ends and releases both listeners; it does not wait beyond the bound and it does not hang.
```

```text
Probe A1 (my own run.sh-started foundry in the local-dev VM, debug binary, no realtime stream open): the process listened on 0.0.0.0:3000 (app) and 0.0.0.0:9090 (metrics) as pid 1615603. SIGTERM sent directly to that pid at 03:28:11.126; the process was gone 102 ms later. One second after the exit, ss -ltnp showed no listener on :3000 or :9090 and pgrep showed no leftover foundry process. This observation covers the quiet case only: no SSE client was connected.
```

```text
Probe C (second independent run, clean slate): ./run.sh brought foundry up on :3000/:9090 in 1 s (pid 1633659). I could not sign in: GET /sign-in served the form with fields _csrf, email, password, and 8 credential attempts built from .env.example all returned HTTP 401, because that database had already been claimed by an earlier bootstrap. So no realtime (SSE) stream could be held open on this instance. SIGTERM to pid 1633659 with no stream open: the process was gone 20 ms later, ss showed no listener on :3000 or :9090 and pgrep showed no leftover foundry process. ./run.sh started immediately afterwards bound both ports again within 1 s (pid 1634143), GET /sign-in answered 200 and GET :9090/metrics answered 200; its output again showed no "Address already in use" and no metrics_listener_bind_failed.
```

```text
Probe D2 (my own fresh unclaimed database, the already-built foundry binary started directly with the settings of .env.example, app :3000 and metrics :9090): I claimed the first admin through the public bootstrap link the server prints ("[BOOTSTRAP] Visit http://localhost:3000/bootstrap?token=... to claim admin"), landed signed in on /dashboard, and walked the signed-in pages (/, /teams, /team/general/project/sandbox, /team/examine-name/project/examine-name and 24 more). No page offered a link ending in /board, so I never got a realtime (SSE) stream open on it. On SIGTERM the server own public log shows, 110 ms after the last request: "shutdown signal received" and then, 187 microseconds later, "in-flight work finished inside the stop allowance" with event shutdown.drained and grace_seconds 10, and both listeners were gone afterwards (ss showed no :3000 or :9090 listener). My in-process timing of that same exit read 40003 ms still_alive=True, but that number is a defect of my own harness: the server was a child of my script and I never reaped it, so an exited process still answered kill(pid,0) as a zombie. The sound timings are the two non-child measurements (102 ms and 20 ms).
```

### E2

met

#### Observations

```text
Probe F2, the stream-open case (my own fresh database, the candidate binary built from this checkout, app :3000 metrics :9090; first admin claimed through the public bootstrap link, then a project page reached as that signed-in user). I held one realtime stream open: GET /team/examine-name/project/examine-name/events answered 200 with Content-Type text/event-stream and ss showed the matching established connection on :3000 (127.0.0.1:49048). With that stream still open I sent SIGTERM. The process ended 10004 ms later with exit code 0 (detected by waitpid on my own child, so no zombie artifact this time). One second after that, ss showed no listener on :3000 or :9090. My streaming client was cut 10002 ms after the signal (IncompleteRead, 0 further bytes). The server public log says: "shutdown signal received" at 03:51:34.086 and then at 03:51:44.087 "stop allowance expired with work still in flight (an open realtime stream never ends by itself) - ending now and releasing the application and metrics listeners", event shutdown.allowance_expired, grace_seconds 10. So with a stream open it uses the whole 10 s allowance and then ends and releases both listeners; it does not wait beyond the bound and it does not hang.
```

```text
Probe F2, the restart and reconnect case (immediately after that stream-open exit): the candidate binary started again on the same ports and was answering /healthz within 1 s (new pid 1641717, both :3000 and :9090 listening). The same streaming client, with the same session cookie and no manual sign-in and no re-claim, re-opened the identical stream URL at once: code 200, Content-Type text/event-stream, 0.0 s after the first attempt. GET /sign-in answered 200 and GET :9090/metrics answered 200 on the new process. The old process did not survive the stream: it was gone and held no port. Limits of this capture: the client was my scripted reader, not a real browser, so the browser EventSource automatic retry itself is evidenced only by the public script board-live.js; events produced during the restart gap and reconnect delay over minutes were not observed.
```

```text
Probe A2 (immediately after the A1 exit): ./run.sh started again in the same checkout. Both ports were listening again within 2 s (new pid 1618242); GET http://127.0.0.1:3000/sign-in answered 200 and GET http://127.0.0.1:9090/metrics answered 200. The run.sh output printed "loaded .env.example", "no stale Foundry app process found" (true at that moment: no foundry process existed), Postgres create and ready, build finished, and "waiting for Foundry at http://localhost:3000/healthz". No "Address already in use" and no "metrics_listener_bind_failed" line appeared.
```

```text
Probe C (second independent run, clean slate): ./run.sh brought foundry up on :3000/:9090 in 1 s (pid 1633659). I could not sign in: GET /sign-in served the form with fields _csrf, email, password, and 8 credential attempts built from .env.example all returned HTTP 401, because that database had already been claimed by an earlier bootstrap. So no realtime (SSE) stream could be held open on this instance. SIGTERM to pid 1633659 with no stream open: the process was gone 20 ms later, ss showed no listener on :3000 or :9090 and pgrep showed no leftover foundry process. ./run.sh started immediately afterwards bound both ports again within 1 s (pid 1634143), GET /sign-in answered 200 and GET :9090/metrics answered 200; its output again showed no "Address already in use" and no metrics_listener_bind_failed.
```

```text
Probe A1 (my own run.sh-started foundry in the local-dev VM, debug binary, no realtime stream open): the process listened on 0.0.0.0:3000 (app) and 0.0.0.0:9090 (metrics) as pid 1615603. SIGTERM sent directly to that pid at 03:28:11.126; the process was gone 102 ms later. One second after the exit, ss -ltnp showed no listener on :3000 or :9090 and pgrep showed no leftover foundry process. This observation covers the quiet case only: no SSE client was connected.
```

### E3

met

#### Observations

```text
Probe A3 (./run.sh started while the previous instance, pid 1618242, was alive and serving on :3000/:9090): run.sh printed, in order, "reaping stale Foundry process(es): 1618242" and then the success line "stale Foundry processes reaped (pid 1618242 gone; :3000 and :9090 free)". A watcher polling the log every 50 ms checked the old pid at the first instant any such line was visible: the pid was already GONE, and the success line itself names the checked facts (pid gone, both ports free). No success text appeared while the old process was alive, within the 50 ms resolution of the check.
```

```text
Probe A4 (uncovered negative case: a foreign program, not foundry, holds the app port). With no foundry alive I bound 0.0.0.0:3000 with a plain python socket (pid 1624942) and ran ./run.sh. run.sh printed "no stale Foundry app process found" (true: the holder was python3.13, not a foundry process), created Postgres, built, waited on /healthz, and then reported the failure: "foundry exited during startup:" with the server log line "Error: Address already in use (os error 98)" and the teardown line "Foundry stopped. Postgres (foundry-ui-pg) stopped". run.sh exited 1 and left no foundry running. It never printed the "stale Foundry processes reaped (... :3000 and :9090 free)" success line and never claimed a clean restart. The same server log shows "foundry metrics listening metrics_addr 0.0.0.0:9090" and "metrics startup probe passed" before the app-port bind failed, so the metrics listener bound and no metrics_listener_bind_failed line appeared.
```

```text
Probe A3, continued (same run): after the truthful reap line, that run.sh failed to bring the new server up and said so: "foundry exited during startup:" followed by "Error: connect to Postgres / pool timed out while waiting for an open connection", then "Foundry stopped. Postgres (foundry-ui-pg) stopped; data kept in volume foundry-ui-pg-data". Nothing bound :3000 or :9090 for the next 300 s and both curl probes returned exit code 000. run.sh reported this failure as a failure and never claimed a clean restart. Provenance limit: the Postgres loss was caused by my own overlapping probe, because the earlier run.sh supervisor whose app child A3 reaped then ran its own teardown and stopped the shared foundry-ui-pg container. So this is an observed honest-failure report, not a clean measurement of the product on the restart-after-exit path.
```

```text
Probe A2 (immediately after the A1 exit): ./run.sh started again in the same checkout. Both ports were listening again within 2 s (new pid 1618242); GET http://127.0.0.1:3000/sign-in answered 200 and GET http://127.0.0.1:9090/metrics answered 200. The run.sh output printed "loaded .env.example", "no stale Foundry app process found" (true at that moment: no foundry process existed), Postgres create and ready, build finished, and "waiting for Foundry at http://localhost:3000/healthz". No "Address already in use" and no "metrics_listener_bind_failed" line appeared.
```

```text
Public operator surface, first ./run.sh start in the VM (my own fixture, output captured in full): run.sh prints its steps in order - loaded .env.example, "no stale Foundry app process found", creating Postgres on :5432 (foundry-ui-pg), Postgres ready, building foundry, "waiting for Foundry at http://localhost:3000/healthz", "Foundry is up at http://localhost:3000", the server log path /tmp/foundry-run.<id>, and "Ctrl-C to stop". When its foundry child was terminated, the same run.sh printed "Foundry stopped. Postgres (foundry-ui-pg) stopped; data kept in volume foundry-ui-pg-data" and exited 0. stop.sh --help and restart.sh --help describe the same ownership: TERM to the run.sh supervisor makes its own trap tear down app and Postgres.
```

### E4

met

#### Observations

```text
Probe F2, the restart and reconnect case (immediately after that stream-open exit): the candidate binary started again on the same ports and was answering /healthz within 1 s (new pid 1641717, both :3000 and :9090 listening). The same streaming client, with the same session cookie and no manual sign-in and no re-claim, re-opened the identical stream URL at once: code 200, Content-Type text/event-stream, 0.0 s after the first attempt. GET /sign-in answered 200 and GET :9090/metrics answered 200 on the new process. The old process did not survive the stream: it was gone and held no port. Limits of this capture: the client was my scripted reader, not a real browser, so the browser EventSource automatic retry itself is evidenced only by the public script board-live.js; events produced during the restart gap and reconnect delay over minutes were not observed.
```

```text
Public client script crates/foundry-app/static/js/board-live.js (read through nwdes examine read, the only public view of the browser end of the realtime stream): the board page opens its stream with new EventSource(board_href + "/events") and deliberately does nothing in its error handler, with the comment that EventSource reconnects on its own after a transport error and that closing the stream would make a transient failure permanent. The stream is same-origin and carries the session cookie, so a signed-in session is needed to hold one open.
```

```text
Probe F2, the stream-open case (my own fresh database, the candidate binary built from this checkout, app :3000 metrics :9090; first admin claimed through the public bootstrap link, then a project page reached as that signed-in user). I held one realtime stream open: GET /team/examine-name/project/examine-name/events answered 200 with Content-Type text/event-stream and ss showed the matching established connection on :3000 (127.0.0.1:49048). With that stream still open I sent SIGTERM. The process ended 10004 ms later with exit code 0 (detected by waitpid on my own child, so no zombie artifact this time). One second after that, ss showed no listener on :3000 or :9090. My streaming client was cut 10002 ms after the signal (IncompleteRead, 0 further bytes). The server public log says: "shutdown signal received" at 03:51:34.086 and then at 03:51:44.087 "stop allowance expired with work still in flight (an open realtime stream never ends by itself) - ending now and releasing the application and metrics listeners", event shutdown.allowance_expired, grace_seconds 10. So with a stream open it uses the whole 10 s allowance and then ends and releases both listeners; it does not wait beyond the bound and it does not hang.
```
