//! check-arch rules: team-membership one seam, team-name one source, team-lifecycle one seam.

use super::*;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// team-membership DDD-19 — `team-membership-one-seam`
// ---------------------------------------------------------------------------

/// The store's team-membership writes: no door may call them directly — every
/// write goes through a `foundry-services` use-case and its policy (ADR-003).
/// 02-01 adds `set_team_role`, 03-01 adds `remove_team_member`.
const TEAM_WRITE_SEAMS: [&str; 3] = ["add_team_member", "set_team_role", "remove_team_member"];

/// The doors whose `src` must not call a [`TEAM_WRITE_SEAMS`] method.
pub(super) const TEAM_WRITE_SEAMS_FORBIDDEN_IN: [&str; 2] = ["foundry-app", "foundry-api"];

/// The crates whose `src` may hold SQL writing `team_memberships`: the store
/// (its one home) and the acceptance harness (fixtures seed rows directly).
pub(super) const TEAM_MEMBERSHIP_SQL_ALLOWED_IN: [&str; 2] =
    ["foundry-store", "foundry-acceptance"];

const TEAM_MEMBERSHIP_ONE_SEAM: OneSeamRule = OneSeamRule {
    id: "team-membership-one-seam",
    tables: &["team_memberships"],
    sql_allowed_in: &TEAM_MEMBERSHIP_SQL_ALLOWED_IN,
    sql_why: "every membership write goes through the store, its lock and the lead trigger \
              (DDD-19, ADR-TEAM-MEMBERSHIP-001)",
    seams: &TEAM_WRITE_SEAMS,
    seams_forbidden_in: &TEAM_WRITE_SEAMS_FORBIDDEN_IN,
    seam_why: "team writes go through the foundry-services use-case and its policy (DDD-19, \
               ADR-003)",
    reference: "DDD-19",
};

/// `team-membership-one-seam` (team-membership DDD-19).
///
/// (a) no SQL `INSERT INTO` / `UPDATE` / `DELETE FROM team_memberships` in any
/// `.rs` under `crates/*/src` except [`TEAM_MEMBERSHIP_SQL_ALLOWED_IN`] — case
/// and line breaks inside one string literal do not matter; comments do not
/// count; each crate's `tests/` is outside `src` and so out of scope.
///
/// (b) no [`TEAM_WRITE_SEAMS`] method has a call site under
/// `crates/{foundry-app,foundry-api}/src`.
///
/// A missing `crates/`, an unreadable directory or file fails the rule.
pub(super) fn check_team_membership_one_seam(root: &Path) -> Vec<String> {
    scan_one_seam(root, &TEAM_MEMBERSHIP_ONE_SEAM)
}

