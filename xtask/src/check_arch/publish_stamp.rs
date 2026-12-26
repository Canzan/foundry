//! check-arch rules: publish workflows and the Dockerfile stamp every image (AC-8).

use std::path::Path;

// ---- check_publish_workflows_stamp_the_image — US-RVF-02 AC-8 --------------
//
// The container build context has no `.git` (`.dockerignore`), so build.rs can
// only stamp a published image with the commit it was built from if the publish
// workflow hands that commit in. An image that silently reads `unknown` in
// production is the failure this rule exists to prevent (DDD-13), as is an ARG
// declared where build.rs never sees it (DDD-11).

/// The two workflows that publish an image. Hand-listed on purpose: each is a
/// publish path that must stamp, and a renamed or deleted one fails closed.
const STAMPED_PUBLISH_WORKFLOWS: [&str; 2] = [
    ".forgejo/workflows/build-and-publish.yml",
    ".github/workflows/release.yml",
];

/// The stamp inputs build.rs reads; each must be a builder-stage `ARG`.
const STAMP_INPUTS: [&str; 2] = ["FOUNDRY_STAMP_SHA", "FOUNDRY_STAMP_DATE"];

/// The DDD-13 refusal phrase; an `exit 1` must follow it inside its `if`.
const EMPTY_STAMP_REFUSAL: &str = "build stamp is empty";

/// AC-8. Both publish workflows compute the stamp from the commit (DDD-3),
/// refuse to publish on an empty value and pass both build-args; the Dockerfile
/// declares both inputs in the builder stage immediately before the cargo
/// build. A missing or unreadable file is a violation, never a pass.
pub(super) fn check_publish_workflows_stamp_the_image(root: &Path) -> Vec<String> {
    let mut violations: Vec<String> = STAMPED_PUBLISH_WORKFLOWS
        .iter()
        .flat_map(|workflow| publish_workflow_stamp_violations(root, workflow))
        .collect();
    violations.extend(dockerfile_stamp_violations(root));
    violations
}

/// The DDD-13 violations in one publish workflow. YAML / shell comment lines
/// are ignored, so a commented-out command cannot satisfy the rule.
fn publish_workflow_stamp_violations(root: &Path, workflow: &str) -> Vec<String> {
    let Ok(source) = std::fs::read_to_string(root.join(workflow)) else {
        return vec![format!(
            "publish-stamp: cannot read {workflow} — it could not be checked for the build \
             stamp; an image it publishes may read `unknown` (DDD-13)."
        )];
    };
    let lines: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .map(|(index, line)| (index + 1, line.trim()))
        .filter(|(_, line)| !line.starts_with('#'))
        .collect();
    let has = |needle: &str| lines.iter().any(|(_, line)| line.contains(needle));

    let mut violations = Vec::new();
    for (needle, what) in [
        (
            "git rev-parse --short=7 HEAD",
            "never computes the stamp SHA with `git rev-parse --short=7 HEAD`",
        ),
        (
            "git log -1 --format=%cd --date=short",
            "never computes the stamp date from the commit with \
             `git log -1 --format=%cd --date=short`",
        ),
        ("build-args:", "passes no `build-args:` to the image build"),
        (
            "FOUNDRY_STAMP_SHA=",
            "passes no `FOUNDRY_STAMP_SHA=` build-arg",
        ),
        (
            "FOUNDRY_STAMP_DATE=",
            "passes no `FOUNDRY_STAMP_DATE=` build-arg",
        ),
    ] {
        if !has(needle) {
            violations.push(format!(
                "publish-stamp: {workflow} {what} — the published image would read `unknown` \
                 or the wrong commit (DDD-3/DDD-13)."
            ));
        }
    }
    if !refuses_an_empty_stamp(&lines) {
        violations.push(format!(
            "publish-stamp: {workflow} does not refuse an empty stamp (`{EMPTY_STAMP_REFUSAL}` \
             followed by `exit 1`) — it could publish an image whose footer reads `unknown` \
             (DDD-13)."
        ));
    }
    for (line_number, line) in &lines {
        if computes_the_build_time(line) {
            violations.push(format!(
                "publish-stamp: {workflow}:{line_number} computes a date from the build time \
                 (`date`) — the stamp date is the commit's own date \
                 (`git log -1 --format=%cd --date=short`, DDD-3)."
            ));
        }
    }
    violations
}

