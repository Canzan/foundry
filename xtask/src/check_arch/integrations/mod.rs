//! check-arch rules: integrations pure core, store capability, secret seam, instance tables, seal fence.

mod seams;

use super::*;
use seams::word_positions;
pub(super) use seams::{
    check_integrations_key_file_seam, check_integrations_outbound_client_seam,
    check_integrations_test_seam,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// external-integration-plugins (DESIGN [REF] check-arch and Dependency Rules;
// ADR-EIP-001 decision 4, DDR-26, ADR-EIP-004). Rule 4 extends
// `project-lifecycle-write-guard` (GUARDED_CHILD_TABLES); rule 6 is a
// `deny.toml` ban, read by LAYER 2.
// ---------------------------------------------------------------------------

const PURE_CORE_ID: &str = "integrations-pure-core";
const PURE_CORE_MANIFEST: &str = "crates/foundry-integrations/Cargo.toml";
const PURE_CORE_ALLOWED: [&str; 7] = [
    "foundry-core",
    "serde",
    "serde_json",
    "async-trait",
    "uuid",
    "time",
    "ipnet",
];
const PURE_CORE_REFERENCE: &str = "external-integration-plugins DDR-1, ADR-EIP-001 decision 4";

/// Rule 1 `integrations-pure-core`, an allow-list: every crate the pure core's
/// `[dependencies]` (or a `[target.….dependencies]` table) names, under its
/// key or its `package = "…"` rename, is one of [`PURE_CORE_ALLOWED`]. Dev
/// and build dependencies are out of scope. A missing manifest fails the rule.
pub(super) fn check_integrations_pure_core(root: &Path) -> Vec<String> {
    let Ok(manifest) = std::fs::read_to_string(root.join(PURE_CORE_MANIFEST)) else {
        return vec![format!(
            "{PURE_CORE_ID}: cannot read {PURE_CORE_MANIFEST} — the pure core's dependencies \
             could not be checked ({PURE_CORE_REFERENCE})."
        )];
    };
    manifest_dependencies(&manifest)
        .into_iter()
        .filter(|(_, name)| !PURE_CORE_ALLOWED.contains(&name.as_str()))
        .map(|(line, name)| {
            format!(
                "{PURE_CORE_ID}: {PURE_CORE_MANIFEST}:{line} depends on `{name}` — the pure \
                 core may depend only on {} ({PURE_CORE_REFERENCE}).",
                PURE_CORE_ALLOWED.join(", ")
            )
        })
        .collect()
}

/// The 1-based line and crate name of every normal dependency a manifest
/// declares: a key of a `[dependencies]` / `[target.….dependencies]` table, or
/// a `[dependencies.<name>]` header; a `package = "…"` rename names the crate.
fn manifest_dependencies(manifest: &str) -> Vec<(usize, String)> {
    let mut found: Vec<(usize, String)> = Vec::new();
    let mut in_table = false;
    let mut header_entry: Option<usize> = None;
    for (index, raw) in manifest.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or_default().trim();
        if let Some(header) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            let header = header.trim();
            in_table = header == "dependencies"
                || (header.starts_with("target.") && header.ends_with(".dependencies"));
            header_entry = dependency_header_name(header).map(|name| {
                found.push((index + 1, name));
                found.len() - 1
            });
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().trim_matches('"');
        if let Some(entry) = header_entry {
            if key == "package" {
                found[entry].1 = value.trim().trim_matches('"').to_string();
            }
        } else if in_table {
            let name = package_rename(value).unwrap_or(key);
            found.push((index + 1, name.to_string()));
        }
    }
    found
}

/// `reqwest` for a `[dependencies.reqwest]` or `[target.….dependencies.reqwest]`
/// header.
fn dependency_header_name(header: &str) -> Option<String> {
    let name = header.strip_prefix("dependencies.").or_else(|| {
        let (_, name) = header
            .strip_prefix("target.")?
            .split_once(".dependencies.")?;
        Some(name)
    })?;
    Some(name.trim_matches('"').to_string())
}

/// The crate an inline table's `package = "…"` key renames, if any.
fn package_rename(value: &str) -> Option<&str> {
    let at = find_sql_word(value, "package", 0)?;
    let rest = value[at + "package".len()..]
        .trim_start()
        .strip_prefix('=')?;
    let rest = rest.trim_start().strip_prefix('"')?;
    rest.split('"').next()
}

const STORE_CAPABILITY_ID: &str = "integrations-store-capability";
const STORE_CAPABILITY_REFERENCE: &str = "external-integration-plugins DDR-26";
/// Each integrations module (as `<module>.rs` or a `<module>/` directory) and
/// the one file of it allowed to name the store.
const STORE_CAPABILITY_MODULES: [(&str, &str); 2] = [
    (
        "crates/foundry-app/src/integrations",
        "store_capabilities.rs",
    ),
    ("crates/foundry-services/src/integrations", "store_impls.rs"),
];

/// Rule 1a `integrations-store-capability`: no file of foundry-app's or
/// foundry-services' integrations module but its capability seam names
/// `foundry_store::Store` — by path, in a `use` group, through a rename, or by
/// a glob import of `foundry_store`. Comments and string literals are ignored.
/// An absent module passes; an unreadable one fails.
pub(super) fn check_integrations_store_capability(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let mut violations = Vec::new();
    for (module, seam) in STORE_CAPABILITY_MODULES {
        let single = root.join(format!("{module}.rs"));
        if single.is_file() {
            files.push(single);
        }
        let dir = root.join(module);
        if !dir.is_dir() {
            continue;
        }
        let (sources, unreadable) = files_under(&dir, "rs", &|_| false);
        files.extend(sources.into_iter().filter(|file| *file != dir.join(seam)));
        violations.extend(cannot_list(
            root,
            &unreadable,
            STORE_CAPABILITY_ID,
            STORE_CAPABILITY_REFERENCE,
        ));
    }
    for file in files {
        let Ok(contents) = std::fs::read_to_string(&file) else {
            violations.push(format!(
                "{STORE_CAPABILITY_ID}: cannot read {} ({STORE_CAPABILITY_REFERENCE}).",
                rel(root, &file)
            ));
            continue;
        };
        let code = RustSource::scan(&contents).code;
        violations.extend(store_namings(&code).into_iter().map(|line| {
            format!(
                "{STORE_CAPABILITY_ID}: {}:{line} names foundry_store::Store — a worker \
                 component or use-case holds only its narrow store capability, never the \
                 Store ({STORE_CAPABILITY_REFERENCE}).",
                rel(root, &file)
            )
        }));
    }
    violations
}

