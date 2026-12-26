//! Shared scanning helpers for the check-arch rules: file walks, comment/region
//! stripping, brace and line arithmetic.

use std::path::{Path, PathBuf};

/// The index of the line on which the item block starting at/after
/// `start` closes: brace depth counted from the FIRST `{` at or after
/// `start`, returning when it drops back to zero. If no brace opens within
/// the next few lines (a bare attribute on a non-block item), returns `start`.
pub(super) fn block_end(stripped: &[String], start: usize) -> usize {
    let mut depth: i32 = 0;
    let mut started = false;
    for (offset, line) in stripped[start..].iter().enumerate() {
        for ch in line.chars() {
            if ch == '{' {
                depth += 1;
                started = true;
            } else if ch == '}' {
                depth -= 1;
            }
            if started && depth == 0 {
                return start + offset;
            }
        }
        // A `#[cfg(test)]` attribute whose item never opens a block within a
        // conservative lookahead: stop masking after that lookahead.
        if !started && offset > 3 {
            return start + offset;
        }
    }
    stripped.len().saturating_sub(1)
}

/// Blank every JS `//` line comment and `/* … */` block comment, PRESERVING
/// newlines so line numbers still map onto the original file. String literals
/// (`'`, `"`, `` ` ``) are tracked and kept intact, so a `//` inside
/// `"https://…"` does not hide a registration later on the same line.
/// Known limitations: regex literals and `${…}` nesting inside template
/// literals are not modelled — neither occurs in a way that matters for the
/// board modules today.
pub(super) fn strip_js_comments(source: &str) -> String {
    #[derive(PartialEq)]
    enum State {
        Code,
        Line,
        Block,
        Str(char),
    }
    let mut out = String::with_capacity(source.len());
    let mut state = State::Code;
    let mut chars = source.chars().peekable();
    while let Some(ch) = chars.next() {
        match state {
            State::Code => match (ch, chars.peek()) {
                ('/', Some('/')) => {
                    chars.next();
                    out.push_str("  ");
                    state = State::Line;
                }
                ('/', Some('*')) => {
                    chars.next();
                    out.push_str("  ");
                    state = State::Block;
                }
                ('"' | '\'' | '`', _) => {
                    out.push(ch);
                    state = State::Str(ch);
                }
                _ => out.push(ch),
            },
            State::Line => {
                if ch == '\n' {
                    out.push('\n');
                    state = State::Code;
                } else {
                    out.push(' ');
                }
            }
            State::Block => {
                if ch == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    out.push_str("  ");
                    state = State::Code;
                } else if ch == '\n' {
                    out.push('\n');
                } else {
                    out.push(' ');
                }
            }
            State::Str(quote) => {
                out.push(ch);
                if ch == '\\' {
                    if let Some(escaped) = chars.next() {
                        out.push(escaped);
                    }
                } else if ch == quote || (ch == '\n' && quote != '`') {
                    state = State::Code;
                }
            }
        }
    }
    out
}

/// Recursively list `*.{extension}` files under `dir`, not descending into any
/// directory `skip` accepts. Also returns every directory that could not be
/// read, so the caller can fail closed instead of passing over it.
pub(super) fn files_under(
    dir: &Path,
    extension: &str,
    skip: &dyn Fn(&Path) -> bool,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut files = Vec::new();
    let mut unreadable = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            unreadable.push(current);
            continue;
        };
        for path in entries.flatten().map(|entry| entry.path()) {
            if path.is_dir() {
                if !skip(&path) {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|e| e == extension) {
                files.push(path);
            }
        }
    }
    files.sort();
    unreadable.sort();
    (files, unreadable)
}

/// Byte offset of the first whole-word occurrence of `word` in `text` at or
/// after `from`. `text` and `word` are expected to share a case.
pub(super) fn find_sql_word(text: &str, word: &str, from: usize) -> Option<usize> {
    let is_word_byte = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let bytes = text.as_bytes();
    text.get(from..)?
        .match_indices(word)
        .map(|(idx, _)| from + idx)
        .find(|&idx| {
            let before = idx.checked_sub(1).map(|b| bytes[b]);
            let after = bytes.get(idx + word.len()).copied();
            !before.is_some_and(is_word_byte) && !after.is_some_and(is_word_byte)
        })
}

/// Blank SQL `--` line comments and `/* … */` block comments, preserving
/// newlines so line offsets survive. `'…'` string literals are kept intact.
pub(super) fn strip_sql_comments(sql: &str) -> String {
    #[derive(PartialEq)]
    enum State {
        Code,
        Line,
        Block,
        Quoted,
    }
    let mut out = String::with_capacity(sql.len());
    let mut state = State::Code;
    let mut chars = sql.chars().peekable();
    while let Some(ch) = chars.next() {
        let blank = if ch == '\n' { '\n' } else { ' ' };
        match state {
            State::Code => match (ch, chars.peek()) {
                ('-', Some('-')) => {
                    chars.next();
                    out.push_str("  ");
                    state = State::Line;
                }
                ('/', Some('*')) => {
                    chars.next();
                    out.push_str("  ");
                    state = State::Block;
                }
                ('\'', _) => {
                    out.push(ch);
                    state = State::Quoted;
                }
                _ => out.push(ch),
            },
            State::Line => {
                out.push(blank);
                if ch == '\n' {
                    state = State::Code;
                }
            }
            State::Block => {
                if ch == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    out.push_str("  ");
                    state = State::Code;
                } else {
                    out.push(blank);
                }
            }
            State::Quoted => {
                out.push(ch);
                if ch == '\'' {
                    state = State::Code;
                }
            }
        }
    }
    out
}

