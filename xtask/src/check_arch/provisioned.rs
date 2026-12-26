//! check-arch rules: users.provisioned_at is never rewritten outside migration 0017 (D9).

use super::*;
use std::path::{Path, PathBuf};

/// The one migration allowed to UPDATE `users.provisioned_at`: its OD-14
/// backfill marks pre-existing password-less accounts at their `created_at`.
const PROVISIONED_MARKER_BACKFILL: &str =
    "crates/foundry-store/migrations/0017_users_provisioned_at.sql";

/// keycloak-sso D9 / DDD-27 / OQ-8 — the provisioned marker is permanent.
/// `users.provisioned_at` is written by exactly one INSERT
/// (`Store::provision_federated_member`) and by migration 0017's backfill;
/// nothing clears or rewrites it. Every `.rs` under `crates/` (except each
/// crate's `tests/`, where store tests seed rows directly) and every
/// `crates/*/migrations/*.sql` is globbed — never hand-listed — and any SQL
/// `UPDATE … SET … provisioned_at = …` is flagged, case-insensitively and
/// across line breaks within one Rust string literal or one SQL statement.
/// Rust and SQL comments are stripped first, so a commented-out statement
/// cannot decide the verdict. An unreadable directory fails the rule.
pub(super) fn check_provisioned_marker_is_never_rewritten(root: &Path) -> Vec<String> {
    let crates_dir = root.join("crates");
    let Ok(entries) = std::fs::read_dir(&crates_dir) else {
        return vec![format!(
            "provisioned-marker: cannot list {} — no crate could be checked for an UPDATE of \
             users.provisioned_at. D9: the provisioned marker is permanent.",
            crates_dir.display()
        )];
    };
    let mut crate_dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    crate_dirs.sort();

    let mut violations = Vec::new();
    for crate_dir in crate_dirs {
        let tests_dir = crate_dir.join("tests");
        let (sources, unreadable) = files_under(&crate_dir, "rs", &|dir| dir == tests_dir);
        let migrations_dir = crate_dir.join("migrations");
        let (migrations, unlisted) = if migrations_dir.is_dir() {
            // `*.sql` directly inside `migrations/` — no descent.
            files_under(&migrations_dir, "sql", &|_| true)
        } else {
            (Vec::new(), Vec::new())
        };
        for dir in unreadable.iter().chain(&unlisted) {
            violations.push(format!(
                "provisioned-marker: cannot list {} — it could not be checked for an UPDATE of \
                 users.provisioned_at (D9).",
                rel(root, dir)
            ));
        }
        for file in sources.iter().chain(&migrations) {
            if rel(root, file) == PROVISIONED_MARKER_BACKFILL {
                continue;
            }
            violations.extend(provisioned_marker_violations_in(root, file));
        }
    }
    violations
}

/// The D9 violations in one file, each naming `file:line`.
fn provisioned_marker_violations_in(root: &Path, file: &Path) -> Vec<String> {
    let Ok(source) = std::fs::read_to_string(file) else {
        return vec![format!(
            "provisioned-marker: cannot read {} — it could not be checked for an UPDATE of \
             users.provisioned_at (D9).",
            rel(root, file)
        )];
    };
    let sql_texts: Vec<(usize, String)> = if file.extension().is_some_and(|e| e == "sql") {
        vec![(1, source)]
    } else {
        rust_string_literals(&source)
    };
    sql_texts
        .iter()
        .flat_map(|(first_line, sql)| {
            provisioned_at_assignments(sql)
                .into_iter()
                .map(move |offset| first_line + offset)
        })
        .map(|line| {
            format!(
                "provisioned-marker: {}:{} UPDATEs users.provisioned_at. D9: the provisioned \
                 marker is permanent — only the provisioning INSERT \
                 (`Store::provision_federated_member`) writes it, and only migration 0017's \
                 backfill may UPDATE it (DDD-27).",
                rel(root, file),
                line
            )
        })
        .collect()
}

