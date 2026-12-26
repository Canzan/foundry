//! check-arch rules: integrations test seam, outbound client seam, key-file seam.

use super::*;
use std::collections::BTreeSet;
use std::path::Path;

const TEST_SEAM_ID: &str = "integrations-test-seam";
const TEST_SEAM_REFERENCE: &str = "external-integration-plugins DIST-22, DEVOPS C-13";
/// Where the seam may be named: foundry-app's sources.
const TEST_SEAM_CRATE: &str = "crates/foundry-app/src";
/// The file declaring the seam module, and the module.
const TEST_SEAM_FILE: &str = "crates/foundry-app/src/integrations/worker.rs";
const TEST_SEAM_MODULE: &str = "claimant_seam";
/// The seam's marker constant, declared inside the module.
const TEST_SEAM_MARKER: &str = "CLAIMANT_SEAM_MARKER";
/// Every test-support seam module of foundry-app, by what it is: the
/// worker's claimant seam (01-11) and the outbound seam (U-D1, 04-01).
/// and the generated-key seam (instance-integration-setup DISTILL D6, 03-04).
const TEST_SEAMS: [(&str, &str); 3] = [
    (TEST_SEAM_MODULE, "the claimant seam"),
    ("outbound_seam", "the outbound seam"),
    (KEY_SEAM_MODULE, "the generated-key seam"),
];
/// The generated-key seam: a module file of its own, gated where
/// `integrations/mod.rs` declares it, with its marker at the file's top.
const KEY_SEAM_FILE: &str = "crates/foundry-app/src/integrations/secrets_key_seam.rs";
const KEY_SEAM_MODULE: &str = "secrets_key_seam";
const KEY_SEAM_MARKER: &str = "SECRETS_KEY_SEAM_MARKER";
const TEST_SEAM_GATE: &str = "#[cfg(feature = \"test-support\")]";
/// The one cargo build the Dockerfile may run, once its `--locked`,
/// `--release` and `--target` flags are set aside.
const TEST_SEAM_BUILD: &str = "-p foundry-app --bin foundry";
/// Where the Dockerfile installs the binary its marker guard reads.
const TEST_SEAM_BINARY: &str = "/usr/local/bin/foundry";

/// Rule `integrations-test-seam` (DEVOPS C-13): (a) every naming of the
/// worker's claimant seam or the outbound seam in foundry-app's sources is
/// gated on
/// `#[cfg(feature = "test-support")]`; (b) the Dockerfile runs exactly one
/// cargo build, of `-p foundry-app --bin foundry` (no features, no workspace),
/// and after it refuses a binary carrying the seam's marker; (c) the seam
/// module declares a non-empty marker string constant found nowhere else in
/// the crates. Comments and string literals are ignored when finding namings.
pub(in crate::check_arch) fn check_integrations_test_seam(root: &Path) -> Vec<String> {
    let mut violations = test_seam_ungated(root);
    let mut markers = Vec::new();
    let claimant = test_seam_marker(root).map(|marker| (marker, "the claimant seam"));
    let key_seam =
        key_seam_marker(root).map(|found| found.map(|marker| (marker, "the generated-key seam")));
    for found in std::iter::once(claimant).chain(key_seam) {
        match found {
            Ok(marker) => markers.push(marker),
            Err(problem) => violations.push(format!(
                "{TEST_SEAM_ID}: {problem} ({TEST_SEAM_REFERENCE})."
            )),
        }
    }
    violations.extend(
        test_seam_dockerfile(root, &markers)
            .into_iter()
            .map(|problem| format!("{TEST_SEAM_ID}: {problem} ({TEST_SEAM_REFERENCE}).")),
    );
    violations
}

/// (a) Every line of foundry-app's sources naming the seam whose item is not
/// gated: the nearest code line above it, past blank, comment and other
/// attribute lines, is not the test-support gate.
fn test_seam_ungated(root: &Path) -> Vec<String> {
    let (sources, unreadable) = files_under(&root.join(TEST_SEAM_CRATE), "rs", &|_| false);
    let mut violations = cannot_list(root, &unreadable, TEST_SEAM_ID, TEST_SEAM_REFERENCE);
    for file in sources {
        let Ok(contents) = std::fs::read_to_string(&file) else {
            violations.push(format!(
                "{TEST_SEAM_ID}: cannot read {} ({TEST_SEAM_REFERENCE}).",
                rel(root, &file)
            ));
            continue;
        };
        let code = RustSource::scan(&contents).code;
        let lines: Vec<&str> = contents.lines().collect();
        for (module, seam) in TEST_SEAMS {
            for at in word_positions(&code, module) {
                let line = line_at(&code, at);
                if !gated(&lines, line) {
                    violations.push(format!(
                        "{TEST_SEAM_ID}: {}:{line} names {seam} outside \
                         {TEST_SEAM_GATE} — the seam must never reach a production build \
                         ({TEST_SEAM_REFERENCE}).",
                        rel(root, &file)
                    ));
                }
            }
        }
    }
    violations
}

/// Every offset of `word` in `code`, as a whole word.
pub(super) fn word_positions<'a>(code: &'a str, word: &'a str) -> impl Iterator<Item = usize> + 'a {
    let mut from = 0;
    std::iter::from_fn(move || {
        let at = find_sql_word(code, word, from)?;
        from = at + word.len();
        Some(at)
    })
}

/// Whether the 1-based `line` of `lines` carries, or sits under, the gate.
fn gated(lines: &[&str], line: usize) -> bool {
    if lines[line - 1].trim_start().starts_with(TEST_SEAM_GATE) {
        return true;
    }
    lines[..line - 1]
        .iter()
        .rev()
        .map(|above| above.trim())
        .find(|above| {
            !above.is_empty()
                && !above.starts_with("//")
                && (*above == TEST_SEAM_GATE || !above.starts_with("#["))
        })
        .is_some_and(|above| above == TEST_SEAM_GATE)
}