/// The 1-based lines of `code` naming `foundry_store::Store`.
fn store_namings(code: &str) -> BTreeSet<usize> {
    let mut lines = BTreeSet::new();
    for (at, path) in code.match_indices("foundry_store::Store") {
        let after = code.as_bytes().get(at + path.len()).copied();
        if !after.is_some_and(|byte| byte.is_ascii_alphanumeric() || byte == b'_') {
            lines.insert(line_at(code, at));
        }
    }
    for (at, _) in code.match_indices("foundry_store::*") {
        lines.insert(line_at(code, at));
    }
    for (at, _) in code.match_indices("foundry_store::{") {
        let rest = &code[at..];
        let open = rest.find('{').unwrap_or_default();
        let group = &rest[open..=matching_brace(rest.as_bytes(), open).unwrap_or(open)];
        if find_sql_word(group, "Store", 0).is_some() {
            lines.insert(line_at(code, at));
        }
    }
    lines
}

fn line_at(text: &str, offset: usize) -> usize {
    text[..offset].matches('\n').count() + 1
}

/// One "cannot list" violation of the integrations rule `id` per directory
/// `files_under` could not read.
fn cannot_list(root: &Path, dirs: &[PathBuf], id: &str, reference: &str) -> Vec<String> {
    dirs.iter()
        .map(|dir| format!("{id}: cannot list {} ({reference}).", rel(root, dir)))
        .collect()
}

const INSTANCE_TABLES_ID: &str = "integrations-instance-tables";
const INSTANCE_TABLES_REFERENCE: &str = "instance-integration-setup ADR-IIS-001: every query on \
     the instance integration tables lives in crates/foundry-store/src/integrations/instance.rs";
/// The one module that may name the tables in SQL.
const INSTANCE_TABLES_MODULE: &str = "crates/foundry-store/src/integrations/instance.rs";
/// The acceptance driver's reads are DISTILL D5 waivers (deliver
/// upstream-issues item 2): the rule covers production `src` only.
const INSTANCE_TABLES_SKIPPED_CRATE: &str = "foundry-acceptance";
/// Migration 0033's tables and Deliverable B's pending app.
const INSTANCE_TABLES: [&str; 6] = [
    "integration_secrets_key",
    "instance_slack_app",
    "instance_slack_app_pending",
    "integration_config_version",
    "integration_replica_states",
    "instance_integration_audit_events",
];

/// Rule `integrations-instance-tables`: in every crate's `src` but the
/// acceptance driver's, a string literal (or a `format!` / `concat!`
/// template) holding SQL — a statement verb or the word `table` — names none
/// of [`INSTANCE_TABLES`] outside [`INSTANCE_TABLES_MODULE`]. A literal that is
/// not SQL (a sealing slot's table name) is out of scope. Every violation
/// starts `integrations-instance-tables: ` and names `file:line` and the
/// table. A missing `crates/` fails the rule.
pub(super) fn check_integrations_instance_tables(root: &Path) -> Vec<String> {
    let crates_dir = root.join("crates");
    let Ok(entries) = std::fs::read_dir(&crates_dir) else {
        return vec![format!(
            "{INSTANCE_TABLES_ID}: cannot list {} — no crate could be checked \
             ({INSTANCE_TABLES_REFERENCE}).",
            crates_dir.display()
        )];
    };
    let mut src_dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| !path.ends_with(INSTANCE_TABLES_SKIPPED_CRATE))
        .map(|path| path.join("src"))
        .filter(|src| src.is_dir())
        .collect();
    src_dirs.sort();
    let mut violations = Vec::new();
    for src in src_dirs {
        let (sources, unreadable) = files_under(&src, "rs", &|_| false);
        violations.extend(cannot_list(
            root,
            &unreadable,
            INSTANCE_TABLES_ID,
            INSTANCE_TABLES_REFERENCE,
        ));
        for file in sources {
            let file_rel = rel(root, &file);
            if file_rel == INSTANCE_TABLES_MODULE {
                continue;
            }
            match std::fs::read_to_string(&file) {
                Ok(contents) => violations.extend(instance_table_sql_in(&file_rel, &contents)),
                Err(_) => violations.push(format!(
                    "{INSTANCE_TABLES_ID}: cannot read {file_rel} ({INSTANCE_TABLES_REFERENCE})."
                )),
            }
        }
    }
    violations
}

/// The violations in one file: each SQL literal naming an instance table, at
/// the line the table stands on, then each `format!` / `concat!` template
/// whose joined pieces do (when no piece already did), at the call's line.
fn instance_table_sql_in(file_rel: &str, contents: &str) -> Vec<String> {
    let source = RustSource::scan(contents);
    let mut violations: Vec<String> = source
        .literals
        .iter()
        .flat_map(|literal| {
            instance_tables_named_in(&literal.text)
                .into_iter()
                .map(|(offset, table)| {
                    instance_table_violation(file_rel, literal.line + offset, table)
                })
        })
        .collect();
    for call in macro_calls(&source) {
        let flagged_piece = call
            .parts
            .iter()
            .any(|part| !instance_tables_named_in(&part.text).is_empty());
        if !flagged_piece {
            violations.extend(
                instance_tables_named_in(&call.joined)
                    .into_iter()
                    .map(|(_, table)| instance_table_violation(file_rel, call.line, table)),
            );
        }
    }
    violations
}

/// Each instance table a SQL text names, with the 0-based line offset it
/// stands on. A text holding no SQL names none.
fn instance_tables_named_in(text: &str) -> Vec<(usize, &'static str)> {
    let code = strip_sql_comments(&unqualified_sql(text));
    if !holds_sql_statement(&code) && find_sql_word(&code, "table", 0).is_none() {
        return Vec::new();
    }
    INSTANCE_TABLES
        .iter()
        .filter_map(|table| {
            find_sql_word(&code, table, 0).map(|at| (code[..at].matches('\n').count(), *table))
        })
        .collect()
}

fn instance_table_violation(file_rel: &str, line: usize, table: &str) -> String {
    format!(
        "{INSTANCE_TABLES_ID}: {file_rel}:{line} names {table} in SQL ({INSTANCE_TABLES_REFERENCE})."
    )
}

const SECRET_SEAM_ID: &str = "integrations-secret-seam";
const SECRET_SEAM_REFERENCE: &str = "external-integration-plugins ADR-EIP-004, DDR-9";
/// The `SecretBox` definition, whose own tests open what they seal.
const SECRET_BOX_DEFINITION: &str = "crates/foundry-auth/src/secret_box.rs";
/// Where a sealed credential may be opened: the integrations adapters and
/// connect handlers.
const SECRET_SEAM_MODULE: &str = "crates/foundry-app/src/integrations";
/// The `doctor rotate-secrets` command, by file and fn.
const SECRET_SEAM_ROTATION: (&str, &str) =
    ("crates/foundry-app/src/admin_cli.rs", "rotate_secrets");
/// The stored secrets key's sealing slot, by its fn and its table name
/// (instance-integration-setup ADR-IIS-001 decision 2).
const SECRETS_KEY_SLOT_FN: &str = "secrets_key_slot";
const SECRETS_KEY_SLOT_TABLE: &str = "integration_secrets_key";

