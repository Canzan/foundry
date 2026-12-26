//! check-arch rules: project-lifecycle-live-reads, project-lifecycle-one-seam.

mod write_guard;

use super::*;
use std::path::{Path, PathBuf};
pub(super) use write_guard::check_project_lifecycle_write_guard;

// ---------------------------------------------------------------------------
// project-lifecycle DDD-22 — `project-lifecycle-live-reads` (rule 1),
// `project-lifecycle-write-guard` (rule 2), `project-lifecycle-one-seam`
// (rule 3). All three are registered in `source_violations()`; the gold tests
// below pin each against a staged tree and against the shipped tree.
// ---------------------------------------------------------------------------

/// `project-lifecycle-live-reads` (ADR-PROJECT-LIFECYCLE-001 decision 7).
///
/// Scans every `.rs` under `crates/*/src` except `crates/foundry-acceptance`
/// and `crates/foundry-store/src/project_lifecycle.rs`. In every Rust string
/// literal (normal or raw, multi-line) that holds an SQL statement, the table
/// name `projects` is a violation in any form — bare, quoted, `public.`-qualified,
/// after `FROM` / `JOIN` / `UPDATE`, in a comma join, after a line break, in a
/// sub-select — except `INSERT INTO projects`. A literal holding no statement
/// verb is still SQL where `projects` stands right after `FROM` or `JOIN` (a
/// fragment such as `" FROM projects p"`), while English copy ("a team with
/// projects") stays clear. The literal pieces of every `concat!` / `format!`
/// call are also read joined as one template (rule 2's [`macro_template`]), a
/// violation found only in the join named at the macro's line.
/// `live_projects` and `project_lifecycle_events` never match; comments are not
/// scanned. An exact
/// `"projects"` literal outside the module is a violation too, except in the
/// four reviewed items named by file and enclosing item: `foundry-store`
/// `lib.rs` const `TENANT_TABLES`, `verify_export.rs` const
/// `DIRECT_WORKSPACE_ID_TABLES`, `name_rule_legacy_seam.rs` fn
/// `NameRuleTable::table`, `foundry-app` `admin_cli.rs` const
/// `KNOWN_FOUNDRY_TABLES`.
///
/// Contract the gold tests pin: every violation starts
/// `project-lifecycle-live-reads: ` and names `file:line`, the line on which the
/// offending `projects` (or the exact literal) stands. A missing `crates/` fails
/// the rule.
pub(super) fn check_project_lifecycle_live_reads(root: &Path) -> Vec<String> {
    let crates_dir = root.join("crates");
    let Ok(entries) = std::fs::read_dir(&crates_dir) else {
        return vec![format!(
            "{LIVE_READS_ID}: cannot list {} — no crate could be checked for a read of the \
             projects base table ({LIVE_READS_REFERENCE}).",
            crates_dir.display()
        )];
    };
    let mut crate_dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("src").is_dir())
        .filter(|path| !path.ends_with(LIVE_READS_SKIPPED_CRATE))
        .collect();
    crate_dirs.sort();

    let mut violations = Vec::new();
    for crate_dir in crate_dirs {
        let (sources, unreadable) = files_under(&crate_dir.join("src"), "rs", &|_| false);
        violations.extend(unreadable.iter().map(|dir| {
            format!(
                "{LIVE_READS_ID}: cannot list {} ({LIVE_READS_REFERENCE}).",
                rel(root, dir)
            )
        }));
        for file in sources {
            let file_rel = rel(root, &file);
            if file_rel == LIVE_READS_MODULE {
                continue;
            }
            match std::fs::read_to_string(&file) {
                Ok(contents) => violations.extend(live_reads_violations_in(&file_rel, &contents)),
                Err(_) => violations.push(format!(
                    "{LIVE_READS_ID}: cannot read {file_rel} ({LIVE_READS_REFERENCE})."
                )),
            }
        }
    }
    violations
}

const LIVE_READS_ID: &str = "project-lifecycle-live-reads";
const LIVE_READS_MODULE: &str = "crates/foundry-store/src/project_lifecycle.rs";
const LIVE_READS_SKIPPED_CRATE: &str = "foundry-acceptance";
const LIVE_READS_TABLE: &str = "projects";
const LIVE_READS_REFERENCE: &str = "ADR-PROJECT-LIFECYCLE-001: outside \
     crates/foundry-store/src/project_lifecycle.rs, read projects through the live_projects view";

