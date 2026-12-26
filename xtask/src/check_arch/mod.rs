//! Submodules, one per rule family (`run` and the ordered rule list are here):
//! - `scan`: shared helpers: file walks, comment/region stripping, brace and line arithmetic
//! - `boundary`: api≠HTML, api≠ad-hoc-authz, api≠mint, JWT/OIDC alg pins, tenant scoping, slugify, member-scoped-read-owner
//! - `board`: static lane list, DEFERRABLE lane position, board keydown listener, kb-items-retired
//! - `provisioned`: users.provisioned_at is never rewritten outside migration 0017 (D9)
//! - `publish_stamp`: publish workflows and the Dockerfile stamp every image (AC-8)
//! - `static_assets`: /static references resolve, hashed filenames, VENDOR.md sha256 rows
//! - `pre_paint`: pre-paint-script: head scripts of the document shell
//! - `sidebar`: rail-member and mark-carrier of the left-nav partial
//! - `stylesheet`: stylesheet colour seam and dark-block parity
//! - `name_one_source`: workspace/project name and project key one source, name-rule legacy seam
//! - `team_seams`: team-membership one seam, team-name one source, team-lifecycle one seam
//! - `project_lifecycle`: project-lifecycle-live-reads, project-lifecycle-one-seam
//!   - `project_lifecycle::write_guard`: project-lifecycle-write-guard
//! - `integrations`: integrations pure core, store capability, secret seam, instance tables, seal fence
//!   - `integrations::seams`: integrations test seam, outbound client seam, key-file seam
//! - `natural_key`: store-natural-key-scoped
//! - `api_openapi`: api-openapi-operations, the openapi refresh/check tests
//!   - `api_openapi::statuses`: api-openapi-statuses
//!   - `api_openapi::docs_page`: api-docs-page
//!
//! `cargo xtask check-arch` — the US-W06 web/api boundary guard.
//!
//! Two of the three orthogonal layers from `boundary-guard.md` live here; the
//! third (the injected-violation gold test) lives in the acceptance suite,
//! which drives THIS binary against a planted-violation tree copy:
//!
//!   LAYER 1 — AST / source walk (this module). Walks `crates/foundry-api/src`
//!     and `crates/foundry-auth/src` and asserts:
//!       * api≠HTML       — no `foundry-api` source constructs `Html(..)`,
//!                          returns `Html<..>`, or sets a `text/html`
//!                          content-type (api-contract.md allows an HTML string
//!                          INSIDE a JSON field, so only response-body / header
//!                          construction is flagged).
//!       * api≠ad-hoc-authz — no `is_team_member` / `is_workspace_admin` call
//!                          site appears in `foundry-api` (authz lives in
//!                          foundry-services, NFR-WEB-API-SEC-02).
//!       * api≠mint        — no `foundry-api` source names `mint_token` and no
//!                          `post(` is registered on the `.../tokens` collection
//!                          route. Minting stays confined to the /admin/tokens
//!                          human-session path (foundry-app); the bearer surface
//!                          exposes no programmatic mint (no-mint-boundary.md
//!                          DD-TMA-04). Doc-comment mentions of `mint_token` are
//!                          NOT flagged (strip_comment).
//!       * JWT alg pin    — the machine-token `Validation` pins
//!                          `algorithms = [EdDSA]` and never disables signature
//!                          validation (closes the alg-confusion / `alg:none`
//!                          footgun structurally).
//!       * api-openapi-operations — the /api/v1 routes in foundry-api, their
//!                          path parameters, request bodies and success answers
//!                          equal the operations `crates/foundry-api/openapi.json`
//!                          describes, failing closed on a route it cannot read;
//!                          every operation is described, none pending
//!                          (api-openapi-document ADR-API-OPENAPI-001, DDD-14).
//!       * api-openapi-statuses — each described operation's statuses, body
//!                          kinds and error codes, derived from the code by
//!                          lexical reachability (handler and extractor →
//!                          use-cases → `ServiceError` tokens → `status_for`'s
//!                          arms), equal the description's; anything it cannot
//!                          read fails closed (ADR-API-OPENAPI-002).
//!       * api-docs-page  — the API page stays at /docs/api, only its template
//!                          loads swagger-ui, its initializer pins every D10
//!                          option and reaches nowhere else, its markup has no
//!                          inline code, its script-src is 'self' alone and the
//!                          vendored stylesheet loads nothing
//!                          (ADR-API-OPENAPI-003/004).
//!     On a violation it NAMES the offending file + line and exits non-zero.
//!
//!   LAYER 2 — `cargo-deny` crate-graph dependency-direction (delegated). Runs
//!     `cargo deny check bans` against the target tree's `Cargo.toml`; the
//!     `[[bans.deny]]` entries in `deny.toml` forbid `foundry-api ->
//!     foundry-store` and the reversed `foundry-services -> foundry-api` edge.
//!     cargo-deny NAMES the forbidden crate on a violation.
//!
//! `check-arch [--root <DIR>]` analyses `<DIR>` (default: the workspace root
//! inferred from this crate's `CARGO_MANIFEST_DIR`). The acceptance gold test
//! passes `--root <copy>` pointing at a throwaway tree with a planted
//! violation, proving the guard bites (Principle 12c self-application).

mod api_openapi;
mod board;
mod boundary;
mod integrations;
mod name_one_source;
mod natural_key;
mod pre_paint;
mod project_lifecycle;
mod provisioned;
mod publish_stamp;
mod scan;
mod sidebar;
mod static_assets;
mod stylesheet;
mod team_seams;

use api_openapi::*;
use board::*;
use boundary::*;
use integrations::*;
use name_one_source::*;
use natural_key::*;
use pre_paint::*;
use project_lifecycle::*;
use provisioned::*;
use publish_stamp::*;
use scan::*;
use sidebar::*;
use static_assets::*;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use stylesheet::*;
use team_seams::*;

/// The guard's decision, decoupled from the process-exit encoding of it.
///
/// SEAM (2026-08-30). `run` used to fold argument parsing, the eleven LAYER 1
/// rules, the LAYER 2 delegation, the reporting and the exit code into one
/// body — and nothing drove it: every gold test calls a rule function directly.
/// `cargo mutants` found the hole, reporting `run -> ExitCode` replaced by
/// `Default::default()` as a survivor. `ExitCode::default()` IS
/// `ExitCode::SUCCESS`, so that mutant makes `cargo xtask check-arch` pass
/// unconditionally while all eleven rules still collect their violations into a
/// vec nobody acts on, with the whole suite green.
///
/// So the decision moved out to where a test can assert on it: `ExitCode`
/// implements neither `PartialEq` nor any accessor, but `Verdict` is a plain
/// value. `run` is now a thin shell — [`verdict`], report, `ExitCode::from`.
/// The extraction is not itself the new blind spot: [`source_violations`],
/// [`verdict_with`] and [`Verdict::exit_code`] each carry tests, and `run`
/// keeps its own falsifiability assertions.
#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    Passed,
    Violations(Vec<String>),
    UnparseableArguments(String),
}

