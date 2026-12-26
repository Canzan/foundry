//! check-arch rules: api-docs-page.

use super::*;
use std::path::{Path, PathBuf};

/// api-docs-page (slice 03, ADR-API-OPENAPI-003/004, DESIGN check-arch rule 3).
///
/// The API page stays at `/docs/api` (i); only its template loads swagger-ui
/// (ii, D12); its initializer reaches nowhere else, pins every D10 option and
/// names no other description, no storage and no eval (iii, DDD-18); its markup
/// has no inline script, handler or style (iv, DDD-16); its `script-src` is
/// `'self'` alone (v, DDD-19); and the vendored stylesheet loads nothing (vi).
/// A file it cannot read fails the rule rather than passing it.
pub(in crate::check_arch) fn check_api_docs_page(root: &Path) -> Vec<String> {
    let app = root.join("crates").join("foundry-app");
    let templates = app.join("templates");
    let mut violations = docs_page_route_and_policy(root, &app.join("src").join("api_docs.rs"));
    violations.extend(docs_page_swagger_ui_loaders(root, &templates));
    violations.extend(docs_page_initializer(
        root,
        &app.join("static").join("js").join("api-docs.js"),
    ));
    violations.extend(docs_page_template(root, &templates.join("api_docs.html")));
    violations.extend(docs_page_vendored_css(
        root,
        &app.join("static").join("vendor"),
    ));
    violations
}

const DOCS_PAGE_PATH: &str = "/docs/api";
const DOCS_PAGE_DOCUMENT: &str = "\"/api/v1/openapi.json\"";

/// Each option the initializer must set, and its value in whitespace-free
/// spelling. The name is named exactly once in the initializer, as that
/// option: JavaScript keeps the last of two equal keys, so a second
/// `persistAuthorization` could quietly undo the first (review D4).
const DOCS_PAGE_PINNED: [(&str, &str); 4] = [
    ("validatorUrl", "\"none\""),
    ("persistAuthorization", "false"),
    ("queryConfigEnabled", "false"),
    ("withCredentials", "false"),
];

/// Names that choose another description, touch the browser's storage or
/// evaluate text, matched where an identifier starts.
const DOCS_PAGE_FORBIDDEN: [&str; 8] = [
    "urls:",
    "configUrl",
    "spec:",
    "localStorage",
    "sessionStorage",
    "indexedDB",
    "document.cookie",
    "eval(",
];

/// Storage names short or common enough to sit inside another name, matched
/// only as a whole identifier: the Cache API's `caches` (not `cachesize`) and
/// `window.name` (not `window.namespace`) (review D5).
const DOCS_PAGE_FORBIDDEN_WORDS: [&str; 2] = ["caches", "window.name"];

fn docs_page_read(root: &Path, file: &Path) -> Result<String, String> {
    std::fs::read_to_string(file).map_err(|e| {
        format!(
            "api-docs-page: cannot read {} ({e}) — the API page could not be checked.",
            rel(root, file)
        )
    })
}

/// Clauses (i) and (v), both read from `api_docs.rs`.
fn docs_page_route_and_policy(root: &Path, file: &Path) -> Vec<String> {
    let source = match docs_page_read(root, file) {
        Ok(source) => source,
        Err(violation) => return vec![violation],
    };
    let label = rel(root, file);
    let literals = rust_string_literals(&source);
    let constant = |name: &str| -> Option<(usize, String)> {
        let line = source
            .lines()
            .position(|line| line.contains(&format!("const {name}:")))?
            + 1;
        literals.iter().find(|(at, _)| *at == line).cloned()
    };
    let mut violations = Vec::new();
    match constant("API_DOCS_PATH") {
        Some((_, path)) if path == DOCS_PAGE_PATH => {}
        Some((line, path)) => violations.push(format!(
            "api-docs-page: {label}:{line} sets API_DOCS_PATH to {path:?}; the API page stays at \
             /docs/api (DDD-15)."
        )),
        None => violations.push(format!(
            "api-docs-page: {label} has no `const API_DOCS_PATH` string; the API page stays at \
             /docs/api (DDD-15)."
        )),
    }
    let stripped: Vec<String> = source.lines().map(strip_comment).collect();
    let blocks = route_blocks(&stripped);
    if blocks.is_empty() {
        violations.push(format!(
            "api-docs-page: {label} mounts no `.route(`; the API page stays at /docs/api (DDD-15)."
        ));
    }
    for (first, last) in blocks {
        let block = stripped[first..=last].join(" ");
        let after = block.split_once(".route(").map_or("", |(_, rest)| rest);
        let target = after.split(',').next().unwrap_or_default().trim();
        if target != "API_DOCS_PATH" && target != format!("\"{DOCS_PAGE_PATH}\"") {
            violations.push(format!(
                "api-docs-page: {label}:{} routes the API page at {target}; it stays at /docs/api, \
                 through API_DOCS_PATH (DDD-15).",
                first + 1
            ));
        }
    }
    let Some((line, policy)) = constant("API_DOCS_CSP") else {
        violations.push(format!(
            "api-docs-page: {label} has no `const API_DOCS_CSP` string; the page's script-src \
             could not be checked (DDD-19)."
        ));
        return violations;
    };
    violations.extend(docs_page_script_src(&format!("{label}:{line}"), &policy));
    violations
}

