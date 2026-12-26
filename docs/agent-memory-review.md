# Agent Memory Review

**Target:** canzan/foundry  ·  **Window:** 14 sessions, 2026-11-27 .. 2026-12-26 (~14.5 sessions/month)  ·  **Harnesses seen:** claude (mined); codex, gemini, opencode share the global file by symlink (not mined)

## Where the tokens go

- Main threads: ~80.3M input tokens and ~159k output tokens per session, almost all cache reads; ~267 requests per session (3,734 in the window); 15 compactions.
- Subagents: 91 Agent calls and 79 transcripts used 600.8M tokens, about half of main-thread input. Most were `nw-software-crafter` (25) and `nw-user-examiner` (24).
- Tool results: Bash 10.8M chars in 5,902 calls (avg ≈457 tok); Read 6.4M chars in 619 calls (avg ≈2,573 tok).
- Always loaded: ~4,311 tok (project ~3,485, global ~826), plus MEMORY.md ~1,154 tok.
- Hook injection: UserPromptSubmit ≈56.9k tok, SessionStart ≈39.3k (+ compact 24.5k, startup 13.3k), PreToolUse:Bash ≈21.9k over the window. The UserPromptSubmit source is not in `~/.claude/settings.json`, and no plugin `hooks` file was found for it.

## Ranked improvements

| # | Improvement | Kind | Evidence | Est. savings / month | Effort | Confidence |
|---|-------------|------|----------|----------------------|--------|------------|
| 1 | Remove the duplicated nWave hook set (`python` and `python3`) | harness: hooks | 18 `nwave_ai.hooks` entries in `~/.claude/settings.json`, each event registered twice; the route block is injected twice at session start | ~550k tok | S | 8/10 |
| 2 | Drop the stale managed nWave block from CLAUDE.md | harness: instructions | CLAUDE.md:7 "Three routes", WIP 2 (CLAUDE.md:23) vs AGENTS.md:36 "Four routes", WIP 4 (AGENTS.md:52) | ~370k tok + conflicting rules | S | 8/10 |
| 3 | Split `integrations_cli.rs` by integration kind | code: structure | +26 same-session re-reads, 33 edits, 1,791 lines (~16.3k tok) | ~440k tok | M | 6/10 |
| 4 | Make nwdes prompt files smaller or indexed | workflow | `~/.cache/nwdes/project-switcher/final-review-prompt.txt` (~94.7k tok) re-read +8, `shutdown-drain-final-review-prompt.txt` +5 | ~340k tok | M (upstream) | 5/10 |
| 5 | Move gotchas into code: build-override strip, `CARGO_BUILD_JOBS`, disk preflight | code: tooling | memories `release-build-sqlx-macros-strip.md`, `lima-gate-oom-on-full-rebuild.md`, `vm-disk-fills-test-volumes-leak.md`; Cargo.toml:138 has `strip = "symbols"` and no build-override | 3 memories gone; fewer failed gate runs | S | 7/10 |
| 6 | Add one `cargo xtask lane <tag>` entry point (build, warm, timeout, run alone) | code: tooling | memories `acceptance-uses-prebuilt-foundry-binary.md`, `foundry-acceptance-lane-needs-warm-binary.md`, `bound-every-lane-run-with-timeout.md`; 56 `timeout 900/3000` runs in 7 sessions | 3 memories gone; fewer false lane reds | M | 6/10 |
| 7 | Fail `xtask ci` when Docker is absent unless skip is explicit | code: tooling | memory `xtask-ci-silently-skips-browser-lane.md`; `xtask/src/main.rs:87-110` skips with a note and exits green | 1 memory gone; no false-green gate | S | 7/10 |
| 8 | Memory cleanup: delete fixed or stale, move non-foundry facts out | harness: memory | see Memory hygiene | ~150k tok | S | 8/10 |
| 9 | Split `xtask/src/check_arch.rs` into one module per rule | code: structure | 19,312 lines (~202.7k tok); +13 re-reads, 14 edits | ~130k tok | L | 6/10 |
| 10 | Split `scripts/examine-foundry` | code: structure | 3,629 lines (~40.4k tok); 36 edits (top edited file), 2 reads >20k chars | ~20k tok + edit churn | M | 4/10 |

