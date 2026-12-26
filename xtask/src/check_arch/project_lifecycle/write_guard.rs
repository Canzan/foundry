//! check-arch rules: project-lifecycle-write-guard.

use super::*;
use std::collections::BTreeSet;
use std::path::Path;

/// `project-lifecycle-write-guard` (ADR-PROJECT-LIFECYCLE-002 decision 7).
///
/// In `crates/foundry-store/src`, every function body that writes `issues`,
/// `comments`, `issue_attachments`, `lanes` or `issue_change_events` must call
/// `lock_live_project(` on the transaction that then performs the writes, before
/// the first write (DDD-7: "the guard is the first statement of the writer's
/// transaction"; DISTILL DIST-10 tightened DESIGN's "with or without
/// `.begin()`", since a guard on a pooled connection or an autocommit write
/// releases the row lock before the write lands). "Writes" is an SQL
/// `INSERT INTO` / `UPDATE` / `DELETE FROM` on those tables (rule 1's lexical
/// rules), or a call to a transaction-taking writing helper (a function with a
/// transaction or connection parameter whose body writes, directly or through
/// another such helper; computed in a first pass). The helpers themselves are
/// exempt; a call to a self-transacting function is not a write in the caller.
/// `insert_issue_attempt` is exempt only while its first SQL literal is
/// `UPDATE live_projects`. A `format!` / `concat!` whose literal pieces, joined,
/// write a guarded table is a write at the macro. A DML template with an
/// interpolation in the table position is a violation (DDL and column-list
/// interpolation are out of scope). Allow-list: [`WRITE_GUARD_ALLOW_LIST`],
/// by file and item path.
///
/// The guard's `bool` gates the write: the call is the condition of an
/// `if !…` / `match` whose false path returns early (or of a plain `if` whose
/// block holds the write), or it is bound by `let` and that binding is tested
/// the same way before the first write. A bare `lock_live_project(…).await?;`
/// or an untested binding guards nothing. The gate stands in the block of the
/// first write or in a block enclosing it, never in a branch that does not
/// dominate it. A `const` / `static` whose literal writes a guarded table is a
/// write in every `fn` naming it; such a literal outside any `fn` and any named
/// `const` / `static` is a violation at its `file:line`.
///
/// Contract the gold tests pin: every violation starts
/// `project-lifecycle-write-guard: `, names the file, and names the function as
/// `` `fn name` ``; a `format!`/`concat!` violation names `file:line` of the
/// template. A missing `crates/` or store `src` fails the rule.
pub(in crate::check_arch) fn check_project_lifecycle_write_guard(root: &Path) -> Vec<String> {
    let crates_dir = root.join("crates");
    if std::fs::read_dir(&crates_dir).is_err() {
        return vec![format!(
            "{WRITE_GUARD_ID}: cannot list {} — no store writer could be checked for the \
             live-project guard ({WRITE_GUARD_REFERENCE}).",
            crates_dir.display()
        )];
    }
    let store_src = root.join(WRITE_GUARD_STORE_SRC);
    if !store_src.is_dir() {
        return vec![format!(
            "{WRITE_GUARD_ID}: cannot list {WRITE_GUARD_STORE_SRC} — no store writer could be \
             checked for the live-project guard ({WRITE_GUARD_REFERENCE})."
        )];
    }
    let (sources, unreadable) = files_under(&store_src, "rs", &|_| false);
    let mut violations: Vec<String> = unreadable
        .iter()
        .map(|dir| {
            format!(
                "{WRITE_GUARD_ID}: cannot list {} ({WRITE_GUARD_REFERENCE}).",
                rel(root, dir)
            )
        })
        .collect();
    let mut scanned = Vec::new();
    for file in &sources {
        let Ok(contents) = std::fs::read_to_string(file) else {
            violations.push(format!(
                "{WRITE_GUARD_ID}: cannot read {} ({WRITE_GUARD_REFERENCE}).",
                rel(root, file)
            ));
            continue;
        };
        let source = RustSource::scan(&contents);
        violations.extend(interpolated_dml_tables(&source).into_iter().map(|line| {
            format!(
                "{WRITE_GUARD_ID}: {}:{line} builds an INSERT INTO / UPDATE / DELETE FROM with \
                 an interpolated table — the guard rule cannot see which table it writes; name \
                 the table in the literal ({WRITE_GUARD_REFERENCE}).",
                rel(root, file)
            )
        }));
        scanned.push((rel(root, file), source));
    }
    let mut writing_items = BTreeSet::new();
    for (file, source) in &scanned {
        let (named, loose) = item_writes(source);
        writing_items.extend(named);
        violations.extend(loose.into_iter().map(|line| {
            format!(
                "{WRITE_GUARD_ID}: {file}:{line} writes a project's issues, comments, \
                 attachments, lanes, change events, routes or email choices from a literal outside any fn and any \
                 named const or static — the guard rule cannot see which writer runs it \
                 ({WRITE_GUARD_REFERENCE})."
            )
        }));
    }
    let functions: Vec<StoreFn> = scanned
        .iter()
        .flat_map(|(file, source)| StoreFn::all_in(file, source, &writing_items))
        .collect();
    let helpers = writing_helpers(&functions);
    let allocator = BlockAllocator::read(&functions);
    violations.extend(
        functions
            .iter()
            .filter(|function| function.must_hold_the_guard(&helpers, &allocator))
            .filter(|function| !function.holds_the_guard_across_its_writes(&helpers))
            .map(|function| {
                format!(
                    "{WRITE_GUARD_ID}: {}:{} fn `{}` writes a project's issues, comments, \
                     attachments, lanes, change events, routes or email choices without lock_live_project( on the \
                     transaction that performs the write, before its first write — a write \
                     queued behind a project delete would land under the deleted project \
                     ({WRITE_GUARD_REFERENCE}).",
                    function.file, function.line, function.name
                )
            }),
    );
    violations
}

/// The tables a project's writers write under it; each such write holds the
/// live-project guard (DDD-7).
///
/// external-integration-plugins rule 4 adds a project's route writers and
/// (slice 05) its members' email-choice writers (DESIGN [REF] check-arch and
/// Dependency Rules 4; ADR-EIP-002 decision 3).
const GUARDED_CHILD_TABLES: [&str; 8] = [
    "issues",
    "comments",
    "issue_attachments",
    "lanes",
    "issue_change_events",
    "integration_routes",
    "integration_route_lanes",
    "integration_email_choices",
];

/// Writers allow-listed (DDD-22), each named by file and enclosing item path
/// (never by bare name): the tombstone GC (D12) and the writers that create the
/// project they write under, in the same transaction, so no delete can be
/// queued on it — `insert_project`, and the two bootstrap doors that seed the
/// first workspace's project through `seed_initial_workspace` (a helper
/// DESIGN's list did not name).
const WRITE_GUARD_ALLOW_LIST: [(&str, &[(&str, &str)]); 4] = [
    (
        "crates/foundry-store/src/lib.rs",
        &[("impl", "Store"), ("fn", "gc_tombstoned_comments")],
    ),
    (
        "crates/foundry-store/src/lib.rs",
        &[("impl", "Store"), ("fn", "insert_project")],
    ),
    (
        "crates/foundry-store/src/lib.rs",
        &[("impl", "Store"), ("fn", "create_initial_workspace")],
    ),
    (
        "crates/foundry-store/src/lib.rs",
        &[
            ("impl", "Store"),
            ("fn", "claim_bootstrap_and_create_workspace"),
        ],
    ),
];

/// Issue create's attempt, whose counter `UPDATE live_projects` is its guard.
const ISSUE_CREATE_ATTEMPT: &str = "insert_issue_attempt";

/// The named owner of the block-allocating counter statement
/// (`crates/foundry-store/src/issue_move.rs::allocate_number_block`,
/// bulk-move-issues D3).
///
/// Calling it before the first write is the SAME guard as spelling that
/// `UPDATE live_projects SET next_issue_number …` inline, which this rule
/// already accepts for issue create: the statement's own `WHERE` names
/// `live_projects`, so it queues behind a held project delete and, once that
/// delete commits, matches no live row — nothing can land under a deleted
/// project. The arm exists because the cross-project mover must take the two
/// project rows in ascending uuid order, so its counter statement is sometimes
/// its FIRST row acquisition and sometimes its second, and naming the one
/// owner of that statement is what lets the rule read either order. Like the
/// inline arm, it says nothing about any OTHER project the writer touches;
/// that is what the explicit `lock_live_project` call is for.
///
/// The NAME alone is not the guard: [`BlockAllocator`] reads the named `fn`'s
/// own body too.
const BLOCK_ALLOCATOR: &str = "allocate_number_block";

/// What the [`BLOCK_ALLOCATOR`] arm may speak for: whether the scanned tree's
/// `fn`s of that name really open with the counter `UPDATE live_projects`.
///
/// The arm keys on a NAME and a call order, and neither says anything about
/// what the called `fn` does (review finding: the exemption never read the
/// allocator's body, so a `fn allocate_number_block` that touches no
/// `live_projects` row exempted every writer that called it). So the body is
/// read here, by the same `first_sql_is_counter` predicate the inline arm uses
/// for issue create.
///
/// EVERY bearer of the name must own that statement, and there must be one: a
/// second `fn` of the same name that does not acquire the row would otherwise
/// disarm the arm for its own callers while the real allocator kept it alive,
/// and a tree with no allocator at all leaves the arm speaking for nothing.
struct BlockAllocator {
    counter_is_the_first_statement: bool,
}

