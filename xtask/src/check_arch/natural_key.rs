//! check-arch rules: store-natural-key-scoped.

use super::*;
use std::path::Path;

// ---------------------------------------------------------------------------
// store-natural-key-scoped (fix-issue-attachment-scoping RC-2)
// ---------------------------------------------------------------------------

/// The natural keys that are unique only within an owner (`UNIQUE (workspace_id,
/// key_prefix)`, `UNIQUE (team_id, slug)`, `UNIQUE (project_id, slug)`,
/// `UNIQUE (project_id, number)` on issues). `number` is included because every
/// shipped `number` filter already compares `project_id` (or `team_id`, with the
/// project slug) to a bound parameter; an issue number alone names an issue in
/// every project at once.
const NATURAL_KEYS: [&str; 3] = ["key_prefix", "slug", "number"];

/// The owner ids that narrow a natural key to one tenant.
const SCOPE_COLUMNS: [&str; 3] = ["workspace_id", "team_id", "project_id"];

/// The one crate whose SQL the rule judges: every production query lives there.
const NATURAL_KEY_STORE_SRC: &str = "crates/foundry-store/src";

/// `store-natural-key-scoped` (RCA RC-2): every `foundry-store` SQL statement
/// that filters on a natural key (`key_prefix`, `slug`, `number`) also compares
/// a scope column (`workspace_id`, `team_id`, `project_id`) with a bind
/// parameter, in the same `OR`-disjunct and not only inside a subquery. A key
/// wrapped in a call or parentheses (`lower(slug)`, `(slug)`), cast
/// (`slug::text`) or collated (`key_prefix COLLATE "C"`) is still filtered on.
///
/// Each Rust string literal is judged on its own — multi-line raw strings
/// included, `;`-separated statements one at a time. A `format!` or `concat!`
/// fragment is therefore judged as written: a scope the other fragments might
/// add is invisible, so the fragment fails closed. Joining on `project_id`
/// (`ON p.id = i.project_id`) is not a scope: nothing the caller resolved
/// narrows the rows. A missing `crates/` or store `src`, an unreadable
/// directory or file fails the rule.
pub(super) fn check_store_natural_key_scoped(root: &Path) -> Vec<String> {
    const WHY: &str = "natural keys are unique only within a workspace, team or project, RCA RC-2";
    let crates_dir = root.join("crates");
    if !crates_dir.is_dir() {
        return vec![format!(
            "store-natural-key-scoped: cannot list {} — no store query could be checked \
             for a natural-key filter without a scope column ({WHY}).",
            crates_dir.display()
        )];
    }
    let (sources, unreadable) = files_under(&root.join(NATURAL_KEY_STORE_SRC), "rs", &|_| false);
    let mut violations: Vec<String> = unreadable
        .iter()
        .map(|dir| {
            format!(
                "store-natural-key-scoped: cannot list {} — it could not be checked for a \
                 natural-key filter without a scope column ({WHY}).",
                rel(root, dir)
            )
        })
        .collect();
    for file in &sources {
        let Ok(contents) = std::fs::read_to_string(file) else {
            violations.push(format!(
                "store-natural-key-scoped: cannot read {} ({WHY}).",
                rel(root, file)
            ));
            continue;
        };
        for (first_line, sql) in rust_string_literals(&contents) {
            for (offset, key) in unscoped_natural_key_filters(&sql) {
                violations.push(format!(
                    "store-natural-key-scoped: {}:{} filters on {key} without comparing \
                     workspace_id, team_id or project_id to a bound parameter — {WHY}.",
                    rel(root, file),
                    first_line + offset
                ));
            }
        }
    }
    violations
}

