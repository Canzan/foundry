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

None.

## Decisions

None.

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
