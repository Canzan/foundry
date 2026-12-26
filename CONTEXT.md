# CONTEXT

## Current Task

**v0.29.0** (Discord integration, ADR-EIP-008) released 2026-12-24: tag on `26eaaeb`, dev and prod footers show v0.29.0 · 26eaaeb; Forgejo CI green on dc8727f and e2d8287. EXAMINE 27/28 pass (E7 is an expectation defect). A second session then added 26 local commits (Discord Test connection door, integrations button row, discord-cli-test-server-check bugfix), not pushed as of 2026-12-25; check its state before touching main.

## Key Decisions

- `foundry integrations discord test` checks only the bot; with `--channel <id>` it posts one test message (owner, EXAMINE E24).
- No-connection copy reads "connect Slack, Matrix or Discord" and "Connect Slack, Matrix or Discord in workspace integrations" (owner, E6).
- Done = pushed Forgejo CI green (no act). Tags are annotated, not signed (no GPG key).

## Next Steps

- Follow-ups: E19 (no lost-connection mark on the workspace page, all kinds), E21 (429 reads "Discord did not answer"), examiner corrects E7.
- Owner (user): manual drill against a real Discord server (R-D1).
- VM snapshots must use their own `CARGO_TARGET_DIR`; a shared target made xtask check `~/foundry-snap-fix` instead of `~/foundry`.