/// The four reviewed items that may hold an exact `"projects"` literal, each
/// named by file and by its enclosing item path (never by line).
const LIVE_READS_EXEMPT_ITEMS: [(&str, &[(&str, &str)]); 4] = [
    (
        "crates/foundry-store/src/lib.rs",
        &[("const", "TENANT_TABLES")],
    ),
    (
        "crates/foundry-store/src/verify_export.rs",
        &[("const", "DIRECT_WORKSPACE_ID_TABLES")],
    ),
    (
        "crates/foundry-store/src/name_rule_legacy_seam.rs",
        &[("impl", "NameRuleTable"), ("fn", "table")],
    ),
    (
        "crates/foundry-app/src/admin_cli.rs",
        &[("const", "KNOWN_FOUNDRY_TABLES")],
    ),
];

/// The rule-1 violations in one file (`file_rel` is root-relative): every SQL
/// literal naming the projects table other than as an `INSERT INTO` target,
/// and every exact `"projects"` literal outside the file's exempt items.
fn live_reads_violations_in(file_rel: &str, contents: &str) -> Vec<String> {
    let source = RustSource::scan(contents);
    let exempt_spans: Vec<(usize, usize)> = LIVE_READS_EXEMPT_ITEMS
        .iter()
        .filter(|(file, _)| *file == file_rel)
        .flat_map(|(_, path)| item_spans(&source.code, path))
        .collect();
    let mut violations = Vec::new();
    for literal in &source.literals {
        if literal.text == LIVE_READS_TABLE {
            if !exempt_spans
                .iter()
                .any(|&(start, end)| start <= literal.start && literal.end <= end)
            {
                violations.push(format!(
                    "{LIVE_READS_ID}: {file_rel}:{} holds the exact literal \"projects\" outside \
                     the four reviewed exempt items ({LIVE_READS_REFERENCE}).",
                    literal.line
                ));
            }
            continue;
        }
        violations.extend(
            projects_reads_in(&literal.text)
                .into_iter()
                .map(|offset| live_reads_violation(file_rel, literal.line + offset)),
        );
    }
    for call in macro_calls(&source) {
        let flagged_piece = call
            .parts
            .iter()
            .any(|part| part.text == LIVE_READS_TABLE || !projects_reads_in(&part.text).is_empty());
        if !flagged_piece {
            violations.extend(
                projects_reads_in(&call.joined)
                    .into_iter()
                    .map(|_| live_reads_violation(file_rel, call.line)),
            );
        }
    }
    violations
}

fn live_reads_violation(file_rel: &str, line: usize) -> String {
    format!(
        "{LIVE_READS_ID}: {file_rel}:{line} names the projects base table in SQL \
         ({LIVE_READS_REFERENCE})."
    )
}

/// The 0-based line offsets, within one literal, of every mention of the
/// `projects` table in SQL, in any lexical form, that is not an
/// `INSERT INTO projects` target. In a literal holding no SQL statement only a
/// `projects` standing right after `FROM` / `JOIN` is SQL.
fn projects_reads_in(text: &str) -> Vec<usize> {
    let code = strip_sql_comments(&unqualified_sql(text));
    let statement = holds_sql_statement(&code);
    let mut offsets = Vec::new();
    let mut from = 0;
    while let Some(at) = find_sql_word(&code, LIVE_READS_TABLE, from) {
        from = at + LIVE_READS_TABLE.len();
        let in_sql = statement || follows_from_or_join(&code, at);
        if in_sql && sql_write_targeting(&code, at).is_none_or(|write| write.verb != "insert") {
            offsets.push(code[..at].matches('\n').count());
        }
    }
    offsets
}

/// The word just before `at` in lowercased `code` is `from` or `join`.
fn follows_from_or_join(code: &str, at: usize) -> bool {
    matches!(
        code[..at].split_whitespace().next_back(),
        Some("from" | "join")
    )
}

