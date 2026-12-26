//! check-arch rules: static lane list, DEFERRABLE lane position, board keydown listener, kb-items-retired.

use super::*;
use std::path::{Path, PathBuf};

/// LAYER 1g — no static lane list (board-lane-management, architecture-
/// design.md §8 / ADR-BOARD-LANE-001). A board's lanes are the project's OWN
/// rows (`Store::list_project_lanes`); the render/validation adapters must
/// never re-acquire a static enumeration of lane slugs. The rule follows the
/// `slugify`-ban idiom: fail the build if a static array/match enumerating
/// lane slugs (`"backlog"`, `"todo"`, …) reappears under
/// `crates/foundry-app/src` or `crates/foundry-api/src` outside `#[cfg(test)]`.
///
/// Matcher shape: within any window of 6 consecutive comment-stripped code
/// lines, string literals naming ≥ 3 DISTINCT lanes of the closed set
/// (slug or label form: backlog/Backlog, todo/Todo, in_progress/in-progress/
/// In-Progress/In Progress, done/Done, cancelled/canceled/Cancelled) flag the
/// window — a genuine lane list enumerates several lanes close together,
/// while a single hardcoded slug (e.g. one OOB column selector) does not.
///
/// The TWO documented exemptions (design contract):
///   * the store creation-seed template (`CREATION_LANE_SEED`,
///     foundry-store/src/lanes.rs) — it WRITES lane rows at project creation
///     and never renders or validates; it lives OUTSIDE the scanned dirs.
///   * `humanize_state`'s historical fallback (foundry-app/src/comments.rs) —
///     the display fallback for DEAD slugs in old change events; its function
///     body is region-skipped below.
///
/// `#[cfg(test)]` blocks are region-skipped (test fixtures may enumerate).
pub(super) fn check_no_static_lane_list(root: &Path) -> Vec<String> {
    /// `(lane identity, the quoted literal forms that name it)`.
    const LANE_TOKENS: &[(&str, &[&str])] = &[
        ("backlog", &["\"backlog\"", "\"Backlog\""]),
        ("todo", &["\"todo\"", "\"Todo\""]),
        (
            "in_progress",
            &[
                "\"in_progress\"",
                "\"in-progress\"",
                "\"In-Progress\"",
                "\"In Progress\"",
            ],
        ),
        ("done", &["\"done\"", "\"Done\""]),
        (
            "cancelled",
            &["\"cancelled\"", "\"canceled\"", "\"Cancelled\""],
        ),
    ];
    const WINDOW: usize = 6;
    const DISTINCT_LANES_THRESHOLD: usize = 3;

    let mut violations = Vec::new();
    for crate_dir in ["foundry-app", "foundry-api"] {
        let src = root.join("crates").join(crate_dir).join("src");
        for file in rust_sources(&src) {
            let Ok(contents) = std::fs::read_to_string(&file) else {
                continue;
            };
            let stripped: Vec<String> = contents.lines().map(strip_comment).collect();
            let scan = lane_scan_mask(&stripped);

            // Per-line distinct-lane sets, zeroed on skipped lines.
            let lanes_per_line: Vec<Vec<&str>> = stripped
                .iter()
                .enumerate()
                .map(|(idx, line)| {
                    if !scan[idx] {
                        return Vec::new();
                    }
                    LANE_TOKENS
                        .iter()
                        .filter(|(_, forms)| forms.iter().any(|form| line.contains(form)))
                        .map(|(lane, _)| *lane)
                        .collect()
                })
                .collect();

            for start in 0..stripped.len() {
                let end = (start + WINDOW).min(stripped.len());
                let mut distinct: Vec<&str> = lanes_per_line[start..end].concat();
                distinct.sort_unstable();
                distinct.dedup();
                if distinct.len() >= DISTINCT_LANES_THRESHOLD {
                    violations.push(format!(
                        "no-static-lane-list: {} enumerates {} lane slugs ({}) near {}:{} — a board's lanes are the project's OWN rows (Store::list_project_lanes); a static lane list in a render/validation adapter is the regression class D8 exists to end (architecture-design.md §8 / ADR-BOARD-LANE-001; exemptions: the store creation seed, humanize_state's historical fallback)",
                        handler_label(&file).replace("foundry-api", crate_dir),
                        distinct.len(),
                        distinct.join(", "),
                        rel(root, &file),
                        start + 1,
                    ));
                    break; // one violation per file names it well enough
                }
            }
        }
    }
    violations
}

