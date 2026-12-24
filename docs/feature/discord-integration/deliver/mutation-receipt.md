# Mutation receipt: discord-integration pure core

Run on 2026-12-23 in the `local-dev` VM, cargo-mutants 27.1.0, on a copy of the working tree (own target directory).

```text
cargo mutants --in-place --no-shuffle --timeout 60 -p foundry-integrations \
  -f crates/foundry-integrations/src/discord/permissions.rs -f crates/foundry-integrations/src/discord/classify.rs \
  -f crates/foundry-integrations/src/discord/encode.rs -f crates/foundry-integrations/src/discord/channel_type.rs
59 mutants tested in 3m: 49 caught, 8 unviable, 2 timeouts
```

Kill rate: (49 caught + 2 timeouts) / 51 viable = **100 %** (CODING_STANDARDS.md bar: 80 %). Both timeouts are mutants of
`ends_with_escape` that make the cut loop forever; the tests detect them by the timeout.

## First run, before the added tests

The same command (timeout 120) gave 59 mutants: 41 caught, 8 missed, 8 unviable, 2 timeouts, so (41 + 2) / 51 = 84 %. The 8 missed
mutants were in `cut_to` / `ends_with_escape` (the cut's lone-backslash and bare-`@` rules), the excerpt room in `content`
(`+ 1`), and `slow_down`'s filter (`&&`). Three unit tests now kill them:
`a_cut_leaves_no_lone_escape_and_no_bare_at`, `a_long_excerpt_fills_the_room_and_keeps_the_link_whole` (encode.rs) and
`a_negative_body_wait_falls_back_to_the_header` (classify.rs).

## Scope and limit

The scope is the pure core this delivery added. The adapter (`foundry-app/src/integrations/discord.rs`), the handlers and the CLI
are covered by the acceptance features di-01 to di-04, not by this probe: a mutation run through the acceptance suite costs minutes
for each mutant.