/// Clause (v): the policy's `script-src` is `'self'` alone.
fn docs_page_script_src(location: &str, policy: &str) -> Option<String> {
    let script_src = policy
        .split(';')
        .map(|directive| directive.split_whitespace().collect::<Vec<_>>().join(" "))
        .find(|directive| directive.split(' ').next() == Some("script-src"));
    match script_src {
        Some(directive) if directive == "script-src 'self'" => None,
        Some(directive) => Some(format!(
            "api-docs-page: {location} API_DOCS_CSP has `{directive}`; the page's script-src \
             is 'self' alone: no 'unsafe-inline', '*', 'unsafe-eval' or host (DDD-19, OQ-U4)."
        )),
        None => Some(format!(
            "api-docs-page: {location} API_DOCS_CSP has no script-src; it is 'self' alone \
             (DDD-19)."
        )),
    }
}

/// Clause (ii): no template but the page's own references swagger-ui.
fn docs_page_swagger_ui_loaders(root: &Path, templates: &Path) -> Vec<String> {
    let own = templates.join("api_docs.html");
    let (files, unreadable) = files_under(templates, "html", &|_| false);
    let mut violations: Vec<String> = unreadable
        .iter()
        .map(|dir| {
            format!(
                "api-docs-page: cannot list {} — no template could be checked for swagger-ui.",
                rel(root, dir)
            )
        })
        .collect();
    for file in files.iter().filter(|file| **file != own) {
        let source = match docs_page_read(root, file) {
            Ok(source) => source,
            Err(violation) => {
                violations.push(violation);
                continue;
            }
        };
        for (idx, line) in source.lines().enumerate() {
            if line.contains("/static/vendor/swagger-ui-") {
                violations.push(format!(
                    "api-docs-page: {}:{} loads swagger-ui; only templates/api_docs.html does \
                     (D12).",
                    rel(root, file),
                    idx + 1
                ));
            }
        }
    }
    violations
}

/// `text` with every whitespace character removed and `'` folded to `"`.
fn docs_page_compact(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == '\'' { '"' } else { c })
        .collect()
}

/// A character that continues a JavaScript identifier.
fn is_js_identifier_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

/// Where `name` occurs in `text` with no identifier character before it.
fn docs_page_starts(text: &str, name: &str) -> Vec<usize> {
    text.match_indices(name)
        .map(|(at, _)| at)
        .filter(|at| {
            text[..*at]
                .chars()
                .next_back()
                .is_none_or(|c| !is_js_identifier_char(c))
        })
        .collect()
}

/// `name` occurs in `text` where no identifier character precedes it.
fn docs_page_names(text: &str, name: &str) -> bool {
    !docs_page_starts(text, name).is_empty()
}

/// Where `word` occurs in `text` as a whole identifier: no identifier
/// character on either side.
fn docs_page_words(text: &str, word: &str) -> Vec<usize> {
    docs_page_starts(text, word)
        .into_iter()
        .filter(|at| {
            text[at + word.len()..]
                .chars()
                .next()
                .is_none_or(|c| !is_js_identifier_char(c))
        })
        .collect()
}

/// Why the whitespace-free initializer `compact` does not pin `name` to
/// `value`: the name must occur exactly once, as a key (bare or quoted)
/// whose value is `value`.
fn docs_page_pin(compact: &str, name: &str, value: &str) -> Option<String> {
    let at = match docs_page_words(compact, name).as_slice() {
        [at] => *at,
        [] => return Some(format!("does not set `{name}:{value}`")),
        many => {
            return Some(format!(
                "names `{name}` {} times; JavaScript keeps the last, so it is set once, as \
                 `{name}:{value}`",
                many.len()
            ));
        }
    };
    let rest = &compact[at + name.len()..];
    let rest = rest.strip_prefix('"').unwrap_or(rest);
    let set = rest.strip_prefix(':').is_some_and(|rest| {
        rest.strip_prefix(value)
            .is_some_and(|after| after.starts_with([',', '}']))
    });
    (!set).then(|| format!("does not set `{name}:{value}`"))
}