/// The scan mask for [`check_no_static_lane_list`]: `false` on lines inside a
/// `#[cfg(test)]` item block or inside `fn humanize_state(`'s body (the
/// documented display-fallback exemption). Blocks are skipped by brace
/// counting from the marker line to the line where its depth returns to zero.
fn lane_scan_mask(stripped: &[String]) -> Vec<bool> {
    let mut scan = vec![true; stripped.len()];
    let mut idx = 0;
    while idx < stripped.len() {
        let line = &stripped[idx];
        if line.contains("#[cfg(test)]") || line.contains("fn humanize_state(") {
            let end = block_end(stripped, idx);
            for masked in scan.iter_mut().take(end + 1).skip(idx) {
                *masked = false;
            }
            idx = end + 1;
        } else {
            idx += 1;
        }
    }
    scan
}

/// LAYER 2 — delegate the crate-graph dependency-direction check to cargo-deny
/// against the target tree's manifest. Returns `Some(violation)` if cargo-deny
/// reports a banned edge (NAMING the forbidden crate), `None` if clean.
/// The `UNIQUE (project_id, position)` constraint on `lanes` must stay
/// `DEFERRABLE`.
///
/// This rule exists because the keyword is load-bearing and its removal is
/// SILENT. `DEFERRABLE INITIALLY IMMEDIATE` makes the constraint checked at
/// end-of-STATEMENT rather than per row, and that is the only reason two
/// shipped operations work:
///
///   * lane INSERT shifts later positions with a plain bulk `UPDATE`
///     (ADR-BOARD-LANE-003), and
///   * lane MOVE applies a whole permutation in one `CASE` statement
///     (ADR-BOARD-LANE-006).
///
/// Both were MEASURED to fail against a non-deferrable twin — insert and all
/// three candidate move shapes, the last with
/// `constraint "…" is not deferrable`. Nothing in the existing test suite
/// notices the keyword's absence until a runtime insert or move fails, because
/// no test asserts the constraint's definition. ADR-BOARD-LANE-003 recommended
/// this guard and left it unimplemented; board-lane-reorder made it a DoD item
/// once the keyword was carrying two operations by four routes.
pub(super) fn check_lane_position_deferrable(root: &Path) -> Vec<String> {
    let migration = root
        .join("crates")
        .join("foundry-store")
        .join("migrations")
        .join("0015_project_lanes.sql");
    let Ok(contents) = std::fs::read_to_string(&migration) else {
        return vec![format!(
            "check-arch: cannot read {} — the lanes position constraint could not be verified. \
             That constraint's DEFERRABLE keyword is load-bearing for lane insert \
             (ADR-BOARD-LANE-003) and lane move (ADR-BOARD-LANE-006).",
            migration.display()
        )];
    };
    // SQL comments are `--`, not `//` — `strip_comment` is the Rust stripper and
    // would leave a commented-out constraint looking live. The gold test
    // `a_commented_out_deferrable_does_not_satisfy_the_rule` failed on exactly
    // that before this line existed.
    let stripped: String = contents
        .lines()
        .map(|line| match line.find("--") {
            Some(idx) => &line[..idx],
            None => line,
        })
        .collect::<Vec<_>>()
        .join(" ");
    let flat = stripped.split_whitespace().collect::<Vec<_>>().join(" ");
    let declares_position_unique = flat.contains("UNIQUE (project_id, position)");
    if !declares_position_unique {
        return vec![format!(
            "check-arch: {} no longer declares `UNIQUE (project_id, position)` on `lanes`. \
             That constraint is the only DB-level guard against two lanes sharing a slot, and \
             lane insert + lane move both depend on its DEFERRABLE end-of-statement semantics \
             (ADR-BOARD-LANE-003 / -006).",
            migration.display()
        )];
    }
    let deferrable = flat.contains("UNIQUE (project_id, position) DEFERRABLE");
    if deferrable {
        return Vec::new();
    }
    vec![format!(
        "check-arch: `UNIQUE (project_id, position)` in {} is no longer DEFERRABLE. This breaks \
         lane INSERT (the bulk position shift, ADR-BOARD-LANE-003) and lane MOVE (the CASE \
         permutation, ADR-BOARD-LANE-006) at RUNTIME while every existing test stays green — \
         both were measured to fail with `duplicate key` against a non-deferrable constraint. \
         Restore the keyword, or change both store operations and their ADRs together.",
        migration.display()
    )]
}