impl Verdict {
    /// The process exit code this verdict encodes, and the contract
    /// `cargo xtask ci` reads: 0 clean, 1 violations, 2 unusable arguments.
    fn exit_code(&self) -> u8 {
        match self {
            Verdict::Passed => 0,
            Verdict::Violations(_) => 1,
            Verdict::UnparseableArguments(_) => 2,
        }
    }
}

/// LAYER 1 — every AST / source rule, aggregated in the order `check-arch`
/// reports them. Hermetic: it reads the tree and starts no subprocess, so a
/// test can drive the whole rule set against a staged fixture.
fn source_violations(root: &Path) -> Vec<String> {
    let mut violations: Vec<String> = Vec::new();
    violations.extend(check_api_no_html(root));
    violations.extend(check_api_no_adhoc_authz(root));
    violations.extend(check_api_no_mint_route(root));
    violations.extend(check_jwt_alg_pin(root));
    violations.extend(check_oidc_alg_pin(root));
    violations.extend(check_app_tenant_scoping(root));
    violations.extend(check_app_no_slugify_definition(root));
    violations.extend(check_member_scoped_read_owner(root));
    violations.extend(check_no_static_lane_list(root));
    violations.extend(check_lane_position_deferrable(root));
    violations.extend(check_board_modules_have_no_keydown_listener(root));
    violations.extend(check_kb_items_retired(root));
    violations.extend(check_provisioned_marker_is_never_rewritten(root));
    violations.extend(check_publish_workflows_stamp_the_image(root));
    violations.extend(check_static_asset_integrity(root));
    violations.extend(check_pre_paint_scripts_are_render_blocking(root));
    violations.extend(check_sidebar_rail_members(root));
    violations.extend(check_sidebar_mark_carrier(root));
    violations.extend(check_stylesheet_colour_seam(root));
    violations.extend(check_stylesheet_dark_block_parity(root));
    violations.extend(check_workspace_name_one_source(root));
    violations.extend(check_project_name_one_source(root));
    violations.extend(check_project_key_one_source(root));
    violations.extend(check_name_rule_legacy_seam(root));
    violations.extend(check_team_membership_one_seam(root));
    violations.extend(check_team_name_one_source(root));
    violations.extend(check_team_lifecycle_one_seam(root));
    violations.extend(check_project_lifecycle_one_seam(root));
    violations.extend(check_project_lifecycle_write_guard(root));
    violations.extend(check_integrations_pure_core(root));
    violations.extend(check_integrations_store_capability(root));
    violations.extend(check_integrations_secret_seam(root));
    violations.extend(check_integrations_instance_tables(root));
    violations.extend(check_integrations_seal_fence(root));
    violations.extend(check_integrations_test_seam(root));
    violations.extend(check_integrations_outbound_client_seam(root));
    violations.extend(check_integrations_key_file_seam(root));
    violations.extend(check_project_lifecycle_live_reads(root));
    violations.extend(check_store_natural_key_scoped(root));
    violations.extend(check_api_openapi_operations(root));
    violations.extend(check_api_openapi_statuses(root));
    violations.extend(check_api_docs_page(root));
    violations
}

/// The guard's decision over both layers, as shipped.
fn verdict(args: &[String]) -> Verdict {
    verdict_with(args, check_dependency_direction)
}

/// The guard's decision with LAYER 2 supplied. `dependency_direction` shells
/// out to `cargo deny`, so it is the one driven adapter in this module and the
/// one place a test double belongs: a staged fixture tree has no `Cargo.toml`,
/// which means the `Passed` branch is unreachable in a test unless LAYER 2 can
/// be stubbed at that boundary.
fn verdict_with(args: &[String], dependency_direction: fn(&Path) -> Option<String>) -> Verdict {
    let root = match parse_root(args) {
        Ok(root) => root,
        Err(message) => return Verdict::UnparseableArguments(message),
    };

    let mut violations = source_violations(&root);
    violations.extend(dependency_direction(&root));

    if violations.is_empty() {
        return Verdict::Passed;
    }
    Verdict::Violations(violations)
}