/// (c) The marker string the seam module declares, if it declares exactly
/// one non-empty marker no other crate source carries.
fn test_seam_marker(root: &Path) -> Result<String, String> {
    let contents = std::fs::read_to_string(root.join(TEST_SEAM_FILE))
        .map_err(|_| format!("cannot read {TEST_SEAM_FILE}, which declares the claimant seam"))?;
    let source = RustSource::scan(&contents);
    let code = &source.code;
    let module = seam_module_body(code)
        .ok_or_else(|| format!("{TEST_SEAM_FILE} declares no `mod {TEST_SEAM_MODULE}`"))?;
    let declared = word_positions(code, TEST_SEAM_MARKER)
        .find(|&at| (module.0..module.1).contains(&at) && code[..at].trim_end().ends_with("const"))
        .ok_or_else(|| {
            format!("the claimant seam in {TEST_SEAM_FILE} declares no `const {TEST_SEAM_MARKER}`")
        })?;
    let statement_end = code[declared..]
        .find(';')
        .map_or(code.len(), |offset| declared + offset);
    let marker = source
        .literals
        .iter()
        .find(|literal| literal.start > declared)
        .filter(|literal| literal.end <= statement_end)
        .map(|literal| literal.text.clone())
        .filter(|text| !text.is_empty())
        .ok_or_else(|| {
            format!("{TEST_SEAM_MARKER} in {TEST_SEAM_FILE} is not a non-empty string")
        })?;
    let (sources, _) = files_under(&root.join("crates"), "rs", &|_| false);
    let elsewhere: Vec<String> = sources
        .iter()
        .filter(|file| **file != root.join(TEST_SEAM_FILE))
        .filter(|file| std::fs::read_to_string(file).is_ok_and(|text| text.contains(&marker)))
        .map(|file| rel(root, file))
        .collect();
    if !elsewhere.is_empty() || contents.matches(&marker).count() != 1 {
        return Err(format!(
            "the claimant seam's marker {marker:?} is not unique (also in {elsewhere:?} or \
             repeated in {TEST_SEAM_FILE})"
        ));
    }
    Ok(marker)
}

/// The `[open, close]` braces of the seam module's body in `code`.
fn seam_module_body(code: &str) -> Option<(usize, usize)> {
    let named = word_positions(code, TEST_SEAM_MODULE)
        .find(|&at| code[..at].trim_end().ends_with("mod"))?;
    let open = code[named..].find('{').map(|offset| named + offset)?;
    Some((open, matching_brace(code.as_bytes(), open)?))
}

/// (c) for the generated-key seam: `None` when its file is absent (a seam
/// that is not there cannot ship; naming it ungated is (a)'s), else the
/// marker its file declares at top level, if exactly one non-empty marker no
/// other crate source carries.
fn key_seam_marker(root: &Path) -> Option<Result<String, String>> {
    let contents = std::fs::read_to_string(root.join(KEY_SEAM_FILE)).ok()?;
    let source = RustSource::scan(&contents);
    let code = &source.code;
    let Some(declared) =
        word_positions(code, KEY_SEAM_MARKER).find(|&at| code[..at].trim_end().ends_with("const"))
    else {
        return Some(Err(format!(
            "the generated-key seam {KEY_SEAM_FILE} declares no `const {KEY_SEAM_MARKER}`"
        )));
    };
    let statement_end = code[declared..]
        .find(';')
        .map_or(code.len(), |offset| declared + offset);
    let Some(marker) = source
        .literals
        .iter()
        .find(|literal| literal.start > declared)
        .filter(|literal| literal.end <= statement_end)
        .map(|literal| literal.text.clone())
        .filter(|text| !text.is_empty())
    else {
        return Some(Err(format!(
            "{KEY_SEAM_MARKER} in {KEY_SEAM_FILE} is not a non-empty string"
        )));
    };
    let (sources, _) = files_under(&root.join("crates"), "rs", &|_| false);
    let elsewhere: Vec<String> = sources
        .iter()
        .filter(|file| **file != root.join(KEY_SEAM_FILE))
        .filter(|file| std::fs::read_to_string(file).is_ok_and(|text| text.contains(&marker)))
        .map(|file| rel(root, file))
        .collect();
    if !elsewhere.is_empty() || contents.matches(&marker).count() != 1 {
        return Some(Err(format!(
            "the generated-key seam's marker {marker:?} is not unique (also in {elsewhere:?} \
             or repeated in {KEY_SEAM_FILE})"
        )));
    }
    Some(Ok(marker))
}

/// (b) The Dockerfile's build line and, after it, each seam marker's guard.
fn test_seam_dockerfile(root: &Path, markers: &[(String, &str)]) -> Vec<String> {
    let Ok(source) = std::fs::read_to_string(root.join("Dockerfile")) else {
        return vec!["cannot read Dockerfile — its foundry build could not be checked".to_string()];
    };
    let joined = source.replace("\\\n", " ");
    let builds: Vec<usize> = joined
        .match_indices("cargo build")
        .map(|(at, _)| at)
        .collect();
    let mut problems: Vec<String> = builds
        .iter()
        .map(|&at| build_arguments(&joined[at + "cargo build".len()..]))
        .filter(|arguments| arguments != TEST_SEAM_BUILD)
        .map(|arguments| {
            format!(
                "the Dockerfile runs `cargo build {arguments}` — an image builds exactly \
                 `{TEST_SEAM_BUILD}` (no features, no workspace)"
            )
        })
        .collect();
    if builds.len() != 1 {
        problems.push(format!(
            "the Dockerfile runs {} cargo builds — an image runs exactly one, `{TEST_SEAM_BUILD}`",
            builds.len()
        ));
    }
    if let Some(&build) = builds.first() {
        for (marker, seam) in markers {
            let guard = format!("! grep -q \"{marker}\" {TEST_SEAM_BINARY}");
            if !joined[build..].contains(&guard) {
                problems.push(format!(
                    "the Dockerfile does not run `{guard}` after its foundry build — an image \
                     carrying {seam} would ship"
                ));
            }
        }
    }
    problems
}