/// DDD-22 / BR-4 — Escape has exactly one owner, `keyboard.js::closeTopLayer()`.
/// A drag module cancels through a closeTopLayer arm, never through a keydown
/// listener of its own. Every `board-*.js` in the served js directory is
/// scanned — listed, never hard-coded, so a new board module is covered the
/// day it lands. Only REGISTRATIONS are flagged (`addEventListener("keydown"`,
/// `.onkeydown =`, `on("keydown"`), after JS comments are stripped: the
/// DEFERRABLE rule's lesson is that a stripper for the wrong comment syntax
/// lets a commented-out case decide the verdict. A missing js directory fails
/// the rule rather than passing it vacuously.
pub(super) fn check_board_modules_have_no_keydown_listener(root: &Path) -> Vec<String> {
    let js_dir = root
        .join("crates")
        .join("foundry-app")
        .join("static")
        .join("js");
    let Ok(entries) = std::fs::read_dir(&js_dir) else {
        return vec![format!(
            "no-board-keydown: cannot list {} — no board module could be checked for a \
             keydown listener. BR-4: Escape has one owner, `keyboard.js::closeTopLayer()`.",
            js_dir.display()
        )];
    };
    let mut modules: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("board-") && n.ends_with(".js"))
        })
        .collect();
    modules.sort();
    let mut violations = Vec::new();
    for module in modules {
        let Ok(source) = std::fs::read_to_string(&module) else {
            violations.push(format!(
                "no-board-keydown: cannot read {} — it could not be checked for a keydown \
                 listener.",
                rel(root, &module)
            ));
            continue;
        };
        for (idx, line) in strip_js_comments(&source).lines().enumerate() {
            if registers_keydown_listener(line) {
                violations.push(format!(
                    "no-board-keydown: {}:{} registers a keydown listener. BR-4: Escape has \
                     one owner, `keyboard.js::closeTopLayer()` — cancel through a \
                     closeTopLayer arm instead.",
                    rel(root, &module),
                    idx + 1
                ));
            }
        }
    }
    violations
}

/// True when `code` (one comment-stripped line) registers a keydown listener:
/// `addEventListener(\s*["'`]keydown["'`]`, `\.onkeydown\s*=`, or
/// `on(\s*["']keydown["']`. The bare word in a string is not a registration.
fn registers_keydown_listener(code: &str) -> bool {
    let quoted_keydown_follows = |rest: &str, quotes: &[char]| -> bool {
        let rest = rest.trim_start();
        let mut it = rest.chars();
        let Some(open) = it.next() else {
            return false;
        };
        let tail = it.as_str();
        quotes.contains(&open)
            && tail
                .strip_prefix("keydown")
                .and_then(|after| after.chars().next())
                .is_some_and(|close| quotes.contains(&close))
    };
    let after_each = |needle: &str| -> Vec<&str> {
        code.match_indices(needle)
            .map(|(idx, _)| &code[idx + needle.len()..])
            .collect()
    };
    after_each("addEventListener(")
        .into_iter()
        .any(|rest| quoted_keydown_follows(rest, &['"', '\'', '`']))
        || after_each(".onkeydown")
            .into_iter()
            .any(|rest| rest.trim_start().starts_with('='))
        || after_each("on(")
            .into_iter()
            .any(|rest| quoted_keydown_follows(rest, &['"', '\'']))
}

// ---- check_kb_items_retired — keyboard-shortcut-bindings ADR-008 -----------
//
// ADR-008 deleted the hidden keyboard-navigation carrier
// `<ul id="kb-items" hidden aria-hidden="true">` WHOLE, and with it the
// acceptance assertion that the carrier carried an ascending issue-number
// order. The carrier contradicted the locked navigation model (D-4) on three
// independent counts: its flat ASC-by-number order is not the visible board's
// column-grouped DESC order, a `hidden` element can take no focus ring and
// answers `scrollIntoView` with nothing, and `aria-hidden="true"` hides it from
// assistive technology. It also had zero browser consumers, ever.
//
// Its absence is a LAW, and a source-shape acceptance test is the wrong home
// for one (a test must not pin source shape), so the law lives here. What the
// retired test asserted about the USER's navigation order is covered by the
// browser lane (ADR-007) against the visible cards.

/// The retired carrier's id, as markup and a Rust identifier spell it. Both
/// spellings are the same dead concept. The rule enforces ADR-008 over the
/// three foundry-app roots that could re-ship the carrier (templates, static
/// js, src) — not ADR-008's wider "zero hits under `crates/`" litmus: the
/// keyboard-shortcut-bindings feature file still names it in prose and in its
/// `@kb-items-collision` tag, which ship nothing. Known bypass, by design: the
/// Rust arm blanks string-literal contents (so prose and doc strings never
/// trip it), so markup re-emitted from a Rust string — `format!("<ul
/// id=\"kb-items\" …>")` — passes this rule; the browser lane (ADR-007) is the
/// observation that catches a carrier rendered that way.
const KB_ITEMS_SPELLINGS: [&str; 2] = ["kb-items", "kb_items"];

const KB_ITEMS_ID: &str = "kb-items-retired";
const KB_ITEMS_REFERENCE: &str =
    "keyboard-shortcut-bindings ADR-008 (retire #kb-items whole), D-4, ADR-007";

