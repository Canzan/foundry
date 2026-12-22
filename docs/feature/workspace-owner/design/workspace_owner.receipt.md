# Receipt: workspace_owner.qnt

Run on 2026-12-22 in the `local-dev` Lima VM (Quint 0.32.0, Rust backend). The model was piped into
`~/.scratch/wo-qnt/`, because the repo is not mounted in the VM.

| Field | Value |
|---|---|
| Model | `docs/feature/workspace-owner/design/workspace_owner.qnt` |
| SHA-256 (Mac and VM copy, equal) | `5fee0137d3e53cee6e757dbf2ebeaace02b9c6d03f117d059cab8404930d7d8a` |

```text
argv: quint typecheck workspace_owner.qnt
exit: 0

argv: quint run --max-samples=1 --max-steps=1 --invariant=proofHolds workspace_owner.qnt
exit: 0   (no violation; reproduce with --seed=0x7b88c251d9f7028f --backend=rust)

argv: quint run --max-samples=20000 --max-steps=15 --invariant=lawsHold workspace_owner.qnt
exit: 0   (trace length 16 for every sample; reproduce with --seed=0x9d5aee6b9aa8df1b --backend=rust)
```

## What each run proves

- `proofHolds` = `inductive` and `mutantCaught`. `inductive` is a `forall` over every role map of 3 users × 3 roles
  (27 maps), every owner, every action and every argument. It shows that each allowed step from a state satisfying
  L1 and L2 leads to a state satisfying them. Because the initial states satisfy L1 and L2 by construction, this
  is exhaustive over the model's domain, not a sample. `mutantCaught` shows that the check fails when `setRole`
  loses its owner guard, so the check is not vacuous.
- `lawsHold` under random simulation checks the same laws on reachable traces from the migration's initial states.

## Limits

- 3 users. The laws are per-user guards plus a size count, so no behaviour needs a 4th user. This is argued, not checked.
- Atomic actions stand for transactions serialised by `SELECT … FOR UPDATE` (ADR-WO-001 decision 4). The
  concurrency claim is that this lock exists; the store tests (P-WO2) observe it, the model does not.
- The model covers the design, not the Rust code. The refinement obligations are P-WO1 and P-WO2 in the brief.