/// The 0-based line offsets, within `sql`, of every natural-key filter that no
/// scope comparison narrows, each with the key it filters on. SQL comments are
/// stripped first; each `;`-separated statement is judged on its own.
///
/// A filter is scoped only when a scope column is compared with a bind
/// parameter in the same `OR`-disjunct of the same parenthesised group as the
/// filter, or of an enclosing group that is not a subquery. So `A AND B OR C`
/// does not let a scope in `C` narrow `A`, and a scope compared only inside an
/// `EXISTS (SELECT …)` narrows the subquery's rows, not the outer ones.
fn unscoped_natural_key_filters(sql: &str) -> Vec<(usize, &'static str)> {
    let code = strip_sql_comments(sql).to_ascii_lowercase();
    let mut found = Vec::new();
    let mut statement_start = 0;
    for statement in code.split(';') {
        let groups = paren_groups(statement);
        let scopes: Vec<usize> = SCOPE_COLUMNS
            .iter()
            .flat_map(|column| parameter_comparisons(statement, column))
            .collect();
        for key in NATURAL_KEYS {
            let mut from = 0;
            while let Some(at) = find_sql_word(statement, key, from) {
                from = at + key.len();
                let unscoped = compared_operand(statement, &groups, at, from)
                    .is_some_and(|operand| !is_scoped(statement, &groups, &scopes, operand));
                if unscoped {
                    let offset = code[..statement_start + at].matches('\n').count();
                    found.push((offset, key));
                }
            }
        }
        statement_start += statement.len() + 1;
    }
    found.sort_unstable();
    found.dedup();
    found
}

/// A parenthesised group of a statement as the byte offsets of its `(` and
/// `)`; `None` is the statement itself.
type SqlGroup = Option<(usize, usize)>;

/// Every matched `(`…`)` pair in `statement`, skipping parentheses inside
/// `'…'` literals and `"…"` identifiers. An unclosed `(` runs to the end.
fn paren_groups(statement: &str) -> Vec<(usize, usize)> {
    let mut open = Vec::new();
    let mut pairs = Vec::new();
    let mut quote: Option<u8> = None;
    for (at, byte) in statement.bytes().enumerate() {
        match (quote, byte) {
            (Some(q), b) if b == q => quote = None,
            (Some(_), _) => {}
            (None, b'\'' | b'"') => quote = Some(byte),
            (None, b'(') => open.push(at),
            (None, b')') => {
                if let Some(opened) = open.pop() {
                    pairs.push((opened, at));
                }
            }
            _ => {}
        }
    }
    pairs.extend(open.into_iter().map(|opened| (opened, statement.len())));
    pairs
}

/// The innermost group strictly enclosing byte `at`.
fn enclosing_group(groups: &[(usize, usize)], at: usize) -> SqlGroup {
    groups
        .iter()
        .copied()
        .filter(|&(open, close)| open < at && at < close)
        .max_by_key(|&(open, _)| open)
}

/// The byte range of the top-level `OR`-disjunct of `group` that holds `at`.
fn disjunct_around(
    statement: &str,
    groups: &[(usize, usize)],
    group: SqlGroup,
    at: usize,
) -> (usize, usize) {
    let (mut low, mut high) = match group {
        Some((open, close)) => (open + 1, close),
        None => (0, statement.len()),
    };
    let body = &statement[..high];
    let mut from = low;
    while let Some(or) = find_sql_word(body, "or", from) {
        from = or + "or".len();
        if enclosing_group(groups, or) != group {
            continue;
        }
        if or < at {
            low = from;
        } else {
            high = or;
            break;
        }
    }
    (low, high)
}

/// True when a scope comparison at one of `scopes` sits in the disjunct holding
/// the filter whose operand starts at `operand`, in its group or an enclosing
/// group that is not a subquery.
fn is_scoped(statement: &str, groups: &[(usize, usize)], scopes: &[usize], operand: usize) -> bool {
    let mut group = enclosing_group(groups, operand);
    let mut at = operand;
    loop {
        let (low, high) = disjunct_around(statement, groups, group, at);
        let scoped = scopes
            .iter()
            .any(|&scope| low <= scope && scope < high && enclosing_group(groups, scope) == group);
        if scoped {
            return true;
        }
        let Some((open, _)) = group else {
            return false;
        };
        if find_sql_word(statement[open + 1..].trim_start(), "select", 0) == Some(0) {
            return false;
        }
        at = open;
        group = enclosing_group(groups, open);
    }
}