/// A cargo build's arguments up to the end of its shell command, with
/// `--locked`, `--release` and `--target <triple>` set aside.
fn build_arguments(rest: &str) -> String {
    let command = rest.split(['&', ';', '|', '\n']).next().unwrap_or_default();
    let mut kept = Vec::new();
    let mut tokens = command.split_whitespace();
    while let Some(token) = tokens.next() {
        match token {
            "--locked" | "--release" => {}
            "--target" => {
                tokens.next();
            }
            _ if token.starts_with("--target=") => {}
            _ => kept.push(token),
        }
    }
    kept.join(" ")
}

const OUTBOUND_SEAM_ID: &str = "integrations-outbound-client-seam";
const OUTBOUND_SEAM_REFERENCE: &str =
    "external-integration-plugins DESIGN check-arch rule 3, ADR-EIP-006 decision 6";
/// The module whose clients the rule governs.
const OUTBOUND_SEAM_DIR: &str = "crates/foundry-app/src/integrations";
/// The two files allowed to build a client, what each builds, and the
/// settings each client's builder must carry.
const OUTBOUND_CLIENTS: [(&str, &str, &[&str]); 2] = [
    (
        "crates/foundry-app/src/integrations/outbound.rs",
        "OutboundHttp",
        &["Policy::none()", ".no_proxy()"],
    ),
    (
        "crates/foundry-app/src/integrations/slack.rs",
        "the fixed-host Slack client",
        &["Policy::none()"],
    ),
];
/// The ways to make a `reqwest` client.
const CLIENT_CONSTRUCTORS: [&str; 4] = [
    "Client::new",
    "Client::builder",
    "ClientBuilder::new",
    "Client::default",
];

/// Rule `integrations-outbound-client-seam` (DESIGN check-arch rule 3,
/// ADR-EIP-006): under foundry-app's integrations module a client is built
/// only by `Client::builder` in OutboundHttp's file and the Slack client's;
/// OutboundHttp's builder statement carries `redirect(Policy::none())` and
/// `no_proxy()`, the Slack client's `redirect(Policy::none())`. Fails closed:
/// each of the two must build its client. Comments and strings are ignored.
pub(in crate::check_arch) fn check_integrations_outbound_client_seam(root: &Path) -> Vec<String> {
    let (sources, unreadable) = files_under(&root.join(OUTBOUND_SEAM_DIR), "rs", &|_| false);
    let mut violations = cannot_list(root, &unreadable, OUTBOUND_SEAM_ID, OUTBOUND_SEAM_REFERENCE);
    let mut built: BTreeSet<&str> = BTreeSet::new();
    for file in sources {
        let file_rel = rel(root, &file);
        let Ok(contents) = std::fs::read_to_string(&file) else {
            violations.push(format!(
                "{OUTBOUND_SEAM_ID}: cannot read {file_rel} ({OUTBOUND_SEAM_REFERENCE})."
            ));
            continue;
        };
        let code = RustSource::scan(&contents).code;
        let allowed = OUTBOUND_CLIENTS
            .iter()
            .find(|(allowed, _, _)| *allowed == file_rel);
        for constructor in CLIENT_CONSTRUCTORS {
            for at in word_positions(&code, constructor) {
                let line = line_at(&code, at);
                let Some((client_file, client, required)) =
                    allowed.filter(|_| constructor == "Client::builder")
                else {
                    violations.push(format!(
                        "{OUTBOUND_SEAM_ID}: {file_rel}:{line} builds a reqwest client with \
                         `{constructor}` — under the integrations module only OutboundHttp and \
                         the fixed-host Slack client build one, with `Client::builder` \
                         ({OUTBOUND_SEAM_REFERENCE})."
                    ));
                    continue;
                };
                built.insert(client_file);
                let statement = builder_statement(&code, at);
                violations.extend(
                    required
                        .iter()
                        .filter(|needed| !statement.contains(*needed))
                        .map(|needed| {
                            format!(
                                "{OUTBOUND_SEAM_ID}: {file_rel}:{line} builds {client} without \
                             `{needed}` in the same statement ({OUTBOUND_SEAM_REFERENCE})."
                            )
                        }),
                );
            }
        }
    }
    violations.extend(
        OUTBOUND_CLIENTS
            .iter()
            .filter(|(file, _, _)| !built.contains(file))
            .map(|(file, client, _)| {
                format!(
                    "{OUTBOUND_SEAM_ID}: {file} does not build {client} with `Client::builder` \
                     ({OUTBOUND_SEAM_REFERENCE})."
                )
            }),
    );
    violations
}

const KEY_FILE_SEAM_ID: &str = "integrations-key-file-seam";
const KEY_FILE_SEAM_REFERENCE: &str = "instance-integration-setup ADR-IIS-002 Enforcement";
/// Where the rule looks: foundry-app's sources.
const KEY_FILE_SEAM_CRATE: &str = "crates/foundry-app/src";
/// The one adapter that knows the data directory and touches the key file.
const KEY_FILE_ADAPTER: &str = "crates/foundry-app/src/integrations/key_file.rs";
/// The one settings reader, which reads the setting by its constant only.
const KEY_FILE_SETTINGS_READER: &str = "crates/foundry-app/src/integrations/config.rs";
const KEY_FILE_SETTING: &str = "FOUNDRY_DATA_DIR";
const KEY_FILE_NAME: &str = "instance.key";
/// The setting's constant and the settings field holding the directory.
const KEY_FILE_SETTING_CONST: &str = "DATA_DIR";
const KEY_FILE_DIR_FIELD: &str = "data_dir";
/// Filesystem calls, as they read lexically.
const KEY_FILE_FS_CALLS: [&str; 4] = ["fs::", "File::", "OpenOptions", "hard_link"];