/// The three places a re-introduced carrier would have to live: the markup
/// that emits it, the script that would walk it, and the Rust that would build
/// its rows. Each is fail-closed on a directory that cannot be listed — a
/// rule that goes quiet when its subject moves is no rule.
const KB_ITEMS_SCANNED: [(&str, &[&str]); 3] = [
    ("crates/foundry-app/templates", &["html"]),
    ("crates/foundry-app/static/js", &["js"]),
    ("crates/foundry-app/src", &["rs"]),
];

/// ADR-008 — nothing under `foundry-app`'s templates, board scripts or source
/// names the retired keyboard-navigation carrier.
///
/// Each file is read in its own language before the search, so a mention in
/// PROSE never decides the verdict: Askama and HTML comment bodies are blanked
/// in templates, `//` and `/* … */` in scripts, and in Rust both the comments
/// and every string literal's CONTENTS (the `RustSource` convention). That
/// leaves the Rust arm reading code — a `kb_items` field, binding or function,
/// which is the only way the carrier could come back on that side, since the
/// markup id is what templates and scripts own.
pub(super) fn check_kb_items_retired(root: &Path) -> Vec<String> {
    let mut violations = Vec::new();
    for (dir, extensions) in KB_ITEMS_SCANNED {
        let scanned = root.join(dir);
        if !scanned.is_dir() {
            violations.push(format!(
                "{KB_ITEMS_ID}: cannot list {} — the retired keyboard-navigation carrier \
                 `kb-items` could not be looked for there, so its absence is unchecked. HOW: \
                 restore the directory, or move this rule's scan root to where that code lives \
                 now ({KB_ITEMS_REFERENCE}).",
                scanned.display()
            ));
            continue;
        }
        for file in files_with_extensions(&scanned, extensions) {
            let Ok(contents) = std::fs::read_to_string(&file) else {
                violations.push(format!(
                    "{KB_ITEMS_ID}: cannot read {} — it could not be checked for the retired \
                     keyboard-navigation carrier `kb-items` ({KB_ITEMS_REFERENCE}).",
                    rel(root, &file)
                ));
                continue;
            };
            let code = kb_items_readable_code(&file, &contents);
            for (index, line) in code.lines().enumerate() {
                if let Some(spelling) = KB_ITEMS_SPELLINGS
                    .into_iter()
                    .find(|spelling| find_sql_word(line, spelling, 0).is_some())
                {
                    violations.push(kb_items_violation(rel(root, &file), index + 1, spelling));
                }
            }
        }
    }
    violations
}

/// One file with its prose blanked, by its own language. Newlines survive every
/// arm, so a reported line number is the line of the original file.
fn kb_items_readable_code(file: &Path, contents: &str) -> String {
    match file.extension().and_then(|e| e.to_str()) {
        Some("html") => strip_markup_comments(contents),
        Some("js") => strip_js_comments(contents),
        _ => RustSource::scan(contents).code,
    }
}

fn kb_items_violation(file: String, line: usize, spelling: &str) -> String {
    format!(
        "{KB_ITEMS_ID}: {file}:{line} names `{spelling}`, the retired keyboard-navigation \
         carrier. ADR-008 deleted it whole: its flat ascending-by-number order is not the \
         order the board renders, and a `hidden`, `aria-hidden` list can take no focus ring \
         and cannot be scrolled to — so j/k walking it walks something no member can see, \
         for a consumer that never existed. HOW: walk the VISIBLE `.issue-card` elements in \
         DOM order (D-4) and delete this line; the user-observable order is asserted by the \
         browser lane, not by a hidden carrier ({KB_ITEMS_REFERENCE})."
    )
}

#[cfg(test)]
mod tests {
    //! Split out of `check_arch::tests`,
    //! which keeps the fixtures these tests share.
    use super::*;
    use crate::check_arch::tests::stage;

    /// The shipped 0015 shape — DEFERRABLE present. Must NOT be flagged.
    const LANES_MIGRATION_DEFERRABLE: &str = "CREATE TABLE lanes (\n\
    id UUID PRIMARY KEY,\n\
    position INTEGER NOT NULL CHECK (position >= 0),\n\
    UNIQUE (project_id, slug),\n\
    UNIQUE (project_id, position) DEFERRABLE INITIALLY IMMEDIATE\n);\n";

    fn stage_lanes_migration(sql: &str) -> tempfile::TempDir {
        stage(&[(
            "crates/foundry-store/migrations/0015_project_lanes.sql",
            sql,
        )])
    }

    #[test]
    fn deferrable_position_constraint_is_accepted() {
        let tree = stage_lanes_migration(LANES_MIGRATION_DEFERRABLE);
        assert!(
            check_lane_position_deferrable(tree.path()).is_empty(),
            "the shipped 0015 shape declares DEFERRABLE and must not be flagged"
        );
    }