### 1. Remove the duplicated nWave hook set
- **Signal:** `~/.claude/settings.json` has 18 `nwave_ai.hooks` commands: each event (SessionStart, SubagentStop, PreToolUse for Agent, SendMessage, TaskCreate|TaskUpdate, Bash, SessionEnd) once with `bin/python` and once with `bin/python3`. The Write/Edit `execution-log.json` guards are also doubled. This session got the nWave route block twice.
- **Why it costs:** each copy injects the same text, and each blocking PreToolUse hook runs twice per Bash call (5,902 Bash calls in the window).
- **Change:** keep one set, the one the current nwave-ai installer writes, and delete the other set from `~/.claude/settings.json`. Use the `update-config` skill.
- **Savings estimate:** `dup-nwave-hook-sessionstart: 3734 ÷ 14 sessions × 14.5 sessions/month × 1,404 tok × 0.1 cache weight ≈ 542,331 tok/month`; `dup-nwave-hook-pretooluse: 1 ÷ 14 × 14.5 × 10,938 tok ≈ 11,315 tok/month`.
- **Verify:** a new session shows the route block once; the miner's SessionStart total falls by about half.

### 2. Drop the stale managed nWave block from CLAUDE.md
- **Signal:** CLAUDE.md imports `@AGENTS.md` and then has its own `nWave-beta-section` (managed by nwave-ai, last changed 2026-11-27). It says three routes and WIP 2. AGENTS.md (2026-12-23) says four routes and WIP 4.
- **Why it costs:** ~950 tok in every request, and two rules contradict each other, so the agent must guess.
- **Change:** delete CLAUDE.md lines 3-75 and keep only `@AGENTS.md`. Check that the nwave-ai installer does not write it back. If it does, set its target to AGENTS.md only. For further pruning, use `jbb-skills:agent-hygiene`.
- **Savings estimate:** `claude-md-dup-nwave-block: 3734 ÷ 14 × 14.5 × 950 tok × 0.1 ≈ 366,962 tok/month`.
- **Verify:** `collect_sources.py` shows CLAUDE.md at a few tokens; no WIP conflict.

### 3. Split `integrations_cli.rs` by integration kind
- **Signal:** `crates/foundry-app/src/integrations_cli.rs` had 30 reads in 3 sessions (+26 extra reads in one session) and 33 edits. It is 1,791 lines.
- **Why it costs:** Slack, Matrix and Discord CLI code is in one file. The agent reads it in slices to find one kind's code.
- **Change:** make `integrations_cli/{mod,slack,matrix,discord}.rs`, with shared argument parsing in `mod.rs`. Use the layout of `integrations/handlers/`.
- **Savings estimate:** `integrations_cli-rereads: 26 ÷ 14 × 14.5 × 16,314 tok ≈ 438,790 tok/month` (upper bound: re-reads are often partial).
- **Verify:** the re-read count for this path drops in the next miner run.

### 4. Make nwdes prompt files smaller or indexed
- **Signal:** nwdes writes review prompts of ~94.7k and ~33.4k tok to `~/.cache/nwdes/`. They were re-read +8 and +5 times. `batch.diff` (~31.9k tok) was re-read +5. Also, `nwdes examine close` failed 6 times and `nwdes review close` failed 3 times.
- **Why it costs:** the prompt is larger than one Read, so the host reads it in pieces and again after compaction.
- **Change:** this is the nWave workflow, not foundry code. Report it to nWave upstream: put a table of contents at the top of the prompt, or pass file paths to the role instead of inline diffs. Make the `close` errors tell what is missing.
- **Savings estimate:** `nwdes-prompt-rereads: 13 ÷ 14 × 14.5 × 25,000 tok ≈ 336,207 tok/month` (25k = one capped Read).
- **Verify:** fewer re-reads of `~/.cache/nwdes/*` paths.