/// The initializer's single `url:` option is the description's path, as a
/// literal or through a variable set to it.
fn docs_page_url_is_the_document(compact: &str) -> bool {
    const OPTION: &str = "url:";
    let values: Vec<&str> = compact
        .match_indices(OPTION)
        .filter(|(at, _)| compact[..*at].ends_with(['{', ',']))
        .map(|(at, _)| {
            let rest = &compact[at + OPTION.len()..];
            &rest[..rest.find([',', '}']).unwrap_or(rest.len())]
        })
        .collect();
    let [value] = values.as_slice() else {
        return false;
    };
    let identifier = !value.is_empty() && value.chars().all(is_js_identifier_char);
    *value == DOCS_PAGE_DOCUMENT
        || (identifier && compact.contains(&format!("{value}={DOCS_PAGE_DOCUMENT}")))
}

/// Clause (iii): the initializer, comments stripped.
fn docs_page_initializer(root: &Path, file: &Path) -> Vec<String> {
    let source = match docs_page_read(root, file) {
        Ok(source) => source,
        Err(violation) => return vec![violation],
    };
    let label = rel(root, file);
    let stripped = strip_js_comments(&source);
    let mut violations = Vec::new();
    for (idx, line) in stripped.lines().enumerate() {
        if ["http:", "https:", "//"]
            .iter()
            .any(|remote| line.contains(remote))
        {
            violations.push(format!(
                "api-docs-page: {label}:{} names a remote address; the initializer reaches only \
                 this Foundry (D10).",
                idx + 1
            ));
        }
        let compact = docs_page_compact(line);
        let forbidden = DOCS_PAGE_FORBIDDEN
            .iter()
            .copied()
            .filter(|name| docs_page_names(&compact, name))
            .chain(
                DOCS_PAGE_FORBIDDEN_WORDS
                    .iter()
                    .copied()
                    .filter(|word| !docs_page_words(&compact, word).is_empty()),
            )
            .chain(compact.contains("Function(").then_some("Function("));
        for name in forbidden {
            violations.push(format!(
                "api-docs-page: {label}:{} uses `{name}`; the initializer picks no other \
                 description, touches no storage and evaluates no text (D10, DDD-18).",
                idx + 1
            ));
        }
    }
    let compact = docs_page_compact(&stripped);
    let count = compact.matches(DOCS_PAGE_DOCUMENT).count();
    if count != 1 {
        violations.push(format!(
            "api-docs-page: {label} names \"/api/v1/openapi.json\" {count} times; exactly once, \
             as the url option (D10)."
        ));
    }
    for (name, value) in DOCS_PAGE_PINNED {
        if let Some(why) = docs_page_pin(&compact, name, value) {
            violations.push(format!(
                "api-docs-page: {label} {why}; every D10 option is pinned, once (DDD-18)."
            ));
        }
    }
    if !docs_page_url_is_the_document(&compact) {
        violations.push(format!(
            "api-docs-page: {label} does not set its one url option to \"/api/v1/openapi.json\" \
             (DDD-18)."
        ));
    }
    violations
}

/// What inline code the tag `tag` (lower-cased, `<` to `>`) carries, given
/// the markup `after` it.
fn docs_page_inline_code(tag: &str, after: &str) -> Option<String> {
    if tag.starts_with("<style") {
        return Some("<style> element".to_string());
    }
    if tag.starts_with("<script") {
        let body = after.find("</script").map_or(after, |end| &after[..end]);
        if !body.trim().is_empty() {
            return Some("<script> body".to_string());
        }
    }
    let attributes = tag
        .trim_end_matches('>')
        .split('=')
        .map(|piece| piece.trim_matches(' '))
        .collect::<Vec<_>>()
        .join("=");
    attributes
        .split_whitespace()
        .skip(1)
        .filter_map(|attribute| attribute.split_once('=').map(|(name, _)| name))
        .find_map(|name| {
            let handler = name.strip_prefix("on").is_some_and(|event| {
                !event.is_empty() && event.chars().all(|c| c.is_ascii_alphabetic())
            });
            match name {
                "style" => Some("style= attribute".to_string()),
                _ if handler => Some(format!("{name}= handler")),
                _ => None,
            }
        })
}

/// Clause (iv): Foundry's markup on the page carries no inline code.
fn docs_page_template(root: &Path, file: &Path) -> Vec<String> {
    let source = match docs_page_read(root, file) {
        Ok(source) => source,
        Err(violation) => return vec![violation],
    };
    let label = rel(root, file);
    let lower = source.to_ascii_lowercase();
    let line_of = |at: usize| lower[..at].matches('\n').count() + 1;
    let mut violations = Vec::new();
    let mut close = 0;
    for chunk in lower.split_inclusive('>') {
        let start = close;
        close += chunk.len();
        let Some(offset) = chunk.find('<') else {
            continue;
        };
        if let Some(what) = docs_page_inline_code(&chunk[offset..], &lower[close..]) {
            violations.push(format!(
                "api-docs-page: {label}:{} has an inline {what}; the API page's markup carries \
                 no inline script, handler or style (DDD-16, ADR-API-OPENAPI-004).",
                line_of(start + offset)
            ));
        }
    }
    for (at, _) in lower.match_indices("javascript:") {
        violations.push(format!(
            "api-docs-page: {label}:{} has a `javascript:` address; the API page's markup carries \
             no inline script (DDD-16).",
            line_of(at)
        ));
    }
    violations
}