/// Rule 2 `integrations-secret-seam`: in every crate's `src`, a file naming
/// `SealedSecret` or `SecretBox` calls `.open(` / `SecretBox::open` only under
/// foundry-app's integrations module or inside the doctor rotation command.
/// The definition file is exempt. Comments and string literals are ignored.
/// Lexical limit, failing closed: in a file naming those types every `.open(`
/// counts, whatever its receiver (an `OpenOptions::open` there is flagged).
pub(super) fn check_integrations_secret_seam(root: &Path) -> Vec<String> {
    let crates_dir = root.join("crates");
    let Ok(entries) = std::fs::read_dir(&crates_dir) else {
        return vec![format!(
            "{SECRET_SEAM_ID}: cannot list {} ({SECRET_SEAM_REFERENCE}).",
            crates_dir.display()
        )];
    };
    let mut crate_dirs: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    crate_dirs.sort();
    let module = root.join(SECRET_SEAM_MODULE);
    let mut violations = Vec::new();
    for src in crate_dirs
        .iter()
        .map(|dir| dir.join("src"))
        .filter(|src| src.is_dir())
    {
        let (sources, unreadable) = files_under(&src, "rs", &|_| false);
        violations.extend(cannot_list(
            root,
            &unreadable,
            SECRET_SEAM_ID,
            SECRET_SEAM_REFERENCE,
        ));
        for file in sources {
            let file_rel = rel(root, &file);
            if file_rel == SECRET_BOX_DEFINITION || file.starts_with(&module) {
                continue;
            }
            let Ok(contents) = std::fs::read_to_string(&file) else {
                violations.push(format!(
                    "{SECRET_SEAM_ID}: cannot read {file_rel} ({SECRET_SEAM_REFERENCE})."
                ));
                continue;
            };
            violations.extend(
                secret_openings(&file_rel, &contents)
                    .into_iter()
                    .map(|line| secret_opening_violation(&file_rel, line)),
            );
            violations.extend(
                secrets_key_unwrappings(&file_rel, &contents)
                    .into_iter()
                    .map(|line| secrets_key_unwrapping_violation(&file_rel, line)),
            );
        }
    }
    violations
}

fn secrets_key_unwrapping_violation(file_rel: &str, line: usize) -> String {
    format!(
        "{SECRET_SEAM_ID}: {file_rel}:{line} unwraps the secrets key — only the \
         integrations adapters and connect handlers ({SECRET_SEAM_MODULE}/) and the \
         doctor rotation command may unwrap it ({SECRET_SEAM_REFERENCE}; \
         instance-integration-setup ADR-IIS-001 Enforcement)."
    )
}

/// The 1-based lines, outside the doctor rotation command, that reach the
/// stored secrets key's wrapping (ADR-IIS-001 Enforcement): a naming of
/// [`SECRETS_KEY_SLOT_FN`], or the slot's table name as a string literal in a
/// file naming `SecretSlot`. SQL literals are out of scope: they hold more
/// than the table name.
fn secrets_key_unwrappings(file_rel: &str, contents: &str) -> BTreeSet<usize> {
    let source = RustSource::scan(contents);
    let code = &source.code;
    let rotation: Vec<(usize, usize)> = fn_spans(code)
        .into_iter()
        .filter(|span| (file_rel, span.name.as_str()) == SECRET_SEAM_ROTATION)
        .map(|span| span.body)
        .collect();
    let outside_rotation = |at: usize| {
        !rotation
            .iter()
            .any(|&(start, end)| (start..end).contains(&at))
    };
    let mut lines: BTreeSet<usize> = word_positions(code, SECRETS_KEY_SLOT_FN)
        .filter(|&at| outside_rotation(at))
        .map(|at| line_at(code, at))
        .collect();
    if find_sql_word(code, "SecretSlot", 0).is_some() {
        lines.extend(
            source
                .literals
                .iter()
                .filter(|literal| literal.text == SECRETS_KEY_SLOT_TABLE)
                .filter(|literal| outside_rotation(literal.start))
                .map(|literal| literal.line),
        );
    }
    lines
}

fn secret_opening_violation(file_rel: &str, line: usize) -> String {
    format!(
        "{SECRET_SEAM_ID}: {file_rel}:{line} opens a sealed credential — only the \
         integrations adapters and connect handlers ({SECRET_SEAM_MODULE}/) and the \
         doctor rotation command may open one ({SECRET_SEAM_REFERENCE})."
    )
}

/// The 1-based lines of the openings in one file naming the sealed-secret
/// types, outside the doctor rotation command.
fn secret_openings(file_rel: &str, contents: &str) -> BTreeSet<usize> {
    let code = RustSource::scan(contents).code;
    let names_the_box = ["SealedSecret", "SecretBox"]
        .iter()
        .any(|name| find_sql_word(&code, name, 0).is_some());
    if !names_the_box {
        return BTreeSet::new();
    }
    let rotation: Vec<(usize, usize)> = fn_spans(&code)
        .into_iter()
        .filter(|span| (file_rel, span.name.as_str()) == SECRET_SEAM_ROTATION)
        .map(|span| span.body)
        .collect();
    let mut lines = BTreeSet::new();
    for call in [".open(", "SecretBox::open"] {
        for (at, _) in code.match_indices(call) {
            if !rotation
                .iter()
                .any(|&(start, end)| (start..end).contains(&at))
            {
                lines.insert(line_at(&code, at));
            }
        }
    }
    lines
}

const SEAL_FENCE_ID: &str = "integrations-seal-fence";
const SEAL_FENCE_REFERENCE: &str = "instance-integration-setup ADR-IIS-001 Enforcement, \
     ADR-IIS-004 rule 2: a sealed column is written only by a fenced store function";
/// The acceptance driver's planted rows are DISTILL waivers, as for
/// `integrations-instance-tables`: the rule covers production `src` only.
const SEAL_FENCE_SKIPPED_CRATE: &str = "foundry-acceptance";
/// The one wrapped column; every other sealed column is named `sealed_*`.
const SEAL_FENCE_WRAPPED_COLUMN: &str = "wrapped_key";
/// `integration_key_checks.sealed_canary` seals a fixed canary, never a
/// secret, and every replica of a rollout writes its key's (DDR-9).
const SEAL_FENCE_CANARY_COLUMN: &str = "sealed_canary";
/// The fenced store functions, by file and fn: the connection save and
/// reconnect (shared lock and fence), the Slack app save (exclusive lock and
/// fence, the one writer of `instance_slack_app` for an admin's save and the
/// confirm's apply alike), the hold of a submitted app awaiting its confirm
/// (shared lock and fence, ADR-IIS-003 r4), Generate and Move's key insert
/// and re-seal, the secrets key's re-wrap at boot and in rotation (exclusive
/// lock), the replacement of the stored key (exclusive lock,
/// compare-and-set, US-IIS-07) and the discard of the stored sealed
/// credentials a start over makes (exclusive lock, US-IIS-07: it names
/// `sealed_credential` in its `WHERE`, and clears it). `doctor
/// rotate-secrets` re-seals through `reseal_sealed_values` under the
/// exclusive lock.
const SEAL_FENCED_WRITERS: [(&str, &str); 8] = [
    (
        "crates/foundry-store/src/integrations/connections.rs",
        "upsert_connection",
    ),
    (
        "crates/foundry-store/src/integrations/instance.rs",
        "update_wrapped_key",
    ),
    (
        "crates/foundry-store/src/integrations/instance.rs",
        "save_slack_app",
    ),
    (
        "crates/foundry-store/src/integrations/instance.rs",
        "hold_pending_slack_app",
    ),
    (
        "crates/foundry-store/src/integrations/instance.rs",
        "insert_secrets_key",
    ),
    (
        "crates/foundry-store/src/integrations/instance.rs",
        "replace_stored_key",
    ),
    (
        "crates/foundry-store/src/integrations/instance.rs",
        "reseal_sealed_values",
    ),
    (
        "crates/foundry-store/src/integrations/instance.rs",
        "discard_sealed_credentials",
    ),
];