### 5. Move the build and VM gotchas into code
- **Signal:** three memories describe traps the code can remove. `xtask/src/main.rs:236-246` already sets `CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=false` for `xtask ci` only, so manual builds and lanes still fail.
- **Change:**
  - `Cargo.toml`: add `[profile.release.build-override]` with `strip = false`. Then remove the env var from `xtask/src/main.rs:236-246` and `scripts/eip-lanes.sh`, and delete `release-build-sqlx-macros-strip.md`.
  - `scripts/test-in-lima.sh`: default `CARGO_BUILD_JOBS=4` in the VM env, and delete `lima-gate-oom-on-full-rebuild.md`.
  - `scripts/test-in-lima.sh`: add a preflight that stops with a clear error when the VM has less than 40 GB free, and that names `docker volume prune -f`. Then cut `vm-disk-fills-test-volumes-leak.md` down to the `.env` rule only.
- **Savings estimate:** no token figure. It removes 3 memories (~830 tok when they are recalled) and the failed gate runs they describe.
- **Verify:** `cargo build --release` works on the Mac with no env var; `cargo xtask ci` is green.

### 6. Add one `cargo xtask lane <tag>` entry point
- **Signal:** three memories tell agents to rebuild the binary, exec it 2-3 times to warm it, wrap the run in `timeout`, and run it alone. The miner saw 29 `timeout 3000` and 27 `timeout 900` runs in 7 sessions. `xtask` has only `ci`, `smoke`, `check-arch` and `openapi` (`xtask/src/main.rs:37-40`).
- **Change:** add `xtask lane <tag> [--release]`. It builds `foundry` for the profile, execs it until it is warm, takes `~/test.lock`, and runs `cargo test -p foundry-acceptance` with `FOUNDRY_ACCEPTANCE_TAGS=<tag>` under a fixed timeout. Name it in one line in AGENTS.md. Then delete the three memories.
- **Savings estimate:** interruptions: fewer false lane reds and discarded mutation results. No token figure.
- **Verify:** sessions call `xtask lane` and not `timeout … cargo test`.

### 7. Fail `xtask ci` when Docker is absent
- **Signal:** `xtask/src/main.rs:87-110` prints a note and skips the @docker-compose group when `docker info` fails. The gate then prints "all gates green". The memory exists because a green gate ran no browser scenarios.
- **Change:** when the variable is not set and Docker is not reachable, stop with an error. Skip only with `FOUNDRY_XTASK_INCLUDE_DOCKER=0`. Delete `xtask-ci-silently-skips-browser-lane.md`.
- **Verify:** `cargo xtask ci` with no Docker exits non-zero and names the variable.

### 8. Memory cleanup
See Memory hygiene below. Savings: `memory-index-trim: 3734 ÷ 14 × 14.5 × 400 tok × 0.1 ≈ 154,510 tok/month`.

### 9. Split `xtask/src/check_arch.rs`
- **Signal:** 19,312 lines, ~692 functions, ~202.7k tok in one file; +13 re-reads and 14 edits in the window.
- **Why it costs:** no Read can hold it, so each rule change starts with grep and slice reads.
- **Change:** `xtask/src/check_arch/` with one module per rule and its `#[cfg(test)]` tests (for example `pre_paint_script_tests` at line 2654 goes with its rule). Keep `run()` in `mod.rs` as the rule list. A deep audit belongs to `skills-architecture:review-architecture`.
- **Savings estimate:** `check_arch-rereads: 13 ÷ 14 × 14.5 × 10,000 tok ≈ 134,483 tok/month` (10k per slice is an assumption).
- **Verify:** `cargo xtask check-arch` gives the same result; the re-read count drops.

### 10. Split `scripts/examine-foundry`
- **Signal:** 3,629 lines of shell (~40.4k tok) and the most-edited file (36 edits).
- **Change:** move the probe families into sourced files under `scripts/examine/`, and keep the entry script as the dispatcher.
- **Savings estimate:** `examine-foundry-big-reads: 2 ÷ 14 × 14.5 × 10,000 tok ≈ 20,690 tok/month`. Low confidence: the main cost is edit churn.

## Memory hygiene

