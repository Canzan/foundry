//! check-arch rules: workspace/project name and project key one source, name-rule legacy seam.

use super::*;
use std::path::Path;

// ---------------------------------------------------------------------------
// instance-workspace-name-rule DDD-12 — `workspace-name-one-source`
// ---------------------------------------------------------------------------

/// The adapter, service and store crates that must never state a name-rule
/// refusal copy themselves (workspace DDD-12a, project DDD-12a).
const NAME_COPY_FORBIDDEN_IN: [&str; 4] = [
    "foundry-app",
    "foundry-services",
    "foundry-api",
    "foundry-store",
];

/// The production-door crates that must never call the raw-name test-seeding
/// seam `create_initial_workspace` (DDD-12b); foundry-store defines it.
const WORKSPACE_SEAM_FORBIDDEN_IN: [&str; 3] = ["foundry-app", "foundry-services", "foundry-api"];

/// A call (or any mention outside a definition) of the test-seeding seam.
const WORKSPACE_SEAM_CALL: &str = "create_initial_workspace(";

/// The opening of every D3 workspace-name refusal, quote included, so prose
/// that merely mentions the rule is not a second copy.
const WORKSPACE_NAME_COPY_PREFIX: &str = "\"Workspace name must";

/// `workspace-name-one-source` (instance-workspace-name-rule DDD-12).
///
/// (a) the literal prefix `"Workspace name must` appears in no `.rs` under
/// `crates/{foundry-app,foundry-services,foundry-api,foundry-store}/src` — its
/// only production home is `crates/foundry-core/src` (the D3 copy is
/// `WorkspaceNameError`'s `Display`, DDD-3). Test trees (`tests/`, the
/// acceptance crate) may hold the expected strings. Every violation names
/// `file:line`; a missing `crates/` or an unreadable directory fails the rule.
///
/// (b) `create_initial_workspace(` — the raw-name test-seeding seam (DDD-7) —
/// has no call site under `crates/{foundry-app,foundry-services,foundry-api}/src`:
/// every production door names a workspace through `WorkspaceName`. The seam's
/// definition in foundry-store and its test callers are not flagged.
pub(super) fn check_workspace_name_one_source(root: &Path) -> Vec<String> {
    scan_one_source(root, &WORKSPACE_NAME_ONE_SOURCE)
}

const WORKSPACE_NAME_ONE_SOURCE: OneSourceRule = OneSourceRule {
    id: "workspace-name-one-source",
    copy_prefix: WORKSPACE_NAME_COPY_PREFIX,
    home: "WorkspaceNameError's Display in foundry-core",
    reference: "DDD-3/DDD-12",
    seam_forbidden_in: &WORKSPACE_SEAM_FORBIDDEN_IN,
    seam_calls_in: Some(workspace_seam_call_violations_in),
};

/// The shared scan behind every one-source rule: walk each forbidden crate's
/// `src`, flag every line stating the copy (`file:line`), and every seam call
/// in the crates the rule closes to it. A missing `crates/`, an unreadable
/// directory or file fails the rule — it never passes vacuously.
pub(super) fn scan_one_source(root: &Path, rule: &OneSourceRule) -> Vec<String> {
    let crates_dir = root.join("crates");
    if !crates_dir.is_dir() {
        return vec![format!(
            "{}: cannot list {} — no crate could be checked for a second copy of the \
             refusal ({}).",
            rule.id,
            crates_dir.display(),
            rule.reference
        )];
    }
    let mut violations = Vec::new();
    for crate_name in NAME_COPY_FORBIDDEN_IN {
        let src = crates_dir.join(crate_name).join("src");
        if !src.is_dir() {
            continue;
        }
        let (sources, unreadable) = files_under(&src, "rs", &|_| false);
        for dir in &unreadable {
            violations.push(format!(
                "{}: cannot list {} — it could not be checked for a second copy of the \
                 refusal ({}).",
                rule.id,
                rel(root, dir),
                rule.reference
            ));
        }
        for file in &sources {
            let Ok(contents) = std::fs::read_to_string(file) else {
                violations.push(format!(
                    "{}: cannot read {} ({}).",
                    rule.id,
                    rel(root, file),
                    rule.reference
                ));
                continue;
            };
            violations.extend(copy_violations_in(root, rule, file, &contents));
            if let Some(seam_calls_in) = rule.seam_calls_in {
                if rule.seam_forbidden_in.contains(&crate_name) {
                    violations.extend(seam_calls_in(root, file, &contents));
                }
            }
        }
    }
    violations
}

