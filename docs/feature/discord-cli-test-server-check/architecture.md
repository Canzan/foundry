# Architecture brief: discord\-cli\-test\-server\-check

## Paradigm

procedural

## Shared records

None.

## Slices

### S1

#### Targets

crates\/foundry\-app\/src\/integrations\_cli\.rs

Extend

None.

crates\/foundry\-acceptance\/tests\/features\/discord\-integration\-04\-operator\-parity\.feature

#### Verification

```text
scripts/test-in-lima.sh bash -c 'export CARGO_BUILD_JOBS=4; cargo build -q --release -p foundry-app --bin foundry && FOUNDRY_ACCEPTANCE_TAGS=di-04 timeout 2400 cargo test -q -p foundry-acceptance --release --test acceptance'
```

#### Supports

crates\/foundry\-acceptance\/src\/steps\/feature\_discord\_integration\.rs

crates\/foundry\-acceptance\/src\/support\/discord\_api\.rs

None.

None.

#### Public oracle

```text
With Discord connected for Canzan Labs and Discord answering 404 Unknown Guild for the saved server, the operator runs: foundry integrations discord test --workspace 'Canzan Labs' --as <admin> (no --channel).
```

```text
The command exits 4 and prints no status: OK line. Standard error carries the words the connect command uses when the bot is not in that server, then the add-bot line with the authorize link for the saved bot's application. Discord is asked about the saved server, and nothing is posted. With the bot still in the server, the command keeps printing posted: nothing and status: OK, exit 0.
```

```text
The command prints status: OK or exits 0 while Discord answers Unknown Guild for the saved server, or it never asks Discord about the saved server.
```

##### Promises

P1

#### Prefactoring

None.

#### Records

None.

## ADRs

None.