- **Delete `worktree-breaks-vm-test-scripts.md`:** fixed by f191a091 (2026-12-02, "test-in-lima.sh runs from git worktrees"); `scripts/test-in-lima.sh:43-64` handles a `.git` file. The memory says "Proper fix (still open)".
- **Update `lima-gate-oom-on-full-rebuild.md`:** it names the `foundry-test` VM, which is now `local-dev` (or delete it with item 5).
- **Rename `act-before-commit-and-push.md`:** the name says the opposite of its content ("No act"). Use `ci-green-is-done.md`. The global CLAUDE.md already says a feature is done only when CI is green, so you can also delete it.
- **Check `github-ci-red-since-june.md`:** its data is from 2026-09-26. Forgejo CI is now the gate (`.forgejo/workflows/ci.yml`). Re-count GitHub runs or delete it.
- **Merge `local-tests-in-isolated-lima-vm.md`:** it repeats the global CLAUDE.md `local-dev` rules. Keep only the foundry part (`scripts/test-in-lima.sh`, `FOUNDRY_TEST_VM`).
- **Move to global or homelab memory:** `canzan-lift-runsh-hijacks-prod-dns.md`, `lima-reports-running-while-vm-is-dead.md`, `lima-watchdog-restarts-stopped-vms.md`, `macos-syspolicyd-stalls-fresh-binaries.md`, `chrome-automation-drag-unreliable.md`, `user-gcn-alias-commits-and-pushes.md`, `canzan-lift-acceptance-port-collisions.md`. These are not foundry facts.
- **CONTEXT.md:** it says that 26 local commits were not pushed as of 2026-12-25. Check `git status`; the working tree is clean on `main`.
- The stale absolute paths (`~/foundry`, `~/foundry/target`) are VM paths, so they are not stale. `~/foundry-act-icon` and `~/foundry-snap-fix` are old VM scratch directories; you can remove them from the memories.

## Not mined / limits

- Codex, Gemini and opencode transcripts were not mined. Their instruction files are symlinks to the global CLAUDE.md, so they do not drift.
- 14 sessions is a thin window. Items 3, 9 and 10 are mostly from 1-3 sessions of integrations and check-arch work.
- Dropped: the UserPromptSubmit injection (≈56.9k tok), because the source was not found; 12 auto-mode denials, because the miner does not say which actions they were; the subagent fan-out (600.8M tok), because it is the nWave route that was chosen, not a repo trap.
- Out of scope: the permission allowlist (`fewer-permission-prompts`).

## Applied (2026-12-26)

- **1:** removed the 9 unquoted `bin/python` nWave hooks from `~/.claude/settings.json`. The quoted `bin/python3` set stays.
- **2:** CLAUDE.md is now only `@AGENTS.md`. nwave-ai writes its block again only on `nwave-ai project enable`.
- **3:** `crates/foundry-app/src/integrations_cli/` now holds `mod.rs`, `slack.rs`, `matrix.rs`, `discord.rs` and `secrets_key.rs`. The same 9 tests pass.
- **4:** this is nWave's tooling, so nothing changed here. The issue text is drafted for the user to post.
- **5:** `[profile.release.build-override] strip = false` is in Cargo.toml, so the env var is gone from xtask, `eip-lanes.sh` and Forgejo CI. `test-in-lima.sh` now sets `CARGO_BUILD_JOBS=4` by default, stops when the VM has less than `FOUNDRY_TEST_MIN_FREE_GB` (15) free, and warns below 40.
- **6:** changed from the plan. `scripts/eip-lanes.sh` already had `eip_warm` and `eip_lane`, so `eip_lane` now calls `eip_warm` first, and AGENTS.md names it. I added no new xtask command.
- **7:** `xtask ci` stops when it cannot reach Docker, unless `FOUNDRY_XTASK_INCLUDE_DOCKER=0`.
- **8:** memories are cleaned up. Changed from the plan: only `canzan-lift-runsh-hijacks-prod-dns.md` moved, to the canzan-lift memory. The other memories that do not name foundry still apply to foundry sessions (VM, Chrome, syspolicyd, `gcn`), so they stay. `canzan-lift-acceptance-port-collisions.md` stays too: the collision can also happen in the shared VM.
- **9:** `xtask/src/check_arch/` now holds 20 files, and none is over 2,200 lines. All 294 tests pass, and `check-arch` gives the same output.
- **10:** `scripts/examine/` now holds 8 sourced parts. The `declare -f` dump differs from the original only in the `in_vm` stdin redirect. A bundled run in `local-dev` dispatches correctly.