/// Whether the refusal phrase is followed by `exit 1` before its `if` closes.
fn refuses_an_empty_stamp(lines: &[(usize, &str)]) -> bool {
    lines
        .iter()
        .enumerate()
        .filter(|(_, (_, line))| line.contains(EMPTY_STAMP_REFUSAL))
        .any(|(index, _)| {
            lines[index + 1..]
                .iter()
                .map(|(_, line)| *line)
                .take_while(|line| *line != "fi")
                .any(|line| line == "exit 1")
        })
}

/// Whether a line runs the `date` command (`$(date …)`, `` `date …` ``, or
/// `date …` as a command), i.e. stamps the build time instead of the commit.
fn computes_the_build_time(line: &str) -> bool {
    line.contains("$(date") || line.contains("`date") || line.starts_with("date ")
}

/// The DDD-11 violations in the Dockerfile: each stamp input is an `ARG` in
/// the `builder` stage, positioned after every other instruction that precedes
/// the cargo build (so no earlier cached layer is invalidated by a new commit),
/// and declared in no other stage (where build.rs would never see it).
fn dockerfile_stamp_violations(root: &Path) -> Vec<String> {
    let Ok(source) = std::fs::read_to_string(root.join("Dockerfile")) else {
        return vec![
            "publish-stamp: cannot read Dockerfile — it could not be checked for the \
             FOUNDRY_STAMP_* build inputs (DDD-11)."
                .to_string(),
        ];
    };
    let instructions = dockerfile_instructions(&source);
    let Some(builder) = instructions
        .iter()
        .position(|i| i.keyword == "FROM" && i.text.to_lowercase().ends_with(" as builder"))
    else {
        return vec![
            "publish-stamp: Dockerfile has no `AS builder` stage — the stamp inputs cannot \
             reach build.rs (DDD-11)."
                .to_string(),
        ];
    };
    let stage_end = instructions[builder + 1..]
        .iter()
        .position(|i| i.keyword == "FROM")
        .map_or(instructions.len(), |offset| builder + 1 + offset);
    let Some(cargo_build) = (builder + 1..stage_end).find(|&index| {
        instructions[index].keyword == "RUN" && instructions[index].text.contains("cargo build")
    }) else {
        return vec![
            "publish-stamp: Dockerfile's builder stage has no `RUN … cargo build` — the stamp \
             inputs cannot reach build.rs (DDD-11)."
                .to_string(),
        ];
    };
    // The ARGs immediately before the cargo build: the run of ARG
    // instructions that ends right at it.
    let adjacent_start = (builder + 1..cargo_build)
        .rev()
        .take_while(|&index| instructions[index].keyword == "ARG")
        .last()
        .unwrap_or(cargo_build);

    let mut violations = Vec::new();
    for input in STAMP_INPUTS {
        let declares = |index: &usize| instructions[*index].declares_arg(input);
        if !(adjacent_start..cargo_build).any(|index| declares(&index)) {
            violations.push(format!(
                "publish-stamp: Dockerfile does not declare `ARG {input}=` in the builder stage \
                 immediately before the `cargo build` RUN (line {}) — build.rs would never see \
                 the stamp, or an earlier cached layer would be busted (DDD-11).",
                instructions[cargo_build].line
            ));
        }
        for index in (0..instructions.len()).filter(|index| !(builder..stage_end).contains(index)) {
            if declares(&index) {
                violations.push(format!(
                    "publish-stamp: Dockerfile:{} declares `ARG {input}` outside the builder \
                     stage — build.rs runs in the builder and never sees it (DDD-11).",
                    instructions[index].line
                ));
            }
        }
    }
    violations
}

/// One Dockerfile instruction: its first line, upper-cased keyword and the
/// full text with `\` continuations joined.
struct DockerInstruction {
    line: usize,
    keyword: String,
    text: String,
}

impl DockerInstruction {
    /// Whether this is `ARG <name>` or `ARG <name>=<default>`.
    fn declares_arg(&self, name: &str) -> bool {
        self.keyword == "ARG"
            && self
                .text
                .split_whitespace()
                .nth(1)
                .is_some_and(|declared| declared.split('=').next() == Some(name))
    }
}

