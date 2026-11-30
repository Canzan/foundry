# Product brief: shutdown\-drain

## Request

```text
./run.sh: foundry exited during startup: ERROR metrics sidecar listener failed to bind — refusing to start, bind metrics listener on 0.0.0.0:9090, Address already in use (os error 48) — after run.sh printed 'stale Foundry processes reaped' for PID 27223; that PID survived SIGTERM for 2+ hours holding :9090, draining one open realtime connection from a browser tab
```

## Work

S

```text
Restart reliably
```

### Rework

None.

## Promises

### P1

Outcome

```text
After SIGTERM, foundry always exits within a bounded drain even while a realtime stream is open, releasing its ports so run.sh can restart it
```

## Scope

```text
Bounded SIGTERM drain for the foundry process and a truthful run.sh reaper
```

```text
Changing what the realtime stream delivers, reconnect behaviour of clients, or stop behaviour of any other signal or platform service manager
```

## Decisions

```text
E3 (run.sh tells the truth about what it stopped) has no automated oracle: no shell-test convention exists and driving run.sh from the suite would reap sibling scenarios' processes. It is a host-observed completion obligation: after craft, the host runs run.sh against a live foundry holding an open stream and records that the reap message is truthful (dead process or an explicit could-not-stop message) before integration.
```

#### Status

Confirmed


```text
Test-time statement: default budgets apply; both oracle scenarios wait out a stop allowance (about 20-30 s each) and are tagged slow - excluded from the default acceptance lane, included in the single-tag shutdown-drain lane and the all lane that cargo xtask ci runs. No derogation requested.
```

#### Status

Confirmed


## Journey

None.

## Slices

### S1

```text
SIGTERM with an open realtime stream ends foundry within the drain deadline
```

#### Promises

P1

#### Depends on

None.

#### Slice work

None.