    #[test]
    fn dropping_deferrable_is_flagged() {
        // The exact silent regression this rule exists for: a "tidy-up"
        // migration that drops one keyword. Lane insert (ADR-BOARD-LANE-003)
        // and lane move (ADR-BOARD-LANE-006) both break at RUNTIME while every
        // other test stays green.
        let tree = stage_lanes_migration(
            &LANES_MIGRATION_DEFERRABLE.replace(" DEFERRABLE INITIALLY IMMEDIATE", ""),
        );
        let violations = check_lane_position_deferrable(tree.path());
        assert_eq!(violations.len(), 1, "dropping DEFERRABLE must be flagged");
        assert!(
            violations[0].contains("no longer DEFERRABLE"),
            "the message must name what broke: {}",
            violations[0]
        );
    }

    #[test]
    fn dropping_the_position_constraint_entirely_is_flagged() {
        let tree = stage_lanes_migration(
            // NB: the const uses `\` line continuations, so Rust has already
            // stripped the leading indentation — match without it.
            &LANES_MIGRATION_DEFERRABLE.replace(
                "UNIQUE (project_id, position) DEFERRABLE INITIALLY IMMEDIATE\n",
                "",
            ),
        );
        let violations = check_lane_position_deferrable(tree.path());
        assert_eq!(violations.len(), 1);
        assert!(
            violations[0].contains("no longer declares"),
            "{}",
            violations[0]
        );
    }

    #[test]
    fn a_commented_out_deferrable_does_not_satisfy_the_rule() {
        // Comments are stripped before matching, so a keyword surviving only
        // inside a comment must NOT count as present.
        let tree = stage_lanes_migration(
            "CREATE TABLE lanes (\n\
             -- UNIQUE (project_id, position) DEFERRABLE INITIALLY IMMEDIATE\n\
             UNIQUE (project_id, position)\n);\n",
        );
        let violations = check_lane_position_deferrable(tree.path());
        assert_eq!(
            violations.len(),
            1,
            "a commented-out keyword is not a live one"
        );
        assert!(
            violations[0].contains("no longer DEFERRABLE"),
            "{}",
            violations[0]
        );
    }

    #[test]
    fn a_missing_migration_is_flagged_rather_than_silently_passing() {
        let tree = stage(&[(
            "crates/foundry-store/migrations/0001_init.sql",
            "SELECT 1;\n",
        )]);
        assert_eq!(
            check_lane_position_deferrable(tree.path()).len(),
            1,
            "an unreadable 0015 must FAIL the guard, never pass it vacuously"
        );
    }

    // ---- DDD-22 / BR-4: no board-*.js registers a keydown listener --------

    const JS_DIR: &str = "crates/foundry-app/static/js";

    fn stage_js(files: &[(&str, &str)]) -> tempfile::TempDir {
        let staged: Vec<(String, &str)> = files
            .iter()
            .map(|(name, body)| (format!("{JS_DIR}/{name}"), *body))
            .collect();
        let borrowed: Vec<(&str, &str)> = staged.iter().map(|(p, b)| (p.as_str(), *b)).collect();
        stage(&borrowed)
    }

    fn shipped_js(name: &str) -> String {
        std::fs::read_to_string(workspace_root().join(JS_DIR).join(name))
            .unwrap_or_else(|e| panic!("read shipped {name}: {e}"))
    }

    #[test]
    fn shipped_board_modules_pass() {
        let dnd = shipped_js("board-dnd.js");
        let lane = shipped_js("board-lane-dnd.js");
        assert!(
            lane.contains("keydown"),
            "ANTI-VACUITY: board-lane-dnd.js is expected to mention `keydown` in a comment"
        );
        let tree = stage_js(&[("board-dnd.js", &dnd), ("board-lane-dnd.js", &lane)]);
        let violations = check_board_modules_have_no_keydown_listener(tree.path());
        assert_eq!(violations.len(), 0, "{violations:?}");
    }

    #[test]
    fn a_keydown_listener_in_a_board_module_is_flagged() {
        let tree = stage_js(&[(
            "board-dnd.js",
            "const a = 1;\n\ndocument.addEventListener(\"keydown\", (e) => cancel(e));\n",
        )]);
        let violations = check_board_modules_have_no_keydown_listener(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            violations[0].contains("board-dnd.js:3"),
            "{}",
            violations[0]
        );
        assert!(
            violations[0].contains("keyboard.js::closeTopLayer()"),
            "the message must name BR-4's single Escape owner: {}",
            violations[0]
        );
    }

    #[test]
    fn a_commented_out_keydown_listener_is_not_flagged() {
        let tree = stage_js(&[(
            "board-dnd.js",
            "// document.addEventListener('keydown', onKey);\nconst a = 1;\n",
        )]);
        let violations = check_board_modules_have_no_keydown_listener(tree.path());
        assert_eq!(violations.len(), 0, "{violations:?}");
    }