/// True when lowercased `code` holds the shape of an SQL statement: `SELECT`,
/// `INSERT INTO`, `UPDATE … SET`, `DELETE FROM` or `TRUNCATE`. Stricter than
/// [`is_sql`] on purpose: rule 1 reads every crate, whose user-facing copy says
/// "a team with projects" or "soft delete:", and a bare `WITH` or `DELETE` in
/// prose is not a query (a CTE always holds one of the shapes above).
pub(super) fn holds_sql_statement(code: &str) -> bool {
    let followed_by = |verb: &str, next: &str| {
        let mut from = 0;
        while let Some(at) = find_sql_word(code, verb, from) {
            from = at + verb.len();
            if code[from..].split_whitespace().next() == Some(next) {
                return true;
            }
        }
        false
    };
    find_sql_word(code, "select", 0).is_some()
        || find_sql_word(code, "truncate", 0).is_some()
        || followed_by("insert", "into")
        || followed_by("delete", "from")
        || find_sql_word(code, "update", 0)
            .is_some_and(|at| find_sql_word(code, "set", at).is_some())
}

/// The `[start, end)` spans in `code` (a [`RustSource::code`]) of the item at
/// `path`, each step a `(keyword, name)` nested inside the previous step's
/// span: a `const` / `static` runs to the `;` ending its value, a `fn` /
/// `impl` to its closing brace.
fn item_spans(code: &str, path: &[(&str, &str)]) -> Vec<(usize, usize)> {
    path.iter()
        .fold(vec![(0, code.len())], |spans, &(keyword, name)| {
            spans
                .into_iter()
                .flat_map(|(start, end)| items_within(code, start, end, keyword, name))
                .collect()
        })
}

/// The spans of every `keyword name` item declared within `code[start..end]`.
fn items_within(
    code: &str,
    start: usize,
    end: usize,
    keyword: &str,
    name: &str,
) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut from = start;
    while let Some(at) = find_sql_word(code, name, from).filter(|&at| at < end) {
        from = at + name.len();
        if code[..at].split_whitespace().next_back() != Some(keyword) {
            continue;
        }
        let item_end = if matches!(keyword, "const" | "static") {
            code[from..end].find('=').and_then(|eq| {
                code[from + eq..end]
                    .find(';')
                    .map(|semi| from + eq + semi + 1)
            })
        } else {
            code[from..end]
                .find('{')
                .and_then(|open| matching_brace(code.as_bytes(), from + open))
                .map(|close| close + 1)
        };
        if let Some(item_end) = item_end.filter(|&e| e <= end) {
            spans.push((at, item_end));
        }
    }
    spans
}

/// The store's project-lifecycle writes, which no door may call: each goes
/// through its `foundry-services` use-case: the audited rename, the soft
/// delete and the operator's restore.
const PROJECT_LIFECYCLE_SEAMS: [&str; 3] = [
    "rename_project_with_audit",
    "soft_delete_project",
    "restore_deleted_project",
];

const PROJECT_LIFECYCLE_ONE_SEAM: OneSeamRule = OneSeamRule {
    id: "project-lifecycle-one-seam",
    tables: &["projects", "live_projects", "project_lifecycle_events"],
    sql_allowed_in: &TEAM_MEMBERSHIP_SQL_ALLOWED_IN,
    sql_why: "every project write goes through the store, its lock and the transaction that \
              writes its lifecycle record (project-lifecycle DDD-22)",
    seams: &PROJECT_LIFECYCLE_SEAMS,
    seams_forbidden_in: &TEAM_WRITE_SEAMS_FORBIDDEN_IN,
    seam_why: "project lifecycle writes go through the foundry-services use-case and its \
               policy (project-lifecycle DDD-10, DDD-22)",
    reference: "project-lifecycle DDD-22",
};

/// `project-lifecycle-one-seam` (project-lifecycle DDD-22 rule 3).
///
/// (i) no SQL `INSERT INTO` / `UPDATE` / `DELETE FROM` on `projects`,
/// `live_projects` or `project_lifecycle_events` in any `.rs` under
/// `crates/*/src` except `foundry-store` (and the acceptance harness, whose
/// fixtures seed rows).
///
/// (ii) no [`PROJECT_LIFECYCLE_SEAMS`] method has a call site under
/// `crates/{foundry-app,foundry-api}/src`.
///
/// A missing `crates/`, an unreadable directory or file fails the rule.
pub(super) fn check_project_lifecycle_one_seam(root: &Path) -> Vec<String> {
    scan_one_seam(root, &PROJECT_LIFECYCLE_ONE_SEAM)
}

#[cfg(test)]
mod project_lifecycle_check_arch_tests {
    //! Injected-violation gold tests for the three project-lifecycle rules
    //! (DESIGN [REF] check-arch Rules, DDD-22), the `team_lifecycle_one_seam_tests`
    //! idiom: a staged tree, the rule run against it, the violations named.