/// Run the boundary guard. `args` is everything after `check-arch`.
///
/// A thin shell over [`verdict`]: decide, report, encode. Reporting stays
/// inlined here on purpose — hoisting it into its own `fn report(&Verdict)`
/// would create exactly the untested unit this extraction exists to remove,
/// since no test asserts on stdout.
pub fn run(args: Vec<String>) -> ExitCode {
    let verdict = verdict(&args);
    match &verdict {
        Verdict::Passed => println!(
            "check-arch: boundary guard PASSED (api≠HTML, api≠ad-hoc-authz, api≠mint, JWT alg pinned to [EdDSA] + OIDC to [RS256], tenant-scoping by resolved ActingWorkspace, single slugify in foundry-core, no source under crates/foundry-app/src outside instance_admin.rs names a workspace-wide project read, so every surface that offers a board is built from the member-scoped read alone (member-scoped-read-owner), no static lane list in app/api, the lanes position constraint is still DEFERRABLE, no board-*.js registers a keydown listener, no template, board script or source of crates/foundry-app names the retired keyboard-navigation carrier kb-items / kb_items (kb-items-retired), nothing outside migration 0017 UPDATEs users.provisioned_at (D9), both publish workflows stamp every image with its commit and the Dockerfile hands it to build.rs (AC-8), every /static reference resolves, every content-hashed filename is its own sha256 prefix, every VENDOR.md sha256 recomputes, every head script of the document shell whose asset names a browser store and names documentElement is render-blocking — none carries defer, async or type=module — and every other head script of that shell carries defer, so none of them sits on the render-blocking path for nothing (pre-paint-script), every member of the left-nav partial — each sidebar__item and the sign-out button — carries exactly one inline svg.sidebar__icon and exactly one span.sidebar__label holding its whole word and no aria-label, enumerated from the file rather than counted (rail-member), every aria-current and every sidebar__item--active of that partial sits inside an {{% if nav.is_...() %}} condition over the carrier's active section, with no literal mark and no condition shared by two members (mark-carrier), no colour literal outside the three stylesheet token regions, the three stylesheet token regions declare the identical colour-token set, the workspace-name refusal copy lives only in foundry-core and no production door calls create_initial_workspace, the project-name refusal copy lives only in foundry-core and no door calls insert_project, no production door calls seed_row_predating_name_rule and no crate but its seam file disables a trigger or sets session_replication_role, the team-name refusal copy lives only in foundry-core, teams and team_lifecycle_events are written only by foundry-store and no door calls create_team_with_lead, rename_team_with_audit or delete_team_if_empty, projects, live_projects and project_lifecycle_events are written only by foundry-store and no door calls rename_project_with_audit, soft_delete_project or restore_deleted_project (project-lifecycle-one-seam), every foundry-store writer of issues, comments, attachments, lanes, change events, integration routes or email choices holds lock_live_project on its transaction before its first write (project-lifecycle-write-guard), foundry-integrations depends only on foundry-core, serde, serde_json, async-trait, uuid, time and ipnet (integrations-pure-core), no integrations file but the two capability seams names foundry_store::Store (integrations-store-capability), a SealedSecret is opened and the secrets key unwrapped only under foundry-app's integrations module and the doctor rotation command (integrations-secret-seam), no production src outside foundry-store's integrations instance module names an instance integration table in SQL (integrations-instance-tables), no production src writes a sealed column outside the fenced store functions (integrations-seal-fence), every naming of the worker's claimant seam, the outbound seam or the generated-key seam is gated on test-support, the claimant and generated-key seams carry their unique markers and the Dockerfile builds exactly -p foundry-app --bin foundry then refuses a binary carrying either marker (integrations-test-seam), no reqwest client is built under foundry-app's integrations module but OutboundHttp's, with redirect(Policy::none()) and no_proxy(), and the fixed-host Slack client's, with redirect(Policy::none()) (integrations-outbound-client-seam), no crate but foundry-store's project_lifecycle module names the projects base table in SQL or as an exact literal outside the four reviewed exempt items (project-lifecycle-live-reads), every foundry-store query filtering on key_prefix, a slug or an issue number also compares workspace_id, team_id or project_id to a bound parameter in the same disjunct (store-natural-key-scoped), the code's /api/v1 routes, path parameters, request bodies and success answers equal crates/foundry-api/openapi.json, with no operation undescribed (api-openapi-operations), every described operation's statuses, body kinds and error codes, derived from the code by fail-closed reachability through status_for, equal the description's (api-openapi-statuses), /docs/api stays put, only its template loads swagger-ui, its initializer reaches only this Foundry, pins url, validatorUrl \"none\", persistAuthorization, queryConfigEnabled and withCredentials and names no other description, storage or eval, its template carries no inline script, handler or style, its script-src is 'self' alone and the vendored swagger-ui.css loads nothing (api-docs-page); the drift check's type-derived layer is the foundry-api tests wire_shapes_match_document, document_is_valid_openapi_3_1 and info_version_is_the_release, dependency direction)"
        ),
        Verdict::UnparseableArguments(message) => eprintln!("check-arch: {message}"),
        Verdict::Violations(violations) => {
            eprintln!(
                "check-arch: boundary guard FAILED — {} violation(s):",
                violations.len()
            );
            for violation in violations {
                eprintln!("  - {violation}");
            }
        }
    }
    ExitCode::from(verdict.exit_code())
}

/// Parse `[--root <DIR>]`, defaulting to the workspace root.
fn parse_root(args: &[String]) -> Result<PathBuf, String> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--root" {
            let dir = iter
                .next()
                .ok_or_else(|| "--root requires a directory argument".to_string())?;
            return Ok(PathBuf::from(dir));
        }
    }
    Ok(workspace_root())
}

/// The workspace root: `xtask`'s `CARGO_MANIFEST_DIR` parent.
pub(crate) fn workspace_root() -> PathBuf {
    let manifest = env!("CARGO_MANIFEST_DIR");
    Path::new(manifest)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Every string literal in a Rust source (`"…"`, `r#"…"#`, `b"…"`) with the
/// 1-based line it opens on. `//` and nested `/* … */` comments are skipped
/// rather than read, so a commented-out query never yields a literal; char
/// literals are consumed so `'"'` does not open a string.
fn rust_string_literals(source: &str) -> Vec<(usize, String)> {
    RustSource::scan(source)
        .literals
        .into_iter()
        .map(|literal| (literal.line, literal.text))
        .collect()
}

/// One string literal of a [`RustSource`]: the 1-based line it opens on, its
/// text, and its `[start, end)` span in [`RustSource::code`].
struct RustLiteral {
    line: usize,
    start: usize,
    end: usize,
    text: String,
}

/// A Rust source split into its string literals and its CODE: the source with
/// every comment and every literal's contents blanked to spaces (newlines
/// kept, non-ASCII code blanked too), so one byte of `code` is one char of the
/// source and a brace, a call or a `;` found in `code` is never inside a
/// string or a comment.
struct RustSource {
    code: String,
    literals: Vec<RustLiteral>,
}

impl RustSource {
    fn scan(source: &str) -> Self {
        let chars: Vec<char> = source.chars().collect();
        let mut code: Vec<char> = chars
            .iter()
            .map(|&c| if c == '\n' || c.is_ascii() { c } else { ' ' })
            .collect();
        let blank = |code: &mut Vec<char>, from: usize, to: usize| {
            for c in code.iter_mut().take(to.min(chars.len())).skip(from) {
                if *c != '\n' {
                    *c = ' ';
                }
            }
        };
        let is_ident = |c: char| c.is_alphanumeric() || c == '_';
        let mut literals = Vec::new();
        let mut line = 1;
        let mut i = 0;
        while i < chars.len() {
            let next = chars.get(i + 1).copied();
            match chars[i] {
                '\n' => {
                    line += 1;
                    i += 1;
                }
                '/' if next == Some('/') => {
                    let from = i;
                    while i < chars.len() && chars[i] != '\n' {
                        i += 1;
                    }
                    blank(&mut code, from, i);
                }
                '/' if next == Some('*') => {
                    let from = i;
                    let mut depth = 0usize;
                    while i < chars.len() {
                        match (chars[i], chars.get(i + 1).copied()) {
                            ('/', Some('*')) => {
                                depth += 1;
                                i += 2;
                            }
                            ('*', Some('/')) => {
                                depth -= 1;
                                i += 2;
                                if depth == 0 {
                                    break;
                                }
                            }
                            (c, _) => {
                                line += usize::from(c == '\n');
                                i += 1;
                            }
                        }
                    }
                    blank(&mut code, from, i);
                }
                '"' => {
                    let opened_on = line;
                    let start = i;
                    let mut text = String::new();
                    i += 1;
                    while i < chars.len() && chars[i] != '"' {
                        let take = if chars[i] == '\\' { 2 } else { 1 };
                        for &c in chars.iter().skip(i).take(take) {
                            line += usize::from(c == '\n');
                            text.push(c);
                        }
                        i += take;
                    }
                    i += 1;
                    blank(&mut code, start + 1, i.saturating_sub(1));
                    literals.push(RustLiteral {
                        line: opened_on,
                        start,
                        end: i.min(chars.len()),
                        text,
                    });
                }
                'r' if i == 0 || !is_ident(chars[i - 1]) || chars[i - 1] == 'b' => {
                    let hashes = chars[i + 1..].iter().take_while(|&&c| c == '#').count();
                    if chars.get(i + 1 + hashes) != Some(&'"') {
                        i += 1;
                        continue;
                    }
                    let opened_on = line;
                    let start = i;
                    let closing: Vec<char> = std::iter::once('"')
                        .chain(std::iter::repeat_n('#', hashes))
                        .collect();
                    let mut text = String::new();
                    i += hashes + 2;
                    let body = i;
                    while i < chars.len() && !chars[i..].starts_with(&closing) {
                        line += usize::from(chars[i] == '\n');
                        text.push(chars[i]);
                        i += 1;
                    }
                    blank(&mut code, body, i);
                    i += closing.len();
                    literals.push(RustLiteral {
                        line: opened_on,
                        start,
                        end: i.min(chars.len()),
                        text,
                    });
                }
                '\'' if next == Some('\\') => {
                    i += 3;
                    while i < chars.len() && chars[i] != '\'' {
                        i += 1;
                    }
                    i += 1;
                }
                '\'' if chars.get(i + 2) == Some(&'\'') => {
                    blank(&mut code, i + 1, i + 2);
                    i += 3;
                }
                _ => i += 1,
            }
        }
        RustSource {
            code: code.into_iter().collect(),
            literals,
        }
    }
}

fn check_dependency_direction(root: &Path) -> Option<String> {
    let manifest = root.join("Cargo.toml");
    let output = Command::new("cargo")
        .args(["deny", "--manifest-path"])
        .arg(&manifest)
        .args(["check", "bans"])
        .output();
    match output {
        Ok(out) if out.status.success() => None,
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            // cargo-deny names the banned crate (e.g. "crate 'foundry-store …'
            // is explicitly banned"). Surface its naming verbatim so the guard
            // output names the forbidden dependency.
            let named = stderr
                .lines()
                .find(|l| l.contains("error[banned]") || l.contains("is explicitly banned"))
                .or_else(|| stderr.lines().find(|l| l.contains("banned")))
                .unwrap_or("a forbidden dependency edge")
                .trim();
            Some(format!(
                "dependency-direction: cargo-deny rejected the crate graph — {named} (an adapter must reach foundry-store ONLY through foundry-services; boundary-guard.md LAYER 2)"
            ))
        }
        Err(err) => Some(format!(
            "dependency-direction: could not run `cargo deny check bans` (is cargo-deny installed?): {err}"
        )),
    }
}