/// The copy violations in one file, each naming `file:line`.
fn copy_violations_in(
    root: &Path,
    rule: &OneSourceRule,
    file: &Path,
    contents: &str,
) -> Vec<String> {
    contents
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains(rule.copy_prefix))
        .map(|(line_no, _)| {
            format!(
                "{}: {}:{} states the refusal copy — its one home is {}; render \
                 `err.to_string()` instead ({})",
                rule.id,
                rel(root, file),
                line_no + 1,
                rule.home,
                rule.reference,
            )
        })
        .collect()
}

/// The DDD-12b violations in one file: each line calling the test-seeding seam,
/// named `file:line`. Comment lines and the seam's own `fn` definition are not calls.
fn workspace_seam_call_violations_in(root: &Path, file: &Path, contents: &str) -> Vec<String> {
    let definition = format!("fn {WORKSPACE_SEAM_CALL}");
    contents
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            line.contains(WORKSPACE_SEAM_CALL)
                && !line.contains(&definition)
                && !line.trim_start().starts_with("//")
        })
        .map(|(line_no, _)| {
            format!(
                "workspace-name-one-source: {}:{} calls the test-seeding seam \
                 `create_initial_workspace` from a production door — it applies no \
                 workspace-name rule; name the workspace through `WorkspaceName` (DDD-7/DDD-12)",
                rel(root, file),
                line_no + 1,
            )
        })
        .collect()
}

#[cfg(test)]
mod workspace_name_one_source_tests {
    //! Injected-violation gold tests for `workspace-name-one-source` (DDD-12),
    //! the `check_provisioned_marker_is_never_rewritten` idiom: a staged tree, the
    //! rule run against it, the violations named by `file:line`.

    use super::check_workspace_name_one_source;

    fn stage(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        for (rel_path, body) in files {
            let path = dir.path().join(rel_path);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
            std::fs::write(&path, body).expect("write fixture");
        }
        dir
    }

    fn flagged_at(violations: &[String], location: &str) -> bool {
        violations.iter().any(|v| v.contains(location))
    }

    /// The copy's one production home, as DELIVER will write it.
    const CORE_COPY: &str =
        "#[derive(Debug, thiserror::Error)]\npub enum WorkspaceNameError {\n    \
        #[error(\"Workspace name must not be empty\")]\n    Empty,\n}\n";