/// The Dockerfile's instructions in order. Comment and blank lines are
/// skipped; a line ending in `\` continues onto the next.
fn dockerfile_instructions(source: &str) -> Vec<DockerInstruction> {
    let mut instructions: Vec<DockerInstruction> = Vec::new();
    let mut continuing = false;
    for (index, raw) in source.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (body, continues) = match line.strip_suffix('\\') {
            Some(body) => (body.trim_end(), true),
            None => (line, false),
        };
        match instructions.last_mut() {
            Some(current) if continuing => {
                current.text.push(' ');
                current.text.push_str(body);
            }
            _ => instructions.push(DockerInstruction {
                line: index + 1,
                keyword: body
                    .split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .to_uppercase(),
                text: body.to_string(),
            }),
        }
        continuing = continues;
    }
    instructions
}

#[cfg(test)]
mod tests {
    //! Split out of `check_arch::tests`,
    //! which keeps the fixtures these tests share.
    use super::*;
    use crate::check_arch::tests::{
        stage, PUBLISH_WORKFLOWS, STAMPING_DOCKERFILE, STAMPING_WORKFLOW,
    };
    use crate::check_arch::workspace_root;

    fn stage_publish(forgejo: &str, github: &str, dockerfile: &str) -> tempfile::TempDir {
        stage(&[
            (PUBLISH_WORKFLOWS[0], forgejo),
            (PUBLISH_WORKFLOWS[1], github),
            ("Dockerfile", dockerfile),
        ])
    }

    #[test]
    fn the_shipped_publish_path_stamps_every_image() {
        let violations = check_publish_workflows_stamp_the_image(&workspace_root());
        assert!(
            violations.is_empty(),
            "both publish workflows must compute, refuse on empty and pass the stamp, and the \
             Dockerfile must receive it right before the cargo build: {violations:?}"
        );
    }

    /// A planner stage ahead of the builder (the cargo-chef shape): the
    /// builder is found by its `AS builder` name, not by being first.
    const PLANNER_STAGE: &str = concat!(
        "FROM --platform=$BUILDPLATFORM rust:1.85-slim AS planner\n",
        "RUN cargo chef prepare --recipe-path recipe.json\n",
    );

    #[test]
    fn a_publish_path_that_stamps_every_image_is_accepted() {
        for (shape, dockerfile) in [
            (
                "the builder is the only build stage",
                STAMPING_DOCKERFILE.to_string(),
            ),
            (
                "a planner stage precedes the builder",
                format!("{PLANNER_STAGE}{STAMPING_DOCKERFILE}"),
            ),
        ] {
            let tree = stage_publish(STAMPING_WORKFLOW, STAMPING_WORKFLOW, &dockerfile);
            assert_eq!(
                check_publish_workflows_stamp_the_image(tree.path()),
                Vec::<String>::new(),
                "{shape}"
            );
        }
    }