/// Rule `integrations-seal-fence` (ADR-IIS-001 Enforcement): in every
/// crate's `src` but the acceptance driver's, a string literal holding an
/// `INSERT INTO` or an `UPDATE … SET` that names a sealed column — `wrapped_key`
/// or any `sealed_*` but `sealed_canary` — stands inside one of
/// [`SEAL_FENCED_WRITERS`]. A column cleared (`= NULL`) is no seal. Lexical
/// limit, failing closed: any naming of a sealed column in such a statement
/// counts, a `WHERE` included. A missing `crates/` fails the rule.
pub(super) fn check_integrations_seal_fence(root: &Path) -> Vec<String> {
    let crates_dir = root.join("crates");
    let Ok(entries) = std::fs::read_dir(&crates_dir) else {
        return vec![format!(
            "{SEAL_FENCE_ID}: cannot list {} — no crate could be checked \
             ({SEAL_FENCE_REFERENCE}).",
            crates_dir.display()
        )];
    };
    let mut src_dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| !path.ends_with(SEAL_FENCE_SKIPPED_CRATE))
        .map(|path| path.join("src"))
        .filter(|src| src.is_dir())
        .collect();
    src_dirs.sort();
    let mut violations = Vec::new();
    for src in src_dirs {
        let (sources, unreadable) = files_under(&src, "rs", &|_| false);
        violations.extend(cannot_list(
            root,
            &unreadable,
            SEAL_FENCE_ID,
            SEAL_FENCE_REFERENCE,
        ));
        for file in sources {
            let file_rel = rel(root, &file);
            match std::fs::read_to_string(&file) {
                Ok(contents) => violations.extend(unfenced_sealed_writes(&file_rel, &contents)),
                Err(_) => violations.push(format!(
                    "{SEAL_FENCE_ID}: cannot read {file_rel} ({SEAL_FENCE_REFERENCE})."
                )),
            }
        }
    }
    violations
}

/// The violations in one file: each sealed-column write outside the fenced
/// writers, at the line its column stands on.
fn unfenced_sealed_writes(file_rel: &str, contents: &str) -> Vec<String> {
    let source = RustSource::scan(contents);
    let spans = fn_spans(&source.code);
    source
        .literals
        .iter()
        .filter_map(|literal| {
            let offset = sealed_column_written(&literal.text)?;
            let writer = innermost(&spans, literal.start).map(|span| span.name.as_str());
            let fenced = writer.is_some_and(|name| SEAL_FENCED_WRITERS.contains(&(file_rel, name)));
            (!fenced).then(|| {
                format!(
                    "{SEAL_FENCE_ID}: {}:{} writes a sealed column in {} — only the fenced \
                     store functions may ({SEAL_FENCE_REFERENCE}).",
                    file_rel,
                    literal.line + offset,
                    writer.map_or("no fn".to_string(), |name| format!("`{name}`")),
                )
            })
        })
        .collect()
}

/// The 0-based line offset of the first sealed column a write statement in
/// `text` names, if it is one.
fn sealed_column_written(text: &str) -> Option<usize> {
    let code = strip_sql_comments(&unqualified_sql(text));
    if !writes_rows(&code) {
        return None;
    }
    let is_word_byte = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let bytes = code.as_bytes();
    let sealed_words = code
        .match_indices("sealed_")
        .map(|(at, _)| at)
        .filter(|&at| {
            let word_end = code[at..]
                .bytes()
                .position(|b| !is_word_byte(b))
                .map_or(code.len(), |len| at + len);
            !at.checked_sub(1).is_some_and(|b| is_word_byte(bytes[b]))
                && &code[at..word_end] != SEAL_FENCE_CANARY_COLUMN
        });
    let wrapped = word_positions(&code, SEAL_FENCE_WRAPPED_COLUMN);
    sealed_words
        .chain(wrapped)
        .filter(|&at| !cleared(&code[at..]))
        .min()
        .map(|at| code[..at].matches('\n').count())
}

/// Whether the column at the head of `rest` is set to `NULL`.
fn cleared(rest: &str) -> bool {
    let mut words = rest.split_whitespace().skip(1);
    words.next() == Some("=") && words.next().is_some_and(|value| value.starts_with("null"))
}

/// Whether lower-cased SQL `code` holds an `INSERT INTO`, or an `UPDATE`
/// (not `FOR UPDATE`, a row lock) followed by `SET`.
fn writes_rows(code: &str) -> bool {
    let words: Vec<&str> = code
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|word| !word.is_empty())
        .collect();
    words.windows(2).any(|pair| pair == ["insert", "into"])
        || words.iter().enumerate().any(|(i, word)| {
            *word == "update"
                && (i == 0 || words[i - 1] != "for")
                && words[i + 1..].contains(&"set")
        })
}

#[cfg(test)]
mod external_integration_plugins_check_arch_tests {
    //! external-integration-plugins — injected-violation gold tests for the
    //! DESIGN check-arch rules (feature-delta DESIGN [REF] check-arch and
    //! Dependency Rules 1-6; DEVOPS C-13 `integrations-test-seam`). Pending
    //! stubs written by DISTILL 2026-10-21 (ADR-025 scaffolded RED): each is
    //! `#[ignore]`d with its DELIVER step id and panics with the RED marker until
    //! DELIVER lands the rule and replaces the body with a plant on a staged
    //! tree (the `--root` convention of the neighbouring gold tests). Every rule
    //! also gets a "passes on the real tree" test, so an always-pass mutant dies.

    use super::*;

    pub(super) fn stage(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        for (rel_path, body) in files {
            let path = dir.path().join(rel_path);
            std::fs::create_dir_all(path.parent().unwrap()).expect("mkdir");
            std::fs::write(&path, body).expect("write fixture");
        }
        dir
    }

    // --- Rule 1 `integrations-pure-core` -----------------------------------

    const CORE_MANIFEST: &str = "crates/foundry-integrations/Cargo.toml";