    use super::{check_project_lifecycle_live_reads, check_project_lifecycle_one_seam};

    pub(super) const STORE_LIB: &str = "crates/foundry-store/src/lib.rs";
    pub(super) const MODULE: &str = "crates/foundry-store/src/project_lifecycle.rs";
    const VERIFY_EXPORT: &str = "crates/foundry-store/src/verify_export.rs";
    pub(super) const LEGACY_SEAM: &str = "crates/foundry-store/src/name_rule_legacy_seam.rs";
    const ADMIN_CLI: &str = "crates/foundry-app/src/admin_cli.rs";

    pub(super) fn stage(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        for (rel_path, body) in files {
            let path = dir.path().join(rel_path);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
            std::fs::write(&path, body).expect("write fixture");
        }
        dir
    }

    pub(super) fn flagged_at(violations: &[String], location: &str) -> bool {
        violations.iter().any(|v| v.contains(location))
    }

    pub(super) fn shipped_root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root")
            .to_path_buf()
    }

    // =======================================================================
    // Rule 1: project-lifecycle-live-reads
    // =======================================================================

    /// The module: the one place that may name `projects` (deleted rows too).
    const MODULE_BODY: &str = r##"pub(crate) async fn lock_live_project(tx: &mut Tx, project_id: Uuid) -> bool {
    sqlx::query("SELECT 1 FROM projects WHERE id = $1 AND deleted_at IS NULL FOR KEY SHARE");
    true
}
pub async fn soft_delete_project(&self) {
    sqlx::query("UPDATE projects SET deleted_at = clock_timestamp(), deleted_by = $3 WHERE id = $1 AND team_id = $2");
}
pub const EXPORT_PROJECTS: (&str, &str) = (
    "projects",
    "SELECT to_jsonb(t.*) FROM projects t WHERE t.workspace_id = $1",
);
"##;

    /// Three of the four reviewed exact-literal exemptions, each in its own file
    /// and item (`TENANT_TABLES` sits in [`CLEAN_STORE_LIB`]).
    const VERIFY_EXPORT_BODY: &str = r##"const DIRECT_WORKSPACE_ID_TABLES: &[&str] = &["teams", "projects"];
"##;
    const LEGACY_SEAM_BODY: &str = r##"impl NameRuleTable {
    pub fn table(self) -> &'static str {
        match self {
            Self::Workspaces => "workspaces",
            Self::Projects => "projects",
        }
    }
}
"##;
    const ADMIN_CLI_BODY: &str = r##"const KNOWN_FOUNDRY_TABLES: &[&str] = &[
    "workspaces",
    "projects",
];
"##;

    /// A clean store lib: live reads, records, the one allowed insert, and
    /// comments that quote old SQL.
    const CLEAN_STORE_LIB: &str = r##"// sqlx::query("SELECT id FROM projects WHERE team_id = $1")