/// Clause (vi): every vendored `swagger-ui.css` loads nothing — no `@import`,
/// no `@font-face`, and no `url(` but a `data:` URI (review H3).
fn docs_page_vendored_css(root: &Path, vendor: &Path) -> Vec<String> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(vendor)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.is_dir()
                        && path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| n.starts_with("swagger-ui-"))
                })
                .collect()
        })
        .unwrap_or_default();
    dirs.sort();
    if dirs.is_empty() {
        return vec![format!(
            "api-docs-page: no vendored swagger-ui-*/swagger-ui.css under {} — the stylesheet \
             could not be checked (D11).",
            rel(root, vendor)
        )];
    }
    let mut violations = Vec::new();
    for dir in dirs {
        let file = dir.join("swagger-ui.css");
        let source = match docs_page_read(root, &file) {
            Ok(source) => source,
            Err(violation) => {
                violations.push(violation);
                continue;
            }
        };
        let label = rel(root, &file);
        for (idx, line) in strip_css_block_comments(&source).lines().enumerate() {
            let lower = line.to_ascii_lowercase();
            let at_rules = ["@import", "@font-face"]
                .into_iter()
                .filter(|at_rule| lower.contains(at_rule))
                .map(|at_rule| format!("`{at_rule}`"));
            let urls = css_url_arguments(&lower)
                .into_iter()
                .filter(|argument| !argument.starts_with("data:"))
                .map(|argument| {
                    let shown: String = argument.chars().take(40).collect();
                    format!("a `url(` to {shown:?}")
                });
            for what in at_rules.chain(urls) {
                violations.push(format!(
                    "api-docs-page: {label}:{} has {what}; the vendored stylesheet loads no \
                     remote stylesheet, font or file (review H3).",
                    idx + 1
                ));
            }
        }
    }
    violations
}

/// What each `url(` in a CSS line points at: the argument from just inside its
/// quote (or its first non-blank character) to the end of the line. A `url(`
/// inside an argument is part of that argument, not another reference.
fn css_url_arguments(line: &str) -> Vec<&str> {
    const OPEN: &str = "url(";
    let mut arguments = Vec::new();
    let mut rest = line;
    while let Some(offset) = rest.find(OPEN) {
        let argument = rest[offset + OPEN.len()..].trim_start();
        let quote = argument.chars().next().filter(|c| *c == '"' || *c == '\'');
        let inner = quote.map_or(argument, |_| &argument[1..]);
        arguments.push(inner);
        let end = quote
            .map_or_else(|| inner.find(')'), |q| inner.find(q))
            .unwrap_or(inner.len());
        rest = &inner[end..];
    }
    arguments
}

#[cfg(test)]
mod api_openapi_check_arch_tests {
    //! Split out of `check_arch::api_openapi::api_openapi_check_arch_tests`,
    //! which keeps the fixtures these tests share.

    // Rule 3: api-docs-page (slice 03, step 03-03).
    //
    // Each test stages the page's five files (route module, its template, one
    // other template, the initializer and the vendored stylesheet) in their
    // shipped shape, plants one fault, and asserts the rule names the file and
    // what is wrong.

    use super::check_api_docs_page;
    use crate::check_arch::api_openapi::api_openapi_check_arch_tests::{assert_named, stage};

    const DOCS_RS: &str = "crates/foundry-app/src/api_docs.rs";
    const DOCS_HTML: &str = "crates/foundry-app/templates/api_docs.html";
    const BOARD_HTML: &str = "crates/foundry-app/templates/board.html";
    const DOCS_JS: &str = "crates/foundry-app/static/js/api-docs.js";
    const DOCS_CSS: &str = "crates/foundry-app/static/vendor/swagger-ui-5.33.3/swagger-ui.css";

    const DOCS_RS_BODY: &str = r#"
/// The page's address (DDD-15).
pub const API_DOCS_PATH: &str = "/docs/api";

pub const API_DOCS_CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'";

pub fn routes<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new().route(
        API_DOCS_PATH,
        get(show).layer(middleware::from_fn(api_docs_headers)),
    )
}
"#;

    const DOCS_HTML_BODY: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Foundry API</title>