impl BlockAllocator {
    fn read(functions: &[StoreFn]) -> Self {
        let bearers: Vec<&StoreFn> = functions
            .iter()
            .filter(|function| function.name == BLOCK_ALLOCATOR)
            .collect();
        BlockAllocator {
            counter_is_the_first_statement: !bearers.is_empty()
                && bearers.iter().all(|bearer| bearer.first_sql_is_counter),
        }
    }

    /// TRUE when calling it acquires the target's `live_projects` row, so the
    /// call can stand in for an explicit `lock_live_project`.
    fn acquires_the_project_row(&self) -> bool {
        self.counter_is_the_first_statement
    }
}

const WRITE_GUARD_CALL: &str = "lock_live_project";
const WRITE_GUARD_ID: &str = "project-lifecycle-write-guard";
const WRITE_GUARD_STORE_SRC: &str = "crates/foundry-store/src";
const WRITE_GUARD_REFERENCE: &str =
    "project-lifecycle DDD-7, DDD-22, ADR-PROJECT-LIFECYCLE-002 decision 2, DIST-10; \
     external-integration-plugins rule 4";

/// One `fn` of a store source, as rule 2 reads it: where it stands, whether it
/// takes a transaction or connection, and the offsets (in its file's
/// [`RustSource::code`]) of its direct writes, its valid guards and its body.
struct StoreFn {
    file: String,
    name: String,
    line: usize,
    takes_connection: bool,
    body: String,
    body_start: usize,
    direct_writes: Vec<usize>,
    autocommit_write: bool,
    guards: Vec<Guard>,
    first_sql_is_counter: bool,
    allow_listed: bool,
}

impl StoreFn {
    /// Every `fn` with a body in `source`; a literal belongs to the innermost.
    /// A `concat!` / `format!` whose joined pieces write a guarded table (no
    /// one piece doing so) is a direct write at the macro.
    /// A word naming one of `writing_items` (a `const` / `static` whose literal
    /// writes a guarded table) is a direct write where it stands.
    fn all_in(file: &str, source: &RustSource, writing_items: &BTreeSet<String>) -> Vec<StoreFn> {
        let spans = fn_spans(&source.code);
        let templates = macro_calls(source);
        let allowed: Vec<(usize, usize)> = WRITE_GUARD_ALLOW_LIST
            .iter()
            .filter(|(allowed_file, _)| *allowed_file == file)
            .flat_map(|(_, path)| item_spans(&source.code, path))
            .collect();
        spans
            .iter()
            .map(|span| {
                let mut function =
                    StoreFn::read(file, source, &spans, span, &templates, writing_items);
                function.allow_listed = allowed
                    .iter()
                    .any(|&(start, end)| start <= span.body.0 && span.body.1 < end);
                function
            })
            .collect()
    }

    fn read(
        file: &str,
        source: &RustSource,
        spans: &[FnSpan],
        span: &FnSpan,
        templates: &[MacroCall],
        writing_items: &BTreeSet<String>,
    ) -> StoreFn {
        let own = source.literals.iter().filter(|literal| {
            innermost(spans, literal.start).is_some_and(|inner| inner.at == span.at)
        });
        let mut direct_writes = Vec::new();
        let mut autocommit_write = false;
        let mut first_sql_is_counter = None;
        for literal in own {
            let sql = unqualified_sql(&literal.text);
            if first_sql_is_counter.is_none() && is_sql(&sql) {
                first_sql_is_counter = Some(is_counter_update(&sql));
            }
            if writes_a_guarded_table(&literal.text) {
                direct_writes.push(literal.start);
                autocommit_write |= runs_on_the_pool(&source.code, literal.end);
            }
        }
        for call in templates {
            let own_call = innermost(spans, call.at).is_some_and(|inner| inner.at == span.at);
            let piece_writes = call
                .parts
                .iter()
                .any(|part| writes_a_guarded_table(&part.text));
            if own_call && !piece_writes && writes_a_guarded_table(&call.joined) {
                direct_writes.push(call.at);
                autocommit_write |= runs_on_the_pool(&source.code, call.close);
            }
        }
        let params = &source.code[span.params.0..=span.params.1];
        let body = &source.code[span.body.0..=span.body.1];
        for item in writing_items {
            let mut from = 0;
            while let Some(at) = find_sql_word(body, item, from) {
                from = at + item.len();
                if innermost(spans, span.body.0 + at).is_some_and(|inner| inner.at == span.at) {
                    direct_writes.push(span.body.0 + at);
                    autocommit_write |= runs_on_the_pool(&source.code, span.body.0 + from);
                }
            }
        }
        StoreFn {
            file: file.to_string(),
            name: span.name.clone(),
            line: span.line,
            takes_connection: params.contains("Transaction") || params.contains("Connection"),
            body: body.to_string(),
            body_start: span.body.0,
            direct_writes,
            autocommit_write,
            guards: call_offsets(body, WRITE_GUARD_CALL)
                .into_iter()
                .filter(|&at| holds_the_transaction(body, at))
                .filter_map(|at| Guard::gating(body, at))
                .map(|guard| guard.shifted(span.body.0))
                .collect(),
            first_sql_is_counter: first_sql_is_counter.unwrap_or(false),
            allow_listed: false,
        }
    }

    fn is_helper(&self, helpers: &BTreeSet<String>) -> bool {
        self.takes_connection && helpers.contains(&self.name)
    }

    /// Every writer that is not exempt.
    fn must_hold_the_guard(&self, helpers: &BTreeSet<String>, allocator: &BlockAllocator) -> bool {
        !self.is_exempt(helpers, allocator) && !self.writes(helpers).is_empty()
    }

    /// A transaction-taking helper (its callers are in scope), the allow-list,
    /// issue create's attempt while its first SQL is the counter
    /// `UPDATE live_projects`, and any writer that calls the named owner of
    /// that counter statement — while that owner really is one — before its
    /// first write.
    fn is_exempt(&self, helpers: &BTreeSet<String>, allocator: &BlockAllocator) -> bool {
        let counter_guarded = (self.name == ISSUE_CREATE_ATTEMPT && self.first_sql_is_counter)
            || (allocator.acquires_the_project_row()
                && self.allocates_the_block_before_its_writes(helpers));
        self.is_helper(helpers) || self.allow_listed || counter_guarded
    }

    /// TRUE when [`BLOCK_ALLOCATOR`] is called before the first write — the
    /// extracted form of "its first SQL is the counter `UPDATE
    /// live_projects`". An allocation AFTER a write guards nothing: the write
    /// has already landed, which is the whole failure this rule names. That
    /// the called `fn` holds that statement at all is [`BlockAllocator`]'s
    /// half of the arm; this one reads only the ORDER.
    fn allocates_the_block_before_its_writes(&self, helpers: &BTreeSet<String>) -> bool {
        let Some(first_write) = self.writes(helpers).into_iter().min() else {
            return false;
        };
        call_offsets(&self.body, BLOCK_ALLOCATOR)
            .into_iter()
            .map(|at| self.body_start + at)
            .min()
            .is_some_and(|allocation| allocation < first_write)
    }

    /// The offsets of every write: a direct write, or a call of a writing helper.
    fn writes(&self, helpers: &BTreeSet<String>) -> Vec<usize> {
        let mut writes = self.direct_writes.clone();
        for helper in helpers {
            writes.extend(
                call_offsets(&self.body, helper)
                    .into_iter()
                    .map(|at| self.body_start + at),
            );
        }
        writes
    }

    /// A guard on the transaction gates the first write — it precedes it, in
    /// its block or one enclosing it — and no write runs in autocommit on the
    /// pool.
    fn holds_the_guard_across_its_writes(&self, helpers: &BTreeSet<String>) -> bool {
        let first_write = self.writes(helpers).into_iter().min();
        !self.autocommit_write
            && first_write.is_some_and(|write| self.guards.iter().any(|guard| guard.gates(write)))
    }
}

/// One guard whose `bool` gates what follows: `at`, the offset of the test of
/// the result (the `if` / `match` taking the call or its binding), and `scope`,
/// the `[open, close]` braces of the block the guard protects — the block the
/// test stands in when its false path returns early, else the block run only
/// on `true`.
struct Guard {
    at: usize,
    scope: (usize, usize),
}

impl Guard {
    /// The gate the guard call at `at` in `body` feeds: the call is the
    /// condition of an `if` / `match`, or bound by `let` and the binding is then
    /// tested. A bare call statement, or an untested binding, gates nothing.
    fn gating(body: &str, at: usize) -> Option<Guard> {
        let open = body[at..].find('(').map(|i| at + i)?;
        let close = matching_brace(body.as_bytes(), open)?;
        let (head, head_at) = statement_head(body, at);
        if let Some(test) = GuardTest::read(&head, head_at) {
            return test.gate(body, close);
        }
        let name = let_bound_name(&head)?;
        let statement_end = body[close..].find(';').map(|i| close + i)?;
        let mut from = statement_end;
        while let Some(use_at) = find_sql_word(body, &name, from) {
            from = use_at + name.len();
            let (head, head_at) = statement_head(body, use_at);
            if let Some(test) = GuardTest::read(&head, head_at) {
                return test.gate(body, from);
            }
        }
        None
    }