/// Reads FROM projects once did; now the view.
pub async fn list_projects_for_workspace(&self) {
    sqlx::query("SELECT p.id FROM live_projects p WHERE p.workspace_id = $1");
    sqlx::query("SELECT kind FROM project_lifecycle_events WHERE workspace_id = $1");
    sqlx::query("INSERT INTO projects (id, team_id, workspace_id, name, slug, key_prefix) VALUES ($1, $2, $3, $4, $5, $6)");
    sqlx::query("UPDATE live_projects SET next_issue_number = next_issue_number + 1 WHERE id = $1");
    sqlx::query("SELECT id FROM projects_archive WHERE workspace_id = $1");
    /* sqlx::query("UPDATE projects SET name = $1") */
}
pub const TENANT_TABLES: [&str; 3] = [
    "workspaces",
    "projects",
    "issues",
];
const CONSTRAINT: &str = "projects_team_id_fkey";
"##;

    fn clean_tree_files() -> Vec<(&'static str, &'static str)> {
        vec![
            (STORE_LIB, CLEAN_STORE_LIB),
            (MODULE, MODULE_BODY),
            (VERIFY_EXPORT, VERIFY_EXPORT_BODY),
            (LEGACY_SEAM, LEGACY_SEAM_BODY),
            (ADMIN_CLI, ADMIN_CLI_BODY),
            (
                "crates/foundry-app/src/lib.rs",
                r##"fn routes() {
    let _ = Router::new().route("/team/{team_slug}/projects/new", get(new_project));
}
const ROUTE: &str = "/team/{t}/projects";
const LABEL: &str = "Your projects";
"##,
            ),
            (
                "crates/foundry-acceptance/src/support/project_lifecycle.rs",
                r##"sqlx::query("SELECT count(*) FROM projects WHERE deleted_at IS NOT NULL");
const T: &str = "projects";
"##,
            ),
            (
                "crates/foundry-store/tests/project_lifecycle.rs",
                r##"sqlx::query("UPDATE projects SET deleted_at = now() WHERE id = $1");
"##,
            ),
        ]
    }

    /// A store method whose single query is `sql`, opening on line 3.
    fn store_query(sql: &str) -> String {
        format!("pub async fn lookup(&self) {{\n    sqlx::query(\n        \"{sql}\",\n    );\n}}\n")
    }

    #[test]
    fn live_reads_a_clean_tree_with_the_four_exemptions_passes() {
        let tree = stage(&clean_tree_files());
        let violations = check_project_lifecycle_live_reads(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn live_reads_every_form_of_the_projects_table_in_sql_is_flagged() {
        for (form, sql) in [
            ("after FROM", "SELECT id FROM projects WHERE team_id = $1"),
            (
                "after JOIN",
                "SELECT i.id FROM issues i JOIN projects p ON p.id = i.project_id WHERE i.project_id = $1",
            ),
            ("after UPDATE", "UPDATE projects SET name = $1 WHERE id = $2"),
            ("a delete", "DELETE FROM projects WHERE id = $1"),
            (
                "a comma join",
                "SELECT i.id FROM issues i, projects p WHERE p.id = i.project_id AND i.project_id = $1",
            ),
            ("public.-qualified", "SELECT id FROM public.projects WHERE team_id = $1"),
            ("quoted", r#"SELECT id FROM \"projects\" WHERE team_id = $1"#),
            (
                "quoted and public.-qualified",
                r#"SELECT id FROM public.\"projects\" WHERE team_id = $1"#,
            ),
            ("any letter case", "select id From PROJECTS where team_id = $1"),
            (
                "a sub-select",
                "SELECT id FROM issues WHERE project_id IN (SELECT id FROM projects WHERE team_id = $1)",
            ),
        ] {
            let tree = stage(&[(STORE_LIB, &store_query(sql)), (MODULE, MODULE_BODY)]);
            let violations = check_project_lifecycle_live_reads(tree.path());
            assert_eq!(violations.len(), 1, "{form}: {violations:?}");
            assert!(
                flagged_at(&violations, &format!("{STORE_LIB}:3")),
                "{form}: {violations:?}"
            );
            assert!(
                violations[0].starts_with("project-lifecycle-live-reads: "),
                "{form}: {violations:?}"
            );
        }
    }

    #[test]
    fn live_reads_a_line_break_before_the_table_name_is_flagged_on_the_names_line() {
        let tree = stage(&[
            (
                STORE_LIB,
                "pub async fn lookup(&self) {\n    sqlx::query(\n        r\"SELECT p.id\n            FROM\n            projects p\n           WHERE p.team_id = $1\",\n    );\n}\n",
            ),
            (MODULE, MODULE_BODY),
        ]);
        let violations = check_project_lifecycle_live_reads(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            flagged_at(&violations, &format!("{STORE_LIB}:5")),
            "{violations:?}"
        );
    }

    #[test]
    fn live_reads_the_rule_scans_every_crates_src_not_only_the_store() {
        let mut files = clean_tree_files();
        files.push((
            "crates/foundry-app/src/backup.rs",
            "fn a() {}\nconst COUNT: &str = \"SELECT count(*) FROM projects\";\n",
        ));
        files.push((
            "crates/foundry-api/src/lib.rs",
            "fn a() {}\nfn b() {}\nlet _ = sqlx::query(\"SELECT id FROM projects WHERE team_id = $1\");\n",
        ));
        let tree = stage(&files);
        let violations = check_project_lifecycle_live_reads(tree.path());
        assert_eq!(violations.len(), 2, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/backup.rs:2"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-api/src/lib.rs:3"),
            "{violations:?}"
        );
    }

    #[test]
    fn live_reads_the_view_the_record_table_and_comments_never_match() {
        let tree = stage(&[
            (
                STORE_LIB,
                r##"pub async fn a(&self) {
    sqlx::query("SELECT id FROM live_projects WHERE team_id = $1 AND slug = $2");
    sqlx::query("UPDATE live_projects SET next_issue_number = next_issue_number + 1 WHERE id = $1");
    sqlx::query("INSERT INTO project_lifecycle_events (id, kind) VALUES ($1, 'renamed')");
    sqlx::query("SELECT i.id FROM issues i JOIN public.live_projects p ON p.id = i.project_id WHERE i.project_id = $1");
    // sqlx::query("DELETE FROM projects WHERE id = $1")
}
"##,
            ),
            (MODULE, MODULE_BODY),
        ]);
        let violations = check_project_lifecycle_live_reads(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn live_reads_an_exact_projects_literal_outside_the_four_exempt_items_is_flagged() {
        let tree = stage(&[
            (
                STORE_LIB,
                r##"pub const TENANT_TABLES: [&str; 3] = [
    "workspaces",
    "projects",
    "issues",
];
const OTHER_TABLES: &[&str] = &["projects"];
pub async fn export_workspace(&self) {
    let tables = [
        (
            "projects",
            "SELECT to_jsonb(t.*) FROM projects t WHERE t.workspace_id = $1",
        ),
    ];
}
"##,
            ),
            (MODULE, MODULE_BODY),
            (
                VERIFY_EXPORT,
                "const DIRECT_WORKSPACE_ID_TABLES: &[&str] = &[\"teams\", \"projects\"];\nconst MORE: &[&str] = &[\"projects\"];\n",
            ),
            (
                LEGACY_SEAM,
                r##"impl NameRuleTable {
    pub fn table(self) -> &'static str {
        match self {
            Self::Workspaces => "workspaces",
            Self::Projects => "projects",
        }
    }
    pub fn label(self) -> &'static str {
        "projects"
    }
}
"##,
            ),
            (
                ADMIN_CLI,
                r##"const KNOWN_FOUNDRY_TABLES: &[&str] = &[
    "workspaces",
    "projects",
];
fn count_rows() {
    let table = "projects";
}
"##,
            ),
            (
                "crates/foundry-services/src/lib.rs",
                "pub const TENANT_TABLES: &[&str] = &[\"projects\"];\n",
            ),
        ]);
        let violations = check_project_lifecycle_live_reads(tree.path());
        for location in [
            format!("{STORE_LIB}:6"),
            format!("{STORE_LIB}:10"),
            format!("{STORE_LIB}:11"),
            format!("{VERIFY_EXPORT}:2"),
            format!("{LEGACY_SEAM}:9"),
            format!("{ADMIN_CLI}:6"),
            "crates/foundry-services/src/lib.rs:1".to_string(),
        ] {
            assert!(
                flagged_at(&violations, &location),
                "expected {location} flagged: {violations:?}"
            );
        }
        assert_eq!(
            violations.len(),
            7,
            "the four exemptions (lib.rs:3, verify_export.rs:1, NameRuleTable::table, \
             KNOWN_FOUNDRY_TABLES) are not flagged: {violations:?}"
        );
    }

    /// Review F-07: a verbless fragment is still SQL where `projects` stands
    /// right after `FROM` / `JOIN` — the shape a query split across literals
    /// leaves in its tail piece.
    #[test]
    fn live_reads_a_verbless_from_or_join_fragment_is_flagged() {
        for (form, sql) in [
            ("FROM, no verb", " FROM projects p"),
            ("JOIN, no verb", " JOIN projects p ON p.id = i.project_id"),
            ("public.-qualified FROM, no verb", " from public.projects"),
        ] {
            let tree = stage(&[(STORE_LIB, &store_query(sql)), (MODULE, MODULE_BODY)]);
            let violations = check_project_lifecycle_live_reads(tree.path());
            assert_eq!(violations.len(), 1, "{form}: {violations:?}");
            assert!(
                flagged_at(&violations, &format!("{STORE_LIB}:3")),
                "{form}: {violations:?}"
            );
        }
    }

    /// Review F-07: the literal pieces of a `concat!` / `format!` are read
    /// joined, as rule 2 reads a DML template; a read found only in the join is
    /// named at the macro's line.
    #[test]
    fn live_reads_concat_and_format_pieces_are_read_joined() {
        for (form, call) in [
            (
                "concat!, the table in a FROM piece",
                r#"concat!("SELECT name ", "FROM projects")"#,
            ),
            (
                "concat!, the verb and the table in different pieces",
                r#"concat!("UPDATE ", "projects SET name = $1 WHERE id = $2")"#,
            ),
            (
                "format!, the SET in an argument piece",
                r#"format!("UPDATE projects{}", " SET name = $1 WHERE id = $2")"#,
            ),
        ] {
            let body = format!("fn a() {{}}\nfn lookup() {{ let q = {call}; }}\n");
            let tree = stage(&[(STORE_LIB, &body), (MODULE, MODULE_BODY)]);
            let violations = check_project_lifecycle_live_reads(tree.path());
            assert_eq!(violations.len(), 1, "{form}: {violations:?}");
            assert!(
                flagged_at(&violations, &format!("{STORE_LIB}:2")),
                "{form}: {violations:?}"
            );
        }
    }

    /// Review F-07: the shipped user-facing copy naming projects in English
    /// (teams.rs, upgrade_warnings.rs) stays clear under the fragment and
    /// macro-join clauses.
    #[test]
    fn live_reads_english_copy_naming_projects_stays_clear() {
        let mut files = clean_tree_files();
        files.push((
            "crates/foundry-app/src/teams.rs",
            r##"fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    match self {
        Self::NoProjectsYet { team } => write!(f, "{team} has no projects yet."),
        Self::HasProjects { team, projects } => write!(
            f,
            "{team} still has {} project(s): {}. A team with projects can't be deleted.",
            projects.len(),
            project_list(projects)
        ),
    }
}
fn notice(team: &str, n: usize) -> String {
    format!("{team} still has {n} project(s): {}. A team with projects can't be deleted.", "x")
}
const EMPTY: &str = "Bakcend has 2 member(s) and no projects. They lose access to Bakcend. This can't be undone.";
"##,
        ));
        files.push((
            "crates/foundry-store/src/upgrade_warnings.rs",
            r##"pub const UPGRADE_WARNING_0026: &str = "Migration 0026 added the live_projects view over \
projects and projects.deleted_by, which references users. A database dump taken before 0026 can \
no longer be restored over this database with pg_restore --clean: restore it into a fresh \
database, or drop live_projects and projects.deleted_by first.";
"##,
        ));
        let tree = stage(&files);
        let violations = check_project_lifecycle_live_reads(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn live_reads_a_missing_crates_directory_fails_the_rule() {
        let tree = stage(&[("README.md", "nothing here\n")]);
        let violations = check_project_lifecycle_live_reads(tree.path());
        assert!(
            !violations.is_empty(),
            "a missing crates directory must FAIL the guard, never pass it vacuously"
        );
    }

    #[test]
    fn live_reads_the_shipped_tree_passes() {
        let root = shipped_root();
        let violations = check_project_lifecycle_live_reads(&root);
        let module = std::fs::read_to_string(root.join(MODULE)).expect("the module exists");
        assert!(
            module.contains("projects"),
            "ANTI-VACUITY: the module is expected to name projects"
        );
        assert!(violations.is_empty(), "{violations:?}");
    }

    // =======================================================================
    // Rule 3: project-lifecycle-one-seam
    // =======================================================================

    const STORE_LIFECYCLE: &str = r##"pub async fn rename_project_with_audit(&self) {
    sqlx::query("UPDATE live_projects SET name = $1 WHERE id = $2");
    sqlx::query("INSERT INTO project_lifecycle_events (id, kind) VALUES ($1, 'renamed')");
}
pub async fn soft_delete_project(&self) {
    sqlx::query("UPDATE projects SET deleted_at = clock_timestamp() WHERE id = $1");
}
"##;

    #[test]
    fn one_seam_a_project_write_outside_the_store_is_flagged() {
        let tree = stage(&[
            (MODULE, STORE_LIFECYCLE),
            (
                "crates/foundry-acceptance/src/support/project_lifecycle.rs",
                "sqlx::query(\"UPDATE projects SET deleted_at = now() WHERE id = $1\");\n",
            ),
            (
                "crates/foundry-app/src/teams.rs",
                "fn a() {}\nsqlx::query(\"UPDATE projects SET name = $1 WHERE id = $2\");\n",
            ),
            (
                "crates/foundry-services/src/projects.rs",
                "sqlx::query(\"INSERT INTO project_lifecycle_events (id) VALUES ($1)\");\n",
            ),
            (
                "crates/foundry-api/src/lib.rs",
                "fn a() {}\nfn b() {}\nsqlx::query(\"update live_projects set name = $1\");\n",
            ),
            (
                "crates/foundry-app/src/lib.rs",
                "const READ: &str = \"SELECT id FROM live_projects WHERE team_id = $1\";\n",
            ),
        ]);
        let violations = check_project_lifecycle_one_seam(tree.path());
        assert_eq!(violations.len(), 3, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/teams.rs:2"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-services/src/projects.rs:1"),
            "{violations:?}"
        );
        assert!(
            flagged_at(&violations, "crates/foundry-api/src/lib.rs:3"),
            "{violations:?}"
        );
        assert!(
            violations
                .iter()
                .all(|v| v.starts_with("project-lifecycle-one-seam: ")),
            "{violations:?}"
        );
    }

    #[test]
    fn one_seam_the_audited_rename_called_from_a_door_is_flagged() {
        let tree = stage(&[
            (MODULE, STORE_LIFECYCLE),
            (
                "crates/foundry-app/src/admin.rs",
                "fn a() {}\nlet _ = state.store.rename_project_with_audit(id, actor, name).await;\n",
            ),
            (
                "crates/foundry-services/src/projects.rs",
                "let w = store.rename_project_with_audit(id, actor, name).await?;\n",
            ),
        ]);
        let violations = check_project_lifecycle_one_seam(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-app/src/admin.rs:2")
                && violations[0].contains("`rename_project_with_audit`"),
            "{violations:?}"
        );
    }

    #[test]
    fn one_seam_the_soft_delete_called_from_a_door_is_flagged() {
        let tree = stage(&[
            (MODULE, STORE_LIFECYCLE),
            (
                "crates/foundry-api/src/lib.rs",
                "\nlet _ = store\n    .soft_delete_project\n    (ws, team, id, actor);\n",
            ),
            (
                "crates/foundry-services/src/projects.rs",
                "let o = store.soft_delete_project(ws, team, id, actor).await?;\n",
            ),
        ]);
        let violations = check_project_lifecycle_one_seam(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            flagged_at(&violations, "crates/foundry-api/src/lib.rs:3")
                && violations[0].contains("`soft_delete_project`"),
            "{violations:?}"
        );
    }

    #[test]
    fn one_seam_the_restore_called_from_the_operator_cli_is_flagged() {
        let tree = stage(&[
            (MODULE, STORE_LIFECYCLE),
            (
                ADMIN_CLI,
                "fn run_restore_project() {\n    let _ = store.restore_deleted_project(id).await;\n}\n",
            ),
            (
                "crates/foundry-services/src/projects.rs",
                "let o = store.restore_deleted_project(id).await?;\n",
            ),
        ]);
        let violations = check_project_lifecycle_one_seam(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            flagged_at(&violations, &format!("{ADMIN_CLI}:2"))
                && violations[0].contains("`restore_deleted_project`"),
            "the CLI goes through services (DDD-10): {violations:?}"
        );
    }

    #[test]
    fn one_seam_a_missing_crates_directory_fails_the_rule() {
        let tree = stage(&[("README.md", "nothing here\n")]);
        assert!(
            !check_project_lifecycle_one_seam(tree.path()).is_empty(),
            "a missing crates directory must FAIL the guard, never pass it vacuously"
        );
    }

    #[test]
    fn one_seam_the_shipped_tree_passes() {
        let root = shipped_root();
        let violations = check_project_lifecycle_one_seam(&root);
        let module = std::fs::read_to_string(root.join(MODULE)).expect("the module exists");
        assert!(
            module.contains("fn rename_project_with_audit("),
            "ANTI-VACUITY: the module is expected to hold the audited rename"
        );
        assert!(violations.is_empty(), "{violations:?}");
    }

    /// X-7: `projects` after `USING` is SQL because the literal is a DELETE
    /// statement, not because it follows FROM or JOIN.
    #[test]
    fn live_reads_a_delete_using_projects_is_flagged() {
        let sql =
            "DELETE FROM issues USING projects p WHERE p.id = issues.project_id AND p.team_id = $1";
        let tree = stage(&[(STORE_LIB, &store_query(sql)), (MODULE, MODULE_BODY)]);
        let violations = check_project_lifecycle_live_reads(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            flagged_at(&violations, &format!("{STORE_LIB}:3")),
            "{violations:?}"
        );
    }
}