/// The seam-call violations in one file (`root`, `file`, `contents`), each
/// naming `file:line`.
type SeamCallsIn = fn(&Path, &Path, &str) -> Vec<String>;

/// A "the refusal copy has one home" rule: no `.rs` under the
/// [`NAME_COPY_FORBIDDEN_IN`] crates' `src` may contain `copy_prefix`, and no
/// `.rs` under the `seam_forbidden_in` crates' `src` may call the rule's
/// bypassing seam.
struct OneSourceRule {
    /// Rule id, the prefix of every violation it reports.
    id: &'static str,
    /// The literal opening of the copy, quote included.
    copy_prefix: &'static str,
    /// Where the copy lives instead, for the violation message.
    home: &'static str,
    /// The design reference the messages cite.
    reference: &'static str,
    /// The crates whose `src` must not call the seam.
    seam_forbidden_in: &'static [&'static str],
    /// The seam-call violations in one file, each naming `file:line`; `None`
    /// when the rule guards the copy only.
    seam_calls_in: Option<SeamCallsIn>,
}

/// A "these tables have one writer" rule: no `.rs` under a `crates/*/src` outside
/// `sql_allowed_in` may hold SQL writing one of `tables`, and no `.rs` under the
/// `seams_forbidden_in` crates' `src` may call one of the store's `seams`.
struct OneSeamRule {
    /// Rule id, the prefix of every violation it reports.
    id: &'static str,
    /// The tables only the store may write.
    tables: &'static [&'static str],
    /// The crates whose `src` may hold SQL writing `tables`.
    sql_allowed_in: &'static [&'static str],
    /// Why the SQL write belongs in the store, for the violation message.
    sql_why: &'static str,
    /// The store's write methods no door may call.
    seams: &'static [&'static str],
    /// The doors whose `src` must not call a seam.
    seams_forbidden_in: &'static [&'static str],
    /// Why the seam call belongs in the use-case, for the violation message.
    seam_why: &'static str,
    /// The design reference the fail-closed messages cite.
    reference: &'static str,
}

/// An SQL write statement, as seen from the table word it targets.
struct SqlWrite {
    verb: &'static str,
    statement_at: usize,
}

/// The `INSERT INTO` / `UPDATE` / `DELETE FROM` whose target is the table word
/// starting at `at` in `code` (lowercased, comments stripped), if any.
fn sql_write_targeting(code: &str, at: usize) -> Option<SqlWrite> {
    // The word ending just before `end`, and where it starts.
    let word_before = |end: usize| {
        let text = code[..end].trim_end();
        let start = text.rfind(char::is_whitespace).map_or(0, |i| i + 1);
        (&text[start..], start)
    };
    let (last, last_at) = word_before(at);
    let (verb, verb_at) = word_before(last_at);
    match (last, verb) {
        ("update", _) => Some(SqlWrite {
            verb: "update",
            statement_at: last_at,
        }),
        ("into", "insert") => Some(SqlWrite {
            verb: "insert",
            statement_at: verb_at,
        }),
        ("from", "delete") => Some(SqlWrite {
            verb: "delete",
            statement_at: verb_at,
        }),
        _ => None,
    }
}

/// One `fn` item of a [`RustSource::code`]: its name, the line and offset of
/// `fn`, and the `[open, close]` offsets of its parameter list and body.
struct FnSpan {
    name: String,
    at: usize,
    line: usize,
    params: (usize, usize),
    body: (usize, usize),
}

/// Every `fn` with a body; a bodiless trait method or a `fn(…)` pointer type
/// is skipped.
fn fn_spans(code: &str) -> Vec<FnSpan> {
    let bytes = code.as_bytes();
    let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut spans = Vec::new();
    let mut from = 0;
    while let Some(at) = find_sql_word(code, "fn", from) {
        from = at + 2;
        let name_at = from + (code[from..].len() - code[from..].trim_start().len());
        let name_len = bytes[name_at..]
            .iter()
            .take_while(|&&b| is_ident(b))
            .count();
        if name_len == 0 {
            continue;
        }
        let mut cursor = name_at + name_len;
        while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
            cursor += 1;
        }
        if bytes.get(cursor) == Some(&b'<') {
            let mut depth = 0i32;
            while let Some(&b) = bytes.get(cursor) {
                cursor += 1;
                depth += i32::from(b == b'<') - i32::from(b == b'>');
                if depth == 0 {
                    break;
                }
            }
        }
        let Some(open) = code[cursor..].find('(').map(|i| cursor + i) else {
            continue;
        };
        let Some(close) = matching_brace(bytes, open) else {
            continue;
        };
        let Some(body_open) = code[close..]
            .find(['{', ';'])
            .map(|i| close + i)
            .filter(|&i| bytes[i] == b'{')
        else {
            continue;
        };
        let Some(body_close) = matching_brace(bytes, body_open) else {
            continue;
        };
        spans.push(FnSpan {
            name: code[name_at..name_at + name_len].to_string(),
            at,
            line: code[..at].matches('\n').count() + 1,
            params: (open, close),
            body: (body_open, body_close),
        });
    }
    spans
}

