# Architecture brief: shutdown\-drain

## Paradigm

procedural

## Shared records

None.

## Slices

### S1

#### Targets

crates\/foundry\-app\/src\/main\.rs

Extend

None.

run\.sh

Extend

None.

\.env\.example

Extend

None.

deploy\/k8s\/foundry\-configmap\.yaml

Extend

None.

deploy\/k8s\/foundry\-deployment\.yaml

Extend

None.

deploy\/k8s\/README\.md

Extend

None.

crates\/foundry\-acceptance\/tests\/features\/shutdown\-drain\.feature

#### Verification

```text
scripts/test-in-lima.sh env FOUNDRY_ACCEPTANCE_TAGS=shutdown-drain cargo test -p foundry-acceptance --release --test acceptance
```

#### Supports

crates\/foundry\-acceptance\/src\/steps\/feature\_shutdown\_drain\.rs

crates\/foundry\-acceptance\/src\/steps\/handler\_instrumentation\.rs

crates\/foundry\-acceptance\/src\/lib\.rs

crates\/foundry\-acceptance\/tests\/acceptance\.rs

#### Public oracle

```text
SIGTERM sent to a running foundry that holds one open realtime (SSE) client connection
```

```text
The process exits within the drain deadline (10 seconds by default, FOUNDRY_SHUTDOWN_GRACE_SECONDS overrides it), the app and metrics listeners are both released, and a new foundry then starts on the same ports
```

```text
The process is still alive after the deadline, or still holds the app or metrics port, so the next start refuses with metrics_listener_bind_failed
```

##### Promises

P1

#### Prefactoring

None.

#### Records

None.

## ADRs

None.