    fn shifted(self, by: usize) -> Guard {
        Guard {
            at: self.at + by,
            scope: (self.scope.0 + by, self.scope.1 + by),
        }
    }

    /// The write at `write` runs after this guard, inside the block it protects.
    fn gates(&self, write: usize) -> bool {
        self.at < write && self.scope.0 < write && write < self.scope.1
    }
}

/// The `if` / `if !` / `match` that takes a guard's result as its condition.
struct GuardTest {
    at: usize,
    keyword: &'static str,
    negated: bool,
}

impl GuardTest {
    /// The test whose condition opens with the text after `head` (the
    /// statement text before the call or binding, starting at `head_at`).
    fn read(head: &str, head_at: usize) -> Option<GuardTest> {
        let words: String = head.split_whitespace().collect::<Vec<_>>().join(" ");
        let (keyword, negated) = match words.as_str() {
            "if" => ("if", false),
            "if !" | "if!" => ("if", true),
            "match" => ("match", false),
            _ => return None,
        };
        let at = head_at + head.find(keyword)?;
        Some(GuardTest {
            at,
            keyword,
            negated,
        })
    }

    /// The guard this test makes, its condition ending at `condition_end`: the
    /// test's own block when the false path returns early, else the block run
    /// only on `true` (a plain `if`).
    fn gate(&self, body: &str, condition_end: usize) -> Option<Guard> {
        let bytes = body.as_bytes();
        let then_open = body[condition_end..].find('{').map(|i| condition_end + i)?;
        let then_close = matching_brace(bytes, then_open)?;
        let returns = |(open, close): (usize, usize)| {
            find_sql_word(&body[open..=close], "return", 0).is_some()
        };
        let enclosing = enclosing_block(body, self.at)?;
        if self.keyword == "match" {
            return returns((then_open, then_close)).then_some(Guard {
                at: self.at,
                scope: enclosing,
            });
        }
        let after = &body[then_close + 1..];
        let else_block = if after.trim_start().starts_with("else") {
            after
                .find('{')
                .map(|i| then_close + 1 + i)
                .and_then(|open| matching_brace(bytes, open).map(|close| (open, close)))
        } else {
            None
        };
        let then_block = (then_open, then_close);
        let (on_true, on_false) = if self.negated {
            (else_block, Some(then_block))
        } else {
            (Some(then_block), else_block)
        };
        if on_false.is_some_and(returns) {
            return Some(Guard {
                at: self.at,
                scope: enclosing,
            });
        }
        on_true.map(|scope| Guard { at: self.at, scope })
    }
}

/// The statement text before `at` (from the last `;`, `{` or `}`), with the
/// path qualifying a call at `at` dropped, and the offset it starts at.
fn statement_head(body: &str, at: usize) -> (String, usize) {
    let start = body[..at].rfind([';', '{', '}']).map_or(0, |i| i + 1);
    let mut head = body[start..at].trim_end();
    while let Some(path) = head.strip_suffix("::") {
        let ident = path.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '_');
        head = ident.trim_end();
    }
    (head.to_string(), start)
}

/// The name a `let [mut] name [: Type] =` head binds; `_` binds nothing.
fn let_bound_name(head: &str) -> Option<String> {
    let rest = head.trim().strip_prefix("let ")?.trim_start();
    let rest = rest.strip_prefix("mut ").unwrap_or(rest).trim_start();
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    (head.trim_end().ends_with('=') && !name.is_empty() && name != "_").then_some(name)
}

/// The `[open, close]` braces of the innermost block of `body` holding `at`.
fn enclosing_block(body: &str, at: usize) -> Option<(usize, usize)> {
    let mut opens = Vec::new();
    for (offset, byte) in body.bytes().enumerate().take(at) {
        match byte {
            b'{' => opens.push(offset),
            b'}' => {
                opens.pop();
            }
            _ => {}
        }
    }
    let open = *opens.last()?;
    matching_brace(body.as_bytes(), open).map(|close| (open, close))
}

/// The literal writes (`INSERT INTO` / `UPDATE` / `DELETE FROM`) one of
/// [`GUARDED_CHILD_TABLES`].
fn writes_a_guarded_table(text: &str) -> bool {
    let sql = unqualified_sql(text);
    GUARDED_CHILD_TABLES
        .iter()
        .any(|table| !sql_writes_of(&sql, table).is_empty())
}

/// The literals of `source` outside every `fn` body that write a guarded
/// table: the names of the `const` / `static` items holding them, and the
/// 1-based lines of those held by no named item.
fn item_writes(source: &RustSource) -> (Vec<String>, Vec<usize>) {
    let code = source.code.as_str();
    let spans = fn_spans(code);
    let items = named_items(code);
    let mut names = Vec::new();
    let mut loose = Vec::new();
    for literal in &source.literals {
        if innermost(&spans, literal.start).is_some() || !writes_a_guarded_table(&literal.text) {
            continue;
        }
        match items
            .iter()
            .find(|(_, start, end)| *start <= literal.start && literal.end <= *end)
        {
            Some((name, _, _)) => names.push(name.clone()),
            None => loose.push(literal.line),
        }
    }
    (names, loose)
}

/// Every `const` / `static` item of `code`: its name and its `[start, end)`
/// span, by [`items_within`].
fn named_items(code: &str) -> Vec<(String, usize, usize)> {
    let mut items = Vec::new();
    for keyword in ["const", "static"] {
        let mut from = 0;
        while let Some(at) = find_sql_word(code, keyword, from) {
            from = at + keyword.len();
            let rest = code[from..].trim_start();
            let rest = rest.strip_prefix("mut ").unwrap_or(rest).trim_start();
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if name.is_empty() || name == "fn" {
                continue;
            }
            items.extend(
                items_within(code, at, code.len(), keyword, &name)
                    .into_iter()
                    .take(1)
                    .map(|(start, end)| (name.clone(), start, end)),
            );
        }
    }
    items
}

/// The transaction-taking writing helpers, by name: a `fn` with a transaction
/// or connection parameter whose body writes, directly or through another
/// such helper (a fixpoint over every store `fn`).
fn writing_helpers(functions: &[StoreFn]) -> BTreeSet<String> {
    let mut helpers = BTreeSet::new();
    loop {
        let found: BTreeSet<String> = functions
            .iter()
            .filter(|function| function.takes_connection)
            .filter(|function| !function.writes(&helpers).is_empty())
            .map(|function| function.name.clone())
            .collect();
        if found == helpers {
            return helpers;
        }
        helpers = found;
    }
}

fn is_sql(sql: &str) -> bool {
    ["select", "insert", "update", "delete", "with"]
        .iter()
        .any(|verb| find_sql_word(sql, verb, 0).is_some())
}

/// Issue create's guard: the statement opens `UPDATE live_projects`.
fn is_counter_update(sql: &str) -> bool {
    let code = strip_sql_comments(sql);
    let words: Vec<&str> = code.split_whitespace().take(2).collect();
    words == ["update", "live_projects"]
}

/// The statement a literal ends in runs on the pool (autocommit), not on the
/// writer's transaction.
fn runs_on_the_pool(code: &str, literal_end: usize) -> bool {
    let rest = &code[literal_end.min(code.len())..];
    rest[..rest.find(';').unwrap_or(rest.len())].contains("pool")
}

/// The guard call at `at` takes the writer's transaction, never a connection or
/// transaction of its own from the pool.
fn holds_the_transaction(body: &str, at: usize) -> bool {
    let Some(open) = body[at..].find('(').map(|i| at + i) else {
        return false;
    };
    matching_brace(body.as_bytes(), open).is_some_and(|close| !body[open..close].contains("pool"))
}

/// The 1-based lines of every `format!` / `concat!` template that builds an
/// `INSERT INTO`, `UPDATE` or `DELETE FROM` with an interpolation where the
/// table stands. DDL and an interpolated column list are out of scope.
fn interpolated_dml_tables(source: &RustSource) -> Vec<usize> {
    let mut lines: Vec<usize> = macro_calls(source)
        .into_iter()
        .filter(|call| {
            let template = if call.joins_arguments {
                call.joined.clone()
            } else {
                call.parts
                    .first()
                    .map(|l| l.text.clone())
                    .unwrap_or_default()
            };
            dml_table_is_interpolated(&template)
        })
        .map(|call| call.line)
        .collect();
    lines.sort_unstable();
    lines
}

fn dml_table_is_interpolated(template: &str) -> bool {
    let sql = unqualified_sql(template);
    let words: Vec<&str> = sql.split_whitespace().collect();
    words.iter().enumerate().any(|(i, word)| {
        let target = match *word {
            "update" => words.get(i + 1),
            "insert" if words.get(i + 1) == Some(&"into") => words.get(i + 2),
            "delete" if words.get(i + 1) == Some(&"from") => words.get(i + 2),
            _ => None,
        };
        target.is_some_and(|table| table.starts_with('{') && !table.starts_with("{{"))
    })
}

