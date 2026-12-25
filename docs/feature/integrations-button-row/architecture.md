# Architecture brief: integrations\-button\-row

## Paradigm

procedural

## Shared records

None.

## Slices

### S1

#### Targets

crates\/foundry\-app\/templates\/integrations\/project\.html

Extend

None.

crates\/foundry\-acceptance\/tests\/features\/ui\-page\-frame\.feature

#### Verification

```text
scripts/test-in-lima.sh bash -c "export CARGO_BUILD_JOBS=4; FOUNDRY_ACCEPTANCE_TAGS=ui-page-frame cargo test -p foundry-acceptance --release --test acceptance"
```

#### Supports

crates\/foundry\-acceptance\/src\/steps\/feature\_ui\_page\_frame\.rs

None.

None.

#### Public oracle

```text
She opens her project's integrations page at desk width
```

```text
No two new-route buttons sit closer than 8px, none is underlined, and the route list starts at least 8px below them
```

```text
The new-route buttons sit 4.5px apart and all three are underlined
```

##### Promises

P1

#### Prefactoring

None.

#### Records

None.

## ADRs

None.