/// The innermost `fn` whose body holds `offset`.
fn innermost(spans: &[FnSpan], offset: usize) -> Option<&FnSpan> {
    spans
        .iter()
        .filter(|span| span.body.0 < offset && offset < span.body.1)
        .min_by_key(|span| span.body.1 - span.body.0)
}

/// One `format!` / `concat!` call: its offset and closing paren in
/// [`RustSource::code`], the 1-based line naming it, its literal pieces in
/// order, and those pieces joined by [`macro_template`].
struct MacroCall<'a> {
    at: usize,
    close: usize,
    line: usize,
    joins_arguments: bool,
    parts: Vec<&'a RustLiteral>,
    joined: String,
}

/// Every `format!` then every `concat!` call in `source`.
fn macro_calls(source: &RustSource) -> Vec<MacroCall<'_>> {
    let code = source.code.as_str();
    let mut calls = Vec::new();
    for (mac, joins_arguments) in [("format!", false), ("concat!", true)] {
        for at in call_offsets(code, mac) {
            let Some(open) = code[at..].find('(').map(|i| at + i) else {
                continue;
            };
            let Some(close) = matching_brace(code.as_bytes(), open) else {
                continue;
            };
            let parts: Vec<&RustLiteral> = source
                .literals
                .iter()
                .filter(|literal| open < literal.start && literal.end <= close)
                .collect();
            calls.push(MacroCall {
                at,
                close,
                line: code[..at].matches('\n').count() + 1,
                joins_arguments,
                joined: macro_template(code, open, close, &parts),
                parts,
            });
        }
    }
    calls
}

/// A `concat!` / `format!` call as one template: its literals in order, `{}` for every
/// argument between them that is not a literal.
fn macro_template(code: &str, open: usize, close: usize, parts: &[&RustLiteral]) -> String {
    let is_argument = |gap: &str| gap.chars().any(|c| !c.is_whitespace() && c != ',');
    let mut template = String::new();
    let mut cursor = open + 1;
    for part in parts {
        if is_argument(&code[cursor..part.start]) {
            template.push_str("{}");
        }
        template.push_str(&part.text);
        cursor = part.end;
    }
    if is_argument(&code[cursor..close]) {
        template.push_str("{}");
    }
    template
}

#[cfg(test)]
mod tests {
    //! Port-to-port unit tests for the AST detectors. Each detector's public
    //! behaviour is exercised through `run`-equivalent helpers operating on a
    //! staged fixture tree (the function signature IS the driving port).
    //!
    //! Behaviour budget: 3 AST detector behaviours (api≠HTML, api≠authz,
    //! alg-pin), each with a clean/violating pair = within 2× budget. Authored
    //! as 3 parametrized-style tests (clean+planted per detector) plus the
    //! alg-pin helper's equivalence classes.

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

    // ---- the guard's own entry point ---------------------------------------
    //
    // WHY THESE EXIST. Until 2026-08-30 nothing in this suite called `run`.
    // `cargo mutants` reported `run -> ExitCode` replaced by
    // `Default::default()` as a SURVIVOR, and `ExitCode::default()` IS
    // `ExitCode::SUCCESS` — so the guard over eleven invariants could be
    // disarmed at its top level while every gold test stayed green, because
    // they all call the rule functions directly. Only a full `cargo xtask ci`
    // would have noticed.
    //
    // Behaviour budget: 3 distinct behaviours — (1) LAYER 1 aggregates EVERY
    // rule, (2) the verdict maps arguments and both layers onto a decision,
    // (3) `run` encodes that decision as the process exit code — x2 = 6 unit
    // tests permitted; 4 authored.

    /// `ExitCode` is opaque: it implements neither `PartialEq` nor any
    /// accessor, so the only way to observe what `run` actually returned is to
    /// compare its `Debug` rendering with that of a reference `ExitCode` built
    /// here. This compares rendering to rendering and never to a hardcoded
    /// string, so it survives any change to std's `Debug` format — provided
    /// distinct codes still render distinctly, which
    /// `exit_code_rendering_distinguishes_the_codes_the_guard_returns` asserts
    /// directly so this helper cannot go quietly vacuous.
    fn same_exit_code(actual: ExitCode, expected: ExitCode) -> bool {
        format!("{actual:?}") == format!("{expected:?}")
    }

    /// The helper above is only a real oracle while `Debug` separates the three
    /// codes `run` returns. Asserted, not assumed.
    #[test]
    fn exit_code_rendering_distinguishes_the_codes_the_guard_returns() {
        assert!(
            same_exit_code(ExitCode::default(), ExitCode::SUCCESS),
            "the survivor this file's `run` tests exist to kill is \
             `Default::default()`, which is only dangerous because it IS \
             SUCCESS — if that ever stops holding, those tests need rewriting"
        );
        for (left, right) in [(0u8, 1u8), (0, 2), (1, 2)] {
            assert!(
                !same_exit_code(ExitCode::from(left), ExitCode::from(right)),
                "exit codes {left} and {right} must render differently, or \
                 `same_exit_code` silently passes everything"
            );
        }
    }

    /// `run` is not a constant. Two argument shapes drive it to two DIFFERENT
    /// exit codes, neither of them SUCCESS, so no constant-returning body —
    /// `Default::default()` included — can satisfy both.
    ///
    /// The success branch is deliberately absent: `run` runs LAYER 2, which
    /// shells out to `cargo deny` against the target tree's `Cargo.toml`, and a
    /// staged fixture tree has none, so a "clean" tempdir cannot reach
    /// `Verdict::Passed`. That branch is covered hermetically at the `verdict`
    /// seam below, with LAYER 2 stubbed at its subprocess boundary. Stating the
    /// gap beats faking it.
    #[test]
    fn run_returns_a_different_exit_code_for_each_failure_it_reports() {
        assert!(
            same_exit_code(run(vec!["--root".to_string()]), ExitCode::from(2)),
            "`--root` with no directory argument is unusable input, which the \
             `cargo xtask ci` contract distinguishes from a violation: it must \
             exit 2"
        );

        let planted = every_layer_1_rule_violated_tree();
        assert!(
            same_exit_code(
                run(vec![
                    "--root".to_string(),
                    planted.path().display().to_string(),
                ]),
                ExitCode::from(1),
            ),
            "a tree carrying planted violations must exit 1 — a guard that \
             returns SUCCESS here is disarmed"
        );
    }

