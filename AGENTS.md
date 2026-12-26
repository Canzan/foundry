# Development Workflow

Trunk-based: commit and push on `main`, open no pull requests, and branch only
when the user asks.

- Commit only after `cargo xtask smoke` prints `xtask smoke :: all gates green`.
- Push only after `cargo xtask ci` prints `xtask ci :: all gates green`.
- Run tests and both gates in the isolated Lima VM through `scripts/test-in-lima.sh`,
  never on Docker on the Mac. `scripts/test-vm-setup.sh` creates the VM once.
- Run one acceptance lane with
  `scripts/test-in-lima.sh bash -c 'source scripts/eip-lanes.sh; eip_lane <tag>'`: it builds
  and warms the release binary, runs alone, and has a time limit.

## Deployment independence

Foundry must always run on its own, with no dependency on Canzan Dev, Canzan Prod, the
homelab repo, or any other project. Anyone must be able to deploy it with docker compose,
plain Kubernetes, or the single binary.

- Every feature works on a standalone deploy: no setting, secret, service, URL, or DNS name
  that only those environments supply.
- Code, defaults, tests, and docs never name Canzan Dev or Prod hosts, clusters, or repos.
  Environment-specific values come from documented `FOUNDRY_*` settings or the UI.
- Changes to the homelab config only configure Foundry from the outside. They never add
  something Foundry needs that a standalone deploy cannot provide.

Writing or changing code or tests → [`CODING_STANDARDS.md`](./CODING_STANDARDS.md).

Adding a CI check, or a gate fails on a missing prerequisite →
[`DEVELOPER.md`, "The local gate"](./DEVELOPER.md#the-local-gate--cargo-xtask-ci).

Adding or changing a compose acceptance harness or the image it builds →
`crates/foundry-acceptance/src/support/compose_harness.rs` module docs.

<!-- BEGIN nWave-beta-section (managed by nwave-ai; do not edit) -->

## nWave (beta) — How to Work in This Project

Four routes are open to a Request:
- Spine waves (whole-feature default): wave gates, independent review and
  source-blind EXAMINE where applicable; durable authorities. Evolution retains
  lasting facts; integration closes delivered work.
- Host-led nwdes steps: the root runs roles with generated prompts; roles record typed
  values with kind verbs and close; nwdes writes the records, launches no model, and
  the host keeps no role reply. Public oracle before code. See nw-nwdes, nwdes --help.
- Express: one executor, steps recorded by nwexpress, independent review always (nw-express).
- Working directly: fastest; nothing attests the result.

The LLM chooses the route by what survives and the cost of late refusal,
and invokes the applicable waves. The final whole-candidate review and integration happen once per Request; per-slice reviews give early feedback, not final approval.
Each Request opens with the LLM's working S/M/L assessment and why; it never decides the route.
The LLM revises it as evidence changes and suggests the fastest route that
keeps what must survive; the user decides scope and trade-offs.
Working directly remains open when little must survive.
Human WIP limit: 4. Finish open work before starting new work.
One close receipt closes only that invocation: keep ready work moving; a refused close is unfinished work.
When a review or EXAMINE rejects work, or new work is ready, the Lane flow
of the nw-throughput skill holds what comes next.
Whichever route this Request takes, say which one.

nWave is in **active development**.

DISCUSS/DESIGN resolve only real gaps. Human authority decides genuine scope/trade-offs.

Several lanes in parallel, nwdes or nwexpress, and thin vertical slices: skills `nw-swarm`, `nw-throughput`, `nw-product-value-slicing`. Express route: skill `nw-express` (a host without skill loading reads each `SKILL.md` from the installed skills folder).

Upgrading this project to a newer nWave: `https://github.com/nWave-ai/nWave/blob/main/docs/guides/upgrading-a-project.md`.

**Batch independent tool calls in one turn (one per turn is a violation); sequence only when one result feeds the next.**

### Asking the User a Question

Fixed shape, every time: **context** -> **recommendation** -> **options** (each
with its consequence/risk) -> one direct question. Real section headers and
bold labels — never a wall of text. User-facing output follows **ASD-STE100**
(Simplified Technical English).

Owner answer pending: independent ready work continues; only dependent work waits. Boundary and durable record: `nw-auto` §4.

- Disk: scratch only in an ignored `.scratch/` folder in the lane or workspace; it goes with the lane once declared disposable.
- Evidence is source in git, a receipt and a verdict; never a binary, a cache or a copy of a tree.
- One owner per build directory. Detail: skill `nw-throughput`.

### Privacy — Non-Negotiable

nWave stores workflow data locally and collects no telemetry. Jev, a remote question service, is on by default for supported questions and sends only permitted data classes; switch it with `"jev": "authorized"` or `"jev": "unauthorized"` in `.nwave/config.json`. `TYPESAFE_API_KEY` is only Jev's technical prerequisite, not its authorization. See [PRIVACY.md](../../PRIVACY.md) for the complete policy. Feedback on nWave itself is welcome via GitHub Issues on the experimental repo, at your discretion — never a required step of doing the work.

<!-- END nWave-beta-section -->

