# CONTEXT

## Current Task

The agent-memory review (`docs/agent-memory-review.md`): all 10 items are applied and pushed (2761e6a7..9dc86295). Forgejo `ci` and build-and-publish are green on 9dc86295, and `foundry:9dc862951b96` is in dev zot. build-and-publish had failed because dev zot returned 503 for missing tags. Homelab commit 91e2f048 fixed that. Homelab 1f574029 made the sync committed config, on for both clusters. Both are applied to Prod. Dev has 91e2f048 applied, but its plan still shows 1 settings ConfigMap change from 1f574029. The nWave issue draft for item 4 is not posted: /private/tmp/claude-501/s/878042679031/scratchpad/nwave-issue-draft.md (the scratchpad is temporary).

## Key Decisions

- Since v2.1.22, zot returns 503 when an on-demand sync fails, and buildx stops on it. The Docker Hub sync entry therefore sets `exclude = ["*", "canzan-core/**"]`, so a missing first-party tag gets a 404. Give first-party images a single-segment name or put them under `canzan-core/`.
- `zot_sync_enabled` is set in the committed `services-state.tfvars`, never in a gitignored var-file. The gitignored file is how Prod ended up with sync off.
- `cargo xtask ci` fails when Docker cannot be reached. `FOUNDRY_XTASK_INCLUDE_DOCKER=0` skips the Docker gates on purpose.

## Next Steps

- If you want to, post the nWave upstream issue (review item 4). It is the user's choice.
- Discord follow-ups from v0.29.0: E19 (no lost-connection mark on the workspace page), E21 (a 429 reads "Discord did not answer"), and the examiner corrects E7. The owner still owes a manual drill against a real Discord server (R-D1).
- When `build + test` is killed with rustc SIGKILL on Forgejo, the runner ran out of memory. Re-run the job before you suspect the code.