    #[test]
    fn the_copy_in_foundry_core_is_its_one_home() {
        let tree = stage(&[("crates/foundry-core/src/lib.rs", CORE_COPY)]);
        let violations = check_workspace_name_one_source(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_second_copy_in_any_adapter_or_service_crate_is_flagged() {
        let tree = stage(&[
            ("crates/foundry-core/src/lib.rs", CORE_COPY),
            (
                "crates/foundry-app/src/instance_admin.rs",
                "fn a() {}\nlet m = \"Workspace name must be at most 24 characters\";\n",
            ),
            (
                "crates/foundry-services/src/deep/workspaces.rs",
                "const M: &str = \"Workspace name must not contain control characters\";\n",
            ),
            (
                "crates/foundry-api/src/lib.rs",
                "\n\n\nlet _ = format!(\"Workspace name must {}\", x);\n",
            ),
            (
                "crates/foundry-store/src/lib.rs",
                "let _ = \"Workspace name must not be empty\";\n",
            ),
        ]);
        let violations = check_workspace_name_one_source(tree.path());
        assert_eq!(violations.len(), 4, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/instance_admin.rs:2"),
            "{violations:?}"
        );
        assert!(
            flagged_at(
                &violations,
                "crates/foundry-services/src/deep/workspaces.rs:1"
            ),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-api/src/lib.rs:4"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-store/src/lib.rs:1"),
            "{violations:?}"
        );
    }

    #[test]
    fn expected_strings_in_the_acceptance_suite_and_crate_tests_are_not_flagged() {
        let tree = stage(&[
            ("crates/foundry-core/src/lib.rs", CORE_COPY),
            (
                "crates/foundry-acceptance/src/steps/feature_x.rs",
                "let m = \"Workspace name must not be empty\";\n",
            ),
            (
                "crates/foundry-app/tests/rename.rs",
                "assert_eq!(m, \"Workspace name must be at most 24 characters\");\n",
            ),
        ]);
        let violations = check_workspace_name_one_source(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_production_call_to_the_test_seeding_seam_is_flagged() {
        let tree = stage(&[
            ("crates/foundry-core/src/lib.rs", CORE_COPY),
            (
                "crates/foundry-app/src/bootstrap.rs",
                "async fn f() {\n    store.create_initial_workspace(id, name).await;\n}\n",
            ),
            (
                "crates/foundry-services/src/provisioning.rs",
                "let _ = s.create_initial_workspace(\n    a,\n);\n",
            ),
        ]);
        let violations = check_workspace_name_one_source(tree.path());
        assert_eq!(violations.len(), 2, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/bootstrap.rs:2"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-services/src/provisioning.rs:1"),
            "{violations:?}"
        );
    }

    #[test]
    fn the_seam_itself_and_its_test_callers_are_not_flagged() {
        let tree = stage(&[
            ("crates/foundry-core/src/lib.rs", CORE_COPY),
            (
                "crates/foundry-store/src/lib.rs",
                "pub async fn create_initial_workspace(&self) {}\n",
            ),
            (
                "crates/foundry-store/tests/seed.rs",
                "store.create_initial_workspace(a).await;\n",
            ),
            (
                "crates/foundry-acceptance/src/steps/feature_mwt_slice_06.rs",
                "store.create_initial_workspace(a).await;\n",
            ),
        ]);
        let violations = check_workspace_name_one_source(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_missing_crates_directory_fails_the_rule() {
        let tree = stage(&[("README.md", "nothing here\n")]);
        let violations = check_workspace_name_one_source(tree.path());
        assert!(
            !violations.is_empty(),
            "a missing crates directory must FAIL the guard, never pass it vacuously"
        );
    }
}

// ---------------------------------------------------------------------------
// project-name-rule DDD-12 — `project-name-one-source`
// ---------------------------------------------------------------------------
//
// Clause (a): the copy has one home (slice 01). Clause (b): no `insert_project(`
// call in the app/api doors (slice 02).

/// The opening of every D4 project-name refusal, quote included.
const PROJECT_NAME_COPY_PREFIX: &str = "\"Project name must";

const PROJECT_NAME_ONE_SOURCE: OneSourceRule = OneSourceRule {
    id: "project-name-one-source",
    copy_prefix: PROJECT_NAME_COPY_PREFIX,
    home: "ProjectNameError's Display in foundry-core",
    reference: "DDD-4/DDD-12",
    seam_forbidden_in: &PROJECT_INSERT_FORBIDDEN_IN,
    seam_calls_in: Some(project_insert_call_violations_in),
};

/// `project-name-one-source` (project-name-rule DDD-12).
///
/// (a) the literal prefix `"Project name must` appears in no `.rs` under
/// `crates/{foundry-app,foundry-services,foundry-api,foundry-store}/src`
/// (comments and in-file `#[cfg(test)]` included) — its one production home is
/// `ProjectNameError`'s `Display` in `crates/foundry-core/src` (DDD-4).
///
/// (b) `insert_project(` has no call site under `crates/{foundry-app,foundry-api}/src`:
/// the one mint point is `foundry_services::projects::create_project` (DDD-5/9).
/// A call split across lines (`insert_project` then `(` on the next) is still a
/// call. Comment lines, the store's definition, the services caller and test
/// callers are not flagged.
pub(super) fn check_project_name_one_source(root: &Path) -> Vec<String> {
    scan_one_source(root, &PROJECT_NAME_ONE_SOURCE)
}

/// The doors that must create a project through the use-case, never the store.
const PROJECT_INSERT_FORBIDDEN_IN: [&str; 2] = ["foundry-app", "foundry-api"];

/// The store method only `create_project` may call (DDD-5/9).
const PROJECT_INSERT_SEAM: &str = "insert_project";

/// The DDD-12b violations in one file: each `insert_project` CALL, named
/// `file:line` (see [`call_sites`] for what counts as a call).
fn project_insert_call_violations_in(root: &Path, file: &Path, contents: &str) -> Vec<String> {
    call_sites(contents, PROJECT_INSERT_SEAM)
        .into_iter()
        .map(|line| {
            format!(
                "project-name-one-source: {}:{line} calls `insert_project` from a door — it \
                 applies no project-name rule and mints no address; create through \
                 `foundry_services::projects::create_project` (DDD-5/DDD-12)",
                rel(root, file),
            )
        })
        .collect()
}

#[cfg(test)]
mod project_name_one_source_tests {
    //! Injected-violation gold tests for `project-name-one-source` (DDD-12), the
    //! `workspace_name_one_source_tests` idiom: a staged tree, the rule run
    //! against it, the violations named by `file:line`.

    use super::check_project_name_one_source;

    fn stage(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        for (rel_path, body) in files {
            let path = dir.path().join(rel_path);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
            std::fs::write(&path, body).expect("write fixture");
        }
        dir
    }

    fn flagged_at(violations: &[String], location: &str) -> bool {
        violations.iter().any(|v| v.contains(location))
    }

    /// The copy's one production home, as DELIVER will write it.
    const CORE_COPY: &str = "#[derive(Debug, thiserror::Error)]\npub enum ProjectNameError {\n    \
        #[error(\"Project name must not be empty\")]\n    Empty,\n}\n";

    #[test]
    fn the_copy_in_foundry_core_is_its_one_home() {
        let tree = stage(&[("crates/foundry-core/src/project_name.rs", CORE_COPY)]);
        let violations = check_project_name_one_source(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_second_copy_in_any_adapter_service_or_store_crate_is_flagged() {
        let tree = stage(&[
            ("crates/foundry-core/src/project_name.rs", CORE_COPY),
            (
                "crates/foundry-app/src/projects.rs",
                "fn a() {}\nlet m = \"Project name must be unique within the team\";\n",
            ),
            (
                "crates/foundry-services/src/projects.rs",
                "/// Trimmed name empty -> 422 \"Project name must not be empty\".\nEmptyName,\n",
            ),
            (
                "crates/foundry-api/src/lib.rs",
                "\n\nlet _ = format!(\"Project name must {}\", x);\n",
            ),
            (
                "crates/foundry-store/src/lib.rs",
                "#[cfg(test)]\nmod t { const M: &str = \"Project name must be at most 256 characters\"; }\n",
            ),
        ]);
        let violations = check_project_name_one_source(tree.path());
        assert_eq!(violations.len(), 4, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/projects.rs:2"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-services/src/projects.rs:1"),
            "a doc comment quoting the copy is a second copy too: {violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-api/src/lib.rs:3"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-store/src/lib.rs:2"),
            "an in-file test quoting the copy is flagged; assert via to_string(): {violations:?}"
        );
    }

    #[test]
    fn expected_strings_in_the_acceptance_suite_and_crate_tests_are_not_flagged() {
        let tree = stage(&[
            ("crates/foundry-core/src/project_name.rs", CORE_COPY),
            (
                "crates/foundry-acceptance/src/steps/feature_project_name_rule.rs",
                "let m = \"Project name must not be empty\";\n",
            ),
            (
                "crates/foundry-core/tests/project_name.rs",
                "assert_eq!(m, \"Project name must be at most 256 characters\");\n",
            ),
            (
                "crates/foundry-services/tests/create_project_use_case.rs",
                "let _ = \"Project name must be unique within the team\";\n",
            ),
        ]);
        let violations = check_project_name_one_source(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn the_workspace_copy_and_other_project_copy_are_not_this_rules_business() {
        let tree = stage(&[
            ("crates/foundry-core/src/project_name.rs", CORE_COPY),
            (
                "crates/foundry-app/src/projects.rs",
                "let a = \"Project key must not be empty\";\nlet b = \"Workspace name must not be empty\";\n",
            ),
        ]);
        let violations = check_project_name_one_source(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_door_that_inserts_a_project_itself_is_flagged() {
        let tree = stage(&[
            ("crates/foundry-core/src/project_name.rs", CORE_COPY),
            (
                "crates/foundry-app/src/projects.rs",
                "async fn f() {\n    state.store.insert_project(id, ws, team, name, slug, key).await;\n}\n",
            ),
            (
                "crates/foundry-api/src/projects.rs",
                "let _ = store\n    .insert_project(\n        a,\n    );\n",
            ),
        ]);
        let violations = check_project_name_one_source(tree.path());
        assert_eq!(violations.len(), 2, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/projects.rs:2"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-api/src/projects.rs:2"),
            "{violations:?}"
        );
    }

    #[test]
    fn the_store_definition_the_use_case_and_test_callers_are_not_flagged() {
        let tree = stage(&[
            ("crates/foundry-core/src/project_name.rs", CORE_COPY),
            (
                "crates/foundry-store/src/lib.rs",
                "pub async fn insert_project(\n    &self,\n) {}\n",
            ),
            (
                "crates/foundry-services/src/projects.rs",
                "store.insert_project(id, ws, team, name.as_str(), slug, key).await?;\n",
            ),
            (
                "crates/foundry-store/tests/projects.rs",
                "store.insert_project(a).await;\n",
            ),
            (
                "crates/foundry-app/src/projects.rs",
                "// the use-case calls insert_project( on our behalf\n",
            ),
        ]);
        let violations = check_project_name_one_source(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_longer_name_that_ends_in_insert_project_is_not_the_store_call() {
        let tree = stage(&[
            ("crates/foundry-core/src/project_name.rs", CORE_COPY),
            (
                "crates/foundry-app/src/projects.rs",
                "async fn f() {\n    state.store.bulk_insert_project(a).await;\n    \
                 let x = reinsert_project(b);\n}\n",
            ),
        ]);
        let violations = check_project_name_one_source(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_comment_mentioning_the_store_call_past_the_first_line_is_not_flagged() {
        let tree = stage(&[
            ("crates/foundry-core/src/project_name.rs", CORE_COPY),
            (
                "crates/foundry-app/src/projects.rs",
                "fn a() {}\n    // the use-case calls insert_project( for us\n",
            ),
        ]);
        let violations = check_project_name_one_source(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_missing_crates_directory_fails_the_rule() {
        let tree = stage(&[("README.md", "nothing here\n")]);
        let violations = check_project_name_one_source(tree.path());
        assert!(
            !violations.is_empty(),
            "a missing crates directory must FAIL the guard, never pass it vacuously"
        );
    }
}

// ---------------------------------------------------------------------------
// project-key-length L7 / T1 — `project-key-one-source`
// ---------------------------------------------------------------------------

/// The opening of the ONE sentence that refuses a project key, quote included.
/// It is the opening of `ProjectKeyError`'s `Display`; the sentence states the
/// whole 2 to 10 capital letter rule and the bound comes from
/// `foundry_core::PROJECT_KEY_MIN_LETTERS` / `PROJECT_KEY_MAX_LETTERS`, so a
/// second copy cannot be kept equal to it by review.
const PROJECT_KEY_COPY_PREFIX: &str = "\"Project key must";

const PROJECT_KEY_ONE_SOURCE: OneSourceRule = OneSourceRule {
    id: "project-key-one-source",
    copy_prefix: PROJECT_KEY_COPY_PREFIX,
    home: "ProjectKeyError's Display in foundry-core",
    reference: "project-key-length L7/T1",
    seam_forbidden_in: &[],
    seam_calls_in: None,
};

/// `project-key-one-source` (project-key-length law L7, architectural test T1).
///
/// The literal prefix `"Project key must` appears in no `.rs` under
/// `crates/{foundry-app,foundry-services,foundry-api,foundry-store}/src`
/// (comments and in-file `#[cfg(test)]` included) — its one home is
/// `ProjectKeyError`'s `Display` in `crates/foundry-core/src`; a door renders
/// `err.to_string()`. Test trees and the acceptance crate may hold the expected
/// sentence. The already-in-use refusal (`"Project key is already in use …"`)
/// answers a different question, uniqueness rather than shape, and stays with
/// the handler. Every violation names `file:line`; a missing `crates/` or an
/// unreadable directory fails the rule rather than passing vacuously.
pub(super) fn check_project_key_one_source(root: &Path) -> Vec<String> {
    scan_one_source(root, &PROJECT_KEY_ONE_SOURCE)
}

// ---------------------------------------------------------------------------
// name-db-checks DDD-12 — `name-rule-legacy-seam`
// ---------------------------------------------------------------------------

/// The test-only seam that seeds a row predating the name rule (DDD-11).
const LEGACY_SEAM_CALL: &str = "seed_row_predating_name_rule";

/// The seam's own file — the one `.rs` allowed to switch the name-rule trigger.
const LEGACY_SEAM_FILE: &str = "crates/foundry-store/src/name_rule_legacy_seam.rs";

/// The production doors that must never call the legacy seam (DDD-12a).
const LEGACY_SEAM_FORBIDDEN_IN: [&str; 3] = ["foundry-app", "foundry-services", "foundry-api"];

/// The trigger bypasses, lowercase with single spaces: SQL keywords are
/// case-insensitive, so lines are compared folded (DDD-12b, D8).
const NAME_RULE_BYPASSES: [&str; 2] = ["disable trigger", "session_replication_role"];

/// `name-rule-legacy-seam` (name-db-checks DDD-12).
///
/// (a) `seed_row_predating_name_rule` has no CALL under
/// `crates/{foundry-app,foundry-services,foundry-api}/src` (a call split across
/// lines included); its definition, test callers, comment lines and longer
/// identifiers are not flagged.
///
/// (b) `DISABLE TRIGGER` (any letter case) and `session_replication_role` appear
/// in no `.rs` under `crates/` except [`LEGACY_SEAM_FILE`] — comments and tests
/// included: one greppable bypass (D8, DDD-11).
///
/// A missing `crates/`, an unreadable directory or file fails the rule.
pub(super) fn check_name_rule_legacy_seam(root: &Path) -> Vec<String> {
    let crates_dir = root.join("crates");
    if !crates_dir.is_dir() {
        return vec![format!(
            "name-rule-legacy-seam: cannot list {} — no crate could be checked for a \
             name-rule bypass (DDD-12).",
            crates_dir.display()
        )];
    }
    let (sources, unreadable) = files_under(&crates_dir, "rs", &|_| false);
    let mut violations: Vec<String> = unreadable
        .iter()
        .map(|dir| {
            format!(
                "name-rule-legacy-seam: cannot list {} — it could not be checked for a \
                 name-rule bypass (DDD-12).",
                rel(root, dir)
            )
        })
        .collect();
    for file in &sources {
        let Ok(contents) = std::fs::read_to_string(file) else {
            violations.push(format!(
                "name-rule-legacy-seam: cannot read {} (DDD-12).",
                rel(root, file)
            ));
            continue;
        };
        if is_production_door(&crates_dir, file) {
            violations.extend(legacy_seam_call_violations_in(root, file, &contents));
        }
        if rel(root, file) != LEGACY_SEAM_FILE {
            violations.extend(name_rule_bypass_violations_in(root, file, &contents));
        }
    }
    violations
}

/// Whether `file` sits under the `src` of a crate the legacy seam is closed to.
fn is_production_door(crates_dir: &Path, file: &Path) -> bool {
    LEGACY_SEAM_FORBIDDEN_IN
        .iter()
        .any(|crate_name| file.starts_with(crates_dir.join(crate_name).join("src")))
}

/// The DDD-12a violations in one file: each legacy-seam call, named `file:line`.
fn legacy_seam_call_violations_in(root: &Path, file: &Path, contents: &str) -> Vec<String> {
    call_sites(contents, LEGACY_SEAM_CALL)
        .into_iter()
        .map(|line| {
            format!(
                "name-rule-legacy-seam: {}:{line} calls the test-only seam \
                 `seed_row_predating_name_rule` from a production door — it switches the \
                 name-rule trigger off; production writes go through the rule (DDD-11/DDD-12)",
                rel(root, file),
            )
        })
        .collect()
}

/// The DDD-12b violations in one file: each line naming a trigger bypass,
/// compared lowercase with whitespace runs folded to one space.
fn name_rule_bypass_violations_in(root: &Path, file: &Path, contents: &str) -> Vec<String> {
    contents
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            let folded = line
                .to_lowercase()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            NAME_RULE_BYPASSES
                .iter()
                .any(|bypass| folded.contains(bypass))
        })
        .map(|(line_no, _)| {
            format!(
                "name-rule-legacy-seam: {}:{} switches the name-rule trigger off (DISABLE \
                 TRIGGER / session_replication_role) — the one bypass lives in {} (D8, \
                 DDD-11/DDD-12)",
                rel(root, file),
                line_no + 1,
                LEGACY_SEAM_FILE,
            )
        })
        .collect()
}

#[cfg(test)]
mod name_rule_legacy_seam_tests {
    //! Injected-violation gold tests for `name-rule-legacy-seam` (DDD-12), the
    //! `project_name_one_source_tests` idiom: a staged tree, the rule run against
    //! it, the violations named by `file:line`.

    use super::check_name_rule_legacy_seam;

    fn stage(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        for (rel_path, body) in files {
            let path = dir.path().join(rel_path);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
            std::fs::write(&path, body).expect("write fixture");
        }
        dir
    }

    fn flagged_at(violations: &[String], location: &str) -> bool {
        violations.iter().any(|v| v.contains(location))
    }

    /// The seam's own file, as DELIVER will write it (working path and name).
    const SEAM_FILE: &str = "crates/foundry-store/src/name_rule_legacy_seam.rs";
    const SEAM: &str = "//! Never `session_replication_role` (superuser, skips FKs).\n\
        #[cfg(feature = \"test-support\")]\n\
        pub async fn seed_row_predating_name_rule(pool: &PgPool, table: NameRuleTable) {\n    \
        let off = format!(\"ALTER TABLE {t} DISABLE TRIGGER {t}_name_rule_on_insert\", t = table.name());\n}\n";

    #[test]
    fn the_seam_its_definition_and_its_test_callers_pass() {
        let tree = stage(&[
            (SEAM_FILE, SEAM),
            (
                "crates/foundry-store/tests/name_rule_in_database.rs",
                "seed_row_predating_name_rule(&pool, NameRuleTable::Workspaces).await;\n",
            ),
            (
                "crates/foundry-acceptance/src/steps/feature_name_db_checks.rs",
                "foundry_store::seed_row_predating_name_rule(&pool, table).await;\n",
            ),
        ]);
        let violations = check_name_rule_legacy_seam(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_door_that_calls_the_seam_is_flagged() {
        let tree = stage(&[
            (SEAM_FILE, SEAM),
            (
                "crates/foundry-app/src/instance_admin.rs",
                "fn a() {}\nstore.seed_row_predating_name_rule(&pool, t).await;\n",
            ),
            (
                "crates/foundry-services/src/workspaces.rs",
                "let _ = foundry_store::seed_row_predating_name_rule\n    (&pool, t);\n",
            ),
            (
                "crates/foundry-api/src/lib.rs",
                "\n\nseed_row_predating_name_rule(&p, t).await;\n",
            ),
        ]);
        let violations = check_name_rule_legacy_seam(tree.path());
        assert_eq!(violations.len(), 3, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/instance_admin.rs:2"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-services/src/workspaces.rs:1"),
            "a call split across lines is still a call: {violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-api/src/lib.rs:3"),
            "{violations:?}"
        );
    }

    #[test]
    fn a_comment_or_a_longer_name_in_a_door_is_not_a_seam_call() {
        let tree = stage(&[
            (SEAM_FILE, SEAM),
            (
                "crates/foundry-app/src/instance_admin.rs",
                "// tests seed legacy rows with seed_row_predating_name_rule( only\n\
                 let x = reseed_row_predating_name_rule_count(a);\n",
            ),
        ]);
        let violations = check_name_rule_legacy_seam(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_trigger_switch_or_replica_mode_outside_the_seam_file_is_flagged() {
        let tree = stage(&[
            (SEAM_FILE, SEAM),
            (
                "crates/foundry-store/src/lib.rs",
                "fn a() {}\nlet s = \"ALTER TABLE projects DISABLE TRIGGER projects_name_rule_on_insert\";\n",
            ),
            (
                "crates/foundry-acceptance/src/steps/feature_x.rs",
                "sqlx::query(\"alter table workspaces disable trigger all\");\n",
            ),
            (
                "crates/foundry-app/tests/fixtures.rs",
                "\n\n\nsqlx::query(\"SET session_replication_role = replica\");\n",
            ),
            (
                "crates/foundry-store/tests/seed.rs",
                "// a fixture once did: DISABLE TRIGGER workspaces_name_rule_on_rename\n",
            ),
        ]);
        let violations = check_name_rule_legacy_seam(tree.path());
        assert_eq!(violations.len(), 4, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-store/src/lib.rs:2"),
            "{violations:?}"
        );
        assert!(
            flagged_at(
                &violations,
                "crates/foundry-acceptance/src/steps/feature_x.rs:1"
            ),
            "letter case does not matter to SQL: {violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-app/tests/fixtures.rs:4"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-store/tests/seed.rs:1"),
            "comments count: one greppable bypass: {violations:?}"
        );
    }

    #[test]
    fn migrations_docs_and_files_outside_crates_are_not_this_rules_business() {
        let tree = stage(&[
            (SEAM_FILE, SEAM),
            (
                "crates/foundry-store/migrations/0019_workspace_name_rule.sql",
                "-- undo: DROP TRIGGER IF EXISTS …; never DISABLE TRIGGER in production\n",
            ),
            (
                "docs/feature/name-db-checks/feature-delta.md",
                "session_replication_role is rejected (D8 d)\n",
            ),
            (
                "xtask/src/check_arch.rs",
                "const SWITCH: &str = \"DISABLE TRIGGER\";\n",
            ),
        ]);
        let violations = check_name_rule_legacy_seam(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_missing_crates_directory_fails_the_rule() {
        let tree = stage(&[("README.md", "nothing here\n")]);
        let violations = check_name_rule_legacy_seam(tree.path());
        assert!(
            !violations.is_empty(),
            "a missing crates directory must FAIL the guard, never pass it vacuously"
        );
    }
}
