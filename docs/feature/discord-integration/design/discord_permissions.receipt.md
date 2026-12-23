# Receipt: discord_permissions.qnt

Run on 2026-12-22 in the `local-dev` Lima VM (NixOS, `quint` from `tools.nix`).
The model was piped into `~/.scratch/discord-qnt/` because the repo is not mounted in the VM.

| Field | Value |
|---|---|
| Model | `docs/feature/discord-integration/design/discord_permissions.qnt` |
| SHA-256 (Mac and VM copy, equal) | `4ad540cc664367d5ef30363a9191f0b3b86eef28ba54ef6e177fe85509252be0` |
| Checker | Quint 0.32.0 (VM), Rust simulator backend |

## Run 1: typecheck

```text
argv: quint typecheck discord_permissions.qnt
exit: 0
stdout/stderr: (empty)
```

## Run 2: laws

```text
argv: quint run --max-samples=1 --max-steps=1 --invariant=lawsHold discord_permissions.qnt
exit: 0
stdout:
[State 0] { checked: true }
[State 1] { checked: true }
[ok] No violation found (79ms at 13 traces/second).
Use --seed=0x73fa121e037c0be3 --backend=rust to reproduce.
```

What this run proves: `allLaws` is a `forall` over every base set and every overwrite triple of the
modelled domain, worked out in the initial state. One sample is enough because the laws hold no
nondeterminism. So this is exhaustive over the model's finite domain, not a random sample.

## Run 3: planted mutant (must fail)

The `effective` order was changed to apply the member overwrite before the role overwrites (`sed`, in the VM).

```text
argv: quint run --max-samples=1 --max-steps=1 --invariant=lawsHold mutant.qnt
exit: 1
stdout:
[State 0] { checked: false }
[violation] Found an issue (15ms at 67 traces/second).
error: Invariant violated
```

## Limits

- The model covers VIEW_CHANNEL, SEND_MESSAGES and ADMINISTRATOR only. Other bits do not change `can_post`.
- It covers the model, not the Rust code. The runtime refinement is the proptest obligation P-D2 in
  `docs/feature/discord-integration/architecture.md`: the same laws, run on `discord_can_post`.
- It does not prove that Discord's real server follows its documented algorithm. That residue is R-D3.