/// The 0-based line offsets, within `sql`, of every assignment to
/// `provisioned_at` in an `UPDATE … SET` clause — `provisioned_at = …` or a
/// `(…, provisioned_at, …) = (…)` row assignment. SQL comments are stripped
/// first and each `;`-separated statement is matched whole, so the clause may
/// span lines. The clause ends at WHERE / FROM / RETURNING, which keeps a
/// `WHERE provisioned_at = $1` filter and every SELECT out of scope.
fn provisioned_at_assignments(sql: &str) -> Vec<usize> {
    let code = strip_sql_comments(sql).to_ascii_lowercase();
    let mut offsets = Vec::new();
    let mut statement_start = 0;
    for statement in code.split(';') {
        let mut from = 0;
        while let Some(update) = find_sql_word(statement, "update", from) {
            from = update + "update".len();
            let Some(set) = find_sql_word(statement, "set", from) else {
                break;
            };
            let clause_start = set + "set".len();
            let clause_end = ["where", "from", "returning"]
                .iter()
                .filter_map(|word| find_sql_word(statement, word, clause_start))
                .min()
                .unwrap_or(statement.len());
            let clause = &statement[clause_start..clause_end];
            let mut at = 0;
            while let Some(column) = find_sql_word(clause, "provisioned_at", at) {
                at = column + "provisioned_at".len();
                if is_assignment_target(clause, column, at) {
                    let offset = statement_start + clause_start + column;
                    offsets.push(code[..offset].matches('\n').count());
                }
            }
        }
        statement_start += statement.len() + 1;
    }
    offsets.dedup();
    offsets
}