    /// Every allowed dependency, plus dev-dependencies that are out of scope.
    const CLEAN_CORE_MANIFEST: &str = r#"[package]
name = "foundry-integrations"

[dependencies]
foundry-core = { path = "../foundry-core" }
serde = { workspace = true }
serde_json = { workspace = true }
async-trait = "0.1"
uuid = { workspace = true }
time = { workspace = true }
ipnet = "2"

[dev-dependencies]
proptest = "1"
tokio = { workspace = true }

[target.'cfg(unix)'.dev-dependencies]
libc = "0.2"

[build-dependencies]
cc = "1"
"#;

    fn core_with(planted: &str) -> tempfile::TempDir {
        stage(&[(CORE_MANIFEST, &format!("{CLEAN_CORE_MANIFEST}{planted}"))])
    }

    pub(super) fn refuses_only(violations: &[String], prefix: &str, named: &str) -> bool {
        violations.len() == 1 && violations[0].starts_with(prefix) && violations[0].contains(named)
    }

    #[test]
    fn pure_core_passes_on_the_tree() {
        let violations = check_integrations_pure_core(&workspace_root());
        assert!(violations.is_empty(), "{violations:?}");
        let violations = check_integrations_pure_core(core_with("").path());
        assert!(violations.is_empty(), "{violations:?}");
        let missing = check_integrations_pure_core(stage(&[]).path());
        assert!(
            refuses_only(&missing, "integrations-pure-core: ", CORE_MANIFEST),
            "a missing manifest fails closed: {missing:?}"
        );
    }

    #[test]
    fn pure_core_refuses_a_planted_reqwest() {
        // The clean manifest is 21 lines; each plant opens with a blank line.
        for (form, line, planted) in [
            (
                "an inline entry",
                24,
                "\n[dependencies]\nreqwest = { workspace = true }\n",
            ),
            (
                "a table header",
                23,
                "\n[dependencies.reqwest]\nversion = \"0.12\"\n",
            ),
            (
                "a renamed table header",
                23,
                "\n[dependencies.http]\nversion = \"0.12\"\npackage = \"reqwest\"\n",
            ),
            (
                "a renamed package",
                24,
                "\n[dependencies]\nhttp = { package = \"reqwest\", version = \"0.12\" }\n",
            ),
            (
                "a target table",
                24,
                "\n[target.'cfg(unix)'.dependencies]\nreqwest = \"0.12\"\n",
            ),
            (
                "a target table header",
                23,
                "\n[target.'cfg(unix)'.dependencies.reqwest]\nversion = \"0.12\"\n",
            ),
        ] {
            let tree = core_with(planted);
            let violations = check_integrations_pure_core(tree.path());
            assert!(
                refuses_only(&violations, "integrations-pure-core: ", "`reqwest`"),
                "{form}: {violations:?}"
            );
            assert!(
                violations[0].contains(&format!("{CORE_MANIFEST}:{line} ")),
                "{form}: {violations:?}"
            );
        }
    }

    #[test]
    fn pure_core_refuses_a_planted_foundry_auth() {
        let tree = core_with("\n[dependencies]\nfoundry-auth = { path = \"../foundry-auth\" }\n");
        let violations = check_integrations_pure_core(tree.path());
        assert!(
            refuses_only(&violations, "integrations-pure-core: ", "`foundry-auth`"),
            "{violations:?}"
        );
        assert!(violations[0].contains(CORE_MANIFEST), "{violations:?}");
    }

    // --- Rule 1a `integrations-store-capability` ----------------------------

    const HYDRATOR: &str = "crates/foundry-app/src/integrations/worker.rs";
    const USE_CASES: &str = "crates/foundry-services/src/integrations.rs";

    /// The two files allowed to name the store, a neighbour outside the
    /// integrations module, and an integrations file naming only StoreError.
    fn capability_tree(extra: &[(&'static str, &'static str)]) -> tempfile::TempDir {
        let mut files = vec![
            (
                "crates/foundry-app/src/integrations/store_capabilities.rs",
                "use foundry_store::Store;\npub struct Reads(std::sync::Arc<Store>);\n",
            ),
            (
                "crates/foundry-services/src/integrations/store_impls.rs",
                "pub struct Routes<'a>(&'a foundry_store::Store);\n",
            ),
            (
                "crates/foundry-app/src/issues.rs",
                "use foundry_store::Store;\nfn f(_: &Store) {}\n",
            ),
            (
                "crates/foundry-app/src/integrations/mod.rs",
                "// a foundry_store::Store must never be held here\nuse foundry_store::StoreError;\nuse foundry_store::{integrations::{ClaimView}, StoreError as E};\nstruct Local(Store);\nconst NOTE: &str = \"foundry_store::Store\";\n",
            ),
        ];
        files.extend_from_slice(extra);
        stage(&files)
    }