#[cfg(test)]
mod project_lifecycle_check_arch_tests {
    //! Split out of `check_arch::project_lifecycle::project_lifecycle_check_arch_tests`,
    //! which keeps the fixtures these tests share.
    use super::{check_project_lifecycle_write_guard, BLOCK_ALLOCATOR};
    use crate::check_arch::project_lifecycle::project_lifecycle_check_arch_tests::{
        flagged_at, shipped_root, stage, LEGACY_SEAM, MODULE, STORE_LIB,
    };

    /// The cross-project mover, which owns the block-allocating counter
    /// statement the guard rule reads as its own arm (bulk-move-issues D3/D5).
    const ISSUE_MOVE: &str = "crates/foundry-store/src/issue_move.rs";

    // =======================================================================
    // Rule 2: project-lifecycle-write-guard
    // =======================================================================

    /// The guard itself, in the module (reads `projects`, writes nothing guarded).
    const GUARD_MODULE: &str = r##"pub(crate) async fn lock_live_project(tx: &mut Transaction<'_, Postgres>, project_id: Uuid) -> Result<bool, StoreError> {
    let row = sqlx::query("SELECT 1 FROM projects WHERE id = $1 AND deleted_at IS NULL FOR KEY SHARE").fetch_optional(&mut **tx).await?;
    Ok(row.is_some())
}
"##;

    /// The shipped shapes, guarded: a direct writer, the transaction-taking
    /// helpers (exempt themselves), their guarded callers, the self-transacting
    /// issue create and its retrying caller, the allow-list, a read-only helper —
    /// inside `impl Store`, where the allow-list's item paths name them.
    const CLEAN_STORE: &str = r##"impl Store {