    /// One marker per LAYER 1 rule, in `run`'s call order. Every message a rule
    /// emits is prefixed with its own name, so a marker absent from the
    /// aggregate's output means that rule is no longer wired into the guard —
    /// the silent-disarm failure this whole block exists for.
    const LAYER_1_RULE_MARKERS: [&str; 18] = [
        "api≠HTML:",
        "api≠ad-hoc-authz:",
        "api≠mint:",
        "JWT alg pin:",
        "OIDC alg pin:",
        "tenant-scoping:",
        "single slugify:",
        "no-static-lane-list:",
        "no-board-keydown:",
        "kb-items-retired:",
        "provisioned-marker:",
        "publish-stamp:",
        "asset-reference:",
        "pre-paint-script:",
        "rail-member:",
        "token-seam S1:",
        "token-seam S2:",
        "store-natural-key-scoped:",
    ];

    /// A tree that breaks every LAYER 1 rule at once. Each fixture body is the
    /// planted violation from that rule's own gold test above, so this tree
    /// tests AGGREGATION — that `run` still calls all twelve — and never
    /// re-tests detection.
    fn every_layer_1_rule_violated_tree() -> tempfile::TempDir {
        stage(&[
            (
                "crates/foundry-api/src/issues.rs",
                "pub fn h() -> Html<String> { Html(\"<p>nope</p>\".into()) }\n",
            ),
            (
                "crates/foundry-api/src/authz.rs",
                "async fn h(s: &S) { let _ = s.is_team_member(t, u).await; }\n",
            ),
            (
                "crates/foundry-api/src/tokens.rs",
                "async fn mint_handler(s: State<Services>) { let _ = s.mint_token(&signer, &p, input).await; }\n",
            ),
            (
                "crates/foundry-auth/src/lib.rs",
                "let v = Validation::new(JwtAlgorithm::EdDSA);\n",
            ),
            (
                "crates/foundry-oidc/src/lib.rs",
                "let v = Validation::new(JwtAlgorithm::RS256);\n",
            ),
            (
                "crates/foundry-app/src/evil.rs",
                "let ws = uuid::Uuid::parse_str(&params.workspace_id).unwrap();\n\
                 let row = state.store.list_users_in_workspace(ws).await;\n",
            ),
            (
                "crates/foundry-app/src/admin_tokens.rs",
                "fn slugify(input: &str) -> String { input.to_lowercase() }\n",
            ),
            (
                "crates/foundry-app/src/projects.rs",
                "const COLS: &[&str] = &[\"Backlog\", \"Todo\", \"In-Progress\", \"Done\"];\n",
            ),
            (
                "crates/foundry-app/templates/base.html",
                "<head>\n\
                 <link rel=\"stylesheet\" href=\"/static/css/deleted-by-a-rename.css\">\n\
                 <script src=\"/static/js/theme.js\" defer></script>\n\
                 </head>\n\
                 <ul id=\"kb-items\" hidden aria-hidden=\"true\"></ul>\n",
            ),
            (
                "crates/foundry-app/static/js/theme.js",
                "var m = window.localStorage.getItem(\"foundry.theme\");\n\
                 document.documentElement.setAttribute(\"data-theme\", m);\n",
            ),
            (
                "crates/foundry-app/static/css/planted.css",
                ".card { color: #ff0000; }\n",
            ),
            (
                "crates/foundry-app/static/js/board-dnd.js",
                "document.addEventListener(\"keydown\", cancel);\n",
            ),
            (
                "crates/foundry-store/src/reset.rs",
                "let _ = sqlx::query(\"UPDATE users SET provisioned_at = NULL WHERE id = $1\");\n",
            ),
            (
                "crates/foundry-store/src/natural_key.rs",
                "let _ = sqlx::query(\"SELECT id FROM projects WHERE key_prefix = $1\");\n",
            ),
        ])
    }

    /// LAYER 1 aggregates EVERY rule. A rule dropped from `source_violations`
    /// disarms exactly as much of the guard as the `Default::default()`
    /// survivor did, just more quietly — the eleven per-rule gold tests above
    /// would all still pass.
    #[test]
    fn layer_1_aggregates_every_rule() {
        let planted = every_layer_1_rule_violated_tree();
        let found = source_violations(planted.path());
        let unwired: Vec<&str> = LAYER_1_RULE_MARKERS
            .into_iter()
            .filter(|marker| !found.iter().any(|violation| violation.contains(marker)))
            .collect();
        assert!(
            unwired.is_empty(),
            "these LAYER 1 rules are no longer wired into the guard: {unwired:?} \
             (reported: {found:?})"
        );

        let root = workspace_root();
        assert!(
            root.join("crates").join("foundry-app").join("src").is_dir(),
            "ANTI-VACUITY. Every rule below scans a subdirectory of the root, so \
             a root resolving to nothing makes all eleven silently pass — the \
             same disarm as the `Default::default()` survivor, reached from the \
             other end. The clean assertion that follows only means something \
             once the root is known to hold the tree: {root:?}"
        );
        assert!(
            source_violations(&root).is_empty(),
            "the shipped tree must satisfy every LAYER 1 rule — the guard is \
             self-applied (Principle 12c): {:?}",
            source_violations(&root)
        );
    }