/// Where the natural key spanning `start..end` is compared: the start of the
/// outermost operand holding it — the key itself, `(key)`, or a call such as
/// `lower(key)` — or `None` when the key is only selected, assigned or listed.
fn compared_operand(
    statement: &str,
    groups: &[(usize, usize)],
    start: usize,
    end: usize,
) -> Option<usize> {
    let (mut start, mut end) = (start, end);
    loop {
        if is_compared(statement, start, end) {
            return Some(start);
        }
        let (open, close) = enclosing_group(groups, start)?;
        start = call_start(statement, open);
        end = (close + 1).min(statement.len());
    }
}

/// The start of the call whose argument list opens at `open` (`lower(` →
/// `lower`), or `open` itself for a bare parenthesis.
fn call_start(statement: &str, open: usize) -> usize {
    let name = statement[..open]
        .trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.');
    name.len()
}

/// `text` with any leading `::type` casts and `COLLATE "x"` clauses skipped.
fn skip_operand_decorations(text: &str) -> &str {
    let is_type_char =
        |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '[' || c == ']';
    let mut text = text.trim_start();
    loop {
        if let Some(cast) = text.strip_prefix("::") {
            text = cast
                .trim_start()
                .trim_start_matches(is_type_char)
                .trim_start();
        } else if find_sql_word(text, "collate", 0) == Some(0) {
            // A literal judged unescaped still carries `\"` around the name.
            let collation = text["collate".len()..].trim_start();
            let collation = collation.strip_prefix('\\').unwrap_or(collation);
            text = match collation.strip_prefix('"') {
                Some(quoted) => quoted.split_once('"').map_or("", |(_, rest)| rest),
                None => collation.trim_start_matches(is_type_char),
            }
            .trim_start();
        } else {
            return text;
        }
    }
}

/// The statement text before the column word starting at `start`, with any
/// `alias.` qualifier and trailing whitespace removed.
fn before_column(statement: &str, start: usize) -> &str {
    let text = &statement[..start];
    let text = match text.strip_suffix('.') {
        Some(qualified) => {
            qualified.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '_')
        }
        None => text,
    };
    text.trim_end()
}

/// True when `text` ends with the whole SQL word `word` (both lower-case).
fn ends_with_sql_word(text: &str, word: &str) -> bool {
    text.len()
        .checked_sub(word.len())
        .is_some_and(|at| find_sql_word(text, word, at).is_some())
}

/// True when `text` ends with a bind parameter (`$1`, `$12`).
fn ends_with_parameter(text: &str) -> bool {
    let unnumbered = text.trim_end_matches(|c: char| c.is_ascii_digit());
    unnumbered.len() < text.len() && unnumbered.ends_with('$')
}