<script defer src="/static/vendor/swagger-ui-5.33.3/swagger-ui-bundle.js"></script>
<link rel="stylesheet" href="/static/vendor/swagger-ui-5.33.3/swagger-ui.css">
<script defer src="/static/js/api-docs.js"></script>
</head>
<body>
<h1>Foundry API</h1>
<p>Foundry API v{{ version }}. The OpenAPI document is at <a href="/api/v1/openapi.json">/api/v1/openapi.json</a>.</p>
<noscript><p>This page needs JavaScript.</p></noscript>
<div id="swagger-ui"></div>
</body>
</html>
"#;

    const BOARD_HTML_BODY: &str = r#"{% extends "base.html" %}
{% block head %}<script defer src="/static/js/board.js"></script>{% endblock %}
"#;

    const DOCS_JS_BODY: &str = r##"// The initializer. A comment may name https://validator.swagger.io,
// urls:, spec: or localStorage: comments are not code.
(function () {
  "use strict";
  /* configUrl in a block comment is not code either */
  var DOCUMENT_URL = "/api/v1/openapi.json";
  window.SwaggerUIBundle({
    url: DOCUMENT_URL,
    dom_id: "#swagger-ui",
    queryConfigEnabled: false,
    validatorUrl: "none",
    persistAuthorization: false,
    withCredentials: false,
  });
})();
"##;

    const DOCS_CSS_BODY: &str = "/*! swagger-ui; @import url(https://fonts.example/x.css) in a comment */\n.swagger-ui .a{background:url(\"data:image/svg+xml;charset=utf-8,%3Csvg%3E\")}.swagger-ui .b{background:url( data:image/png;base64,AAAA )}\n";

    /// The page's files in their shipped shape; `plant` changes one of them.
    struct DocsTree {
        files: Vec<(&'static str, String)>,
    }

    impl DocsTree {
        fn clean() -> Self {
            Self {
                files: vec![
                    (DOCS_RS, DOCS_RS_BODY.to_string()),
                    (DOCS_HTML, DOCS_HTML_BODY.to_string()),
                    (BOARD_HTML, BOARD_HTML_BODY.to_string()),
                    (DOCS_JS, DOCS_JS_BODY.to_string()),
                    (DOCS_CSS, DOCS_CSS_BODY.to_string()),
                ],
            }
        }

        /// Replace `from` with `to` in `file`; a plant that misses is a test bug.
        fn plant(mut self, file: &str, from: &str, to: &str) -> Self {
            let body = &mut self
                .files
                .iter_mut()
                .find(|(path, _)| *path == file)
                .expect("a staged file")
                .1;
            assert!(body.contains(from), "the fixture {file} has no {from:?}");
            *body = body.replacen(from, to, 1);
            self
        }

        fn violations(&self) -> Vec<String> {
            let files: Vec<(&str, &str)> = self
                .files
                .iter()
                .map(|(path, body)| (*path, body.as_str()))
                .collect();
            let tree = stage(&files);
            check_api_docs_page(tree.path())
        }
    }

    /// Kills the "always fail" mutant, on the fixture and on the shipped tree.
    #[test]
    fn docs_page_clean_tree_passes() {
        let violations = DocsTree::clean().violations();
        assert!(violations.is_empty(), "{violations:#?}");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let shipped = check_api_docs_page(&root);
        assert!(shipped.is_empty(), "{shipped:#?}");
    }

    /// Clause (i): the page stays at /docs/api, by the constant or by the route.
    #[test]
    fn docs_page_names_a_moved_route() {
        let moved_constant = DocsTree::clean()
            .plant(DOCS_RS, "\"/docs/api\"", "\"/docs/openapi\"")
            .violations();
        assert_named(
            &moved_constant,
            &["api-docs-page", "api_docs.rs", "/docs/openapi"],
        );
        let moved_route = DocsTree::clean()
            .plant(DOCS_RS, "        API_DOCS_PATH,", "        \"/swagger\",")
            .violations();
        assert_named(&moved_route, &["api-docs-page", "api_docs.rs", "/swagger"]);
        let no_route = DocsTree::clean()
            .plant(DOCS_RS, "Router::new().route(", "Router::new().nest(")
            .violations();
        assert_named(&no_route, &["api-docs-page", "api_docs.rs", "/docs/api"]);
    }

    /// Clause (ii): no other template loads swagger-ui (D12).
    #[test]
    fn docs_page_names_another_template_loading_swagger_ui() {
        let violations = DocsTree::clean()
            .plant(
                BOARD_HTML,
                "/static/js/board.js",
                "/static/vendor/swagger-ui-5.33.3/swagger-ui-bundle.js",
            )
            .violations();
        assert_named(&violations, &["api-docs-page", "board.html", "swagger-ui"]);
    }

    /// Clause (iii): no remote address in the initializer, comments aside.
    #[test]
    fn docs_page_names_a_remote_url_in_the_initializer() {
        for remote in [
            "http://foundry.example/api/v1/openapi.json",
            "https://foundry.example/api/v1/openapi.json",
            "//foundry.example/api/v1/openapi.json",
        ] {
            let violations = DocsTree::clean()
                .plant(
                    DOCS_JS,
                    "dom_id: \"#swagger-ui\",",
                    &format!("dom_id: \"#swagger-ui\", oauth2RedirectUrl: \"{remote}\","),
                )
                .violations();
            assert_named(&violations, &["api-docs-page", "api-docs.js:9", "remote"]);
        }
        let twice = DocsTree::clean()
            .plant(
                DOCS_JS,
                "url: DOCUMENT_URL,",
                "url: \"/api/v1/openapi.json\",",
            )
            .violations();
        assert_named(
            &twice,
            &[
                "api-docs-page",
                "api-docs.js",
                "/api/v1/openapi.json",
                "exactly once",
            ],
        );
        let elsewhere = DocsTree::clean()
            .plant(
                DOCS_JS,
                "url: DOCUMENT_URL,",
                "url: location.hash.slice(1),",
            )
            .violations();
        assert_named(&elsewhere, &["api-docs-page", "api-docs.js", "url"]);
    }

    /// Clause (iii): every D10 option is pinned explicitly (DDD-18).
    #[test]
    fn docs_page_names_a_missing_pinned_option() {
        for (from, to, option) in [
            ("    validatorUrl: \"none\",\n", "", "validatorUrl"),
            (
                "validatorUrl: \"none\"",
                "validatorUrl: null",
                "validatorUrl",
            ),
            (
                "persistAuthorization: false",
                "persistAuthorization: true",
                "persistAuthorization",
            ),
            ("    queryConfigEnabled: false,\n", "", "queryConfigEnabled"),
            (
                "withCredentials: false",
                "withCredentials: true",
                "withCredentials",
            ),
            ("    url: DOCUMENT_URL,\n", "", "url"),
        ] {
            let violations = DocsTree::clean().plant(DOCS_JS, from, to).violations();
            assert_named(&violations, &["api-docs-page", "api-docs.js", option]);
        }
    }

    /// Clause (iii): a pinned option set twice is named, because JavaScript
    /// keeps the last of two equal keys (review D4).
    #[test]
    fn docs_page_names_a_pinned_option_set_twice() {
        for (planted, option) in [
            ("persistAuthorization: true,", "persistAuthorization"),
            ("\"persistAuthorization\": true,", "persistAuthorization"),
            ("withCredentials: false,", "withCredentials"),
            ("'validatorUrl': \"none\",", "validatorUrl"),
            ("queryConfigEnabled: true,", "queryConfigEnabled"),
        ] {
            let violations = DocsTree::clean()
                .plant(
                    DOCS_JS,
                    "    withCredentials: false,\n",
                    &format!("    withCredentials: false,\n    {planted}\n"),
                )
                .violations();
            assert_named(
                &violations,
                &["api-docs-page", "api-docs.js", option, "2 times"],
            );
        }
        for (from, to, option) in [
            (
                "persistAuthorization: false",
                "persistAuthorization: falsey",
                "persistAuthorization",
            ),
            (
                "persistAuthorization: false",
                "persistAuthorization: false || x",
                "persistAuthorization",
            ),
            (
                "withCredentials: false",
                "withCredentials = false",
                "withCredentials",
            ),
        ] {
            let violations = DocsTree::clean().plant(DOCS_JS, from, to).violations();
            assert_named(
                &violations,
                &["api-docs-page", "api-docs.js", option, "does not set"],
            );
        }
        let quoted = DocsTree::clean()
            .plant(
                DOCS_JS,
                "persistAuthorization: false",
                "\"persistAuthorization\": false",
            )
            .violations();
        assert!(
            quoted.is_empty(),
            "a quoted pinned key is still that key: {quoted:#?}"
        );
        let last = DocsTree::clean()
            .plant(
                DOCS_JS,
                "    withCredentials: false,\n",
                "    withCredentials: false\n",
            )
            .violations();
        assert!(last.is_empty(), "the last option needs no comma: {last:#?}");
    }

    /// Clause (iii): the Cache API, IndexedDB and `window.name` are storage too
    /// (review D5); a name that only contains a forbidden one is not.
    #[test]
    fn docs_page_names_the_other_browser_stores() {
        for (planted, name) in [
            ("x: indexedDB.open(\"d\"),", "indexedDB"),
            ("x: caches.open(\"c\"),", "caches"),
            ("x: self.caches,", "caches"),
            ("x: window.name,", "window.name"),
            ("x: localStorage,", "localStorage"),
        ] {
            let violations = DocsTree::clean()
                .plant(
                    DOCS_JS,
                    "dom_id: \"#swagger-ui\",",
                    &format!("dom_id: \"#swagger-ui\", {planted}"),
                )
                .violations();
            assert_named(&violations, &["api-docs-page", "api-docs.js:9", name]);
        }
        for innocent in [
            "x: my_localStorage,",
            "x: $localStorage,",
            "x: mylocalStorage,",
            "x: cachesize,",
            "x: mycaches,",
            "x: my_caches,",
            "x: $caches,",
            "x: caches_,",
            "x: caches$,",
            "x: window.namespace,",
            "x: window.name_,",
            "x: window.name$,",
            "x: \"url:other\",",
        ] {
            let violations = DocsTree::clean()
                .plant(
                    DOCS_JS,
                    "dom_id: \"#swagger-ui\",",
                    &format!("dom_id: \"#swagger-ui\", {innocent}"),
                )
                .violations();
            assert!(
                violations.is_empty(),
                "{innocent:?} was named: {violations:#?}"
            );
        }
    }

    /// Clause (iii): the url option may come through any identifier set to the
    /// document, `_` and `$` included, but not through an expression.
    #[test]
    fn docs_page_url_through_a_variable() {
        for name in ["DOC_URL", "$doc", "doc1"] {
            let violations = DocsTree::clean()
                .plant(DOCS_JS, "var DOCUMENT_URL =", &format!("var {name} ="))
                .plant(DOCS_JS, "url: DOCUMENT_URL,", &format!("url: {name},"))
                .violations();
            assert!(violations.is_empty(), "url through {name}: {violations:#?}");
        }
        for (from, to) in [
            ("url: DOCUMENT_URL,", "url: DOCUMENT_URL + x,"),
            ("url: DOCUMENT_URL,", "url: OTHER,"),
            ("url: DOCUMENT_URL,", "url: ,"),
            ("var DOCUMENT_URL = ", "var DOCUMENT_URL = x || "),
        ] {
            let violations = DocsTree::clean().plant(DOCS_JS, from, to).violations();
            assert_named(&violations, &["api-docs-page", "api-docs.js", "url option"]);
        }
        let first = DocsTree::clean()
            .plant(DOCS_JS, "    url: DOCUMENT_URL,\n", "")
            .plant(
                DOCS_JS,
                "window.SwaggerUIBundle({",
                "window.SwaggerUIBundle({url: DOCUMENT_URL,",
            )
            .violations();
        assert!(first.is_empty(), "url first in the object: {first:#?}");
        let last = DocsTree::clean()
            .plant(DOCS_JS, "    url: DOCUMENT_URL,\n", "")
            .plant(
                DOCS_JS,
                "withCredentials: false,",
                "withCredentials: false, url: DOCUMENT_URL",
            )
            .violations();
        assert!(last.is_empty(), "url last in the object: {last:#?}");
    }

    /// Clause (iii): nothing that picks another description or touches storage
    /// or evaluates text.
    #[test]
    fn docs_page_names_a_forbidden_initializer_name() {
        for (planted, name) in [
            ("urls: [],", "urls:"),
            ("configUrl: DOCUMENT_URL,", "configUrl"),
            ("spec: {},", "spec:"),
            ("x: localStorage.length,", "localStorage"),
            ("x: sessionStorage.length,", "sessionStorage"),
            ("x: document.cookie,", "document.cookie"),
            ("x: eval(\"1\"),", "eval("),
            ("x: new Function(\"1\"),", "Function("),
        ] {
            let violations = DocsTree::clean()
                .plant(
                    DOCS_JS,
                    "dom_id: \"#swagger-ui\",",
                    &format!("dom_id: \"#swagger-ui\", {planted}"),
                )
                .violations();
            assert_named(&violations, &["api-docs-page", "api-docs.js:9", name]);
        }
    }

    /// Clause (iv): Foundry's markup carries no inline code (DDD-16).
    #[test]
    fn docs_page_names_inline_code_in_the_template() {
        for (from, to, what) in [
            (
                "<div id=\"swagger-ui\"></div>",
                "<script>window.x = 1;</script>",
                "script",
            ),
            (
                "<div id=\"swagger-ui\"></div>",
                "<div id=\"swagger-ui\" onclick=\"go()\"></div>",
                "onclick",
            ),
            (
                "<div id=\"swagger-ui\"></div>",
                "<div id=\"swagger-ui\" ONLOAD = \"go()\"></div>",
                "onload",
            ),
            (
                "<div id=\"swagger-ui\"></div>",
                "<div id=\"swagger-ui\" style=\"color: red\"></div>",
                "style",
            ),
            (
                "<div id=\"swagger-ui\"></div>",
                "<style>p { color: red }</style>",
                "style",
            ),
            (
                "<div id=\"swagger-ui\"></div>",
                "<a href=\"javascript:go()\">go</a>",
                "javascript:",
            ),
        ] {
            let violations = DocsTree::clean().plant(DOCS_HTML, from, to).violations();
            assert_named(&violations, &["api-docs-page", "api_docs.html:14", what]);
        }
    }

    /// Clause (iv): an attribute only named `on`, or `on` and no letter, is no
    /// handler; `on` and an event name is one.
    #[test]
    fn docs_page_tells_a_handler_from_an_on_attribute() {
        for innocent in [
            "<div id=\"swagger-ui\" on=\"x\"></div>",
            "<div id=\"swagger-ui\" on-x=\"y\"></div>",
            "<div id=\"swagger-ui\" data-onclick=\"go()\"></div>",
        ] {
            let violations = DocsTree::clean()
                .plant(DOCS_HTML, "<div id=\"swagger-ui\"></div>", innocent)
                .violations();
            let handlers: Vec<&String> = violations
                .iter()
                .filter(|v| v.contains("handler"))
                .collect();
            assert!(handlers.is_empty(), "{innocent:?}: {violations:#?}");
        }
        let spaced = DocsTree::clean()
            .plant(
                DOCS_HTML,
                "<div id=\"swagger-ui\"></div>",
                "<div id=\"swagger-ui\" onclick  =  \"go()\"></div>",
            )
            .violations();
        assert_named(&spaced, &["api_docs.html:14", "onclick= handler"]);
        let spaced_style = DocsTree::clean()
            .plant(
                DOCS_HTML,
                "<div id=\"swagger-ui\"></div>",
                "<div id=\"swagger-ui\" style =\"color: red\"></div>",
            )
            .violations();
        assert_named(&spaced_style, &["api_docs.html:14", "style= attribute"]);
        let empty_script = DocsTree::clean()
            .plant(
                DOCS_HTML,
                "<div id=\"swagger-ui\"></div>",
                "<script src=\"/static/js/x.js\">\n </script>",
            )
            .violations();
        assert!(
            empty_script.is_empty(),
            "a blank script body is no inline code: {empty_script:#?}"
        );
    }

    /// Clause (vi): only a `swagger-ui-*` directory is a vendored release; a
    /// file so named, or another vendored file, is not read as one.
    #[test]
    fn docs_page_reads_only_swagger_ui_directories() {
        let mut tree = DocsTree::clean();
        tree.files.push((
            "crates/foundry-app/static/vendor/swagger-ui-x",
            "@import \"theme.css\";".to_string(),
        ));
        tree.files.push((
            "crates/foundry-app/static/vendor/htmx.min.js",
            "x".to_string(),
        ));
        tree.files.push((
            "crates/foundry-app/static/vendor/htmx-2/swagger-ui.css",
            "@import \"theme.css\";".to_string(),
        ));
        let violations = tree.violations();
        assert!(violations.is_empty(), "{violations:#?}");
        let mut second = DocsTree::clean();
        second.files.push((
            "crates/foundry-app/static/vendor/swagger-ui-6.0.0/swagger-ui.css",
            ".a{}\n.b{background:url(/x.png)}".to_string(),
        ));
        assert_named(
            &second.violations(),
            &["api-docs-page", "swagger-ui-6.0.0/swagger-ui.css:2", "url("],
        );
    }

    /// Clause (v): the page's script-src stays `'self'` alone (DDD-19).
    #[test]
    fn docs_page_names_a_loose_script_policy() {
        for loosened in [
            "script-src 'self' 'unsafe-inline'",
            "script-src 'self' *",
            "script-src *",
            "script-src 'self' 'unsafe-eval'",
            "script-src 'self' https://cdn.example",
        ] {
            let violations = DocsTree::clean()
                .plant(DOCS_RS, "script-src 'self'", loosened)
                .violations();
            assert_named(
                &violations,
                &["api-docs-page", "api_docs.rs", "API_DOCS_CSP", loosened],
            );
        }
        let dropped = DocsTree::clean()
            .plant(DOCS_RS, " script-src 'self';", "")
            .violations();
        assert_named(
            &dropped,
            &["api-docs-page", "api_docs.rs", "API_DOCS_CSP", "script-src"],
        );
    }

    /// Clause (vi): the vendored stylesheet loads nothing (review H3).
    #[test]
    fn docs_page_names_a_remote_reference_in_the_css() {
        for (planted, what) in [
            ("@import \"theme.css\";", "@import"),
            ("@font-face{font-family:x;src:local(x)}", "@font-face"),
            (".c{background:url(https://cdn.example/x.png)}", "url("),
            (".c{background:url('/static/x.png')}", "url("),
        ] {
            let violations = DocsTree::clean()
                .plant(
                    DOCS_CSS,
                    ".swagger-ui .a{",
                    &format!("{planted}.swagger-ui .a{{"),
                )
                .violations();
            assert_named(&violations, &["api-docs-page", "swagger-ui.css:2", what]);
        }
        let mut unvendored = DocsTree::clean();
        unvendored.files.retain(|(path, _)| *path != DOCS_CSS);
        assert_named(
            &unvendored.violations(),
            &["api-docs-page", "swagger-ui.css"],
        );
    }
}