/// Rule `integrations-key-file-seam` (ADR-IIS-002 r6): in foundry-app's
/// sources, outside the key file adapter, (a) no string literal is the
/// `FOUNDRY_DATA_DIR` setting or the key file's name (`instance.key…`);
/// (b) no file but the settings reader names the setting's constant; (c) no
/// file naming the data directory field makes a filesystem call. Fails closed
/// when the adapter is missing. Comments are ignored; lexical limit: in a
/// file naming the field every filesystem call counts, whatever its path.
pub(in crate::check_arch) fn check_integrations_key_file_seam(root: &Path) -> Vec<String> {
    let fail =
        |problem: String| format!("{KEY_FILE_SEAM_ID}: {problem} ({KEY_FILE_SEAM_REFERENCE}).");
    if !root.join(KEY_FILE_ADAPTER).is_file() {
        return vec![fail(format!("{KEY_FILE_ADAPTER} is missing"))];
    }
    let mut violations = Vec::new();
    let (sources, unreadable) = files_under(&root.join(KEY_FILE_SEAM_CRATE), "rs", &|_| false);
    violations.extend(cannot_list(
        root,
        &unreadable,
        KEY_FILE_SEAM_ID,
        KEY_FILE_SEAM_REFERENCE,
    ));
    for file in sources {
        let file_rel = rel(root, &file);
        if file_rel == KEY_FILE_ADAPTER {
            continue;
        }
        let Ok(contents) = std::fs::read_to_string(&file) else {
            violations.push(fail(format!("cannot read {file_rel}")));
            continue;
        };
        violations.extend(key_file_reaches(&file_rel, &contents).into_iter().map(
            |(line, what)| {
                fail(format!(
                    "{file_rel}:{line} {what} — only {KEY_FILE_ADAPTER} may know the \
                         data directory or touch the instance key file"
                ))
            },
        ));
    }
    violations
}