    #[test]
    fn store_capability_passes_on_the_tree() {
        let violations = check_integrations_store_capability(&workspace_root());
        assert!(violations.is_empty(), "{violations:?}");
        let violations = check_integrations_store_capability(capability_tree(&[]).path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn store_capability_refuses_arc_store_in_the_hydrator() {
        for (form, body) in [
            ("a use", "use foundry_store::Store;\npub struct Hydrator { store: Arc<Store> }\n"),
            ("a group use", "use foundry_store::{StoreError, Store};\npub struct Hydrator { store: Arc<Store> }\n"),
            ("a renamed use", "use foundry_store::Store as Db;\npub struct Hydrator { store: Arc<Db> }\n"),
            (
                "a group use after a nested group",
                "use foundry_store::{integrations::{ClaimView}, Store};\npub struct Hydrator { store: Arc<Store> }\n",
            ),
            ("a glob use", "use foundry_store::*;\npub struct Hydrator { store: Arc<Store> }\n"),
            ("a qualified path", "pub struct Hydrator { store: Arc<foundry_store::Store> }\n"),
        ] {
            let tree = capability_tree(&[(HYDRATOR, body)]);
            let violations = check_integrations_store_capability(tree.path());
            assert!(
                refuses_only(&violations, "integrations-store-capability: ", HYDRATOR),
                "{form}: {violations:?}"
            );
        }
    }

    #[test]
    fn store_capability_refuses_store_in_a_use_case() {
        for file in [
            USE_CASES,
            "crates/foundry-services/src/integrations/routes.rs",
        ] {
            let body = "pub async fn create_route(store: &foundry_store::Store) {}\n";
            let tree = capability_tree(&[(file, body)]);
            let violations = check_integrations_store_capability(tree.path());
            assert!(
                refuses_only(&violations, "integrations-store-capability: ", file),
                "{file}: {violations:?}"
            );
            assert!(
                violations[0].contains(&format!("{file}:1")),
                "{violations:?}"
            );
        }
    }

    // --- Rule 2 `integrations-secret-seam` -----------------------------------

    const VIEW_MODULE: &str = "crates/foundry-app/src/views.rs";

    fn secret_tree(extra: &[(&'static str, &'static str)]) -> tempfile::TempDir {
        let mut files = vec![
            (
                "crates/foundry-auth/src/secret_box.rs",
                "pub struct SealedSecret(Vec<u8>);\nimpl SecretBox { pub fn open(&self, sealed: &SealedSecret) {} }\nfn t(b: &SecretBox, s: &SealedSecret) { b.open(s); }\n",
            ),
            (
                "crates/foundry-app/src/integrations/slack.rs",
                "use foundry_auth::secret_box::SealedSecret;\nfn token(b: &SecretBox, s: &SealedSecret) { b.open(s, &slot); }\n",
            ),
            (
                "crates/foundry-app/src/admin_cli.rs",
                "use foundry_auth::secret_box::{SecretBox, SealedSecret};\nfn rotate_secrets(b: &SecretBox, s: &SealedSecret) {\n    let plain = b.open(s, &slot);\n}\n",
            ),
            (
                "crates/foundry-app/src/attachments.rs",
                "fn read() { let f = std::fs::OpenOptions::new().read(true).open(path); }\n",
            ),
        ];
        files.extend_from_slice(extra);
        stage(&files)
    }

    #[test]
    fn secret_seam_passes_on_the_tree() {
        let violations = check_integrations_secret_seam(&workspace_root());
        assert!(violations.is_empty(), "{violations:?}");
        let violations = check_integrations_secret_seam(secret_tree(&[]).path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn secret_seam_refuses_open_in_a_view_module() {
        for (file, form, body) in [
            (
                VIEW_MODULE,
                "a method call",
                "use foundry_auth::secret_box::SealedSecret;\nfn render(b: &SecretBox, s: &SealedSecret) {\n    let token = b.open(s, &slot);\n}\n",
            ),
            (
                VIEW_MODULE,
                "a path call",
                "use foundry_auth::secret_box::SecretBox;\nfn render(b: &SecretBox, s: &Sealed) {\n    let token = SecretBox::open(b, s, &slot);\n}\n",
            ),
            (
                "crates/foundry-services/src/integrations.rs",
                "a use-case",
                "use foundry_auth::secret_box::SealedSecret;\nfn upsert(b: &Keys, s: SealedSecret) {\n    let token = b.open(&s, &slot);\n}\n",
            ),
        ] {
            let tree = secret_tree(&[(file, body)]);
            let violations = check_integrations_secret_seam(tree.path());
            assert!(
                refuses_only(&violations, "integrations-secret-seam: ", &format!("{file}:3")),
                "{form}: {violations:?}"
            );
        }
        let outside_rotation = secret_tree(&[(
            "crates/foundry-app/src/admin_cli.rs",
            "use foundry_auth::secret_box::SealedSecret;\nfn rotate_secrets() {}\nfn show(b: &SecretBox, s: &SealedSecret) { b.open(s, &slot); }\n",
        )]);
        let violations = check_integrations_secret_seam(outside_rotation.path());
        assert!(
            refuses_only(
                &violations,
                "integrations-secret-seam: ",
                "crates/foundry-app/src/admin_cli.rs:3"
            ),
            "the doctor file outside its rotation command: {violations:?}"
        );
    }

    // --- `integrations-instance-tables` ---------------------------------------

    fn instance_tables_tree(extra: &[(&'static str, &'static str)]) -> tempfile::TempDir {
        let mut files = vec![
            (
                INSTANCE_TABLES_MODULE,
                "fn read() { sqlx::query(\"SELECT key_id FROM integration_secrets_key\"); }\n",
            ),
            (
                "crates/foundry-acceptance/src/support/instance_integration_setup.rs",
                "fn count() { sqlx::query(\"SELECT count(*) FROM integration_secrets_key\"); }\n",
            ),
            (
                "crates/foundry-store/tests/iis_instance_store.rs",
                "fn dump() { sqlx::query(\"SELECT * FROM instance_slack_app\"); }\n",
            ),
            (
                "crates/foundry-app/src/integrations/mod.rs",
                "fn slot() { SecretSlot::new(\"instance_slack_app\", \"1\", \"sealed_client_secret\"); }\n",
            ),
        ];
        files.extend_from_slice(extra);
        stage(&files)
    }

    #[test]
    fn instance_tables_pass_on_the_tree() {
        let violations = check_integrations_instance_tables(&workspace_root());
        assert!(violations.is_empty(), "{violations:?}");
        let violations = check_integrations_instance_tables(instance_tables_tree(&[]).path());
        assert!(violations.is_empty(), "{violations:?}");
        let missing = check_integrations_instance_tables(stage(&[]).path());
        assert!(
            refuses_only(&missing, "integrations-instance-tables: ", "crates"),
            "a missing crates/ fails closed: {missing:?}"
        );
    }

    #[test]
    fn instance_tables_refuse_sql_outside_the_store_module() {
        for (file, table, body) in [
            (
                "crates/foundry-store/src/integrations/keys.rs",
                "integration_secrets_key",
                "fn a() {}\nfn b() {}\nfn peek() { sqlx::query(\"SELECT wrapped_key FROM integration_secrets_key\"); }\n",
            ),
            (
                "crates/foundry-app/src/integrations/reload.rs",
                "integration_config_version",
                "fn a() {}\nfn b() {}\nfn bump() { sqlx::query(\"UPDATE integration_config_version SET version = version + 1\"); }\n",
            ),
            (
                "crates/foundry-services/src/integrations.rs",
                "instance_integration_audit_events",
                "fn a() {}\nfn b() {}\nfn log() { sqlx::query(concat!(\"INSERT INTO \", \"instance_integration_audit_events (id) VALUES ($1)\")); }\n",
            ),
            (
                "crates/foundry-store/src/lib.rs",
                "integration_replica_states",
                "fn a() {}\nfn b() {}\nconst P: &str = \"SELECT count(*) FROM information_schema.tables WHERE table_name = 'integration_replica_states'\";\n",
            ),
            (
                "crates/foundry-store/src/integrations/sweeps.rs",
                "instance_slack_app_pending",
                "fn a() {}\nfn b() {}\nfn sweep() { sqlx::query(\"DELETE FROM instance_slack_app_pending WHERE expires_at < $1\"); }\n",
            ),
            (
                "crates/foundry-store/src/integrations/connections.rs",
                "instance_slack_app",
                "fn a() {}\nfn b() {}\nfn app() { sqlx::query(\"SELECT client_id FROM instance_slack_app\"); }\n",
            ),
        ] {
            let tree = instance_tables_tree(&[(file, body)]);
            let violations = check_integrations_instance_tables(tree.path());
            assert!(
                refuses_only(
                    &violations,
                    "integrations-instance-tables: ",
                    &format!("{file}:3")
                ) && violations[0].contains(table),
                "{table} in {file}: {violations:?}"
            );
        }
    }

    // --- Rule 4 `project-lifecycle-write-guard`, route writers ---------------

    const ROUTE_STORE: &str = "crates/foundry-store/src/integrations.rs";

    #[test]
    fn write_guard_refuses_a_route_writer_without_the_lock() {
        let guarded = "pub async fn create_route(&self, route: &NewRoute) -> Result<(), StoreError> {\n    let mut tx = self.pool.begin().await?;\n    if !lock_live_project(&mut tx, route.project_id).await? {\n        return Ok(());\n    }\n    sqlx::query(\"INSERT INTO integration_routes (id) VALUES ($1)\").execute(&mut *tx).await?;\n    sqlx::query(\"INSERT INTO integration_route_lanes (route_id) VALUES ($1)\").execute(&mut *tx).await?;\n    Ok(())\n}\n";
        let clean = check_project_lifecycle_write_guard(stage(&[(ROUTE_STORE, guarded)]).path());
        assert!(clean.is_empty(), "{clean:?}");
        for (form, body) in [
            (
                "a route insert",
                "pub async fn create_route(&self) -> Result<(), StoreError> {\n    let mut tx = self.pool.begin().await?;\n    sqlx::query(\"INSERT INTO integration_routes (id) VALUES ($1)\").execute(&mut *tx).await?;\n    Ok(())\n}\n",
            ),
            (
                "a lane-filter delete",
                "pub async fn edit_route(&self) -> Result<(), StoreError> {\n    sqlx::query(\"DELETE FROM integration_route_lanes WHERE route_id = $1\").execute(&self.pool).await?;\n    Ok(())\n}\n",
            ),
            (
                "a pause",
                "pub async fn pause_route(&self) -> Result<(), StoreError> {\n    sqlx::query(\"UPDATE integration_routes SET paused_at = now()\").execute(&self.pool).await?;\n    Ok(())\n}\n",
            ),
            (
                "an email-choice save",
                "pub async fn save_email_choices(&self) -> Result<(), StoreError> {\n    sqlx::query(\"INSERT INTO integration_email_choices (user_id) VALUES ($1)\").execute(&self.pool).await?;\n    Ok(())\n}\n",
            ),
        ] {
            let tree = stage(&[(ROUTE_STORE, body)]);
            let violations = check_project_lifecycle_write_guard(tree.path());
            assert!(
                refuses_only(&violations, "project-lifecycle-write-guard: ", ROUTE_STORE),
                "{form}: {violations:?}"
            );
        }
    }

    // --- Rule 6 `deny.toml` wrapper -------------------------------------------

    /// A two-crate workspace under the real `deny.toml`; `core_deps` is
    /// foundry-core's `[dependencies]` body.
    fn deny_workspace(core_deps: &str) -> tempfile::TempDir {
        let deny = std::fs::read_to_string(workspace_root().join("deny.toml")).expect("deny.toml");
        let package = |name: &str| {
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\nlicense = \"AGPL-3.0-only\"\npublish = false\n")
        };
        let core = format!("{}\n[dependencies]\n{core_deps}", package("foundry-core"));
        let integrations = package("foundry-integrations");
        stage(&[
            (
                "Cargo.toml",
                "[workspace]\nresolver = \"2\"\nmembers = [\"crates/foundry-core\", \"crates/foundry-integrations\"]\n",
            ),
            ("deny.toml", &deny),
            ("crates/foundry-core/Cargo.toml", &core),
            ("crates/foundry-core/src/lib.rs", ""),
            ("crates/foundry-integrations/Cargo.toml", &integrations),
            ("crates/foundry-integrations/src/lib.rs", ""),
        ])
    }

    #[test]
    fn deny_wrapper_refuses_foundry_integrations_in_core() {
        let without_the_edge = check_dependency_direction(deny_workspace("").path());
        assert_eq!(without_the_edge, None, "the staged workspace itself passes");
        let with_the_edge = check_dependency_direction(
            deny_workspace("foundry-integrations = { path = \"../foundry-integrations\" }\n")
                .path(),
        );
        assert!(
            with_the_edge
                .as_deref()
                .is_some_and(|v| v.contains("foundry-integrations")),
            "{with_the_edge:?}"
        );
    }

    // Rule 4 `project-lifecycle-write-guard` extended, slice 05 half.

    /// 05-01: a member's email-choice writer opens with `lock_live_project`
    /// on the transaction that then writes, as the shipped
    /// `save_email_choices` does; one that writes a choice without it (an
    /// insert, an upsert, a delete, a stop's delete, an update of the scope,
    /// a write before the lock) is refused, naming its file and its `fn`.
    #[test]
    fn write_guard_refuses_a_choice_writer_without_the_lock() {
        let guarded = "pub async fn save_email_choices(&self, user_id: Uuid, project_id: Uuid) -> Result<bool, StoreError> {\n    let mut tx = self.pool.begin().await?;\n    if !lock_live_project(&mut tx, project_id).await? {\n        tx.rollback().await?;\n        return Ok(false);\n    }\n    sqlx::query(\"DELETE FROM integration_email_choices WHERE user_id = $1 AND project_id = $2\").execute(&mut *tx).await?;\n    sqlx::query(\"INSERT INTO integration_email_choices (user_id, project_id, event, scope) VALUES ($1, $2, $3, $4) ON CONFLICT (user_id, project_id, event) DO UPDATE SET scope = EXCLUDED.scope\").execute(&mut *tx).await?;\n    tx.commit().await?;\n    Ok(true)\n}\n";
        let clean = check_project_lifecycle_write_guard(stage(&[(ROUTE_STORE, guarded)]).path());
        assert!(clean.is_empty(), "{clean:?}");
        for (form, writer, body) in [
            (
                "a choice insert in a transaction",
                "save_email_choices",
                "pub async fn save_email_choices(&self) -> Result<(), StoreError> {\n    let mut tx = self.pool.begin().await?;\n    sqlx::query(\"INSERT INTO integration_email_choices (user_id) VALUES ($1)\").execute(&mut *tx).await?;\n    tx.commit().await?;\n    Ok(())\n}\n",
            ),
            (
                "an upsert of a scope",
                "choose",
                "pub async fn choose(&self) -> Result<(), StoreError> {\n    sqlx::query(\"INSERT INTO integration_email_choices (user_id) VALUES ($1) ON CONFLICT (user_id, project_id, event) DO UPDATE SET scope = $2\").execute(&self.pool).await?;\n    Ok(())\n}\n",
            ),
            (
                "a stop's delete",
                "stop_email_choice",
                "pub async fn stop_email_choice(&self) -> Result<(), StoreError> {\n    sqlx::query(\"DELETE FROM integration_email_choices WHERE user_id = $1\").execute(&self.pool).await?;\n    Ok(())\n}\n",
            ),
            (
                "a scope update",
                "rescope",
                "pub async fn rescope(&self) -> Result<(), StoreError> {\n    sqlx::query(\"UPDATE integration_email_choices SET scope = 'all'\").execute(&self.pool).await?;\n    Ok(())\n}\n",
            ),
            (
                "a write before the lock",
                "save_email_choices",
                "pub async fn save_email_choices(&self, project_id: Uuid) -> Result<(), StoreError> {\n    let mut tx = self.pool.begin().await?;\n    sqlx::query(\"DELETE FROM integration_email_choices WHERE project_id = $1\").execute(&mut *tx).await?;\n    if !lock_live_project(&mut tx, project_id).await? {\n        return Ok(());\n    }\n    Ok(())\n}\n",
            ),
        ] {
            let tree = stage(&[(ROUTE_STORE, body)]);
            let violations = check_project_lifecycle_write_guard(tree.path());
            assert!(
                refuses_only(&violations, "project-lifecycle-write-guard: ", ROUTE_STORE),
                "{form}: {violations:?}"
            );
            assert!(
                violations.iter().any(|v| v.contains(&format!("fn `{writer}`"))),
                "{form} names its writer: {violations:?}"
            );
        }
    }

    // --- instance-integration-setup 03-04: `integrations-seal-fence` --------

    const FENCED_CONNECTIONS: &str = "crates/foundry-store/src/integrations/connections.rs";
    const FENCED_INSTANCE: &str = "crates/foundry-store/src/integrations/instance.rs";

    /// Every fenced writer, plus an unlisted fn that only clears a sealed
    /// column and row-locks over one: none is a seal.
    fn fence_tree(extra: &[(&'static str, &'static str)]) -> tempfile::TempDir {
        let mut files = vec![
            (
                FENCED_CONNECTIONS,
                concat!(
                    "async fn upsert_connection() {\n",
                    "    q(\"INSERT INTO integration_connections (id, sealed_credential) VALUES ($1, $2)\");\n",
                    "}\n",
                    "async fn disconnect_connection() {\n",
                    "    q(\"SELECT id, sealed_credential FROM integration_connections FOR UPDATE\");\n",
                    "    q(\"UPDATE integration_connections SET state = 'disconnected',\n",
                    "        sealed_credential = NULL WHERE id = $1\");\n",
                    "}\n",
                ),
            ),
            (
                FENCED_INSTANCE,
                concat!(
                    "async fn save_slack_app() {\n",
                    "    q(\"INSERT INTO instance_slack_app (id, sealed_client_secret) VALUES (1, $1)\");\n",
                    "}\n",
                    "async fn insert_secrets_key() {\n",
                    "    q(\"INSERT INTO integration_secrets_key (id, wrapped_key) VALUES (1, $1)\");\n",
                    "}\n",
                    "async fn store_secrets_key() {\n",
                    "    q(\"INSERT INTO integration_key_checks (key_id, sealed_canary) VALUES ($1, $2)\");\n",
                    "}\n",
                ),
            ),
        ];
        files.extend_from_slice(extra);
        stage(&files)
    }

    #[test]
    fn seal_fence_passes_on_the_tree() {
        let violations = check_integrations_seal_fence(&workspace_root());
        assert!(violations.is_empty(), "{violations:?}");
        let violations = check_integrations_seal_fence(fence_tree(&[]).path());
        assert!(violations.is_empty(), "{violations:?}");
        let missing = check_integrations_seal_fence(stage(&[]).path());
        assert!(
            refuses_only(&missing, "integrations-seal-fence: ", "crates"),
            "{missing:?}"
        );
    }

    #[test]
    fn seal_fence_refuses_an_unfenced_sealed_write() {
        for (form, file, body, named) in [
            (
                "a connection write beside the fenced one",
                "crates/foundry-store/src/integrations/routes.rs",
                "async fn quick_connect() {\n    q(\"UPDATE integration_connections\n        SET sealed_credential = $2 WHERE id = $1\");\n}\n",
                "routes.rs:3 writes a sealed column in `quick_connect`",
            ),
            (
                "an unfenced pending-app insert",
                "crates/foundry-store/src/integrations/pending.rs",
                "async fn insert_pending() {\n    q(\"INSERT INTO instance_slack_app_pending (id, sealed_client_secret) VALUES ($1, $2)\");\n}\n",
                "pending.rs:2 writes a sealed column in `insert_pending`",
            ),
            (
                "a re-wrap outside the store",
                "crates/foundry-services/src/integrations.rs",
                "fn rewrap() {\n    q(\"UPDATE integration_secrets_key SET wrapped_key = $1\");\n}\n",
                "integrations.rs:2 writes a sealed column in `rewrap`",
            ),
            (
                "a sealed write outside any fn",
                "crates/foundry-app/src/admin_cli.rs",
                "const SQL: &str = \"INSERT INTO integration_connections (sealed_credential) VALUES ($1)\";\n",
                "admin_cli.rs:1 writes a sealed column in no fn",
            ),
        ] {
            let tree = fence_tree(&[(file, body)]);
            let violations = check_integrations_seal_fence(tree.path());
            assert!(
                refuses_only(&violations, "integrations-seal-fence: ", named),
                "{form}: {violations:?}"
            );
        }
    }

    // --- instance-integration-setup 03-04: `integrations-secret-seam` --------
    // extended to unwrapping the secrets key (ADR-IIS-001 Enforcement)

    #[test]
    fn secret_seam_refuses_unwrapping_the_secrets_key_outside_the_seam() {
        for (form, file, body, named) in [
            (
                "the slot fn in a use-case",
                "crates/foundry-services/src/integrations.rs",
                "fn unwrap(b: &Keys) {\n    let text = b.unseal(&wrapped, &secrets_key_slot());\n}\n",
                "crates/foundry-services/src/integrations.rs:2 unwraps the secrets key",
            ),
            (
                "the slot rebuilt in a view",
                VIEW_MODULE,
                "use foundry_auth::secret_box::SecretSlot;\nfn render() {\n    let slot = SecretSlot::new(\"integration_secrets_key\", \"1\", \"wrapped_key\");\n}\n",
                "crates/foundry-app/src/views.rs:3 unwraps the secrets key",
            ),
            (
                "the doctor file outside its rotation command",
                "crates/foundry-app/src/admin_cli.rs",
                "fn rotate_secrets() { let s = secrets_key_slot(); }\nfn show() { let s = secrets_key_slot(); }\n",
                "crates/foundry-app/src/admin_cli.rs:2 unwraps the secrets key",
            ),
        ] {
            let tree = secret_tree(&[(file, body)]);
            let violations = check_integrations_secret_seam(tree.path());
            assert!(
                refuses_only(&violations, "integrations-secret-seam: ", named),
                "{form}: {violations:?}"
            );
        }
        let inside = secret_tree(&[(
            "crates/foundry-app/src/integrations/keys.rs",
            "fn secrets_key_slot() -> SecretSlot {\n    SecretSlot::new(\"integration_secrets_key\", \"1\", \"wrapped_key\")\n}\n",
        )]);
        let violations = check_integrations_secret_seam(inside.path());
        assert!(
            violations.is_empty(),
            "the integrations module: {violations:?}"
        );
    }
}