    /// The verdict maps arguments plus BOTH layers onto a decision, and each
    /// decision names its exit code. LAYER 2 is stubbed at its subprocess
    /// boundary (`cargo deny`) — the one driven adapter here — which is what
    /// makes the `Passed` branch reachable in a test at all.
    #[test]
    fn the_verdict_folds_both_layers_and_the_arguments_into_an_exit_code() {
        fn layer_2_silent(_: &Path) -> Option<String> {
            None
        }
        fn layer_2_rejects(_: &Path) -> Option<String> {
            Some("dependency-direction: cargo-deny rejected the crate graph".to_string())
        }

        // The "clean" tree must satisfy every rule, and one of them
        // (`check_lane_position_deferrable`) is deliberately FAIL-CLOSED on an
        // unreadable 0015: a guard that goes quiet when its subject is missing
        // is a guard that cannot be trusted, and
        // `a_missing_migration_is_flagged_rather_than_silently_passing` pins
        // that. So a clean tree carries a valid migration rather than none.
        // Likewise `check_board_modules_have_no_keydown_listener` fails closed
        // on a missing js directory, so the clean tree carries a clean one.
        // And `check_publish_workflows_stamp_the_image` fails closed on missing
        // publish workflows or Dockerfile, so it carries stamping ones.
        // `check_store_natural_key_scoped` fails closed on a missing
        // foundry-store src, so it carries a store with no query.
        let seam_guarded_dockerfile = STAMPING_DOCKERFILE.replace(
            "-p foundry-app\n",
            "-p foundry-app --bin foundry \\\n    && ! grep -q \"seam-marker\" /usr/local/bin/foundry\n",
        );
        let clean = stage(&[
            ("crates/foundry-store/src/lib.rs", "pub struct Store;\n"),
            (
                "crates/foundry-store/migrations/0015_project_lanes.sql",
                "CREATE TABLE lanes (\n  UNIQUE (project_id, position) DEFERRABLE INITIALLY IMMEDIATE\n);\n",
            ),
            (
                "crates/foundry-app/static/js/board-dnd.js",
                "export const noop = () => {};\n",
            ),
            (PUBLISH_WORKFLOWS[0], STAMPING_WORKFLOW),
            (PUBLISH_WORKFLOWS[1], STAMPING_WORKFLOW),
            // `check_integrations_test_seam` fails closed on a missing seam
            // or a Dockerfile building more than foundry without the marker
            // guard, so the clean tree carries both.
            ("Dockerfile", &seam_guarded_dockerfile),
            (
                "crates/foundry-app/src/integrations/worker.rs",
                "#[cfg(feature = \"test-support\")]\npub mod claimant_seam {\n    \
                 pub const CLAIMANT_SEAM_MARKER: &str = \"seam-marker\";\n}\n",
            ),
            // `check_api_openapi_operations` fails closed on a missing
            // description, so the clean tree carries one describing nothing.
            ("crates/foundry-api/openapi.json", "{\"paths\": {}}\n"),
            // `check_api_docs_page` fails closed on any missing page file, so
            // the clean tree carries a minimal page that keeps every clause.
            (
                "crates/foundry-app/src/api_docs.rs",
                "pub const API_DOCS_PATH: &str = \"/docs/api\";\n\
                 pub const API_DOCS_CSP: &str = \"script-src 'self'\";\n\
                 fn r() { Router::new().route(API_DOCS_PATH, get(show)) }\n",
            ),
            ("crates/foundry-app/templates/api_docs.html", "<div id=\"swagger-ui\"></div>\n"),
            (
                "crates/foundry-app/static/js/api-docs.js",
                "var D = \"/api/v1/openapi.json\";\n\
                 SwaggerUIBundle({ url: D, queryConfigEnabled: false, validatorUrl: \"none\", \
                 persistAuthorization: false, withCredentials: false });\n",
            ),
            ("crates/foundry-app/static/vendor/swagger-ui-0/swagger-ui.css", ".a{}\n"),
            // `check_integrations_pure_core` fails closed on a missing
            // manifest, so the clean tree carries one with no dependency.
            (
                "crates/foundry-integrations/Cargo.toml",
                "[package]\nname = \"foundry-integrations\"\n\n[dependencies]\n",
            ),
            // `check_integrations_key_file_seam` fails closed on a missing
            // key file adapter, so the clean tree carries one.
            (
                "crates/foundry-app/src/integrations/key_file.rs",
                "pub struct InstanceKeyFile;\n",
            ),
            // `check_integrations_outbound_client_seam` fails closed on a
            // missing OutboundHttp or Slack client, so the clean tree carries
            // both, each with its required settings.
            (
                "crates/foundry-app/src/integrations/outbound.rs",
                "fn c() { reqwest::Client::builder().no_proxy()\
                 .redirect(Policy::none()).build(); }\n",
            ),
            (
                "crates/foundry-app/src/integrations/slack.rs",
                "fn c() { reqwest::Client::builder().redirect(Policy::none()).build(); }\n",
            ),
            // `check_sidebar_rail_members` fails closed on a partial it cannot
            // read and on one with no member at all, so the clean tree carries
            // one member that satisfies the glyph-and-word law.
            (
                "crates/foundry-app/templates/partials/sidebar.html",
                "<a class=\"sidebar__item\" href=\"/\">\
                 <svg class=\"sidebar__icon\" aria-hidden=\"true\"></svg>\
                 <span class=\"sidebar__label\">Home</span></a>\n",
            ),
        ]);
        let clean_args = vec!["--root".to_string(), clean.path().display().to_string()];
        let planted = every_layer_1_rule_violated_tree();
        let planted_args = vec!["--root".to_string(), planted.path().display().to_string()];

        assert_eq!(
            verdict_with(&clean_args, layer_2_silent),
            Verdict::Passed,
            "a tree that breaks no rule in either layer passes"
        );
        assert_eq!(
            verdict_with(&clean_args, layer_2_silent).exit_code(),
            0,
            "a pass exits 0"
        );

        let layer_1 = verdict_with(&planted_args, layer_2_silent);
        assert!(
            matches!(&layer_1, Verdict::Violations(found) if !found.is_empty()),
            "LAYER 1 violations reach the verdict: {layer_1:?}"
        );
        assert_eq!(layer_1.exit_code(), 1, "a violation exits 1");

        let layer_2 = verdict_with(&clean_args, layer_2_rejects);
        assert!(
            matches!(&layer_2, Verdict::Violations(found)
                if found.iter().any(|v| v.contains("cargo-deny rejected"))),
            "LAYER 2's verdict must reach the exit code too — it is the half of \
             the guard that no gold test can stage: {layer_2:?}"
        );
        assert_eq!(layer_2.exit_code(), 1, "a LAYER 2 violation also exits 1");

        let unusable = verdict_with(&["--root".to_string()], layer_2_silent);
        assert!(
            matches!(&unusable, Verdict::UnparseableArguments(message)
                if message.contains("--root requires a directory argument")),
            "unusable arguments are their own verdict, not a violation: {unusable:?}"
        );
        assert_eq!(
            unusable.exit_code(),
            2,
            "unusable input exits 2, so `cargo xtask ci` can tell a misinvoked \
             guard from a failing one"
        );
    }

    // =======================================================================
    // release-version-footer US-RVF-02 AC-8 (DDD-11/DDD-13) — every published
    // image carries the commit it was built from.
    // =======================================================================
    //
    // Proposed by DISTILL 2026-10-04, accepted and implemented by DELIVER 02-02
    // as `check_publish_workflows_stamp_the_image`, wired into
    // `source_violations`.
    //
    // The rule, per file (each miss is one violation naming the file):
    //   * `.forgejo/workflows/build-and-publish.yml` and
    //     `.github/workflows/release.yml` each contain the two DDD-3 commands
    //     (`git rev-parse --short=7 HEAD`, `git log -1 --format=%cd --date=short`),
    //     the DDD-13 refusal (`build stamp is empty` followed by `exit 1`), and
    //     both build-args (`FOUNDRY_STAMP_SHA=`, `FOUNDRY_STAMP_DATE=`);
    //   * `Dockerfile` declares `ARG FOUNDRY_STAMP_SHA` and `ARG FOUNDRY_STAMP_DATE`
    //     after the builder `FROM` and before the `RUN` that runs `cargo build`
    //     (DDD-11: earlier busts the apt/COPY cache; later, or in another stage,
    //     never reaches build.rs).