    #[test]
    fn a_block_commented_keydown_listener_is_not_flagged() {
        let tree = stage_js(&[(
            "board-dnd.js",
            "/* legacy:\n   window.addEventListener(`keydown`, onKey); */\nconst a = 1;\n",
        )]);
        let violations = check_board_modules_have_no_keydown_listener(tree.path());
        assert_eq!(violations.len(), 0, "{violations:?}");
    }

    #[test]
    fn an_onkeydown_assignment_is_flagged() {
        let tree = stage_js(&[("board-dnd.js", "card.onkeydown = handler;\n")]);
        let violations = check_board_modules_have_no_keydown_listener(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
    }

    #[test]
    fn a_new_board_module_is_scanned() {
        let tree = stage_js(&[
            ("board-dnd.js", "const a = 1;\n"),
            ("board-foo.js", "board.on('keydown', cancel);\n"),
        ]);
        let violations = check_board_modules_have_no_keydown_listener(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            violations[0].contains("board-foo.js:1"),
            "{}",
            violations[0]
        );
    }

    #[test]
    fn keyboard_js_is_out_of_scope() {
        let tree = stage_js(&[
            ("board-dnd.js", "const a = 1;\n"),
            (
                "keyboard.js",
                "document.addEventListener(\"keydown\", closeTopLayer);\n",
            ),
        ]);
        let violations = check_board_modules_have_no_keydown_listener(tree.path());
        assert_eq!(violations.len(), 0, "{violations:?}");
    }

    #[test]
    fn the_word_keydown_in_a_string_is_not_a_listener() {
        let tree = stage_js(&[("board-dnd.js", "console.log(\"no keydown here\");\n")]);
        let violations = check_board_modules_have_no_keydown_listener(tree.path());
        assert_eq!(violations.len(), 0, "{violations:?}");
    }

    #[test]
    fn a_missing_js_directory_is_flagged() {
        let tree = stage(&[("crates/foundry-app/src/main.rs", "fn main() {}\n")]);
        let violations = check_board_modules_have_no_keydown_listener(tree.path());
        assert_eq!(
            violations.len(),
            1,
            "a missing js directory must FAIL the guard, never pass it vacuously: {violations:?}"
        );
    }

    // ---- ADR-008: the retired keyboard-navigation carrier stays retired ----

    /// A tree with all three scan roots present, so a staged case fails for
    /// the carrier it names and never for a directory the rule cannot find.
    fn kb_items_tree(files: &[(&str, &str)]) -> tempfile::TempDir {
        let mut staged = vec![
            ("crates/foundry-app/templates/base.html", "<head></head>\n"),
            ("crates/foundry-app/static/js/keyboard.js", "const a = 1;\n"),
            ("crates/foundry-app/src/views.rs", "pub struct BoardPage;\n"),
        ];
        staged.extend_from_slice(files);
        stage(&staged)
    }

    /// The carrier back in each of the three places it could return to: the
    /// markup that emits it, the script that would walk it, and the Rust that
    /// would build its rows. One violation each, located, citing ADR-008.
    #[test]
    fn kb_items_retired_the_carrier_in_a_template_script_or_source_is_flagged() {
        let tree = kb_items_tree(&[
            (
                "crates/foundry-app/templates/board.html",
                "<div class=\"board\">\n<ul id=\"kb-items\" hidden aria-hidden=\"true\"></ul>\n</div>\n",
            ),
            (
                "crates/foundry-app/static/js/board-nav.js",
                "const list = document.getElementById(\"kb-items\");\n",
            ),
            (
                "crates/foundry-app/src/projects.rs",
                "fn page() -> BoardPage {\n    let kb_items: Vec<String> = Vec::new();\n    BoardPage { kb_items }\n}\n",
            ),
        ]);
        let violations = check_kb_items_retired(tree.path());
        for (location, spelling) in [
            ("crates/foundry-app/templates/board.html:2", "kb-items"),
            ("crates/foundry-app/static/js/board-nav.js:1", "kb-items"),
            ("crates/foundry-app/src/projects.rs:2", "kb_items"),
        ] {
            assert!(
                violations.iter().any(|v| v.contains(location)
                    && v.contains(&format!("names `{spelling}`"))
                    && v.contains("ADR-008")),
                "expected the carrier flagged at {location} as {spelling}, citing ADR-008: \
                 {violations:?}"
            );
        }
        assert_eq!(
            violations.len(),
            4,
            "one violation per naming — the Rust source names it twice: {violations:?}"
        );
    }

    /// PROSE is not the carrier. Each language's comments are blanked before
    /// the search, and in Rust a string literal's contents are too (the
    /// `RustSource` convention) — the markup id is owned by templates and
    /// scripts, which is where the law bites.
    #[test]
    fn kb_items_retired_a_tree_that_only_mentions_the_carrier_in_prose_passes() {
        let tree = kb_items_tree(&[
            (
                "crates/foundry-app/templates/board.html",
                "<!-- the hidden kb-items carrier is gone (ADR-008) -->\n<div class=\"board\"></div>\n",
            ),
            (
                "crates/foundry-app/static/js/board-nav.js",
                "// j/k used to walk #kb-items; they walk the visible cards now.\nconst a = 1;\n",
            ),
            (
                "crates/foundry-app/src/projects.rs",
                "//! ADR-008 retired the kb_items carrier.\nfn page() { let _ = \"kb-items\"; }\n",
            ),
        ]);
        let violations = check_kb_items_retired(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn kb_items_retired_a_missing_scan_root_fails_the_rule() {
        let none = stage(&[("README.md", "nothing here\n")]);
        assert_eq!(
            check_kb_items_retired(none.path()).len(),
            KB_ITEMS_SCANNED.len(),
            "a tree with none of the three scan roots must FAIL once per root, never pass \
             vacuously"
        );
        let no_js = stage(&[
            ("crates/foundry-app/templates/base.html", "<head></head>\n"),
            ("crates/foundry-app/src/views.rs", "pub struct BoardPage;\n"),
        ]);
        let violations = check_kb_items_retired(no_js.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            violations[0].contains("static/js"),
            "the refusal must name the directory it could not list: {}",
            violations[0]
        );
    }

    /// The law as shipped. ADR-008's own litmus, run by the gate rather than
    /// believed: zero hits in the app's markup, scripts and source.
    #[test]
    fn kb_items_retired_the_shipped_tree_passes() {
        let root = workspace_root();
        for (dir, _) in KB_ITEMS_SCANNED {
            assert!(
                root.join(dir).is_dir(),
                "ANTI-VACUITY: {dir} is the directory this rule scans; with it absent the \
                 clean verdict below would mean nothing"
            );
        }
        let board = root.join("crates/foundry-app/templates/board.html");
        assert!(
            board.is_file(),
            "ANTI-VACUITY: {} is the carrier's former home and the file a re-introduction \
             would most likely land in",
            board.display()
        );
        let violations = check_kb_items_retired(&root);
        assert!(violations.is_empty(), "{violations:?}");
    }

    /// board-lane-management D8 (architecture-design.md §8): a static
    /// array/match enumerating lane slugs under foundry-app/foundry-api src
    /// is flagged; a lone hardcoded slug, the `humanize_state` fallback body,
    /// and `#[cfg(test)]` fixtures are NOT.
    #[test]
    fn static_lane_list_is_flagged_but_exemptions_are_not() {
        // CLEAN: a single column selector literal + lane-row-driven render.
        let clean = stage(&[(
            "crates/foundry-app/src/issues.rs",
            "let oob = format!(\"beforeend:[data-column='backlog']\");\n\
             for lane in board.lanes { render(lane.slug, lane.label); }\n",
        )]);
        assert!(
            check_no_static_lane_list(clean.path()).is_empty(),
            "lane-row-driven render with one hardcoded selector must NOT be flagged: {:?}",
            check_no_static_lane_list(clean.path())
        );

        // PLANTED: a reintroduced static lane array (the DEFAULT_COLUMNS shape).
        let array = stage(&[(
            "crates/foundry-app/src/projects.rs",
            "const COLS: &[&str] = &[\"Backlog\", \"Todo\", \"In-Progress\", \"Done\"];\n",
        )]);
        let found = check_no_static_lane_list(array.path());
        assert!(
            !found.is_empty() && found[0].contains("projects.rs:1"),
            "a static lane array must be flagged and NAME file:line: {found:?}"
        );

        // PLANTED: a reintroduced label→slug match (the column_label_to_state
        // shape) in foundry-api, arms on separate lines.
        let arms = stage(&[(
            "crates/foundry-api/src/lib.rs",
            "fn to_state(label: &str) -> &str {\n\
             match label {\n\
             \"Backlog\" => \"backlog\",\n\
             \"Todo\" => \"todo\",\n\
             \"Done\" => \"done\",\n\
             _ => \"\",\n\
             }\n}\n",
        )]);
        assert!(
            !check_no_static_lane_list(arms.path()).is_empty(),
            "a multi-line lane match must be flagged: {:?}",
            check_no_static_lane_list(arms.path())
        );

        // EXEMPT: humanize_state's historical fallback body (comments.rs) and
        // a #[cfg(test)] fixture enumerating grandfather lanes.
        let exempt = stage(&[(
            "crates/foundry-app/src/comments.rs",
            "pub(crate) fn humanize_state(slug: &str) -> String {\n\
             match slug {\n\
             \"backlog\" => \"Backlog\".to_string(),\n\
             \"todo\" => \"Todo\".to_string(),\n\
             \"done\" => \"Done\".to_string(),\n\
             other => other.to_string(),\n\
             }\n}\n\
             #[cfg(test)]\n\
             mod tests {\n\
             fn lanes() -> Vec<(&'static str, &'static str)> {\n\
             vec![(\"backlog\", \"Backlog\"), (\"todo\", \"Todo\"), (\"done\", \"Done\")]\n\
             }\n}\n",
        )]);
        assert!(
            check_no_static_lane_list(exempt.path()).is_empty(),
            "the humanize_state fallback and #[cfg(test)] fixtures must NOT be flagged: {:?}",
            check_no_static_lane_list(exempt.path())
        );
    }

    /// The `#[cfg(test)]` region-skip must end EXACTLY at the block close
    /// (added at DELIVER Phase 5: mutation testing showed the brace-counting
    /// arithmetic in `block_end`/`lane_scan_mask` survived the coarse
    /// exemption fixture above). Four boundary fixtures:
    ///   1. a static lane list AFTER a long `#[cfg(test)]` mod IS flagged —
    ///      the mask may not overrun the closing brace;
    ///   2. a lane enumeration DEEP inside a `#[cfg(test)]` mod (beyond the
    ///      bare-attribute lookahead) and ON the block-closing line is NOT
    ///      flagged — the mask covers the whole block through its last line;
    ///   3. a single-line `#[cfg(test)]` item masks only itself and the scan
    ///      resumes on the very next line, where a planted list IS flagged;
    ///   4. a bare `#[cfg(test)]` attribute that never opens a block masks
    ///      the conservative 4-line lookahead — a lane list on the last
    ///      looked-ahead line is NOT flagged.
    #[test]
    fn cfg_test_masking_ends_exactly_at_the_block_close() {
        // 1. The mask may not overrun: production list after a LONG test mod.
        let after_long_mod = stage(&[(
            "crates/foundry-app/src/projects.rs",
            "#[cfg(test)]\n\
             mod tests {\n\
             fn a() { let x = 1; }\n\
             fn b() { let y = 2; }\n\
             fn c() { let z = 3; }\n\
             fn d() { let w = 4; }\n\
             }\n\
             const COLS: &[&str] = &[\"Backlog\", \"Todo\", \"Done\"];\n",
        )]);
        let found = check_no_static_lane_list(after_long_mod.path());
        assert!(
            !found.is_empty(),
            "a lane list AFTER the #[cfg(test)] block must be flagged (the mask may not overrun to EOF): {found:?}"
        );

        // 2. The mask covers the whole block: lane fixture deep inside the
        //    mod, enumerated on the block-CLOSING line itself.
        let deep_fixture = stage(&[(
            "crates/foundry-app/src/projects.rs",
            "#[cfg(test)]\n\
             mod tests {\n\
             fn setup() { let a = 1; }\n\
             fn more() { let b = 2; }\n\
             fn lanes() -> Vec<(&'static str, &'static str)> {\n\
             vec![(\"backlog\", \"Backlog\"), (\"todo\", \"Todo\"), (\"done\", \"Done\")] } }\n",
        )]);
        assert!(
            check_no_static_lane_list(deep_fixture.path()).is_empty(),
            "a lane fixture on the deep block-closing line must be masked: {:?}",
            check_no_static_lane_list(deep_fixture.path())
        );

        // 3. Single-line #[cfg(test)] item: the scan resumes on the NEXT line.
        let single_line = stage(&[(
            "crates/foundry-app/src/projects.rs",
            "#[cfg(test)] mod t { fn x() {} }\n\
             const COLS: &[&str] = &[\"Backlog\", \"Todo\", \"Done\"];\n",
        )]);
        assert!(
            !check_no_static_lane_list(single_line.path()).is_empty(),
            "a lane list right after a SINGLE-LINE test item must be flagged"
        );

        // 4. Bare attribute, no block: the conservative lookahead masks
        //    exactly 4 following lines (the documented stop-after-lookahead).
        let bare_attribute = stage(&[(
            "crates/foundry-app/src/projects.rs",
            "#[cfg(test)]\n\
             use a;\n\
             use b;\n\
             use c;\n\
             const COLS: &[&str] = &[\"Backlog\", \"Todo\", \"Done\"];\n",
        )]);
        assert!(
            check_no_static_lane_list(bare_attribute.path()).is_empty(),
            "the bare-attribute lookahead must mask its 4-line window: {:?}",
            check_no_static_lane_list(bare_attribute.path())
        );
    }
}