pub async fn insert_comment_with_outbox(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    if !lock_live_project(&mut tx, project_id).await? {
        return Err(StoreError::NotFound);
    }
    sqlx::query("INSERT INTO comments (id, issue_id, body) VALUES ($1, $2, $3)").execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn insert_attachment(&self, issue_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    let (project_id,): (Uuid,) = sqlx::query_as("SELECT project_id FROM issues WHERE id = $1").fetch_one(&mut *tx).await?;
    if !lock_live_project(&mut tx, project_id).await? {
        return Err(StoreError::NotFound);
    }
    sqlx::query("INSERT INTO issue_attachments (id, issue_id) VALUES ($1, $2)").execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

async fn renumber_column(tx: &mut Transaction<'_, Postgres>, project_id: Uuid) -> Result<(), StoreError> {
    sqlx::query("UPDATE issues SET position = position + 1 WHERE project_id = $1").execute(&mut **tx).await?;
    Ok(())
}

async fn move_cards_to_destination(tx: &mut Transaction<'_, Postgres>, project_id: Uuid) -> Result<(), StoreError> {
    renumber_column(tx, project_id).await
}

async fn record_issue_change(conn: &mut PgConnection, issue_id: Uuid) -> Result<(), StoreError> {
    sqlx::query("INSERT INTO issue_change_events (id, issue_id) VALUES ($1, $2)").execute(&mut *conn).await?;
    Ok(())
}

async fn read_positions(tx: &mut Transaction<'_, Postgres>, project_id: Uuid) -> Result<(), StoreError> {
    sqlx::query("SELECT position FROM issues WHERE project_id = $1").fetch_all(&mut **tx).await?;
    Ok(())
}

pub async fn reposition_issue_with_outbox(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    if !lock_live_project(&mut tx, project_id).await? {
        return Err(StoreError::NotFound);
    }
    renumber_column(&mut tx, project_id).await?;
    record_issue_change(&mut tx, project_id).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn delete_lane(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    if !lock_live_project(&mut tx, project_id).await? {
        return Err(StoreError::NotFound);
    }
    move_cards_to_destination(&mut tx, project_id).await?;
    sqlx::query("DELETE FROM lanes WHERE id = $1").execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn board_positions(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    read_positions(&mut tx, project_id).await?;
    Ok(())
}

async fn insert_issue_attempt(&self, project_id: Uuid) -> Result<Option<Uuid>, StoreError> {
    let mut tx = self.pool.begin().await?;
    let row = sqlx::query("UPDATE live_projects SET next_issue_number = next_issue_number + 1 WHERE id = $1 RETURNING next_issue_number - 1").fetch_optional(&mut *tx).await?;
    let Some(row) = row else { return Ok(None) };
    sqlx::query("INSERT INTO issues (id, project_id, number) VALUES ($1, $2, $3)").execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Some(row))
}

pub async fn insert_issue_with_outbox(&self, project_id: Uuid) -> Result<Uuid, StoreError> {
    match self.insert_issue_attempt(project_id).await? {
        Some(issue) => Ok(issue),
        None => self.insert_issue_attempt(project_id).await?.ok_or(StoreError::NotFound),
    }
}

pub async fn gc_tombstoned_comments(&self) -> Result<u64, StoreError> {
    sqlx::query("DELETE FROM comments WHERE deleted_at < now() - interval '90 days'").execute(&self.pool).await?;
    Ok(0)
}

pub async fn insert_project(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    sqlx::query("INSERT INTO projects (id) VALUES ($1)").execute(&mut *tx).await?;
    sqlx::query("INSERT INTO lanes (id, project_id) VALUES ($1, $2)").execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn update_issue_field(&self, project_id: Uuid, column: &str) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    if !lock_live_project(&mut tx, project_id).await? {
        return Err(StoreError::NotFound);
    }
    let sql = format!("UPDATE issues SET {column} = $1 WHERE id = $2");
    sqlx::query(&sql).execute(&mut *tx).await?;
    Ok(())
}

pub async fn find_user(&self) -> Result<(), StoreError> {
    let sql = format!("SELECT {USER_ROW_COLUMNS} FROM users WHERE id = $1");
    sqlx::query(&sql).fetch_one(&self.pool).await?;
    Ok(())
}

pub async fn the_comment_says(&self) -> Result<(), StoreError> {
    // sqlx::query("DELETE FROM comments WHERE id = $1")
    sqlx::query("SELECT body FROM comments WHERE id = $1").fetch_one(&self.pool).await?;
    Ok(())
}
}
"##;

    const LEGACY_SEAM_DDL: &str = r##"pub async fn seed_row_predating_name_rule(conn: &mut PgConnection, table: NameRuleTable) {
    let t = table.table();
    let sql = format!("ALTER TABLE {t} DISABLE TRIGGER USER");
    sqlx::query(&sql).execute(&mut *conn).await;
}
"##;

    fn guard_tree(extra: &[(&'static str, &'static str)]) -> tempfile::TempDir {
        let mut files = vec![
            (STORE_LIB, CLEAN_STORE),
            (MODULE, GUARD_MODULE),
            (LEGACY_SEAM, LEGACY_SEAM_DDL),
        ];
        files.extend_from_slice(extra);
        stage(&files)
    }

    fn names_writer(violations: &[String], file: &str, function: &str) -> bool {
        violations
            .iter()
            .any(|v| v.contains(file) && v.contains(&format!("`{function}`")))
    }

    #[test]
    fn write_guard_a_clean_store_passes() {
        let tree = guard_tree(&[
            (
                "crates/foundry-store/tests/issue_delete.rs",
                "sqlx::query(\"DELETE FROM issues WHERE id = $1\");\n",
            ),
            (
                "crates/foundry-app/src/admin_cli.rs",
                "fn a() { sqlx::query(\"UPDATE comments SET deleted_at = NULL\"); }\n",
            ),
        ]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn write_guard_an_unguarded_direct_writer_of_each_table_is_flagged() {
        const FILE: &str = "crates/foundry-store/src/attachments.rs";
        for (form, body) in [
            (
                "an autocommit INSERT INTO issue_attachments",
                "pub async fn writer(&self) {\n    sqlx::query(\"INSERT INTO issue_attachments (id, issue_id) VALUES ($1, $2)\").execute(&self.pool).await;\n}\n",
            ),
            (
                "UPDATE issues",
                "pub async fn writer(&self) {\n    let mut tx = self.pool.begin().await?;\n    sqlx::query(\"UPDATE issues SET title = $1 WHERE id = $2\").execute(&mut *tx).await;\n}\n",
            ),
            (
                "DELETE FROM comments",
                "pub async fn writer(&self) {\n    sqlx::query(\"DELETE FROM comments WHERE id = $1\").execute(&self.pool).await;\n}\n",
            ),
            (
                "public.lanes, lower case",
                "pub async fn writer(&self) {\n    sqlx::query(\"insert into public.lanes (id) values ($1)\").execute(&self.pool).await;\n}\n",
            ),
            (
                "quoted issue_change_events",
                "pub async fn writer(&self) {\n    sqlx::query(\"UPDATE \\\"issue_change_events\\\" SET kind = $1\").execute(&self.pool).await;\n}\n",
            ),
            (
                "a line break inside DELETE FROM lanes",
                "pub async fn writer(&self) {\n    sqlx::query(r\"DELETE\n        FROM\n        lanes WHERE id = $1\").execute(&self.pool).await;\n}\n",
            ),
        ] {
            let tree = guard_tree(&[(FILE, body)]);
            let violations = check_project_lifecycle_write_guard(tree.path());
            assert_eq!(violations.len(), 1, "{form}: {violations:?}");
            assert!(names_writer(&violations, FILE, "writer"), "{form}: {violations:?}");
            assert!(
                violations[0].starts_with("project-lifecycle-write-guard: "),
                "{form}: {violations:?}"
            );
        }
    }

    /// DIST-10: the guard must hold across the write (DDD-7, INV-PL-3). A lock
    /// taken on a pooled connection with the write in autocommit, or a write
    /// before the lock in the same transaction, is flagged.
    #[test]
    fn write_guard_a_guard_that_does_not_hold_across_the_write_is_flagged() {
        const FILE: &str = "crates/foundry-store/src/lanes.rs";
        for (form, body) in [
            (
                "a guard on a pooled connection, the write in autocommit",
                r##"pub async fn writer(&self, project_id: Uuid) -> Result<(), StoreError> {
    if !lock_live_project(&mut self.pool.acquire().await?, project_id).await? {
        return Err(StoreError::NotFound);
    }
    sqlx::query("UPDATE lanes SET name = $1 WHERE id = $2").execute(&self.pool).await?;
    Ok(())
}
"##,
            ),
            (
                "a write before the guard in the same transaction",
                r##"pub async fn writer(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    sqlx::query("UPDATE lanes SET name = $1 WHERE id = $2").execute(&mut *tx).await?;
    if !lock_live_project(&mut tx, project_id).await? {
        return Err(StoreError::NotFound);
    }
    tx.commit().await?;
    Ok(())
}
"##,
            ),
        ] {
            let tree = guard_tree(&[(FILE, body)]);
            let violations = check_project_lifecycle_write_guard(tree.path());
            assert!(
                names_writer(&violations, FILE, "writer"),
                "{form}: {violations:?}"
            );
        }
    }

    #[test]
    fn write_guard_a_caller_of_a_writing_helper_without_the_guard_is_flagged_transitively() {
        const FILE: &str = "crates/foundry-store/src/lanes.rs";
        let tree = guard_tree(&[(
            FILE,
            r##"pub async fn reorder(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    renumber_column(&mut tx, project_id).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn collapse_lane(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    move_cards_to_destination(&mut tx, project_id).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn log_change(&self, issue_id: Uuid) -> Result<(), StoreError> {
    let mut conn = self.pool.acquire().await?;
    record_issue_change(&mut conn, issue_id).await
}
"##,
        )]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert_eq!(violations.len(), 3, "{violations:?}");
        assert!(names_writer(&violations, FILE, "reorder"), "{violations:?}");
        assert!(
            names_writer(&violations, FILE, "collapse_lane"),
            "a helper that writes only through another helper is in the set: {violations:?}"
        );
        assert!(
            names_writer(&violations, FILE, "log_change"),
            "a connection parameter makes a helper too: {violations:?}"
        );
    }

    #[test]
    fn write_guard_insert_issue_attempt_with_a_write_before_its_counter_update_is_flagged() {
        let bad_first_insert = CLEAN_STORE.replace(
            "    let row = sqlx::query(\"UPDATE live_projects",
            "    sqlx::query(\"INSERT INTO issue_change_events (id) VALUES ($1)\").execute(&mut *tx).await?;\n    let row = sqlx::query(\"UPDATE live_projects",
        );
        let base_projects = CLEAN_STORE.replace(
            "sqlx::query(\"UPDATE live_projects SET next_issue_number",
            "sqlx::query(\"UPDATE projects SET next_issue_number",
        );
        for (form, store) in [
            ("an INSERT before UPDATE live_projects", bad_first_insert),
            ("the counter on the base table", base_projects),
        ] {
            assert_ne!(store, CLEAN_STORE, "{form}: the fixture edit applied");
            let tree = stage(&[
                (STORE_LIB, store.as_str()),
                (MODULE, GUARD_MODULE),
                (LEGACY_SEAM, LEGACY_SEAM_DDL),
            ]);
            let violations = check_project_lifecycle_write_guard(tree.path());
            assert!(
                names_writer(&violations, STORE_LIB, "insert_issue_attempt"),
                "{form}: {violations:?}"
            );
            assert!(
                !names_writer(&violations, STORE_LIB, "insert_issue_with_outbox"),
                "{form}: the caller holds no SQL and calls a self-transacting fn: {violations:?}"
            );
        }
    }

    #[test]
    fn write_guard_the_retrying_caller_with_an_inline_issue_insert_is_flagged() {
        let store = CLEAN_STORE.replace(
            "    match self.insert_issue_attempt(project_id).await? {",
            "    sqlx::query(\"INSERT INTO issues (id, project_id, number) VALUES ($1, $2, 0)\").execute(&self.pool).await?;\n    match self.insert_issue_attempt(project_id).await? {",
        );
        assert_ne!(store, CLEAN_STORE, "the fixture edit applied");
        let tree = stage(&[
            (STORE_LIB, store.as_str()),
            (MODULE, GUARD_MODULE),
            (LEGACY_SEAM, LEGACY_SEAM_DDL),
        ]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            names_writer(&violations, STORE_LIB, "insert_issue_with_outbox"),
            "{violations:?}"
        );
    }

    #[test]
    fn write_guard_the_allow_list_is_by_name_only() {
        const FILE: &str = "crates/foundry-store/src/gc.rs";
        let tree = guard_tree(&[(
            FILE,
            "pub async fn purge_old_comments(&self) {\n    sqlx::query(\"DELETE FROM comments WHERE deleted_at < now() - interval '90 days'\").execute(&self.pool).await;\n}\n",
        )]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert_eq!(
            violations.len(),
            1,
            "gc_tombstoned_comments and insert_project pass; the same body under another name does not: {violations:?}"
        );
        assert!(
            names_writer(&violations, FILE, "purge_old_comments"),
            "{violations:?}"
        );
    }

    #[test]
    fn write_guard_a_dml_template_with_an_interpolated_table_is_flagged_even_when_guarded() {
        const FILE: &str = "crates/foundry-store/src/generic.rs";
        let tree = guard_tree(&[(
            FILE,
            r##"pub async fn touch(&self, project_id: Uuid, t: &str) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    if !lock_live_project(&mut tx, project_id).await? {
        return Err(StoreError::NotFound);
    }
    let a = format!("UPDATE {t} SET position = $1 WHERE id = $2");
    let b = format!("INSERT INTO {} (id) VALUES ($1)", t);
    let c = concat!("DELETE FROM ", TABLE, " WHERE id = $1");
    Ok(())
}
"##,
        )]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert_eq!(violations.len(), 3, "{violations:?}");
        for line in [6, 7, 8] {
            assert!(
                flagged_at(&violations, &format!("{FILE}:{line}")),
                "line {line}: {violations:?}"
            );
        }
    }

    /// Review F-04: the guard's `bool` must gate the write. A bare call
    /// statement, a binding never tested (or tested only after the write), and
    /// an `if !` that does not return each guard nothing.
    #[test]
    fn write_guard_a_guard_whose_bool_is_ignored_is_flagged() {
        const FILE: &str = "crates/foundry-store/src/lanes.rs";
        for (form, gate) in [
            (
                "a bare call statement",
                "    crate::project_lifecycle::lock_live_project(&mut tx, project_id).await?;\n    WRITE\n",
            ),
            (
                "bound to _",
                "    let _ = lock_live_project(&mut tx, project_id).await?;\n    WRITE\n",
            ),
            (
                "a binding never tested",
                "    let live = lock_live_project(&mut tx, project_id).await?;\n    WRITE\n",
            ),
            (
                "a binding tested only after the write",
                "    let live = lock_live_project(&mut tx, project_id).await?;\n    WRITE\n    if !live {\n        return Err(StoreError::NotFound);\n    }\n",
            ),
            (
                "an if ! that does not return",
                "    if !lock_live_project(&mut tx, project_id).await? {\n        tracing::warn!(\"gone\");\n    }\n    WRITE\n",
            ),
        ] {
            let body = format!(
                "pub async fn writer(&self, project_id: Uuid) -> Result<(), StoreError> {{\n    let mut tx = self.pool.begin().await?;\n{}    tx.commit().await?;\n    Ok(())\n}}\n",
                gate.replace(
                    "WRITE",
                    "sqlx::query(\"UPDATE lanes SET name = $1 WHERE id = $2\").execute(&mut *tx).await?;"
                )
            );
            let tree = stage(&[(STORE_LIB, CLEAN_STORE), (MODULE, GUARD_MODULE), (FILE, &body)]);
            let violations = check_project_lifecycle_write_guard(tree.path());
            assert_eq!(violations.len(), 1, "{form}: {violations:?}");
            assert!(names_writer(&violations, FILE, "writer"), "{form}: {violations:?}");
        }
    }

    /// The gating forms the rule accepts: the call (qualified or not) as an
    /// `if !` / `match` condition whose false path returns, a binding tested so
    /// before the write, a plain `if` whose block holds the write, and a plain
    /// `if` whose `else` returns.
    #[test]
    fn write_guard_every_gating_form_of_the_guard_passes() {
        const FILE: &str = "crates/foundry-store/src/lanes.rs";
        let tree = guard_tree(&[(
            FILE,
            r##"pub async fn bound(&self, project_id: Uuid) -> Result<bool, StoreError> {
    let mut tx = self.pool.begin().await?;
    let live = crate::project_lifecycle::lock_live_project(&mut tx, project_id).await?;
    if !live {
        return Ok(false);
    }
    sqlx::query("UPDATE lanes SET name = $1 WHERE id = $2").execute(&mut *tx).await?;
    Ok(true)
}

pub async fn matched(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    match project_lifecycle::lock_live_project(&mut tx, project_id).await? {
        true => {}
        false => return Err(StoreError::NotFound),
    }
    sqlx::query("DELETE FROM lanes WHERE id = $1").execute(&mut *tx).await?;
    Ok(())
}

pub async fn inside(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    if lock_live_project(&mut tx, project_id).await? {
        sqlx::query("INSERT INTO lanes (id) VALUES ($1)").execute(&mut *tx).await?;
        tx.commit().await?;
    }
    Ok(())
}

pub async fn otherwise(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    if lock_live_project(&mut tx, project_id).await? {
        tracing::debug!("live");
    } else {
        return Err(StoreError::NotFound);
    }
    sqlx::query("UPDATE issues SET title = $1 WHERE id = $2").execute(&mut *tx).await?;
    Ok(())
}
"##,
        )]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    /// Review F-06: a guard inside a branch that does not dominate the first
    /// write protects only that branch.
    #[test]
    fn write_guard_a_guard_in_a_branch_that_does_not_dominate_the_write_is_flagged() {
        const FILE: &str = "crates/foundry-store/src/lanes.rs";
        for (form, gate) in [
            (
                "an if ! guard inside an if",
                "    if strict {\n        if !lock_live_project(&mut tx, project_id).await? {\n            return Err(StoreError::NotFound);\n        }\n    }\n",
            ),
            (
                "an if ! guard inside a match arm",
                "    match mode {\n        Mode::Strict => {\n            if !lock_live_project(&mut tx, project_id).await? {\n                return Err(StoreError::NotFound);\n            }\n        }\n        _ => {}\n    }\n",
            ),
            (
                "a plain if guard whose block ends before the write",
                "    if lock_live_project(&mut tx, project_id).await? {\n        tracing::debug!(\"live\");\n    }\n",
            ),
        ] {
            let body = format!(
                "pub async fn writer(&self, project_id: Uuid, strict: bool) -> Result<(), StoreError> {{\n    let mut tx = self.pool.begin().await?;\n{gate}    sqlx::query(\"UPDATE lanes SET name = $1 WHERE id = $2\").execute(&mut *tx).await?;\n    tx.commit().await?;\n    Ok(())\n}}\n"
            );
            let tree = stage(&[(STORE_LIB, CLEAN_STORE), (MODULE, GUARD_MODULE), (FILE, &body)]);
            let violations = check_project_lifecycle_write_guard(tree.path());
            assert_eq!(violations.len(), 1, "{form}: {violations:?}");
            assert!(names_writer(&violations, FILE, "writer"), "{form}: {violations:?}");
        }
    }

    /// Review F-05: a `const` / `static` literal writing a guarded table is a
    /// write in every `fn` naming it; such a literal held by no fn and no named
    /// item is flagged where it stands.
    #[test]
    fn write_guard_a_const_dml_on_a_guarded_table_is_a_write_in_every_fn_naming_it() {
        const FILE: &str = "crates/foundry-store/src/positions.rs";
        let tree = guard_tree(&[(
            FILE,
            r##"const BUMP_POSITIONS: &str = "UPDATE issues SET position = position + 1 WHERE project_id = $1";
static PURGE_LANE: &str = "DELETE FROM lanes WHERE id = $1";
const READ_POSITIONS: &str = "SELECT position FROM issues WHERE project_id = $1";

pub async fn bump_unguarded(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    sqlx::query(BUMP_POSITIONS).bind(project_id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn bump_guarded(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    if !lock_live_project(&mut tx, project_id).await? {
        return Err(StoreError::NotFound);
    }
    sqlx::query(BUMP_POSITIONS).bind(project_id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn purge(&self, lane_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    sqlx::query(PURGE_LANE).bind(lane_id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn read(&self, project_id: Uuid) -> Result<(), StoreError> {
    sqlx::query(READ_POSITIONS).bind(project_id).fetch_all(&self.pool).await?;
    Ok(())
}

macro_rules! renumber_sql {
    () => {
        "UPDATE issues SET number = number + 1 WHERE project_id = $1"
    };
}
"##,
        )]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert_eq!(violations.len(), 3, "{violations:?}");
        assert!(
            names_writer(&violations, FILE, "bump_unguarded"),
            "{violations:?}"
        );
        assert!(names_writer(&violations, FILE, "purge"), "{violations:?}");
        assert!(
            flagged_at(&violations, &format!("{FILE}:36")),
            "a guarded-table write held by no fn and no named item: {violations:?}"
        );
    }

    /// Review F-21: the allow-list names each writer by file and item path; the
    /// same name in another file, or in another impl, is not exempt.
    #[test]
    fn write_guard_the_allow_list_is_by_file_and_item_path() {
        const FILE: &str = "crates/foundry-store/src/gc.rs";
        let store = format!(
            "{CLEAN_STORE}impl Seeder {{\npub async fn insert_project(&self) {{\n    sqlx::query(\"INSERT INTO lanes (id) VALUES ($1)\").execute(&self.pool).await;\n}}\n}}\n"
        );
        let tree = stage(&[
            (STORE_LIB, store.as_str()),
            (MODULE, GUARD_MODULE),
            (
                FILE,
                "impl Store {\npub async fn gc_tombstoned_comments(&self) {\n    sqlx::query(\"DELETE FROM comments WHERE deleted_at < now() - interval '90 days'\").execute(&self.pool).await;\n}\n}\n",
            ),
        ]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert_eq!(violations.len(), 2, "{violations:?}");
        assert!(
            names_writer(&violations, FILE, "gc_tombstoned_comments"),
            "{violations:?}"
        );
        assert!(
            violations
                .iter()
                .any(|v| v.contains(STORE_LIB) && v.contains("`insert_project`")),
            "{violations:?}"
        );
    }

    #[test]
    fn write_guard_a_missing_crates_or_store_src_fails_the_rule() {
        let none = stage(&[("README.md", "nothing here\n")]);
        assert!(
            !check_project_lifecycle_write_guard(none.path()).is_empty(),
            "a missing crates directory must FAIL the guard"
        );
        let no_store = stage(&[("crates/foundry-app/src/lib.rs", "fn a() {}\n")]);
        assert!(
            !check_project_lifecycle_write_guard(no_store.path()).is_empty(),
            "a missing foundry-store/src must FAIL the guard, never pass it vacuously"
        );
    }

    #[test]
    fn write_guard_the_shipped_tree_passes() {
        let root = shipped_root();
        let violations = check_project_lifecycle_write_guard(&root);
        let module = std::fs::read_to_string(root.join(MODULE)).expect("the module exists");
        assert!(
            module.contains("fn lock_live_project("),
            "ANTI-VACUITY: the module is expected to define the guard"
        );
        let mover = std::fs::read_to_string(root.join(ISSUE_MOVE)).expect("the mover exists");
        assert!(
            mover.contains(&format!("fn {BLOCK_ALLOCATOR}(")),
            "ANTI-VACUITY: the cross-project mover is expected to own the block-allocating \
             counter statement under that name, which is the guard arm below"
        );
        assert!(
            mover.contains("lock_live_project(&mut tx, ctx.source_project_id)"),
            "ANTI-VACUITY: the mover is expected to keep the EXPLICIT guard on the board the \
             issues leave; the allocator arm only speaks for the board they land on"
        );
        assert!(violations.is_empty(), "{violations:?}");
    }

    /// The new arm, in the shape the mover uses: the counter statement lives
    /// behind its named owner (the mover takes the two project rows in
    /// ascending uuid order, so that statement is sometimes its FIRST
    /// acquisition), and the writer calls it before its first write.
    #[test]
    fn write_guard_a_writer_calling_the_block_allocator_before_its_write_passes() {
        const FILE: &str = "crates/foundry-store/src/issue_move.rs";
        let tree = guard_tree(&[(
            FILE,
            r##"async fn allocate_number_block(&self, tx: &mut Transaction<'_, Postgres>) -> Result<Option<i32>, StoreError> {
    let row: Option<(i32,)> = sqlx::query_as("UPDATE live_projects SET next_issue_number = next_issue_number + $2 WHERE id = $1 AND next_issue_number <= $3 - $2 RETURNING next_issue_number - $2").fetch_optional(&mut **tx).await?;
    Ok(row.map(|(base,)| base))
}

async fn move_issues_attempt(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    let Some(_base) = self.allocate_number_block(&mut tx).await? else {
        return Ok(());
    };
    sqlx::query("UPDATE issues SET project_id = $1 WHERE id = $2").execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}
"##,
        )]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert!(
            !names_writer(&violations, FILE, "move_issues_attempt"),
            "the allocating counter statement, called by its owner's name before the write, IS \
             the live-project guard: {violations:?}"
        );
        assert!(violations.is_empty(), "{violations:?}");
    }

    /// The arm is an ORDER claim, not a word: an allocation after the write
    /// guards nothing, and a writer that calls neither the guard nor the
    /// allocator is still flagged.
    #[test]
    fn write_guard_the_block_allocator_after_a_write_or_absent_is_flagged() {
        const FILE: &str = "crates/foundry-store/src/issue_move.rs";
        const ALLOCATOR: &str = r##"async fn allocate_number_block(&self, tx: &mut Transaction<'_, Postgres>) -> Result<Option<i32>, StoreError> {
    let row: Option<(i32,)> = sqlx::query_as("UPDATE live_projects SET next_issue_number = next_issue_number + $2 WHERE id = $1 RETURNING next_issue_number - $2").fetch_optional(&mut **tx).await?;
    Ok(row.map(|(base,)| base))
}
"##;
        let after_the_write = format!(
            "{ALLOCATOR}
async fn move_issues_attempt(&self, project_id: Uuid) -> Result<(), StoreError> {{
    let mut tx = self.pool.begin().await?;
    sqlx::query(\"UPDATE issues SET project_id = $1 WHERE id = $2\").execute(&mut *tx).await?;
    let Some(_base) = self.allocate_number_block(&mut tx).await? else {{
        return Ok(());
    }};
    tx.commit().await?;
    Ok(())
}}
"
        );
        let neither = format!(
            "{ALLOCATOR}
async fn move_issues_attempt(&self, project_id: Uuid) -> Result<(), StoreError> {{
    let mut tx = self.pool.begin().await?;
    sqlx::query(\"UPDATE issues SET project_id = $1 WHERE id = $2\").execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}}
"
        );
        for (form, store) in [
            ("the allocation after the write", after_the_write),
            ("neither the guard nor the allocation", neither),
        ] {
            let tree = guard_tree(&[(FILE, Box::leak(store.into_boxed_str()))]);
            let violations = check_project_lifecycle_write_guard(tree.path());
            assert!(
                names_writer(&violations, FILE, "move_issues_attempt"),
                "{form}: the writer must be flagged: {violations:?}"
            );
        }
    }

    /// The arm reads the ALLOCATOR'S BODY, not only its name and the call
    /// order. A `fn allocate_number_block` that acquires no `live_projects`
    /// row — here it only READS the counter off `projects` — is no guard, so
    /// the writer calling it before its write is still flagged. Keying the
    /// exemption on the name alone (the shape before this test) let any
    /// same-named function disarm the rule for every one of its callers.
    #[test]
    fn write_guard_an_allocator_that_acquires_no_live_project_row_does_not_exempt_its_caller() {
        const FILE: &str = "crates/foundry-store/src/issue_move.rs";
        let tree = guard_tree(&[(
            FILE,
            r##"async fn allocate_number_block(&self, tx: &mut Transaction<'_, Postgres>) -> Result<Option<i32>, StoreError> {
    let row: Option<(i32,)> = sqlx::query_as("SELECT next_issue_number FROM projects WHERE id = $1").fetch_optional(&mut **tx).await?;
    Ok(row.map(|(base,)| base))
}

async fn move_issues_attempt(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    let Some(_base) = self.allocate_number_block(&mut tx).await? else {
        return Ok(());
    };
    sqlx::query("UPDATE issues SET project_id = $1 WHERE id = $2").execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}
"##,
        )]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert!(
            names_writer(&violations, FILE, "move_issues_attempt"),
            "a same-named allocator whose first statement acquires nothing is not the guard: \
             {violations:?}"
        );
    }

    /// X-5, X-6 through rule 2: a `'{'` inside a writer and a `}` or `fn`
    /// inside its SQL do not break its span — its guard and its write are both
    /// found, and the next fn is read on its own.
    #[test]
    fn write_guard_a_brace_char_or_brace_in_sql_keeps_the_writers_span() {
        const FILE: &str = "crates/foundry-store/src/lanes.rs";
        let tree = guard_tree(&[(
            FILE,
            r##"pub async fn opener(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    let brace = '{';
    if !lock_live_project(&mut tx, project_id).await? {
        return Err(StoreError::NotFound);
    }
    sqlx::query("UPDATE lanes SET name = 'fn }' WHERE id = $2").execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn unguarded(&self) -> Result<(), StoreError> {
    sqlx::query("DELETE FROM lanes WHERE id = $1").execute(&self.pool).await?;
    Ok(())
}
"##,
        )]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            names_writer(&violations, FILE, "unguarded"),
            "{violations:?}"
        );
    }

    /// X-8: a guarded writer whose write runs on the pool (autocommit) after
    /// the guard is flagged — an inline literal, a writing `const`, a DML split
    /// across `concat!` pieces, and two of each (a toggled flag would clear
    /// itself on the second).
    #[test]
    fn write_guard_a_pooled_write_after_the_guard_is_flagged() {
        const FILE: &str = "crates/foundry-store/src/lanes.rs";
        for (form, writes) in [
            (
                "an inline literal",
                "    sqlx::query(\"UPDATE lanes SET name = $1 WHERE id = $2\").execute(&self.pool).await?;\n",
            ),
            (
                "two inline literals",
                "    sqlx::query(\"UPDATE lanes SET name = $1 WHERE id = $2\").execute(&self.pool).await?;\n    sqlx::query(\"DELETE FROM lanes WHERE id = $1\").execute(&self.pool).await?;\n",
            ),
            (
                "a writing const",
                "    sqlx::query(RENAME_LANE).execute(&self.pool).await?;\n",
            ),
            (
                "two writing consts",
                "    sqlx::query(RENAME_LANE).execute(&self.pool).await?;\n    sqlx::query(DROP_LANE).execute(&self.pool).await?;\n",
            ),
            (
                "a DML split across concat! pieces",
                "    sqlx::query(concat!(\"UPDATE \", \"lanes \", \"SET name = $1\")).execute(&self.pool).await?;\n",
            ),
            (
                "two DMLs split across concat! pieces",
                "    sqlx::query(concat!(\"UPDATE \", \"lanes \", \"SET name = $1\")).execute(&self.pool).await?;\n    sqlx::query(concat!(\"DELETE FROM \", \"lanes WHERE id = $1\")).execute(&self.pool).await?;\n",
            ),
        ] {
            let body = format!(
                "const RENAME_LANE: &str = \"UPDATE lanes SET name = $1 WHERE id = $2\";\nconst DROP_LANE: &str = \"DELETE FROM lanes WHERE id = $1\";\n\npub async fn writer(&self, project_id: Uuid) -> Result<(), StoreError> {{\n    let mut tx = self.pool.begin().await?;\n    if !lock_live_project(&mut tx, project_id).await? {{\n        return Err(StoreError::NotFound);\n    }}\n{writes}    tx.commit().await?;\n    Ok(())\n}}\n"
            );
            let tree = stage(&[(STORE_LIB, CLEAN_STORE), (MODULE, GUARD_MODULE), (FILE, &body)]);
            let violations = check_project_lifecycle_write_guard(tree.path());
            assert_eq!(violations.len(), 1, "{form}: {violations:?}");
            assert!(names_writer(&violations, FILE, "writer"), "{form}: {violations:?}");
        }
    }

    /// X-9: a writer on the pool that shares its name with a transaction-taking
    /// helper elsewhere (another impl) is not that helper: it holds the guard.
    #[test]
    fn write_guard_a_pool_writer_named_like_a_helper_must_hold_the_guard() {
        const FILE: &str = "crates/foundry-store/src/positions.rs";
        let tree = guard_tree(&[(
            FILE,
            r##"impl Board {
pub async fn renumber_column(&self, project_id: Uuid) -> Result<(), StoreError> {
    sqlx::query("UPDATE issues SET position = position + 1 WHERE project_id = $1").execute(&self.pool).await?;
    Ok(())
}
}
"##,
        )]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            names_writer(&violations, FILE, "renumber_column"),
            "{violations:?}"
        );
    }

    /// Run rule 2 on `tree` on a worker thread: a scan that loops forever is
    /// a failure, not a hang.
    fn write_guard_within_ten_seconds(tree: &tempfile::TempDir) -> Vec<String> {
        let root = tree.path().to_path_buf();
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(check_project_lifecycle_write_guard(&root));
        });
        receiver
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the write-guard rule finishes within 10 s")
    }

    /// X-10: a guard binding used before its test (a log line) still gates the
    /// write once tested; X-11: a bound guard tested by a plain `if` whose
    /// `else` returns gates a write after the if/else.
    #[test]
    fn write_guard_a_binding_used_before_its_test_or_tested_by_if_else_gates_the_write() {
        const FILE: &str = "crates/foundry-store/src/lanes.rs";
        let tree = guard_tree(&[(
            FILE,
            r##"pub async fn logged(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    let live = lock_live_project(&mut tx, project_id).await?;
    tracing::debug!(live);
    if !live {
        return Err(StoreError::NotFound);
    }
    sqlx::query("UPDATE lanes SET name = $1 WHERE id = $2").execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn branched(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    let live = lock_live_project(&mut tx, project_id).await?;
    if live {
        tracing::debug!("live");
    } else {
        return Err(StoreError::NotFound);
    }
    sqlx::query("DELETE FROM lanes WHERE id = $1").execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}
"##,
        )]);
        let violations = write_guard_within_ten_seconds(&tree);
        assert!(violations.is_empty(), "{violations:?}");
    }

    /// X-11 (control): the same plain `if` whose `else` does not return gates
    /// nothing after the if/else.
    #[test]
    fn write_guard_a_bound_guard_whose_else_does_not_return_is_flagged() {
        const FILE: &str = "crates/foundry-store/src/lanes.rs";
        let tree = guard_tree(&[(
            FILE,
            r##"pub async fn branched(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    let live = lock_live_project(&mut tx, project_id).await?;
    if live {
        tracing::debug!("live");
    } else {
        tracing::warn!("gone");
    }
    sqlx::query("DELETE FROM lanes WHERE id = $1").execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}
"##,
        )]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            names_writer(&violations, FILE, "branched"),
            "{violations:?}"
        );
    }

    /// X-12: a guard nested in another call's arguments is not a binding of the
    /// guard, so testing the outer result gates nothing; X-13: a guard taking a
    /// connection of its own from the pool is not a guard on the writer's
    /// transaction (DELIVER pin 02-02).
    #[test]
    fn write_guard_a_wrapped_guard_or_a_guard_on_a_pooled_transaction_is_flagged() {
        const FILE: &str = "crates/foundry-store/src/lanes.rs";
        for (form, gate) in [
            (
                "a guard wrapped in another call",
                "    let ok = wrap(lock_live_project(&mut tx, project_id).await?);\n    if !ok {\n        return Err(StoreError::NotFound);\n    }\n",
            ),
            (
                "a guard on a transaction begun from the pool",
                "    if !lock_live_project(&mut self.pool.begin().await?, project_id).await? {\n        return Err(StoreError::NotFound);\n    }\n",
            ),
        ] {
            let body = format!(
                "pub async fn writer(&self, project_id: Uuid) -> Result<(), StoreError> {{\n    let mut tx = self.pool.begin().await?;\n{gate}    sqlx::query(\"UPDATE lanes SET name = $1 WHERE id = $2\").execute(&mut *tx).await?;\n    tx.commit().await?;\n    Ok(())\n}}\n"
            );
            let tree = stage(&[(STORE_LIB, CLEAN_STORE), (MODULE, GUARD_MODULE), (FILE, &body)]);
            let violations = check_project_lifecycle_write_guard(tree.path());
            assert_eq!(violations.len(), 1, "{form}: {violations:?}");
            assert!(names_writer(&violations, FILE, "writer"), "{form}: {violations:?}");
        }
    }

    /// X-14: generic fns are read past their generics: a generic writer must
    /// hold the guard, and a generic helper whose generics hold a `Fn(…)` is
    /// still read by its real parameter list (it takes the transaction, so it
    /// is an exempt helper and its guarded caller passes).
    #[test]
    fn write_guard_generic_fns_are_read_by_their_real_parameters() {
        const FILE: &str = "crates/foundry-store/src/positions.rs";
        let tree = guard_tree(&[(
            FILE,
            r##"pub async fn write<'a, T: Into<Uuid>>(&self, id: T) -> Result<(), StoreError> {
    sqlx::query("UPDATE lanes SET name = $1 WHERE id = $2").execute(&self.pool).await?;
    Ok(())
}

async fn bump_positions<F: FnOnce(Uuid)>(tx: &mut Transaction<'_, Postgres>, project_id: Uuid, then: F) -> Result<(), StoreError> {
    sqlx::query("UPDATE issues SET position = position + 1 WHERE project_id = $1").execute(&mut **tx).await?;
    then(project_id);
    Ok(())
}

pub async fn bump(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    if !lock_live_project(&mut tx, project_id).await? {
        return Err(StoreError::NotFound);
    }
    bump_positions(&mut tx, project_id, |_| {}).await?;
    tx.commit().await?;
    Ok(())
}
"##,
        )]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(names_writer(&violations, FILE, "write"), "{violations:?}");
    }

    /// X-15: the violation names the writer's own 1-based line.
    #[test]
    fn write_guard_the_violation_names_the_writers_line() {
        const FILE: &str = "crates/foundry-store/src/lanes.rs";
        let tree = guard_tree(&[(
            FILE,
            "// Lanes.\n\npub async fn writer(&self) {\n    sqlx::query(\"DELETE FROM lanes WHERE id = $1\").execute(&self.pool).await;\n}\n",
        )]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            violations[0].contains(&format!("{FILE}:3 fn `writer`")),
            "{violations:?}"
        );
    }

    /// X-16: a write in a fn nested near the end of a long guarded fn belongs
    /// to the nested fn, which holds no guard.
    #[test]
    fn write_guard_a_write_in_a_nested_fn_belongs_to_the_nested_fn() {
        const FILE: &str = "crates/foundry-store/src/lanes.rs";
        let body = format!(
            "pub async fn outer(&self, project_id: Uuid) -> Result<(), StoreError> {{\n    let mut tx = self.pool.begin().await?;\n    if !lock_live_project(&mut tx, project_id).await? {{\n        return Err(StoreError::NotFound);\n    }}\n{}    async fn nested(pool: &PgPool) {{\n        sqlx::query(\"DELETE FROM lanes WHERE id = $1\").execute(pool).await;\n    }}\n    tx.commit().await?;\n    Ok(())\n}}\n",
            "    let _step = 1;\n".repeat(60)
        );
        let tree = stage(&[
            (STORE_LIB, CLEAN_STORE),
            (MODULE, GUARD_MODULE),
            (FILE, &body),
        ]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(names_writer(&violations, FILE, "nested"), "{violations:?}");
    }

    /// X-17: issue create's attempt stays exempt when a non-SQL literal (a
    /// constraint name) stands before its counter `UPDATE live_projects`.
    #[test]
    fn write_guard_insert_issue_attempt_with_a_constraint_name_before_its_counter_passes() {
        let store = CLEAN_STORE.replace(
            "    let row = sqlx::query(\"UPDATE live_projects",
            "    let _retry_on = \"issues_project_id_number_key\";\n    let row = sqlx::query(\"UPDATE live_projects",
        );
        assert_ne!(store, CLEAN_STORE, "the fixture edit applied");
        let tree = stage(&[
            (STORE_LIB, store.as_str()),
            (MODULE, GUARD_MODULE),
            (LEGACY_SEAM, LEGACY_SEAM_DDL),
        ]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    /// X-18: an inline-capture `format!` (no arguments) with the table
    /// interpolated is flagged; X-19: a `concat!` of literals only names its
    /// table and is not; X-20: DDL with `ON DELETE CASCADE, {…}` and an
    /// `INSERT` not followed by `INTO` are not DML targets.
    #[test]
    fn write_guard_only_an_interpolated_dml_table_is_a_template_violation() {
        const FILE: &str = "crates/foundry-store/src/generic.rs";
        let tree = guard_tree(&[(
            FILE,
            r##"pub async fn templates(&self, project_id: Uuid, table: &str, rest: &str) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    if !lock_live_project(&mut tx, project_id).await? {
        return Err(StoreError::NotFound);
    }
    let named = concat!("UPDATE ", "lanes ", "SET name = $1 WHERE id = $2");
    let fk = format!("ALTER TABLE lanes ADD CONSTRAINT lanes_project_fk FOREIGN KEY (project_id) REFERENCES live_projects ON DELETE CASCADE, {rest}");
    let rule = format!("CREATE RULE keep AS ON INSERT TO {table} DO INSTEAD NOTHING");
    let interpolated = format!("UPDATE {table} SET name = $1");
    Ok(())
}
"##,
        )]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            flagged_at(&violations, &format!("{FILE}:9")),
            "{violations:?}"
        );
    }

    /// A `concat!` that splits its DML across pieces writes the table its
    /// joined pieces name: an unguarded one is flagged, whatever the split.
    #[test]
    fn write_guard_an_unguarded_dml_split_across_concat_pieces_is_flagged() {
        const FILE: &str = "crates/foundry-store/src/lanes.rs";
        let tree = guard_tree(&[(
            FILE,
            r##"pub async fn writer(&self) {
    sqlx::query(concat!("UPDATE ", "lanes ", "SET name = $1")).execute(&self.pool).await;
}
pub async fn writer2(&self) {
    sqlx::query(concat!("DELETE FROM ", "lanes WHERE id = $1")).execute(&self.pool).await;
}
"##,
        )]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert_eq!(violations.len(), 2, "{violations:?}");
        assert!(names_writer(&violations, FILE, "writer"), "{violations:?}");
        assert!(names_writer(&violations, FILE, "writer2"), "{violations:?}");
    }

    /// The same split DML behind the guard on its transaction passes, and a
    /// `concat!` whose joined pieces are not DML is no write.
    #[test]
    fn write_guard_a_guarded_or_non_dml_concat_passes() {
        const FILE: &str = "crates/foundry-store/src/lanes.rs";
        let tree = guard_tree(&[(
            FILE,
            r##"pub async fn writer(&self, project_id: Uuid) -> Result<(), StoreError> {
    let mut tx = self.pool.begin().await?;
    if !lock_live_project(&mut tx, project_id).await? {
        return Err(StoreError::NotFound);
    }
    sqlx::query(concat!("UPDATE ", "lanes ", "SET name = $1")).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}
pub async fn reader(&self) {
    sqlx::query(concat!("SELECT name ", "FROM ", "lanes WHERE id = $1")).fetch_one(&self.pool).await;
}
"##,
        )]);
        let violations = check_project_lifecycle_write_guard(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }
}