/// Enumerate files under `dir` (recursively) whose extension is in
/// `extensions`; an EMPTY `extensions` means every file. `rust_sources` walks
/// `*.rs` only, so R1's `.html` / `.css` / `.webmanifest` scan and R2's
/// walk-everything need this generalised form.
pub(super) fn files_with_extensions(dir: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let matches = extensions.is_empty()
                || path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| extensions.contains(&e))
                    .unwrap_or(false);
            if matches {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// Enumerate `*.rs` files under `dir` (recursively). Empty if `dir` is absent.
pub(super) fn rust_sources(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().map(|e| e == "rs").unwrap_or(false) {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// Strip a trailing `//` line comment so a doc-comment mention of `Html(` or
/// `is_team_member` (this file's own design prose, or foundry-api's doc
/// comments) is not flagged as a code construction. A `//` inside a string
/// literal is rare in this codebase's handlers; the guard errs toward NOT
/// flagging commentary, which the gold test compensates for by planting REAL
/// code violations.
pub(super) fn strip_comment(line: &str) -> String {
    match line.find("//") {
        Some(idx) => line[..idx].to_string(),
        None => line.to_string(),
    }
}

/// A human label for the offending file — the file stem (e.g. `lib`, `issues`)
/// which names the handler module the maintainer must inspect.
pub(super) fn handler_label(file: &Path) -> String {
    let stem = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("foundry-api handler");
    format!("foundry-api::{stem}")
}

/// Path relative to `root` for compact output.
pub(super) fn rel(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .unwrap_or(file)
        .to_string_lossy()
        .to_string()
}

/// The offset of the bracket closing the `{`, `(` or `[` at `open`, or `None`
/// if it never does.
pub(super) fn matching_brace(bytes: &[u8], open: usize) -> Option<usize> {
    let (opener, closer) = match bytes.get(open) {
        Some(b'(') => (b'(', b')'),
        Some(b'[') => (b'[', b']'),
        _ => (b'{', b'}'),
    };
    let mut depth: i32 = 0;
    for (offset, &byte) in bytes[open..].iter().enumerate() {
        if byte == opener {
            depth += 1;
        } else if byte == closer {
            depth -= 1;
            if depth == 0 {
                return Some(open + offset);
            }
        }
    }
    None
}

/// Byte offsets at which each line of `text` starts.
pub(super) fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    starts.extend(
        text.bytes()
            .enumerate()
            .filter(|(_, byte)| *byte == b'\n')
            .map(|(idx, _)| idx + 1),
    );
    starts
}

/// The 1-based line number containing byte `offset`.
pub(super) fn line_of(starts: &[usize], offset: usize) -> usize {
    starts.partition_point(|start| *start <= offset)
}

/// The 1-based line of every CALL of `name` in a Rust source: the name, optional
/// whitespace (newlines included), then `(`. A longer identifier containing the
/// name, a `fn name` definition and any occurrence on a `//` comment line are
/// not calls. A call split across lines is reported at the line naming it.
pub(super) fn call_sites(contents: &str, name: &str) -> Vec<usize> {
    call_offsets(contents, name)
        .into_iter()
        .map(|at| contents[..at].matches('\n').count() + 1)
        .collect()
}

/// The byte offset of every CALL of `name` in a Rust source, by the rules of
/// [`call_sites`].
pub(super) fn call_offsets(contents: &str, name: &str) -> Vec<usize> {
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    contents
        .match_indices(name)
        .filter(|(at, _)| {
            let before = &contents[..*at];
            let after = &contents[at + name.len()..];
            let line_start = before.rfind('\n').map_or(0, |i| i + 1);
            let joined_to_ident = before.chars().next_back().is_some_and(is_ident)
                || after.chars().next().is_some_and(is_ident);
            !joined_to_ident
                && after.trim_start().starts_with('(')
                && !before.trim_end().ends_with("fn")
                && !contents[line_start..].trim_start().starts_with("//")
        })
        .map(|(at, _)| at)
        .collect()
}

/// An SQL literal with its quoting and schema dropped, so `"lanes"`,
/// `public.lanes` and `\"lanes\"` read as `lanes` (rule 1's lexical forms).
pub(super) fn unqualified_sql(text: &str) -> String {
    text.to_ascii_lowercase()
        .replace(['"', '\\'], " ")
        .replace("public.", "")
}