/// The 1-based lines of one file reaching the data directory or the key
/// file, each with what it does.
fn key_file_reaches(file_rel: &str, contents: &str) -> BTreeSet<(usize, &'static str)> {
    let source = RustSource::scan(contents);
    let code = &source.code;
    let mut lines: BTreeSet<(usize, &'static str)> = source
        .literals
        .iter()
        .filter(|literal| {
            literal.text == KEY_FILE_SETTING || literal.text.starts_with(KEY_FILE_NAME)
        })
        .map(|literal| {
            (
                literal.line,
                "names the data directory setting or the key file",
            )
        })
        .collect();
    if file_rel != KEY_FILE_SETTINGS_READER {
        lines.extend(
            word_positions(code, KEY_FILE_SETTING_CONST)
                .map(|at| (line_at(code, at), "reads the data directory setting")),
        );
    }
    if word_positions(code, KEY_FILE_DIR_FIELD).next().is_some() {
        for call in KEY_FILE_FS_CALLS {
            // A whole-word start: `KeyFile::` is no filesystem call.
            let starts_word = |at: usize| {
                !code[..at]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
            };
            lines.extend(
                code.match_indices(call)
                    .filter(|&(at, _)| starts_word(at))
                    .map(|(at, _)| {
                        (
                            line_at(code, at),
                            "touches the filesystem beside the data directory",
                        )
                    }),
            );
        }
    }
    lines
}

/// The builder statement starting at `at`, whitespace removed: up to its
/// `;`, or the end of the innermost `fn` body around it.
fn builder_statement(code: &str, at: usize) -> String {
    let body_end = fn_spans(code)
        .into_iter()
        .map(|span| span.body)
        .filter(|&(open, close)| (open..close).contains(&at))
        .map(|(_, close)| close)
        .min()
        .unwrap_or(code.len());
    let end = code[at..body_end]
        .find(';')
        .map_or(body_end, |offset| at + offset);
    code[at..end].split_whitespace().collect()
}

#[cfg(test)]
mod external_integration_plugins_check_arch_tests {
    //! Split out of `check_arch::integrations::external_integration_plugins_check_arch_tests`,
    //! which keeps the fixtures these tests share.
    use super::*;
    use crate::check_arch::integrations::external_integration_plugins_check_arch_tests::{
        refuses_only, stage,
    };

    // --- Rule 3 `integrations-outbound-client-seam`, slice 04 (DELIVER 04-01)

    const OUTBOUND_FILE: &str = "crates/foundry-app/src/integrations/outbound.rs";
    const SLACK_FILE: &str = "crates/foundry-app/src/integrations/slack.rs";
    const HANDLERS_FILE: &str = "crates/foundry-app/src/integrations/handlers.rs";

    /// OutboundHttp's one builder, with both settings; a comment and a string
    /// naming a constructor are not code.
    const CLEAN_OUTBOUND: &str = concat!(
        "pub struct OutboundHttp;\n",
        "impl OutboundHttp {\n",
        "    fn build() -> reqwest::Client {\n",
        "        // reqwest::Client::new() would follow redirects\n",
        "        let _ = \"reqwest::Client::new()\";\n",
        "        let builder = reqwest::Client::builder()\n",
        "            .no_proxy()\n",
        "            .redirect(reqwest::redirect::Policy::none())\n",
        "            .timeout(CALL_TIMEOUT);\n",
        "        builder.build().expect(\"builds\")\n",
        "    }\n",
        "}\n",
    );

    /// The Slack client's builder, a tail expression.
    const CLEAN_SLACK: &str = concat!(
        "fn client() -> reqwest::Client {\n",
        "    reqwest::Client::builder()\n",
        "        .redirect(reqwest::redirect::Policy::none())\n",
        "        .build()\n",
        "        .unwrap_or_default()\n",
        "}\n",
        "fn other() {}\n",
    );

    fn clients_tree(outbound: &str, slack: &str, extra: &[(&str, &str)]) -> tempfile::TempDir {
        let mut files = vec![(OUTBOUND_FILE, outbound), (SLACK_FILE, slack)];
        files.extend_from_slice(extra);
        stage(&files)
    }

    const OUTBOUND_PREFIX: &str = "integrations-outbound-client-seam: ";

    #[test]
    fn outbound_seam_passes_on_the_tree() {
        let violations = check_integrations_outbound_client_seam(&workspace_root());
        assert!(violations.is_empty(), "{violations:?}");
        let violations = check_integrations_outbound_client_seam(
            clients_tree(CLEAN_OUTBOUND, CLEAN_SLACK, &[]).path(),
        );
        assert!(violations.is_empty(), "{violations:?}");
        assert!(
            source_violations(&workspace_root()).is_empty(),
            "the rule runs in check-arch and passes there"
        );
        let empty = check_integrations_outbound_client_seam(stage(&[]).path());
        assert!(
            empty.len() == 3
                && empty.iter().all(|v| v.starts_with(OUTBOUND_PREFIX))
                && empty[0].contains("cannot list crates/foundry-app/src/integrations")
                && empty[1].contains(OUTBOUND_FILE)
                && empty[1].contains("does not build OutboundHttp")
                && empty[2].contains(SLACK_FILE)
                && empty[2].contains("does not build the fixed-host Slack client"),
            "a tree without either client fails closed: {empty:?}"
        );
        let no_slack = check_integrations_outbound_client_seam(
            clients_tree(CLEAN_OUTBOUND, "fn client() {}\n", &[]).path(),
        );
        assert!(
            refuses_only(
                &no_slack,
                OUTBOUND_PREFIX,
                "does not build the fixed-host Slack client"
            ),
            "{no_slack:?}"
        );
    }

    #[test]
    fn outbound_seam_refuses_a_stray_client() {
        for (form, file, body, named) in [
            (
                "a builder in the handlers",
                HANDLERS_FILE,
                "fn h() {\n    let c = reqwest::Client::builder().build();\n}\n".to_string(),
                format!("{HANDLERS_FILE}:2 builds a reqwest client with `Client::builder`"),
            ),
            (
                "Client::new in the worker",
                "crates/foundry-app/src/integrations/worker.rs",
                "fn w() { let c = reqwest::Client::new(); }\n".to_string(),
                "worker.rs:1 builds a reqwest client with `Client::new`".to_string(),
            ),
            (
                "a ClientBuilder in a nested module",
                "crates/foundry-app/src/integrations/matrix/client.rs",
                "\n\nfn m() { reqwest::ClientBuilder::new(); }\n".to_string(),
                "matrix/client.rs:3 builds a reqwest client with `ClientBuilder::new`".to_string(),
            ),
            (
                "Client::default beside OutboundHttp",
                OUTBOUND_FILE,
                format!(
                    "{CLEAN_OUTBOUND}fn d() -> reqwest::Client {{ reqwest::Client::default() }}\n"
                ),
                format!("{OUTBOUND_FILE}:13 builds a reqwest client with `Client::default`"),
            ),
            (
                "Client::new in the Slack client's file",
                SLACK_FILE,
                format!("{CLEAN_SLACK}fn n() {{ reqwest::Client::new(); }}\n"),
                format!("{SLACK_FILE}:8 builds a reqwest client with `Client::new`"),
            ),
        ] {
            let tree = match file {
                OUTBOUND_FILE => clients_tree(&body, CLEAN_SLACK, &[]),
                SLACK_FILE => clients_tree(CLEAN_OUTBOUND, &body, &[]),
                _ => clients_tree(CLEAN_OUTBOUND, CLEAN_SLACK, &[(file, &body)]),
            };
            let violations = check_integrations_outbound_client_seam(tree.path());
            assert!(
                refuses_only(&violations, OUTBOUND_PREFIX, &named),
                "{form}: {violations:?}"
            );
        }
        let outside = clients_tree(
            CLEAN_OUTBOUND,
            CLEAN_SLACK,
            &[(
                "crates/foundry-app/src/notify.rs",
                "fn n() { reqwest::Client::new(); }\n",
            )],
        );
        let violations = check_integrations_outbound_client_seam(outside.path());
        assert!(
            violations.is_empty(),
            "outside the integrations module: {violations:?}"
        );
    }

    #[test]
    fn outbound_seam_refuses_a_removed_redirect_policy() {
        let redirect = "            .redirect(reqwest::redirect::Policy::none())\n";
        for (form, outbound) in [
            ("removed", CLEAN_OUTBOUND.replace(redirect, "")),
            (
                "in a later statement",
                CLEAN_OUTBOUND.replace(redirect, "").replace(
                    "        builder.build()",
                    "        let _ = reqwest::redirect::Policy::none();\n        builder.build()",
                ),
            ),
            (
                "following redirects",
                CLEAN_OUTBOUND.replace("Policy::none()", "Policy::limited(10)"),
            ),
        ] {
            let violations = check_integrations_outbound_client_seam(
                clients_tree(&outbound, CLEAN_SLACK, &[]).path(),
            );
            assert!(
                refuses_only(
                    &violations,
                    OUTBOUND_PREFIX,
                    &format!("{OUTBOUND_FILE}:6 builds OutboundHttp without `Policy::none()`")
                ),
                "{form}: {violations:?}"
            );
        }
    }

    #[test]
    fn outbound_seam_refuses_a_removed_no_proxy() {
        let outbound = CLEAN_OUTBOUND.replace("            .no_proxy()\n", "");
        let violations = check_integrations_outbound_client_seam(
            clients_tree(&outbound, CLEAN_SLACK, &[]).path(),
        );
        assert!(
            refuses_only(
                &violations,
                OUTBOUND_PREFIX,
                &format!("{OUTBOUND_FILE}:6 builds OutboundHttp without `.no_proxy()`")
            ),
            "{violations:?}"
        );
        let both = CLEAN_OUTBOUND
            .replace("            .no_proxy()\n", "")
            .replace(
                "            .redirect(reqwest::redirect::Policy::none())\n",
                "",
            );
        let violations =
            check_integrations_outbound_client_seam(clients_tree(&both, CLEAN_SLACK, &[]).path());
        assert_eq!(
            violations.len(),
            2,
            "each missing setting is named: {violations:?}"
        );
    }

    #[test]
    fn outbound_seam_refuses_a_slack_client_that_follows_redirects() {
        let slack =
            CLEAN_SLACK.replace("        .redirect(reqwest::redirect::Policy::none())\n", "");
        let violations = check_integrations_outbound_client_seam(
            clients_tree(CLEAN_OUTBOUND, &slack, &[]).path(),
        );
        assert!(
            refuses_only(
                &violations,
                OUTBOUND_PREFIX,
                &format!(
                    "{SLACK_FILE}:2 builds the fixed-host Slack client without `Policy::none()`"
                )
            ),
            "{violations:?}"
        );
        let later = CLEAN_SLACK
            .replace("        .redirect(reqwest::redirect::Policy::none())\n", "")
            .replace(
                "fn other() {}",
                "fn other() { reqwest::redirect::Policy::none(); }",
            );
        let violations = check_integrations_outbound_client_seam(
            clients_tree(CLEAN_OUTBOUND, &later, &[]).path(),
        );
        assert!(
            refuses_only(&violations, OUTBOUND_PREFIX, "Slack client without"),
            "a Policy::none() in another fn does not count: {violations:?}"
        );
    }
    // --- DEVOPS C-13 `integrations-test-seam` (DELIVER 01-11) ----------------

    const SEAM_FILE: &str = "crates/foundry-app/src/integrations/worker.rs";
    const SEAM_LIB: &str = "crates/foundry-app/src/lib.rs";
    const MARKER: &str = "seam-marker-under-test";

    /// A gated field naming the seam, then the gated seam module and marker.
    const CLEAN_SEAM: &str = concat!(
        "struct Sender {\n",
        "    /// Names the claimant.\n",
        "    #[cfg(feature = \"test-support\")]\n",
        "    claimant: claimant_seam::Claimant,\n",
        "}\n",
        "#[cfg(feature = \"test-support\")]\n",
        "#[allow(dead_code)]\n",
        "pub mod claimant_seam {\n",
        "    pub const CLAIMANT_SEAM_MARKER: &str = \"seam-marker-under-test\";\n",
        "}\n",
    );

    const CLEAN_BUILD: &str = concat!(
        "RUN triple=x \\\n",
        "    && cargo build --locked --release --target \"$triple\" -p foundry-app --bin foundry \\\n",
        "    && cp a /usr/local/bin/foundry \\\n",
        "    && ! grep -q \"seam-marker-under-test\" /usr/local/bin/foundry\n",
    );

    fn seam_tree(seam: &str, dockerfile: &str, extra: &[(&str, &str)]) -> tempfile::TempDir {
        let mut files = vec![(SEAM_FILE, seam), ("Dockerfile", dockerfile)];
        files.extend_from_slice(extra);
        stage(&files)
    }

    #[test]
    fn test_seam_passes_on_the_tree() {
        let violations = check_integrations_test_seam(&workspace_root());
        assert!(violations.is_empty(), "{violations:?}");
        let violations =
            check_integrations_test_seam(seam_tree(CLEAN_SEAM, CLEAN_BUILD, &[]).path());
        assert!(violations.is_empty(), "{violations:?}");
        let empty = check_integrations_test_seam(stage(&[]).path());
        assert!(
            empty.len() == 3
                && empty
                    .iter()
                    .all(|v| v.starts_with("integrations-test-seam: "))
                && empty[0].contains("cannot list crates/foundry-app/src")
                && empty[1].contains(SEAM_FILE)
                && empty[2].contains("Dockerfile"),
            "a tree without the seam or the Dockerfile fails closed: {empty:?}"
        );
    }

    #[test]
    fn test_seam_refuses_an_item_outside_test_support() {
        for (form, file, body, line) in [
            (
                "an ungated field",
                SEAM_FILE,
                CLEAN_SEAM.replacen("    #[cfg(feature = \"test-support\")]\n", "", 1),
                3,
            ),
            (
                "an ungated module",
                SEAM_FILE,
                CLEAN_SEAM.replacen("#[cfg(feature = \"test-support\")]\n#[allow", "#[allow", 1),
                7,
            ),
            (
                "a gate on the line before last",
                SEAM_FILE,
                format!("{CLEAN_SEAM}#[cfg(feature = \"test-support\")]\nfn a() {{}}\nfn b() {{ claimant_seam::took(); }}\n"),
                13,
            ),
            (
                "an ungated re-export elsewhere in the crate",
                SEAM_LIB,
                "// claimant_seam in a comment is fine\npub use integrations::worker::claimant_seam;\n"
                    .to_string(),
                2,
            ),
        ] {
            let tree = if file == SEAM_FILE {
                seam_tree(&body, CLEAN_BUILD, &[])
            } else {
                seam_tree(CLEAN_SEAM, CLEAN_BUILD, &[(file, &body)])
            };
            let violations = check_integrations_test_seam(tree.path());
            assert!(
                refuses_only(&violations, "integrations-test-seam: ", &format!("{file}:{line} ")),
                "{form}: {violations:?}"
            );
        }
        let gated_use = seam_tree(
            CLEAN_SEAM,
            CLEAN_BUILD,
            &[(
                SEAM_LIB,
                "#[cfg(feature = \"test-support\")] pub use integrations::worker::claimant_seam;\n",
            )],
        );
        let violations = check_integrations_test_seam(gated_use.path());
        assert!(
            violations.is_empty(),
            "a gate on the same line: {violations:?}"
        );
    }

    #[test]
    fn test_seam_refuses_a_dockerfile_build_with_features() {
        let build = "-p foundry-app --bin foundry";
        for (form, planted) in [
            (
                "--features",
                "--features test-support -p foundry-app --bin foundry",
            ),
            ("-F", "-p foundry-app --bin foundry -F test-support"),
            (
                "--all-features",
                "--all-features -p foundry-app --bin foundry",
            ),
            ("--workspace", "--workspace --bin foundry"),
            ("--all", "--all"),
            ("another package", "-p foundry-acceptance --bin foundry"),
        ] {
            let dockerfile = CLEAN_BUILD.replace(build, planted);
            let violations =
                check_integrations_test_seam(seam_tree(CLEAN_SEAM, &dockerfile, &[]).path());
            assert!(
                refuses_only(
                    &violations,
                    "integrations-test-seam: ",
                    &format!("cargo build {planted}`")
                ),
                "{form}: {violations:?}"
            );
        }
        for (form, dockerfile, named) in [
            (
                "a second build",
                format!("RUN cargo build -p foundry-app --bin foundry\n{CLEAN_BUILD}"),
                "runs 2 cargo builds",
            ),
            ("no build", "RUN true\n".to_string(), "runs 0 cargo builds"),
            (
                "no marker guard",
                CLEAN_BUILD.replace(
                    " \\\n    && ! grep -q \"seam-marker-under-test\" /usr/local/bin/foundry",
                    "",
                ),
                "does not run `! grep -q",
            ),
            (
                "the guard before the build",
                format!(
                    "RUN ! grep -q \"{MARKER}\" /usr/local/bin/foundry\n{}",
                    CLEAN_BUILD.replace(
                        " \\\n    && ! grep -q \"seam-marker-under-test\" /usr/local/bin/foundry",
                        ""
                    )
                ),
                "after its foundry build",
            ),
            (
                "a guard on another binary",
                CLEAN_BUILD.replace("foundry\n", "other\n"),
                "does not run `! grep -q",
            ),
        ] {
            let violations =
                check_integrations_test_seam(seam_tree(CLEAN_SEAM, &dockerfile, &[]).path());
            assert!(
                refuses_only(&violations, "integrations-test-seam: ", named),
                "{form}: {violations:?}"
            );
        }
        let spelled =
            CLEAN_BUILD.replace("--target \"$triple\"", "--target=x86_64-unknown-linux-gnu");
        let violations = check_integrations_test_seam(seam_tree(CLEAN_SEAM, &spelled, &[]).path());
        assert!(violations.is_empty(), "--target=<triple>: {violations:?}");
    }

    #[test]
    fn test_seam_requires_its_marker_constant() {
        let outside = CLEAN_SEAM.replace(
            "    pub const CLAIMANT_SEAM_MARKER: &str = \"seam-marker-under-test\";\n",
            "",
        ) + "pub const CLAIMANT_SEAM_MARKER: &str = \"seam-marker-under-test\";\n";
        for (form, seam, extra, named) in [
            (
                "no marker",
                CLEAN_SEAM.replace(
                    "    pub const CLAIMANT_SEAM_MARKER: &str = \"seam-marker-under-test\";\n",
                    "",
                ),
                None,
                "declares no `const CLAIMANT_SEAM_MARKER`",
            ),
            (
                "a marker outside the module",
                outside,
                None,
                "declares no `const CLAIMANT_SEAM_MARKER`",
            ),
            (
                "an empty marker",
                CLEAN_SEAM.replace("\"seam-marker-under-test\"", "\"\""),
                None,
                "is not a non-empty string",
            ),
            (
                "a marker that is not a string",
                CLEAN_SEAM.replace(
                    "&str = \"seam-marker-under-test\";",
                    "u8 = 1;\n    const LATER: &str = \"a later literal\";",
                ),
                None,
                "is not a non-empty string",
            ),
            (
                "no seam module",
                "pub const CLAIMANT_SEAM_MARKER: &str = \"seam-marker-under-test\";\n".to_string(),
                None,
                "declares no `mod claimant_seam`",
            ),
            (
                "the marker repeated in the seam file",
                format!("{CLEAN_SEAM}// seam-marker-under-test\n"),
                None,
                "is not unique",
            ),
            (
                "the marker in another crate",
                CLEAN_SEAM.to_string(),
                Some((
                    "crates/foundry-store/src/lib.rs",
                    "const X: &str = \"seam-marker-under-test\";\n",
                )),
                "crates/foundry-store/src/lib.rs",
            ),
        ] {
            let extra: Vec<(&str, &str)> = extra.into_iter().collect();
            let violations =
                check_integrations_test_seam(seam_tree(&seam, CLEAN_BUILD, &extra).path());
            assert!(
                refuses_only(&violations, "integrations-test-seam: ", named),
                "{form}: {violations:?}"
            );
        }
    }

    /// DELIVER Phase 5: the marker read is the one the seam module's body
    /// declares, found from the module's opening brace even when the brace
    /// sits far below `mod claimant_seam` and a decoy `const` stands just
    /// above the module: the decoy is never the marker.
    #[test]
    fn test_seam_marker_is_read_from_the_seam_modules_body() {
        let seam = format!(
            "pub const CLAIMANT_SEAM_MARKER: &str = \"decoy-before-the-seam\";\n\
             #[cfg(feature = \"test-support\")]\n\
             pub mod claimant_seam\n\
             // {:-<82}\n\
             {{\n    pub const CLAIMANT_SEAM_MARKER: &str = \"seam-marker-under-test\";\n}}\n",
            "a note between the module's name and its body "
        );
        let tree = seam_tree(&seam, CLEAN_BUILD, &[]);
        assert_eq!(test_seam_marker(tree.path()), Ok(MARKER.to_string()));
        let violations = check_integrations_test_seam(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    // --- instance-integration-setup 03-04: the generated-key seam ----------

    const KEY_SEAM: &str = "crates/foundry-app/src/integrations/secrets_key_seam.rs";
    const KEY_SEAM_DECLARED: &str = "crates/foundry-app/src/integrations/mod.rs";
    const KEY_SEAM_BODY: &str = concat!(
        "pub const SECRETS_KEY_SEAM_MARKER: &str = \"generated-key-marker-for-the-gold-tree\";\n",
        "pub async fn generated_secrets_key() {}\n",
    );
    const KEY_SEAM_GATED: &str = "#[cfg(feature = \"test-support\")]\npub mod secrets_key_seam;\n";

    fn key_seam_build() -> String {
        format!(
            "{} \\\n    && ! grep -q \"generated-key-marker-for-the-gold-tree\" /usr/local/bin/foundry\n",
            CLEAN_BUILD.trim_end()
        )
    }

    #[test]
    fn key_seam_passes_when_gated_marked_and_refused() {
        let build = key_seam_build();
        let tree = seam_tree(
            CLEAN_SEAM,
            &build,
            &[
                (KEY_SEAM, KEY_SEAM_BODY),
                (KEY_SEAM_DECLARED, KEY_SEAM_GATED),
            ],
        );
        let violations = check_integrations_test_seam(tree.path());
        assert!(violations.is_empty(), "{violations:?}");
    }

    #[test]
    fn key_seam_refuses_an_unguarded_build_an_unmarked_seam_and_an_ungated_module() {
        let build = key_seam_build();
        let unmarked = KEY_SEAM_BODY.replace("SECRETS_KEY_SEAM_MARKER", "SOME_OTHER_NAME");
        let empty = KEY_SEAM_BODY.replace("\"generated-key-marker-for-the-gold-tree\"", "\"\"");
        for (form, dockerfile, seam, declared, named) in [
            (
                "a Dockerfile without the generated-key guard",
                CLEAN_BUILD,
                KEY_SEAM_BODY,
                KEY_SEAM_GATED,
                "carrying the generated-key seam would ship",
            ),
            (
                "a seam without its marker",
                build.as_str(),
                unmarked.as_str(),
                KEY_SEAM_GATED,
                "declares no `const SECRETS_KEY_SEAM_MARKER`",
            ),
            (
                "an empty marker",
                build.as_str(),
                empty.as_str(),
                KEY_SEAM_GATED,
                "is not a non-empty string",
            ),
            (
                "the module declared ungated",
                build.as_str(),
                KEY_SEAM_BODY,
                "pub mod secrets_key_seam;\n",
                "integrations/mod.rs:1 names the generated-key seam outside",
            ),
        ] {
            let tree = seam_tree(
                CLEAN_SEAM,
                dockerfile,
                &[(KEY_SEAM, seam), (KEY_SEAM_DECLARED, declared)],
            );
            let violations = check_integrations_test_seam(tree.path());
            assert!(
                refuses_only(&violations, "integrations-test-seam: ", named),
                "{form}: {violations:?}"
            );
        }
        let repeated = seam_tree(
            CLEAN_SEAM,
            &build,
            &[
                (KEY_SEAM, KEY_SEAM_BODY),
                (KEY_SEAM_DECLARED, KEY_SEAM_GATED),
                (
                    "crates/foundry-store/src/lib.rs",
                    "const X: &str = \"generated-key-marker-for-the-gold-tree\";\n",
                ),
            ],
        );
        let violations = check_integrations_test_seam(repeated.path());
        assert!(
            refuses_only(&violations, "integrations-test-seam: ", "is not unique"),
            "the marker in another crate: {violations:?}"
        );
    }

    // --- `integrations-key-file-seam` (instance-integration-setup 05-01) -------

    const KEY_FILE_HANDLER: &str = "crates/foundry-app/src/integrations/handlers/instance.rs";

    fn key_file_tree(extra: &[(&str, &str)]) -> tempfile::TempDir {
        let mut files: Vec<(&str, &str)> = vec![
            (
                KEY_FILE_ADAPTER,
                "pub const DATA_DIR: &str = \"FOUNDRY_DATA_DIR\";\n\
                 const FILE_NAME: &str = \"instance.key\";\n\
                 fn make(dir: &Path) { std::fs::hard_link(a, dir.join(FILE_NAME)); }\n",
            ),
            (
                KEY_FILE_SETTINGS_READER,
                "pub use super::key_file::DATA_DIR;\nfn read() { let data_dir = get(DATA_DIR); }\n",
            ),
            (
                KEY_FILE_HANDLER,
                "fn facts(s: &Settings) -> String { key_file::key_path(&s.data_dir).display() }\n\
                 fn mode(f: KeyFile) -> bool { f == KeyFile::Held }\n",
            ),
            (
                "crates/foundry-app/src/attachments.rs",
                "fn read() { let f = std::fs::read(path); }\n",
            ),
        ];
        files.extend_from_slice(extra);
        stage(&files)
    }

    #[test]
    fn key_file_seam_passes_on_the_tree() {
        let violations = check_integrations_key_file_seam(&workspace_root());
        assert!(violations.is_empty(), "{violations:?}");
        let violations = check_integrations_key_file_seam(key_file_tree(&[]).path());
        assert!(violations.is_empty(), "{violations:?}");
        let missing = check_integrations_key_file_seam(stage(&[]).path());
        assert!(
            refuses_only(&missing, "integrations-key-file-seam: ", KEY_FILE_ADAPTER),
            "a missing adapter fails closed: {missing:?}"
        );
    }

    #[test]
    fn key_file_seam_refuses_a_data_directory_read_in_a_handler() {
        for (form, body) in [
            (
                "the setting by name",
                "fn facts() {}\nfn h() {}\nfn show() { let dir = std::env::var(\"FOUNDRY_DATA_DIR\"); }\n",
            ),
            (
                "the setting by its constant",
                "fn facts() {}\nfn h() {}\nfn show() { let dir = std::env::var(config::DATA_DIR); }\n",
            ),
            (
                "the key file by name",
                "fn facts() {}\nfn h() {}\nfn show(d: &Path) { let p = d.join(\"instance.key\"); }\n",
            ),
            (
                "a read beside the settings field",
                "fn facts() {}\nfn h() {}\nfn show(s: &Settings) { std::fs::read(key_file::key_path(&s.data_dir)); }\n",
            ),
        ] {
            let tree = key_file_tree(&[(KEY_FILE_HANDLER, body)]);
            let violations = check_integrations_key_file_seam(tree.path());
            let at = format!("{KEY_FILE_HANDLER}:3");
            assert!(
                !violations.is_empty()
                    && violations.iter().all(|v| v.starts_with("integrations-key-file-seam: ") && v.contains(&at)),
                "{form}: {violations:?}"
            );
        }
    }
}