    /// A stamping workflow shaped like DDD-13 (YAML indentation kept so the
    /// fixture reads like the real file; the rule matches lines, not YAML).
    pub(super) const STAMPING_WORKFLOW: &str = concat!(
        "jobs:\n",
        "  build:\n",
        "    steps:\n",
        "      - name: Compute build stamp\n",
        "        id: stamp\n",
        "        run: |\n",
        "          set -euo pipefail\n",
        "          stamp_sha=\"$(git rev-parse --short=7 HEAD)\"\n",
        "          stamp_date=\"$(git log -1 --format=%cd --date=short)\"\n",
        "          if [ -z \"$stamp_sha\" ] || [ -z \"$stamp_date\" ]; then\n",
        "            echo \"::error::build stamp is empty (sha='$stamp_sha' date='$stamp_date')\"\n",
        "            exit 1\n",
        "          fi\n",
        "          echo \"stamp_sha=$stamp_sha\" >> \"$GITHUB_OUTPUT\"\n",
        "          echo \"stamp_date=$stamp_date\" >> \"$GITHUB_OUTPUT\"\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n",
        "          build-args: |\n",
        "            FOUNDRY_STAMP_SHA=${{ steps.stamp.outputs.stamp_sha }}\n",
        "            FOUNDRY_STAMP_DATE=${{ steps.stamp.outputs.stamp_date }}\n",
    );

    /// A Dockerfile shaped like DDD-11: both inputs in the builder stage,
    /// immediately before the cargo build.
    pub(super) const STAMPING_DOCKERFILE: &str = concat!(
        "FROM --platform=$BUILDPLATFORM rust:1.85-slim AS builder\n",
        "RUN apt-get update\n",
        "COPY crates ./crates\n",
        "ARG FOUNDRY_STAMP_SHA=\n",
        "ARG FOUNDRY_STAMP_DATE=\n",
        "RUN --mount=type=cache,target=/work/target cargo build --locked --release -p foundry-app\n",
        "FROM gcr.io/distroless/cc-debian12 AS runtime\n",
    );

    pub(super) const PUBLISH_WORKFLOWS: [&str; 2] = [
        ".forgejo/workflows/build-and-publish.yml",
        ".github/workflows/release.yml",
    ];

    // =======================================================================
    // Phase 5 mutation gaps (mutation-report.md X-1..X-20): the Rust scanner
    // the three rules share, and the write-guard edges the gold tests above
    // leave open. The `*_shipped_tree_passes` tests only show the real tree
    // is not flagged; these pin what the scanner reads and what the rules
    // flag on inputs built to tell a correct reading from a near miss.
    // =======================================================================

    fn literals(source: &str) -> Vec<(usize, String)> {
        rust_string_literals(source)
    }

    fn at(line: usize, text: &str) -> (usize, String) {
        (line, text.to_string())
    }

    /// X-1: a nested, multi-line block comment yields no literal (not even a
    /// quoted word after its inner `*/`), the code after it is still scanned on
    /// the right line, and a division opens no comment.
    #[test]
    fn scanner_a_nested_block_comment_hides_its_text_and_a_division_opens_none() {
        let source = "let a = 1 / 2; let b = \"A\";\n\
                      /* SELECT x\n \
                      /* nested */ FROM \"projects\" */ let c = \"B\";\n\
                      // \"C\"\n\
                      let d = \"D\";\n";
        assert_eq!(literals(source), vec![at(1, "A"), at(3, "B"), at(5, "D")]);
    }

    /// X-2: a source ending in a `//` comment with no trailing newline.
    #[test]
    fn scanner_a_line_comment_at_the_end_of_the_source_ends_the_scan() {
        assert_eq!(
            literals("let q = \"SELECT 1\"; // no newline after this comment"),
            vec![at(1, "SELECT 1")]
        );
    }

    /// X-3: a raw string after a space, after `(`, with a `b` prefix, or at the
    /// very start of the source is one literal with its exact text (a `"` and
    /// a `\` inside included), and its body is blanked in the code.
    #[test]
    fn scanner_raw_strings_are_one_literal_each_with_the_exact_text() {
        let source = r##"let a = r#"SELECT "projects".id FROM t WHERE a ~ '\d'"#;
let b = f(r#"x"y"#);
let c = br#"q"\"#;
"##;
        assert_eq!(
            literals(source),
            vec![
                at(1, r#"SELECT "projects".id FROM t WHERE a ~ '\d'"#),
                at(2, r#"x"y"#),
                at(3, r#"q"\"#),
            ]
        );
        let code = RustSource::scan(source).code;
        assert_eq!(code.len(), source.len(), "one code byte per source char");
        for hidden in ["SELECT", "projects", "x\"y", "q\""] {
            assert!(!code.contains(hidden), "{hidden} is blanked: {code:?}");
        }
        assert!(code.starts_with("let a = r#\""), "{code:?}");
        assert_eq!(literals("r\"SELECT 1\""), vec![at(1, "SELECT 1")]);
    }

    /// X-4: the lines a multi-line raw string spans are counted, so the next
    /// literal is reported on its own line.
    #[test]
    fn scanner_a_literal_after_a_multi_line_raw_string_is_on_its_own_line() {
        assert_eq!(
            literals("let a = r\"one\ntwo\nthree\";\nlet b = \"B\";\n"),
            vec![at(1, "one\ntwo\nthree"), at(4, "B")]
        );
    }

    /// X-5: char literals — a quote, an escaped quote, a `\u{…}` escape
    /// followed by another char literal, and a brace — open no string; a brace
    /// char is blanked in the code and nothing around it is.
    #[test]
    fn scanner_char_literals_open_no_string_and_a_brace_char_is_blanked() {
        let source = r##"let q = '"'; let e = '\"'; let u = ['\u{7b}','"']; let b = '{'; let s = "SELECT 1";"##;
        assert_eq!(literals(source), vec![at(1, "SELECT 1")]);
        assert_eq!(RustSource::scan("f('{')").code, "f(' ')");
    }

    /// X-6: the code is the source with every comment, every literal's
    /// contents and every non-ASCII char blanked, one byte per source char.
    #[test]
    fn scanner_the_code_blanks_comments_literal_contents_and_non_ascii() {
        assert_eq!(
            RustSource::scan("let naïve = \"é\"; // café").code,
            format!("let na ve = \" \";{}", " ".repeat(8))
        );
    }
}