/// True when the column word spanning `start..end` in a SET clause is assigned:
/// followed by `=`, or inside a parenthesised column list followed by `=`.
fn is_assignment_target(clause: &str, start: usize, end: usize) -> bool {
    let assigns = |rest: &str| {
        let rest = rest.trim_start();
        rest.starts_with('=') && !rest.starts_with("==")
    };
    if assigns(&clause[end..]) {
        return true;
    }
    let opened = clause[..start].rfind('(');
    let closed_before = clause[..start].rfind(')');
    match (opened, clause[end..].find(')')) {
        (Some(open), Some(close)) if closed_before.is_none_or(|c| c < open) => {
            assigns(&clause[end + close + 1..])
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    //! Split out of `check_arch::tests`,
    //! which keeps the fixtures these tests share.
    use super::*;
    use crate::check_arch::tests::stage;

    // ---- keycloak-sso D9 / OQ-8: nothing UPDATEs users.provisioned_at ------

    const MIGRATION_0017: &str = "crates/foundry-store/migrations/0017_users_provisioned_at.sql";

    fn assert_flagged_at(violations: &[String], location: &str) {
        assert!(
            violations
                .iter()
                .any(|v| v.contains(location) && v.contains("D9")),
            "expected a D9 violation naming {location}: {violations:?}"
        );
    }

    #[test]
    fn an_update_clearing_the_marker_in_a_rust_string_is_flagged() {
        let tree = stage(&[
            (
                "crates/foundry-store/src/lib.rs",
                "fn a() {}\n\nlet _ = sqlx::query(\"UPDATE users SET provisioned_at = NULL WHERE id = $1\");\n",
            ),
            (
                "crates/foundry-services/src/deep/nested/reset.rs",
                "const Q: &str = \"update users set Provisioned_At = null where id = $1\";\n",
            ),
        ]);
        let violations = check_provisioned_marker_is_never_rewritten(tree.path());
        assert_eq!(violations.len(), 2, "{violations:?}");
        assert_flagged_at(&violations, "crates/foundry-store/src/lib.rs:3");
        assert_flagged_at(
            &violations,
            "crates/foundry-services/src/deep/nested/reset.rs:1",
        );
    }

    #[test]
    fn a_multi_line_update_that_also_clears_the_marker_is_flagged() {
        let tree = stage(&[
            (
                "crates/foundry-store/src/lib.rs",
                "let _ = sqlx::query(\n    \"UPDATE users\n SET password_hash = $1, provisioned_at = NULL\n WHERE id = $2\",\n);\n",
            ),
            (
                "crates/foundry-store/src/raw.rs",
                "let _ = sqlx::query(r#\"UPDATE users\n   SET (display_name, provisioned_at) = ($1, NULL)\n WHERE id = $2\"#);\n",
            ),
        ]);
        let violations = check_provisioned_marker_is_never_rewritten(tree.path());
        assert_eq!(violations.len(), 2, "{violations:?}");
        assert_flagged_at(&violations, "crates/foundry-store/src/lib.rs:3");
        assert_flagged_at(&violations, "crates/foundry-store/src/raw.rs:2");
    }

    #[test]
    fn the_same_update_inside_a_comment_is_not_flagged() {
        let tree = stage(&[(
            "crates/foundry-store/src/lib.rs",
            "// sqlx::query(\"UPDATE users\n// SET password_hash = $1, provisioned_at = NULL\")\n\
             /* legacy: sqlx::query(\"UPDATE users SET provisioned_at = NULL\") */\n\
             let _ = sqlx::query(\"UPDATE users SET password_hash = $1 -- , provisioned_at = NULL\n WHERE id = $2\");\n",
        )]);
        let violations = check_provisioned_marker_is_never_rewritten(tree.path());
        assert_eq!(violations.len(), 0, "{violations:?}");
    }

    #[test]
    fn a_new_migration_that_updates_the_marker_is_flagged_but_0017s_backfill_is_not() {
        let backfill = std::fs::read_to_string(workspace_root().join(MIGRATION_0017))
            .expect("read shipped migration 0017");
        assert!(
            backfill.contains("SET provisioned_at = created_at"),
            "ANTI-VACUITY: 0017 is expected to carry the sanctioned backfill UPDATE"
        );
        let tree = stage(&[
            (MIGRATION_0017, &backfill),
            (
                "crates/foundry-store/migrations/0018_reset_provenance.sql",
                "-- clear the marker on reset\n\
                 /* UPDATE users SET provisioned_at = NULL; */\n\
                 UPDATE users\n   SET provisioned_at = NULL\n WHERE password_hash IS NOT NULL;\n",
            ),
        ]);
        let violations = check_provisioned_marker_is_never_rewritten(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert_flagged_at(
            &violations,
            "crates/foundry-store/migrations/0018_reset_provenance.sql:4",
        );
    }

    #[test]
    fn writing_the_marker_on_insert_and_reading_it_are_not_flagged() {
        let tree = stage(&[(
            "crates/foundry-store/src/lib.rs",
            "let _ = sqlx::query_as(\n\
             \"INSERT INTO users (id, email_lower, password_hash,\n\
                                 provisioned_at)\n\
                   VALUES ($1, $2, NULL, $3)\n\
              ON CONFLICT (email_lower) DO NOTHING\n\
                RETURNING id\",\n);\n\
             const READ: &str = \"SELECT (provisioned_at IS NOT NULL OR password_hash IS NULL) AS provisioned FROM users\";\n\
             const OTHER: &str = \"UPDATE users SET display_name = $1 WHERE provisioned_at = $2\";\n",
        )]);
        let violations = check_provisioned_marker_is_never_rewritten(tree.path());
        assert_eq!(violations.len(), 0, "{violations:?}");
    }

    #[test]
    fn integration_tests_may_seed_the_marker_directly() {
        let tree = stage(&[(
            "crates/foundry-store/tests/users_provisioned_at.rs",
            "sqlx::query(\"UPDATE users SET provisioned_at = $2 WHERE id = $1\");\n",
        )]);
        let violations = check_provisioned_marker_is_never_rewritten(tree.path());
        assert_eq!(violations.len(), 0, "{violations:?}");
    }

    #[test]
    fn a_missing_crates_directory_is_flagged() {
        let tree = stage(&[("README.md", "nothing here\n")]);
        let violations = check_provisioned_marker_is_never_rewritten(tree.path());
        assert_eq!(
            violations.len(),
            1,
            "a missing crates directory must FAIL the guard, never pass it vacuously: {violations:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_source_directory_is_flagged() {
        use std::os::unix::fs::PermissionsExt;
        let tree = stage(&[("crates/foundry-store/src/locked/lib.rs", "fn a() {}\n")]);
        let locked = tree.path().join("crates/foundry-store/src/locked");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000))
            .expect("lock dir");
        // Root (an `act` container, a root CI image) reads a 0o000 directory
        // anyway, so the unreadable state cannot be built here.
        if std::fs::read_dir(&locked).is_ok() {
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755))
                .expect("unlock dir");
            eprintln!("skipped: this user can read a 0o000 directory (running as root)");
            return;
        }
        let violations = check_provisioned_marker_is_never_rewritten(tree.path());
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755))
            .expect("unlock dir");
        assert_eq!(
            violations.len(),
            1,
            "an unreadable directory must FAIL the guard: {violations:?}"
        );
    }

    #[test]
    fn the_shipped_tree_writes_the_marker_only_where_sanctioned() {
        let root = workspace_root();
        let store = std::fs::read_to_string(root.join("crates/foundry-store/src/lib.rs"))
            .expect("read shipped store");
        assert!(
            store.contains("provisioned_at"),
            "ANTI-VACUITY: the store is expected to name provisioned_at"
        );
        let violations = check_provisioned_marker_is_never_rewritten(&root);
        assert_eq!(violations.len(), 0, "{violations:?}");
    }
}