    #[test]
    fn a_publish_path_that_can_ship_an_unstamped_image_is_flagged() {
        let dockerfile_late_arg = STAMPING_DOCKERFILE
            .replace("ARG FOUNDRY_STAMP_SHA=\n", "")
            .replace(
                "FROM gcr.io/distroless/cc-debian12 AS runtime\n",
                "FROM gcr.io/distroless/cc-debian12 AS runtime\nARG FOUNDRY_STAMP_SHA=\n",
            );
        let refusal = "            echo \"::error::build stamp is empty (sha='$stamp_sha' \
                       date='$stamp_date')\"\n";
        let exit = "            exit 1\n";
        let exit_before_refusal =
            STAMPING_WORKFLOW.replace(&format!("{refusal}{exit}"), &format!("{exit}{refusal}"));
        assert_ne!(
            exit_before_refusal, STAMPING_WORKFLOW,
            "the swap must apply"
        );
        let planner_holds_the_args = format!(
            "{}{}",
            PLANNER_STAGE.replace(
                "RUN cargo chef prepare --recipe-path recipe.json\n",
                "ARG FOUNDRY_STAMP_SHA=\nARG FOUNDRY_STAMP_DATE=\n\
                 RUN cargo build --release -p foundry-app\n",
            ),
            STAMPING_DOCKERFILE
                .replace("ARG FOUNDRY_STAMP_SHA=\n", "")
                .replace("ARG FOUNDRY_STAMP_DATE=\n", ""),
        );
        for (fault, forgejo, github, dockerfile, names) in [
            (
                "a workflow passes no SHA build-arg",
                STAMPING_WORKFLOW.replace("FOUNDRY_STAMP_SHA=", "OTHER_ARG="),
                STAMPING_WORKFLOW.to_string(),
                STAMPING_DOCKERFILE.to_string(),
                PUBLISH_WORKFLOWS[0],
            ),
            (
                "a workflow publishes with an empty stamp",
                STAMPING_WORKFLOW.to_string(),
                STAMPING_WORKFLOW.replace("build stamp is empty", "stamp missing, continuing"),
                STAMPING_DOCKERFILE.to_string(),
                PUBLISH_WORKFLOWS[1],
            ),
            (
                "a workflow stamps the build time, not the commit date",
                STAMPING_WORKFLOW
                    .replace("git log -1 --format=%cd --date=short", "date -u +%Y-%m-%d"),
                STAMPING_WORKFLOW.to_string(),
                STAMPING_DOCKERFILE.to_string(),
                PUBLISH_WORKFLOWS[0],
            ),
            (
                "the Dockerfile declares the SHA input outside the builder stage",
                STAMPING_WORKFLOW.to_string(),
                STAMPING_WORKFLOW.to_string(),
                dockerfile_late_arg,
                "Dockerfile",
            ),
            (
                "a workflow keeps both commit commands but also stamps the build time",
                STAMPING_WORKFLOW.replace(
                    "          stamp_date=\"$(git log -1 --format=%cd --date=short)\"\n",
                    "          stamp_date=\"$(git log -1 --format=%cd --date=short)\"\n          \
                     built_on=\"$(date -u +%F)\"\n",
                ),
                STAMPING_WORKFLOW.to_string(),
                STAMPING_DOCKERFILE.to_string(),
                ".forgejo/workflows/build-and-publish.yml:10 computes a date from the build time",
            ),
            (
                "the Dockerfile stamps the builder correctly but also declares the SHA in runtime",
                STAMPING_WORKFLOW.to_string(),
                STAMPING_WORKFLOW.to_string(),
                format!("{STAMPING_DOCKERFILE}ARG FOUNDRY_STAMP_SHA=\n"),
                "Dockerfile:8 declares `ARG FOUNDRY_STAMP_SHA` outside the builder stage",
            ),
            (
                "a workflow's `exit 1` comes before the refusal, not after it",
                exit_before_refusal,
                STAMPING_WORKFLOW.to_string(),
                STAMPING_DOCKERFILE.to_string(),
                ".forgejo/workflows/build-and-publish.yml does not refuse an empty stamp",
            ),
            (
                "a workflow stamps the build time with backtick `date`",
                STAMPING_WORKFLOW.to_string(),
                STAMPING_WORKFLOW.replace(
                    "          stamp_date=\"$(git log -1 --format=%cd --date=short)\"\n",
                    "          stamp_date=\"$(git log -1 --format=%cd --date=short)\"\n          \
                     built_on=`date -u +%F`\n",
                ),
                STAMPING_DOCKERFILE.to_string(),
                ".github/workflows/release.yml:10 computes a date from the build time",
            ),
            (
                "the stamp inputs sit in a planner stage ahead of the builder, not in it",
                STAMPING_WORKFLOW.to_string(),
                STAMPING_WORKFLOW.to_string(),
                planner_holds_the_args,
                "Dockerfile does not declare `ARG FOUNDRY_STAMP_SHA=` in the builder stage",
            ),
            (
                "the builder declares only the date input, the SHA input nowhere",
                STAMPING_WORKFLOW.to_string(),
                STAMPING_WORKFLOW.to_string(),
                STAMPING_DOCKERFILE.replace("ARG FOUNDRY_STAMP_SHA=\n", ""),
                "Dockerfile does not declare `ARG FOUNDRY_STAMP_SHA=` in the builder stage",
            ),
        ] {
            let tree = stage_publish(&forgejo, &github, &dockerfile);
            let violations = check_publish_workflows_stamp_the_image(tree.path());
            assert!(
                violations.iter().any(|v| v.contains(names)),
                "{fault}: expected a violation naming {names}, got {violations:?}"
            );
        }
    }
}