/// The shared scan behind every one-seam rule: walk each crate's `src`, flag
/// every SQL write of a guarded table outside the allowed crates and every seam
/// call in the closed doors, each named `file:line`. A missing `crates/`, an
/// unreadable directory or file fails the rule — it never passes vacuously.
pub(super) fn scan_one_seam(root: &Path, rule: &OneSeamRule) -> Vec<String> {
    let crates_dir = root.join("crates");
    let tables = rule.tables.join(" or ");
    let Ok(entries) = std::fs::read_dir(&crates_dir) else {
        return vec![format!(
            "{}: cannot list {} — no crate could be checked for a {tables} write outside the \
             store ({}).",
            rule.id,
            crates_dir.display(),
            rule.reference
        )];
    };
    let mut crate_dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("src").is_dir())
        .collect();
    crate_dirs.sort();

    let mut violations = Vec::new();
    for crate_dir in crate_dirs {
        let crate_name = crate_dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let scan_sql = !rule.sql_allowed_in.contains(&crate_name);
        let scan_calls = rule.seams_forbidden_in.contains(&crate_name);
        if !(scan_sql || scan_calls) {
            continue;
        }
        let (sources, unreadable) = files_under(&crate_dir.join("src"), "rs", &|_| false);
        for dir in &unreadable {
            violations.push(format!(
                "{}: cannot list {} — it could not be checked for a {tables} write ({}).",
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
            if scan_sql {
                violations.extend(sql_write_violations_in(root, rule, file, &contents));
            }
            if scan_calls {
                violations.extend(seam_call_violations_in(root, rule, file, &contents));
            }
        }
    }
    violations
}

/// The SQL-clause violations in one file: each SQL write of a guarded table,
/// named `file:line`.
fn sql_write_violations_in(
    root: &Path,
    rule: &OneSeamRule,
    file: &Path,
    contents: &str,
) -> Vec<String> {
    let literals = rust_string_literals(contents);
    rule.tables
        .iter()
        .flat_map(|table| {
            literals.iter().flat_map(move |(first_line, sql)| {
                sql_writes_of(sql, table)
                    .into_iter()
                    .map(move |offset| (table, first_line + offset))
            })
        })
        .map(|(table, line)| {
            format!(
                "{}: {}:{line} writes {table} in SQL outside foundry-store — {}",
                rule.id,
                rel(root, file),
                rule.sql_why,
            )
        })
        .collect()
}

/// The 0-based line offsets, within `sql`, of every `INSERT INTO` / `UPDATE` /
/// `DELETE FROM` naming `table` as its target. SQL comments are stripped first;
/// the verb may sit on an earlier line than the table.
pub(super) fn sql_writes_of(sql: &str, table: &str) -> Vec<usize> {
    let code = strip_sql_comments(sql).to_ascii_lowercase();
    let mut offsets = Vec::new();
    let mut from = 0;
    while let Some(at) = find_sql_word(&code, table, from) {
        from = at + table.len();
        if let Some(write) = sql_write_targeting(&code, at) {
            offsets.push(code[..write.statement_at].matches('\n').count());
        }
    }
    offsets
}

/// The seam-clause violations in one file: each call of a guarded store write,
/// named `file:line` (see [`call_sites`] for what counts as a call).
fn seam_call_violations_in(
    root: &Path,
    rule: &OneSeamRule,
    file: &Path,
    contents: &str,
) -> Vec<String> {
    rule.seams
        .iter()
        .flat_map(|seam| {
            call_sites(contents, seam)
                .into_iter()
                .map(move |line| (seam, line))
        })
        .map(|(seam, line)| {
            format!(
                "{}: {}:{line} calls `{seam}` from a door — {}",
                rule.id,
                rel(root, file),
                rule.seam_why,
            )
        })
        .collect()
}

#[cfg(test)]
mod team_membership_one_seam_tests {
    //! Injected-violation gold tests for `team-membership-one-seam` (DDD-19), the
    //! `name_rule_legacy_seam_tests` idiom: a staged tree, the rule run against
    //! it, the violations named by `file:line`.

    use super::check_team_membership_one_seam;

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

    /// The store's own writes, as shipped: the one place SQL may write the table.
    const STORE_TEAMS: &str = "pub async fn add_team_member(&self) {\n    \
        sqlx::query(\n        \"INSERT INTO team_memberships (team_id, user_id, role)\n         \
        SELECT $1, $2, 'member' ON CONFLICT DO NOTHING\",\n    );\n}\n";

    // ---- clause (a): SQL writing team_memberships lives only in foundry-store/src

    #[test]
    fn a_team_memberships_write_in_store_src_acceptance_or_tests_passes() {
        let tree = stage(&[
            ("crates/foundry-store/src/teams.rs", STORE_TEAMS),
            (
                "crates/foundry-store/src/bootstrap.rs",
                "sqlx::query(\"DELETE FROM team_memberships WHERE user_id = $1\");\n",
            ),
            (
                "crates/foundry-acceptance/src/steps/feature_x.rs",
                "sqlx::query(\"INSERT INTO team_memberships (team_id, user_id, role) VALUES ($1, $2, 'lead')\");\n",
            ),
            (
                "crates/foundry-acceptance/src/support/team_membership.rs",
                "sqlx::query(\"UPDATE team_memberships SET role = $3\");\n",
            ),
            (
                "crates/foundry-store/tests/team_lead_guard.rs",
                "sqlx::query(\"UPDATE team_memberships SET role = 'member' WHERE team_id = $1\");\n",
            ),
            (
                "crates/foundry-services/tests/write_use_cases.rs",
                "sqlx::query(\"INSERT INTO team_memberships (team_id, user_id, role) VALUES ($1, $2, 'member')\");\n",
            ),
        ]);
        let violations = check_team_membership_one_seam(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_team_memberships_write_in_any_other_crates_src_is_flagged() {
        let tree = stage(&[
            ("crates/foundry-store/src/teams.rs", STORE_TEAMS),
            (
                "crates/foundry-app/src/teams.rs",
                "fn a() {}\nsqlx::query(\"INSERT INTO team_memberships (team_id, user_id, role) VALUES ($1, $2, 'member')\");\n",
            ),
            (
                "crates/foundry-services/src/teams.rs",
                "\n\nlet _ = sqlx::query(r#\"\n    update\n    Team_Memberships SET role = 'lead'\"#);\n",
            ),
            (
                "crates/foundry-api/src/lib.rs",
                "sqlx::query(\"DELETE   FROM team_memberships WHERE user_id = $1\");\n",
            ),
        ]);
        let violations = check_team_membership_one_seam(tree.path());
        assert_eq!(violations.len(), 3, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/teams.rs:2"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-services/src/teams.rs:4"),
            "letter case and line breaks do not matter to SQL; the verb's line is named: {violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-api/src/lib.rs:1"),
            "{violations:?}"
        );
    }

    #[test]
    fn a_read_a_comment_or_another_table_outside_the_store_is_not_a_write() {
        let tree = stage(&[
            ("crates/foundry-store/src/teams.rs", STORE_TEAMS),
            (
                "crates/foundry-app/src/teams.rs",
                "// sqlx::query(\"DELETE FROM team_memberships\")\n\
                 const READ: &str = \"SELECT user_id FROM team_memberships WHERE team_id = $1\";\n\
                 const OTHER: &str = \"DELETE FROM team_memberships_archive WHERE id = $1\";\n\
                 const JOIN: &str = \"UPDATE teams SET name = $1 FROM team_memberships tm WHERE tm.team_id = teams.id\";\n",
            ),
        ]);
        let violations = check_team_membership_one_seam(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    // ---- clause (b): the store's team writes have no call site in app or api src

    #[test]
    fn a_team_write_called_from_app_or_api_src_is_flagged() {
        let tree = stage(&[
            ("crates/foundry-store/src/teams.rs", STORE_TEAMS),
            (
                "crates/foundry-app/src/teams.rs",
                "fn a() {}\nlet _ = state.store.add_team_member(ws, team, user).await;\n",
            ),
            (
                "crates/foundry-api/src/lib.rs",
                "\nlet _ = store\n    .add_team_member\n    (ws, team, user);\n",
            ),
        ]);
        let violations = check_team_membership_one_seam(tree.path());
        assert_eq!(violations.len(), 2, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/teams.rs:2"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-api/src/lib.rs:3"),
            "a call split across lines is still a call: {violations:?}"
        );
    }

    #[test]
    fn a_role_change_called_from_app_src_is_flagged() {
        let tree = stage(&[
            ("crates/foundry-store/src/teams.rs", STORE_TEAMS),
            (
                "crates/foundry-app/src/teams.rs",
                "fn a() {}\n\nlet _ = state.store.set_team_role(team, user, TeamRole::Lead).await;\n",
            ),
            (
                "crates/foundry-services/src/teams.rs",
                "let changed = self.store.set_team_role(facts.team_id, user_id, role).await?;\n",
            ),
        ]);
        let violations = check_team_membership_one_seam(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/teams.rs:3")
                && violations[0].contains("`set_team_role`"),
            "{violations:?}"
        );
    }

    #[test]
    fn a_team_removal_called_from_api_src_is_flagged() {
        let tree = stage(&[
            ("crates/foundry-store/src/teams.rs", STORE_TEAMS),
            (
                "crates/foundry-api/src/teams.rs",
                "fn a() {}\nfn b() {}\n\nlet _ = state.store.remove_team_member(team, user).await;\n",
            ),
            (
                "crates/foundry-services/src/teams.rs",
                "let removed = self.store.remove_team_member(facts.team_id, user_id).await?;\n",
            ),
        ]);
        let violations = check_team_membership_one_seam(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-api/src/teams.rs:4")
                && violations[0].contains("`remove_team_member`"),
            "{violations:?}"
        );
    }

    #[test]
    fn a_team_write_called_from_services_store_or_tests_passes() {
        let tree = stage(&[
            ("crates/foundry-store/src/teams.rs", STORE_TEAMS),
            (
                "crates/foundry-services/src/teams.rs",
                "let added = self.store.add_team_member(ws, facts.team_id, user_id).await?;\n",
            ),
            (
                "crates/foundry-store/tests/team_lead_guard.rs",
                "s1.add_team_member(ws, team, tomas).await;\n",
            ),
            (
                "crates/foundry-app/tests/teams.rs",
                "store.add_team_member(ws, team, tomas).await;\n",
            ),
            (
                "crates/foundry-app/src/teams.rs",
                "// the use-case calls add_team_member( behind the policy\n\
                 let r = services.add_member_to_team(principal, slug, user_id).await;\n",
            ),
        ]);
        let violations = check_team_membership_one_seam(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_missing_crates_directory_fails_the_rule() {
        let tree = stage(&[("README.md", "nothing here\n")]);
        let violations = check_team_membership_one_seam(tree.path());
        assert!(
            !violations.is_empty(),
            "a missing crates directory must FAIL the guard, never pass it vacuously"
        );
    }

    #[test]
    fn the_shipped_tree_passes() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root")
            .to_path_buf();
        let store = std::fs::read_to_string(root.join("crates/foundry-store/src/teams.rs"))
            .expect("store teams");
        assert!(
            store.contains("INSERT INTO team_memberships"),
            "ANTI-VACUITY: the store is expected to write team_memberships"
        );
        let violations = check_team_membership_one_seam(&root);
        assert!(violations.is_empty(), "{violations:?}");
    }
}

// ---------------------------------------------------------------------------
// team-lifecycle DDD-19 — `team-name-one-source` and `team-lifecycle-one-seam`
// ---------------------------------------------------------------------------

/// The opening of every team-name refusal, quote included.
const TEAM_NAME_COPY_PREFIX: &str = "\"Team name must";

const TEAM_NAME_ONE_SOURCE: OneSourceRule = OneSourceRule {
    id: "team-name-one-source",
    copy_prefix: TEAM_NAME_COPY_PREFIX,
    home: "TeamNameError's Display in foundry-core",
    reference: "team-lifecycle DDD-19",
    seam_forbidden_in: &[],
    seam_calls_in: None,
};

/// `team-name-one-source` (team-lifecycle DDD-19): the literal prefix
/// `"Team name must` appears in no `.rs` under
/// `crates/{foundry-app,foundry-services,foundry-api,foundry-store}/src`
/// (comments and in-file `#[cfg(test)]` included) — its one production home is
/// `TeamNameError`'s `Display` in `crates/foundry-core/src`. Test trees
/// (`tests/`, the acceptance crate) may hold the expected strings.
pub(super) fn check_team_name_one_source(root: &Path) -> Vec<String> {
    scan_one_source(root, &TEAM_NAME_ONE_SOURCE)
}

/// The store's team-lifecycle writes, which no door may call: every create,
/// rename and delete goes through its `foundry-services` use-case. 02-01
/// added `delete_team_if_empty`; 04-01 added `rename_team_with_audit`.
const TEAM_LIFECYCLE_SEAMS: [&str; 3] = [
    "create_team_with_lead",
    "delete_team_if_empty",
    "rename_team_with_audit",
];

const TEAM_LIFECYCLE_ONE_SEAM: OneSeamRule = OneSeamRule {
    id: "team-lifecycle-one-seam",
    tables: &["teams", "team_lifecycle_events"],
    sql_allowed_in: &TEAM_MEMBERSHIP_SQL_ALLOWED_IN,
    sql_why: "every team create, rename and delete goes through the store, its lock and the \
              transaction that writes its audit record (team-lifecycle DDD-19)",
    seams: &TEAM_LIFECYCLE_SEAMS,
    seams_forbidden_in: &TEAM_WRITE_SEAMS_FORBIDDEN_IN,
    seam_why: "team lifecycle writes go through the foundry-services use-case, its policy and \
               its one slug mint (team-lifecycle DDD-1, DDD-19)",
    reference: "team-lifecycle DDD-19",
};

/// `team-lifecycle-one-seam` (team-lifecycle DDD-19).
///
/// (i) no SQL `INSERT INTO` / `UPDATE` / `DELETE FROM` on `teams` or
/// `team_lifecycle_events` in any `.rs` under `crates/*/src` except
/// `foundry-store` (and the acceptance harness, whose fixtures seed rows) — a
/// `teams` UPDATE joined to `team_memberships` is a `teams` write (OQ-D7).
///
/// (ii) no [`TEAM_LIFECYCLE_SEAMS`] method has a call site under
/// `crates/{foundry-app,foundry-api}/src`.
///
/// A missing `crates/`, an unreadable directory or file fails the rule.
pub(super) fn check_team_lifecycle_one_seam(root: &Path) -> Vec<String> {
    scan_one_seam(root, &TEAM_LIFECYCLE_ONE_SEAM)
}

#[cfg(test)]
mod team_name_one_source_tests {
    //! Injected-violation gold tests for `team-name-one-source` (team-lifecycle
    //! DDD-19), the `project_name_one_source_tests` idiom: a staged tree, the
    //! rule run against it, the violations named by `file:line`.

    use super::check_team_name_one_source;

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

    /// The copy's one production home, as shipped.
    const CORE_COPY: &str = "#[derive(Debug, thiserror::Error)]\npub enum TeamNameError {\n    \
        #[error(\"Team name must not be empty\")]\n    Empty,\n}\n";

    #[test]
    fn the_copy_in_foundry_core_is_its_one_home() {
        let tree = stage(&[("crates/foundry-core/src/team_name.rs", CORE_COPY)]);
        let violations = check_team_name_one_source(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_second_copy_in_any_adapter_service_or_store_crate_is_flagged() {
        let tree = stage(&[
            ("crates/foundry-core/src/team_name.rs", CORE_COPY),
            (
                "crates/foundry-app/src/teams.rs",
                "fn a() {}\nlet m = \"Team name must be unique within the workspace\";\n",
            ),
            (
                "crates/foundry-services/src/teams.rs",
                "/// Trimmed name empty -> 422 \"Team name must not be empty\".\nEmpty,\n",
            ),
            (
                "crates/foundry-api/src/lib.rs",
                "\n\nlet _ = format!(\"Team name must {}\", x);\n",
            ),
            (
                "crates/foundry-store/src/teams.rs",
                "#[cfg(test)]\nmod t { const M: &str = \"Team name must be at most 64 characters\"; }\n",
            ),
        ]);
        let violations = check_team_name_one_source(tree.path());
        assert_eq!(violations.len(), 4, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/teams.rs:2"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-services/src/teams.rs:1"),
            "a doc comment quoting the copy is a second copy too: {violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-api/src/lib.rs:3"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-store/src/teams.rs:2"),
            "an in-file test quoting the copy is flagged; assert via to_string(): {violations:?}"
        );
        assert!(
            violations
                .iter()
                .all(|v| v.starts_with("team-name-one-source: ")),
            "{violations:?}"
        );
    }

    #[test]
    fn expected_strings_in_the_acceptance_suite_and_crate_tests_are_not_flagged() {
        let tree = stage(&[
            ("crates/foundry-core/src/team_name.rs", CORE_COPY),
            (
                "crates/foundry-acceptance/src/steps/feature_team_lifecycle.rs",
                "let m = \"Team name must not be empty\";\n",
            ),
            (
                "crates/foundry-core/tests/team_name.rs",
                "assert_eq!(m, \"Team name must be at most 64 characters\");\n",
            ),
            (
                "crates/foundry-app/tests/teams.rs",
                "let _ = \"Team name must be unique within the workspace\";\n",
            ),
        ]);
        let violations = check_team_name_one_source(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn the_project_and_workspace_copy_are_not_this_rules_business() {
        let tree = stage(&[
            ("crates/foundry-core/src/team_name.rs", CORE_COPY),
            (
                "crates/foundry-app/src/teams.rs",
                "let a = \"Project name must not be empty\";\nlet b = \"Workspace name must not be empty\";\nlet c = \"Team names are listed here\";\n",
            ),
        ]);
        let violations = check_team_name_one_source(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_missing_crates_directory_fails_the_rule() {
        let tree = stage(&[("README.md", "nothing here\n")]);
        let violations = check_team_name_one_source(tree.path());
        assert!(
            !violations.is_empty(),
            "a missing crates directory must FAIL the guard, never pass it vacuously"
        );
    }

    #[test]
    fn the_shipped_tree_passes() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root")
            .to_path_buf();
        let core = std::fs::read_to_string(root.join("crates/foundry-core/src/team_name.rs"))
            .expect("core team_name");
        assert!(
            core.contains("\"Team name must"),
            "ANTI-VACUITY: foundry-core is expected to state the copy"
        );
        let violations = check_team_name_one_source(&root);
        assert!(violations.is_empty(), "{violations:?}");
    }
}

#[cfg(test)]
mod team_lifecycle_one_seam_tests {
    //! Injected-violation gold tests for `team-lifecycle-one-seam` (team-lifecycle
    //! DDD-19), the `team_membership_one_seam_tests` idiom: a staged tree, the
    //! rule run against it, the violations named by `file:line`.

    use super::{check_team_lifecycle_one_seam, check_team_membership_one_seam};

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

    /// The store's own writes, as shipped: the one place SQL may write the tables.
    const STORE_TEAMS: &str = "pub async fn create_team_with_lead(&self) {\n    \
        sqlx::query(\"INSERT INTO teams (id, workspace_id, name, slug) VALUES ($1, $2, $3, $4)\");\n    \
        sqlx::query(\"INSERT INTO team_lifecycle_events (id, kind) VALUES ($1, 'created')\");\n}\n";

    // ---- clause (i): SQL writing teams / team_lifecycle_events lives only in foundry-store/src

    #[test]
    fn a_team_write_in_store_src_acceptance_or_tests_passes() {
        let tree = stage(&[
            ("crates/foundry-store/src/teams.rs", STORE_TEAMS),
            (
                "crates/foundry-store/src/lib.rs",
                "sqlx::query(\"UPDATE teams SET name = $1 WHERE id = $2\");\n",
            ),
            (
                "crates/foundry-acceptance/src/steps/feature_x.rs",
                "sqlx::query(\"INSERT INTO teams (id, workspace_id, name, slug) VALUES ($1, $2, 'Core', 'core')\");\n",
            ),
            (
                "crates/foundry-acceptance/src/support/team_lifecycle.rs",
                "sqlx::query(\"DELETE FROM team_lifecycle_events\");\n",
            ),
            (
                "crates/foundry-store/tests/team_delete.rs",
                "sqlx::query(\"DELETE FROM teams WHERE id = $1\");\n",
            ),
            (
                "crates/foundry-services/tests/team_lifecycle_use_cases.rs",
                "sqlx::query(\"DELETE FROM teams WHERE workspace_id = $1\");\n",
            ),
        ]);
        let violations = check_team_lifecycle_one_seam(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_team_write_in_any_other_crates_src_is_flagged() {
        let tree = stage(&[
            ("crates/foundry-store/src/teams.rs", STORE_TEAMS),
            (
                "crates/foundry-app/src/teams.rs",
                "fn a() {}\nsqlx::query(\"INSERT INTO teams (id, workspace_id, name, slug) VALUES ($1, $2, $3, $4)\");\n",
            ),
            (
                "crates/foundry-services/src/teams.rs",
                "\n\nlet _ = sqlx::query(r#\"\n    update\n    Teams SET name = 'x'\"#);\n",
            ),
            (
                "crates/foundry-api/src/lib.rs",
                "sqlx::query(\"DELETE   FROM teams WHERE id = $1\");\n",
            ),
            (
                "crates/foundry-realtime/src/lib.rs",
                "fn a() {}\nfn b() {}\nsqlx::query(\"INSERT INTO team_lifecycle_events (id) VALUES ($1)\");\n",
            ),
        ]);
        let violations = check_team_lifecycle_one_seam(tree.path());
        assert_eq!(violations.len(), 4, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/teams.rs:2"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-services/src/teams.rs:4"),
            "letter case and line breaks do not matter to SQL; the verb's line is named: {violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-api/src/lib.rs:1"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-realtime/src/lib.rs:3")
                && violations
                    .iter()
                    .any(|v| v.contains("team_lifecycle_events")),
            "the audit table is guarded too: {violations:?}"
        );
        assert!(
            violations
                .iter()
                .all(|v| v.starts_with("team-lifecycle-one-seam: ")),
            "{violations:?}"
        );
    }

    /// OQ-D7: team-membership-one-seam's own counter-example — a `teams` UPDATE
    /// joined to `team_memberships` — is not a membership write, but it IS a
    /// `teams` write, so in app src it is this rule's positive case.
    #[test]
    fn the_team_membership_join_example_is_a_teams_write_outside_the_store() {
        let tree = stage(&[
            ("crates/foundry-store/src/teams.rs", STORE_TEAMS),
            (
                "crates/foundry-app/src/teams.rs",
                "fn a() {}\n\
                 const JOIN: &str = \"UPDATE teams SET name = $1 FROM team_memberships tm WHERE tm.team_id = teams.id\";\n",
            ),
        ]);
        let violations = check_team_lifecycle_one_seam(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/teams.rs:2")
                && violations[0].contains("writes teams"),
            "{violations:?}"
        );
        let membership = check_team_membership_one_seam(tree.path());
        assert!(
            membership.is_empty(),
            "the JOIN stays a non-violation of team-membership-one-seam: {membership:?}"
        );
    }

    #[test]
    fn a_read_a_comment_or_another_table_outside_the_store_is_not_a_team_write() {
        let tree = stage(&[
            ("crates/foundry-store/src/teams.rs", STORE_TEAMS),
            (
                "crates/foundry-app/src/teams.rs",
                "// sqlx::query(\"DELETE FROM teams\")\n\
                 const READ: &str = \"SELECT id FROM teams WHERE slug = $1\";\n\
                 const OTHER: &str = \"DELETE FROM teams_archive WHERE id = $1\";\n\
                 const EVENTS: &str = \"SELECT kind FROM team_lifecycle_events\";\n\
                 const PROJECTS: &str = \"UPDATE projects SET team_id = teams.id FROM teams\";\n",
            ),
        ]);
        let violations = check_team_lifecycle_one_seam(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    // ---- clause (ii): the store's team-lifecycle writes have no call site in app or api src

    #[test]
    fn a_team_lifecycle_write_called_from_app_or_api_src_is_flagged() {
        let tree = stage(&[
            ("crates/foundry-store/src/teams.rs", STORE_TEAMS),
            (
                "crates/foundry-app/src/teams.rs",
                "fn a() {}\nlet _ = state.store.create_team_with_lead(ws, name, slug, actor).await;\n",
            ),
            (
                "crates/foundry-api/src/lib.rs",
                "\nlet _ = store\n    .create_team_with_lead\n    (ws, name, slug, actor);\n",
            ),
        ]);
        let violations = check_team_lifecycle_one_seam(tree.path());
        assert_eq!(violations.len(), 2, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/teams.rs:2")
                && violations[0].contains("`create_team_with_lead`"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-api/src/lib.rs:3"),
            "a call split across lines is still a call: {violations:?}"
        );
    }

    /// 02-01: the guarded delete is a seam too — a door calling it directly
    /// skips the `Administer` policy (ADR-TEAM-LIFECYCLE-002 decision 7).
    #[test]
    fn a_team_delete_called_from_app_or_api_src_is_flagged() {
        let tree = stage(&[
            ("crates/foundry-store/src/teams.rs", STORE_TEAMS),
            (
                "crates/foundry-app/src/teams.rs",
                "fn a() {}\nlet _ = state.store.delete_team_if_empty(ws, team, actor).await;\n",
            ),
            (
                "crates/foundry-services/src/teams.rs",
                "let outcome = store.delete_team_if_empty(ws, team, actor).await?;\n",
            ),
        ]);
        let violations = check_team_lifecycle_one_seam(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/teams.rs:2")
                && violations[0].contains("`delete_team_if_empty`"),
            "{violations:?}"
        );
    }

    /// 04-01: the audited rename is a seam too — a door calling it directly
    /// skips the `Manage` policy and the name rule (ADR-TEAM-LIFECYCLE-003).
    #[test]
    fn a_team_rename_called_from_app_or_api_src_is_flagged() {
        let tree = stage(&[
            ("crates/foundry-store/src/teams.rs", STORE_TEAMS),
            (
                "crates/foundry-app/src/teams.rs",
                "fn a() {}\nlet _ = state.store.rename_team_with_audit(ws, team, actor, name).await;\n",
            ),
            (
                "crates/foundry-services/src/teams.rs",
                "let outcome = store.rename_team_with_audit(ws, team, actor, name).await?;\n",
            ),
        ]);
        let violations = check_team_lifecycle_one_seam(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/teams.rs:2")
                && violations[0].contains("`rename_team_with_audit`"),
            "{violations:?}"
        );
    }

    #[test]
    fn a_team_lifecycle_write_called_from_services_store_or_tests_passes() {
        let tree = stage(&[
            ("crates/foundry-store/src/teams.rs", STORE_TEAMS),
            (
                "crates/foundry-services/src/teams.rs",
                "let created = self.store.create_team_with_lead(ws, &name, &slug, actor).await?;\n",
            ),
            (
                "crates/foundry-store/tests/team_create.rs",
                "store.create_team_with_lead(ws, &name, &slug, actor).await;\n",
            ),
            (
                "crates/foundry-app/tests/teams.rs",
                "store.create_team_with_lead(ws, &name, &slug, actor).await;\n",
            ),
            (
                "crates/foundry-app/src/teams.rs",
                "// the use-case calls create_team_with_lead( behind the policy\n\
                 let r = services.create_team(&principal, &typed).await;\n",
            ),
        ]);
        let violations = check_team_lifecycle_one_seam(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_missing_crates_directory_fails_the_rule() {
        let tree = stage(&[("README.md", "nothing here\n")]);
        let violations = check_team_lifecycle_one_seam(tree.path());
        assert!(
            !violations.is_empty(),
            "a missing crates directory must FAIL the guard, never pass it vacuously"
        );
    }

    #[test]
    fn the_shipped_tree_passes() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root")
            .to_path_buf();
        let store = std::fs::read_to_string(root.join("crates/foundry-store/src/teams.rs"))
            .expect("store teams");
        assert!(
            store.contains("INSERT INTO teams"),
            "ANTI-VACUITY: the store is expected to write teams"
        );
        let services = std::fs::read_to_string(root.join("crates/foundry-services/src/teams.rs"))
            .expect("services teams");
        assert!(
            services.contains("create_team_with_lead("),
            "ANTI-VACUITY: the services use-case is expected to call the store's create"
        );
        let violations = check_team_lifecycle_one_seam(&root);
        assert!(violations.is_empty(), "{violations:?}");
    }
}