/// True when `text` starts with a bind parameter (`$1`, `$12`).
fn starts_with_parameter(text: &str) -> bool {
    text.strip_prefix('$')
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

/// True when the operand spanning `start..end` is compared (`=`, `<>`, `!=`,
/// `<`, `>`, `<=`, `>=`, `~` on either side; `IN`, `NOT …`, `LIKE`, `ILIKE`,
/// `SIMILAR TO`, `BETWEEN`), looking past any `::type` cast or `COLLATE`
/// clause, and is not the target of a `SET` assignment.
fn is_compared(statement: &str, start: usize, end: usize) -> bool {
    let after = skip_operand_decorations(&statement[end..]);
    let before = before_column(statement, start);
    let assigned =
        after.starts_with('=') && (before.ends_with(',') || ends_with_sql_word(before, "set"));
    if assigned {
        return false;
    }
    let operator_after = after.starts_with(['=', '<', '>', '!', '~'])
        || ["in", "not", "like", "ilike", "similar", "between"]
            .iter()
            .any(|word| find_sql_word(after, word, 0) == Some(0));
    let operator_before = before.ends_with(['=', '<', '>', '~']);
    operator_after || operator_before
}

/// Where `column` is compared with a bind parameter in the statement:
/// `column = $n`, `$n = column`, `column = ANY($n)` or `column IN ($n, …)`. A
/// `SET column = $n` assignment does not count.
fn parameter_comparisons(statement: &str, column: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = find_sql_word(statement, column, from) {
        from = at + column.len();
        if !is_compared(statement, at, from) {
            continue;
        }
        let after = statement[from..].trim_start();
        let right = match after.strip_prefix('=') {
            Some(rest) => {
                let rest = rest.trim_start();
                rest.strip_prefix("any(").unwrap_or(rest).trim_start()
            }
            None if find_sql_word(after, "in", 0) == Some(0) => after["in".len()..]
                .trim_start()
                .trim_start_matches('(')
                .trim_start(),
            None => "",
        };
        let left = before_column(statement, at)
            .strip_suffix('=')
            .is_some_and(|rest| ends_with_parameter(rest.trim_end()));
        if starts_with_parameter(right) || left {
            found.push(at);
        }
    }
    found
}

#[cfg(test)]
mod store_natural_key_scoped_tests {
    //! Injected-violation gold tests for `store-natural-key-scoped` (RCA RC-2):
    //! a staged tree, the rule run against it, the violations named by
    //! `file:line`.

    use super::check_store_natural_key_scoped;

    const STORE_LIB: &str = "crates/foundry-store/src/lib.rs";

    fn stage(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        for (rel_path, body) in files {
            let path = dir.path().join(rel_path);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
            std::fs::write(&path, body).expect("write fixture");
        }
        dir
    }

    /// A store method whose single query is `sql`, opening on line 3.
    fn store_query(sql: &str) -> String {
        format!("pub async fn lookup(&self) {{\n    sqlx::query(\n        \"{sql}\",\n    );\n}}\n")
    }

    fn violations_for(sql: &str) -> Vec<String> {
        let tree = stage(&[(STORE_LIB, &store_query(sql))]);
        check_store_natural_key_scoped(tree.path())
    }

    fn flagged_at(violations: &[String], location: &str) -> bool {
        violations.iter().any(|v| v.contains(location))
    }

    // ---- violations ---------------------------------------------------------

    /// The pre-01-01 issue lookup: the join compares `project_id`, but no
    /// owner id bound by the caller narrows the prefix to one workspace.
    #[test]
    fn a_lookup_by_key_prefix_and_number_alone_is_flagged_at_file_and_line() {
        let violations = violations_for(
            "SELECT i.id FROM issues i JOIN projects p ON p.id = i.project_id \
             WHERE p.key_prefix = $1 AND i.number = $2",
        );
        assert!(
            flagged_at(&violations, &format!("{STORE_LIB}:3")),
            "{violations:?}"
        );
        assert!(
            violations
                .iter()
                .all(|v| v.starts_with("store-natural-key-scoped:")),
            "{violations:?}"
        );
        assert!(
            violations.iter().any(|v| v.contains("key_prefix")),
            "{violations:?}"
        );
    }

    #[test]
    fn a_lookup_by_slug_alone_is_flagged_at_file_and_line() {
        let violations = violations_for("SELECT id, name FROM teams WHERE slug = $1");
        assert!(
            flagged_at(&violations, &format!("{STORE_LIB}:3")),
            "{violations:?}"
        );
        assert!(
            violations.iter().any(|v| v.contains("slug")),
            "{violations:?}"
        );
    }

    #[test]
    fn a_reversed_comparison_on_a_slug_is_still_a_filter() {
        let violations = violations_for("SELECT id FROM projects WHERE $1 = p.slug");
        assert!(
            flagged_at(&violations, &format!("{STORE_LIB}:3")),
            "{violations:?}"
        );
    }

    /// A scope column ASSIGNED is not a scope column filtered on.
    #[test]
    fn assigning_a_scope_column_does_not_scope_the_slug_filter() {
        let violations = violations_for("UPDATE projects SET workspace_id = $1 WHERE slug = $2");
        assert!(
            flagged_at(&violations, &format!("{STORE_LIB}:3")),
            "{violations:?}"
        );
    }

    #[test]
    fn a_case_when_slug_in_an_unscoped_statement_is_flagged() {
        let violations = violations_for(
            "UPDATE lanes SET position = CASE WHEN slug = $2 THEN $4 ELSE position END",
        );
        assert!(
            flagged_at(&violations, &format!("{STORE_LIB}:3")),
            "{violations:?}"
        );
    }

    /// The literal opens on line 3; the predicate sits on line 6, and that is
    /// the line reported.
    #[test]
    fn a_violation_inside_a_multi_line_raw_string_is_flagged_on_its_own_line() {
        let source = "pub async fn lookup(&self) {\n    sqlx::query(\n        r#\"\n            \
                      SELECT id, name\n              FROM projects\n             WHERE slug = $1\n        \
                      \"#,\n    );\n}\n";
        let tree = stage(&[(STORE_LIB, source)]);
        let violations = check_store_natural_key_scoped(tree.path());
        assert!(
            flagged_at(&violations, &format!("{STORE_LIB}:6")),
            "{violations:?}"
        );
    }

    /// The scope a `format!` argument might splice in is invisible to a source
    /// scan, so the literal is judged as written: it fails closed.
    #[test]
    fn a_format_fragment_is_judged_on_its_own_literal_and_fails_closed() {
        let source = "pub async fn lookup(&self, scope: &str) {\n    let sql = format!(\n        \
                      \"SELECT id FROM projects WHERE slug = $1 {scope}\"\n    );\n}\n";
        let tree = stage(&[(STORE_LIB, source)]);
        let violations = check_store_natural_key_scoped(tree.path());
        assert!(
            flagged_at(&violations, &format!("{STORE_LIB}:3")),
            "{violations:?}"
        );
    }

    /// `concat!` joins its literals at compile time, but each literal is judged
    /// on its own: the scope in the second literal does not rescue the first.
    #[test]
    fn a_concat_fragment_is_judged_on_its_own_literal_and_fails_closed() {
        let source =
            "const SQL: &str = concat!(\n    \"SELECT id FROM projects WHERE slug = $2\",\n    \
                      \" AND team_id = $1\",\n);\n";
        let tree = stage(&[(STORE_LIB, source)]);
        let violations = check_store_natural_key_scoped(tree.path());
        assert!(
            flagged_at(&violations, &format!("{STORE_LIB}:2")),
            "{violations:?}"
        );
    }

    /// An `OR` beside the natural key defeats the scope: `A AND B OR C` is
    /// `(A AND B) OR C`, so the scope on the far side of the `OR` narrows
    /// nothing on this side.
    #[test]
    fn an_or_beside_the_natural_key_defeats_the_scope_and_is_flagged() {
        let violations = violations_for(
            "SELECT i.id FROM issues i JOIN projects p ON p.id = i.project_id \
             WHERE p.key_prefix = $1 AND i.number = $2 OR i.workspace_id = $3",
        );
        assert!(
            flagged_at(&violations, &format!("{STORE_LIB}:3")),
            "{violations:?}"
        );
        let violations = violations_for(
            "SELECT id FROM teams WHERE (workspace_id = $1 AND slug = $2) OR slug = $3",
        );
        assert!(
            flagged_at(&violations, &format!("{STORE_LIB}:3")),
            "{violations:?}"
        );
    }

    /// A scope compared only inside a subquery narrows the subquery's rows,
    /// not the rows the natural key selects.
    #[test]
    fn a_scope_only_inside_a_subquery_does_not_scope_the_outer_filter() {
        let violations = violations_for(
            "SELECT id FROM teams WHERE slug = $1 \
             AND EXISTS (SELECT 1 FROM teams t WHERE t.workspace_id = $2)",
        );
        assert!(
            flagged_at(&violations, &format!("{STORE_LIB}:3")),
            "{violations:?}"
        );
    }

    /// A natural key wrapped in a call or parentheses, cast, or given a
    /// collation is still the operand being compared.
    #[test]
    fn a_wrapped_cast_or_collated_natural_key_is_still_a_filter() {
        for sql in [
            "SELECT id FROM teams WHERE lower(slug) = $1",
            "SELECT id FROM teams WHERE (slug) = $1",
            "SELECT id FROM teams WHERE slug::text = $1",
            "SELECT id FROM projects WHERE key_prefix COLLATE \\\"C\\\" = $1",
            "SELECT id FROM teams WHERE $1 = lower(t.slug)",
            "SELECT id FROM teams WHERE coalesce(slug, '') = $1",
        ] {
            let violations = violations_for(sql);
            assert!(
                flagged_at(&violations, &format!("{STORE_LIB}:3")),
                "{sql}: {violations:?}"
            );
        }
    }

    /// An issue number is unique only within its project.
    #[test]
    fn a_lookup_by_issue_number_alone_is_flagged() {
        let violations = violations_for("SELECT id FROM issues WHERE number = $1");
        assert!(
            flagged_at(&violations, &format!("{STORE_LIB}:3")),
            "{violations:?}"
        );
        assert!(
            violations.iter().any(|v| v.contains("number")),
            "{violations:?}"
        );
        let violations =
            violations_for("SELECT id FROM issues WHERE project_id = $1 AND number = $2");
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_missing_crates_directory_fails_the_rule() {
        let tree = stage(&[("README.md", "nothing here\n")]);
        let violations = check_store_natural_key_scoped(tree.path());
        assert!(
            !violations.is_empty(),
            "a missing crates directory must FAIL the guard, never pass it vacuously"
        );
    }

    // ---- counter-examples ---------------------------------------------------

    #[test]
    fn a_slug_scoped_by_workspace_id_passes() {
        let violations =
            violations_for("SELECT id, name FROM teams WHERE t.workspace_id = $1 AND t.slug = $2");
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_slug_scoped_by_team_id_passes() {
        let violations = violations_for(
            "SELECT id, name, key_prefix FROM projects WHERE team_id = $1 AND slug = $2",
        );
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_slug_scoped_by_project_id_passes() {
        let violations =
            violations_for("SELECT id FROM lanes WHERE project_id = $1 AND slug = $2 FOR UPDATE");
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_key_prefix_scoped_by_workspace_id_passes() {
        let violations =
            violations_for("SELECT 1 FROM projects WHERE workspace_id = $1 AND key_prefix = $2");
        assert!(violations.is_empty(), "{violations:?}");
    }

    /// The shipped lane move (lanes.rs): the slug is compared inside a CASE,
    /// in a statement scoped by `project_id`.
    #[test]
    fn a_case_when_slug_in_a_project_id_scoped_statement_passes() {
        let violations = violations_for(
            "UPDATE lanes SET position = CASE WHEN slug = $2 THEN $4 ELSE position END \
             WHERE project_id = $1",
        );
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_wrapped_natural_key_scoped_in_its_own_conjunct_passes() {
        for sql in [
            "SELECT id FROM teams WHERE workspace_id = $1 AND lower(slug) = $2",
            "SELECT id FROM teams WHERE workspace_id = $1 AND (slug = $2 OR slug = $3)",
            "SELECT id FROM teams WHERE (workspace_id = $1 AND slug = $2) OR (team_id = $3 AND slug = $4)",
            "SELECT id FROM issues WHERE project_id = (SELECT id FROM projects WHERE workspace_id = $1 AND key_prefix = $2)",
        ] {
            let violations = violations_for(sql);
            assert!(violations.is_empty(), "{sql}: {violations:?}");
        }
    }

    #[test]
    fn listing_a_natural_key_as_a_column_is_not_filtering_on_it() {
        for sql in [
            "INSERT INTO teams (workspace_id, slug, name) VALUES ($1, $2, $3)",
            "INSERT INTO teams (workspace_id, slug) VALUES ($1, $2) ON CONFLICT (workspace_id, slug) DO NOTHING",
            "SELECT json_build_object('slug', p.slug) FROM projects p WHERE p.id = $1",
        ] {
            let violations = violations_for(sql);
            assert!(violations.is_empty(), "{sql}: {violations:?}");
        }
    }

    #[test]
    fn selecting_or_assigning_a_natural_key_is_not_filtering_on_it() {
        let violations = violations_for(
            "SELECT e.id, p.key_prefix, p.slug FROM issue_change_events e \
             JOIN projects p ON p.id = e.project_id ORDER BY e.id",
        );
        assert!(violations.is_empty(), "{violations:?}");
        let violations = violations_for("UPDATE projects SET slug = $2 WHERE id = $1");
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn sql_outside_foundry_store_src_is_not_this_rules_business() {
        let unscoped = store_query("SELECT id FROM projects WHERE key_prefix = $1");
        let tree = stage(&[
            ("crates/foundry-store/src/lib.rs", "pub struct Store;\n"),
            ("crates/foundry-app/src/admin_cli.rs", unscoped.as_str()),
            ("crates/foundry-store/tests/seed.rs", unscoped.as_str()),
            (
                "crates/foundry-acceptance/src/steps/seed.rs",
                unscoped.as_str(),
            ),
        ]);
        let violations = check_store_natural_key_scoped(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn a_commented_out_unscoped_query_is_not_flagged() {
        let source = "// sqlx::query(\"SELECT id FROM projects WHERE slug = $1\");\n\
                      pub fn q() -> &'static str {\n    \"SELECT id FROM projects -- WHERE slug = $1\n     \
                      WHERE id = $1\"\n}\n";
        let tree = stage(&[(STORE_LIB, source)]);
        let violations = check_store_natural_key_scoped(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn the_shipped_tree_passes() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root")
            .to_path_buf();
        let lanes = std::fs::read_to_string(root.join("crates/foundry-store/src/lanes.rs"))
            .expect("store lanes");
        assert!(
            lanes.contains("WHEN slug = $2"),
            "ANTI-VACUITY: the store's lane move is expected to compare a slug in a CASE"
        );
        let store = std::fs::read_to_string(root.join("crates/foundry-store/src/lib.rs"))
            .expect("store lib");
        assert!(
            store.contains("i.project_id = $1 AND i.number = $2"),
            "ANTI-VACUITY: the store is expected to look issues up by a project-scoped number"
        );
        let violations = check_store_natural_key_scoped(&root);
        assert!(violations.is_empty(), "{violations:?}");
    }
}

#[cfg(test)]
mod store_natural_key_scoped_boundary_tests {
    //! Boundary gold tests for the `store-natural-key-scoped` helpers: the
    //! rule's verdicts on the SQL shapes each helper exists to read, and the
    //! helpers' own byte-offset contracts where a verdict cannot see them.

    use super::{
        check_store_natural_key_scoped, disjunct_around, enclosing_group, ends_with_parameter,
        is_scoped, paren_groups, unscoped_natural_key_filters,
    };

    const STORE_LIB: &str = "crates/foundry-store/src/lib.rs";

    /// The rule's violations for a store whose single query is `sql`, opening
    /// on line 3.
    fn violations_for(sql: &str) -> Vec<String> {
        let tree = tempfile::tempdir().expect("tempdir");
        let path = tree.path().join(STORE_LIB);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        let source = format!(
            "pub async fn lookup(&self) {{\n    sqlx::query(\n        \"{sql}\",\n    );\n}}\n"
        );
        std::fs::write(&path, source).expect("write fixture");
        check_store_natural_key_scoped(tree.path())
    }

    fn assert_flagged(sql: &str) {
        let violations = violations_for(sql);
        assert!(
            violations
                .iter()
                .any(|v| v.contains(&format!("{STORE_LIB}:3"))),
            "{sql}: {violations:?}"
        );
    }

    fn assert_passes(sql: &str) {
        let violations = violations_for(sql);
        assert!(violations.is_empty(), "{sql}: {violations:?}");
    }

    // ---- verdicts -----------------------------------------------------------

    /// A key in a later statement is reported on its own line: the offset
    /// counts every earlier statement and its `;`.
    #[test]
    fn a_filter_in_a_later_statement_is_reported_on_its_own_line() {
        let sql = "update teams set name = $1 where id = $2 and workspace_id = $3\n\
                   ;select id from teams where\nslug = $4";
        assert_eq!(unscoped_natural_key_filters(sql), vec![(2, "slug")]);
    }

    /// The scope column on the left of `=`, compared with a parameter on the
    /// right, scopes the filter; a bare `$` or a literal number does not.
    #[test]
    fn a_parameter_on_the_left_of_the_scope_comparison_scopes_the_filter() {
        assert_passes("SELECT id FROM teams WHERE $1 = workspace_id AND slug = $2");
        assert_passes("SELECT id FROM teams WHERE $12 = t.team_id AND slug = $2");
        assert_flagged("SELECT id FROM teams WHERE 5 = workspace_id AND slug = $1");
        assert_flagged("SELECT id FROM teams WHERE $ = workspace_id AND slug = $1");
    }

    /// `IN ($n, …)` scopes; an inequality with a parameter does not.
    #[test]
    fn an_in_list_of_parameters_scopes_and_an_inequality_does_not() {
        assert_passes("SELECT id FROM teams WHERE workspace_id IN ($1, $2) AND slug = $3");
        assert_passes("SELECT id FROM teams WHERE workspace_id in($1) AND slug = $2");
        assert_flagged("SELECT id FROM teams WHERE workspace_id <> $1 AND slug = $2");
        assert_flagged("SELECT id FROM teams WHERE workspace_id IN (1, 2) AND slug = $1");
    }

    /// A key filtered inside a subquery is judged by the subquery's own scope:
    /// the outer query's scope narrows the outer rows only.
    #[test]
    fn an_outer_scope_does_not_scope_a_filter_inside_a_subquery() {
        assert_flagged(
            "SELECT id FROM issues WHERE workspace_id = $1 \
             AND project_id IN (SELECT id FROM projects WHERE slug = $2)",
        );
        assert_passes(
            "SELECT id FROM issues WHERE workspace_id = $1 \
             AND (project_id = $3 OR slug = $2)",
        );
    }

    /// A call named with `_` is still the call wrapping the key, and a cast to
    /// a schema-qualified, underscored or array type is still a cast.
    #[test]
    fn underscored_calls_and_qualified_or_array_casts_still_wrap_the_key() {
        for sql in [
            "SELECT id FROM teams WHERE $1 = my_lower(slug)",
            "SELECT id FROM teams WHERE slug::pg_catalog.text = $1",
            "SELECT id FROM teams WHERE slug::my_text = $1",
            "SELECT id FROM teams WHERE slug::text[] = $1",
        ] {
            assert_flagged(sql);
        }
    }

    // ---- helper contracts ---------------------------------------------------

    #[test]
    fn parentheses_inside_literals_and_quoted_identifiers_open_no_group() {
        assert_eq!(paren_groups("f('(x') y"), vec![(1, 6)]);
        assert_eq!(paren_groups("f(\"(x\") y"), vec![(1, 6)]);
        assert_eq!(paren_groups("f('x\"(') y"), vec![(1, 7)]);
        assert_eq!(paren_groups("a (b (c) d"), vec![(5, 7), (2, 10)]);
    }

    #[test]
    fn a_group_encloses_only_the_bytes_strictly_between_its_parentheses() {
        let groups = [(0, 5), (1, 3)];
        assert_eq!(enclosing_group(&groups, 0), None);
        assert_eq!(enclosing_group(&groups, 2), Some((1, 3)));
        assert_eq!(enclosing_group(&groups, 3), Some((0, 5)));
        assert_eq!(enclosing_group(&groups, 5), None);
    }

    #[test]
    fn a_disjunct_runs_from_after_the_previous_or_to_the_next_one() {
        let grouped = "(a or b)";
        let groups = paren_groups(grouped);
        assert_eq!(disjunct_around(grouped, &groups, Some((0, 7)), 1), (1, 3));
        assert_eq!(disjunct_around("aa or b", &[], None, 6), (5, 7));
        assert_eq!(disjunct_around("a or b", &[], None, 2), (0, 2));
        assert_eq!(disjunct_around("a or b or c", &[], None, 10), (9, 11));
        assert_eq!(disjunct_around("a or b or c", &[], None, 5), (4, 7));
    }

    #[test]
    fn a_scope_at_the_end_of_the_disjunct_is_outside_it() {
        assert!(!is_scoped("a or b", &[], &[2], 0));
        assert!(is_scoped("a or b", &[], &[1], 0));
    }

    #[test]
    fn a_parameter_is_a_dollar_followed_by_digits_at_the_end() {
        for (text, expected) in [
            ("$1", true),
            ("x = $12", true),
            ("$", false),
            ("5", false),
            ("", false),
            ("$1a", false),
        ] {
            assert_eq!(ends_with_parameter(text), expected, "{text:?}");
        }
    }
}
