//! check-arch rules: pre-paint-script: head scripts of the document shell.

use super::*;
use std::path::Path;

/// LAYER 1j — the pre-paint script law (nav-collapse-toggle T1 / L8,
/// ADR-NAV-COLLAPSE-001, ADR-NAV-ICON-RAIL-004).
///
/// The pre-paint family in `templates/base.html`'s head stamps the document
/// element from the operator's STORED choice before the browser is permitted to
/// paint: `theme.js` writes `data-theme`, `nav-collapse.js` writes
/// `data-nav-collapsed`. A plain external `<script>` in `<head>` is
/// render-blocking by specification, and that is the whole mechanism — the
/// browser blocks rather than paints, so the attribute is on `<html>` before the
/// body is painted. `defer`, `async` and `type="module"` each move the stamp
/// PAST the first paint, and each does it SILENTLY: every test that looks at the
/// settled page still passes while the operator sees the wrong theme, or the
/// wrong rail, flash on every single navigation.
///
/// ONE RULE, TWO ARMS, TOTAL OVER THE HEAD'S EXTERNAL SCRIPTS. A member of the
/// pre-paint family must carry NONE of the three; every other head script must
/// carry `defer`. So no head script shape is answered with silence, which a
/// contributor reads as permission: the deferred neighbours act on the settled
/// DOM (htmx, the board modules, the keyboard layer, csrf-upload, form-errors)
/// and a neighbour that quietly loses its `defer` sits on the render-blocking
/// path for nothing, delaying the paint the operator waits for.
///
/// MEMBERSHIP IS A NAMES TEST AND IT IS DERIVED, NOT ENUMERATED. The gate reads
/// what the asset NAMES in its comment-stripped source — a browser store and
/// `documentElement` — never when it touches them, which no source test can
/// decide. The strength this gives is one-sided and that is the side the promise
/// needs: no asset that names the pair is missed, in whatever idiom it spells
/// them, so a third pre-paint script added later is governed the moment the head
/// references it and the rule cannot be escaped by editing `base.html` alone.
/// The costs are stated rather than claimed away. It OVER-APPROXIMATES: an asset
/// that names the pair and touches it only on the settled DOM is refused, and
/// the refusal says so and leaves the choice of remedy to the contributor
/// (ADR-NAV-ICON-RAIL-004). It UNDER-APPROXIMATES where identifiers are built at
/// run time: such an asset reads as a non-member and is then required to defer,
/// which is wrong for it and LOUD. An inline script, a script added at run time,
/// and a head script whose asset this gate cannot read — a src outside
/// `/static/`, the driven port this layer is declared over — are not in its
/// input at all and get no verdict.
///
/// IT FAILS CLOSED ON BLINDNESS. A head that declares scripts and holds no
/// pre-paint script among them is reported, because that is what a parse which
/// stopped seeing the family looks like — and from then on the law would hold
/// over nothing.
pub(super) fn check_pre_paint_scripts_are_render_blocking(root: &Path) -> Vec<String> {
    let app = root.join("crates").join("foundry-app");
    let shell = app.join("templates").join("base.html");
    let Ok(markup) = std::fs::read_to_string(&shell) else {
        return Vec::new();
    };
    let label = rel(root, &shell);
    let stripped = strip_markup_comments(&markup);
    let Some(head) = head_region(&stripped) else {
        return vec![format!(
            "pre-paint-script: {label} declares no <head> region, so the pre-paint scripts that stamp the document from the operator's stored choice cannot be found at all — a shell whose head cannot be read is a shell whose render-blocking tags are unguarded, and the flash of the wrong theme or the wrong rail would return unseen (nav-collapse-toggle T1 / L8)"
        )];
    };

    let tags = head_script_tags(head);
    let mut violations = Vec::new();
    let mut pre_paint = 0usize;
    for (src, deferring) in &tags {
        let Some(asset) = src.strip_prefix("/static/") else {
            continue;
        };
        let Ok(source) = std::fs::read_to_string(app.join("static").join(asset)) else {
            continue;
        };
        if paints_stored_state_onto_the_document(&source) {
            pre_paint += 1;
            if !deferring.is_empty() {
                violations.push(refusal_for_a_script_that_names_the_pair(
                    &label, src, deferring,
                ));
            }
            continue;
        }
        if !deferring.iter().any(|attribute| attribute == "defer") {
            violations.push(refusal_for_a_neighbour_that_does_not_defer(
                &label, src, deferring,
            ));
        }
    }
    if pre_paint == 0 && !tags.is_empty() {
        violations.push(format!(
            "pre-paint-script: {label} declares {} head script(s) and NOT ONE of them reads stored state and stamps the document element. The shell carries at least the theme stamp and the nav-collapse stamp, so an empty pre-paint set means this rule is looking at the wrong thing and would hold over nothing — the flash of the wrong state could return with the gate green. Re-check the head parse and the two assets before trusting a PASSED line (nav-collapse-toggle T1 / L8)",
            tags.len()
        ));
    }
    violations
}

/// THE ONE REFUSAL TEXT for the single input class NAMES-THE-PAIR-AND-CARRIES-A-
/// DEFERRING-ATTRIBUTE (ADR-NAV-ICON-RAIL-004). The gate decides by names, so an
/// aliased true stamper and a settled-DOM neighbour that merely names the same
/// pair are INDISTINGUISHABLE in its input: one text, five clauses, and the
/// contributor — who knows which asset she wrote — picks the case. C1 names the
/// src and the attributes carried; C2 says the verdict came from the NAMES and
/// that source cannot show WHEN they are touched; C3 is the remedy for a true
/// stamper; C4 the two remedies for a settled-DOM neighbour; C5 the warning that
/// dropping the attributes instead would be accepted by this very gate with
/// nothing left to observe it. It never claims the asset was watched reading or
/// stamping — naming is all the gate establishes.
fn refusal_for_a_script_that_names_the_pair(label: &str, src: &str, carried: &[String]) -> String {
    let carried = carried.join(", ");
    format!(
        "pre-paint-script: {label} loads `{src}` with {carried}, and the gate decided that BY NAME: \
         the comment-stripped source of that asset NAMES a browser store (`localStorage` or \
         `sessionStorage`) and NAMES `documentElement`. Source cannot show WHEN it touches them, so \
         the gate cannot tell the two legitimate cases apart and you must pick the one that is true \
         of this asset. CASE ONE — it paints stored state onto the document element before the \
         first paint: remove {carried}, because a plain external <script> in <head> is \
         render-blocking by specification and that is the property this tag exists for; each of \
         `defer`, `async` and `type=\"module\"` moves the stamp past the first paint and brings back \
         the flash of the WRONG STATE on every navigation, silently, because every assertion that \
         looks at the settled page still passes. CASE TWO — it touches those names only on the \
         settled DOM: split the stored-state read into its own deferred asset so this one no longer \
         names both, or record a deliberate exception as a design decision with its reason. In CASE \
         TWO, do not drop {carried} to satisfy this refusal: a plain tag puts a script with nothing \
         to do before paint on the render-blocking path, and this gate would then accept it with \
         nothing left in the repository observing it (nav-collapse-toggle T1 / L8, \
         ADR-NAV-COLLAPSE-001, ADR-NAV-ICON-RAIL-004)"
    )
}

/// The refusal for the OTHER arm: a head script outside the pre-paint family
/// that does not carry `defer`. `defer` is the one loading mode that keeps a
/// settled-DOM script off the render-blocking path AND in document order, so
/// plain, `async` and `type="module"` are each refused for it and each is
/// answered with the same one remedy (ADR-NAV-ICON-RAIL-002 D10).
fn refusal_for_a_neighbour_that_does_not_defer(
    label: &str,
    src: &str,
    carried: &[String],
) -> String {
    let loading = if carried.is_empty() {
        "plain".to_string()
    } else {
        format!("with {}", carried.join(", "))
    };
    format!(
        "pre-paint-script: {label} loads `{src}` {loading}, and the comment-stripped source of that \
         asset does not name BOTH a browser store (`localStorage` or `sessionStorage`) and \
         `documentElement` — so the gate does not read it as a member of the pre-paint family, and \
         a script with nothing to do before the first paint must not sit on the render-blocking \
         path. Add `defer` to this tag: a plain external <script> in <head> is render-blocking by \
         specification and delays the paint the operator waits for, `async` may run before that \
         paint and in any order, and `type=\"module\"` is deferred but needs the module machinery \
         to say so. If this asset really does paint stored state onto the document element, it is \
         not a neighbour at all: it belongs in the pre-paint family, which this gate joins by the \
         NAMES in the asset's source — identifiers built at run time are invisible to it — and its \
         tag must then carry none of the three (nav-collapse-toggle T1 / L8, \
         ADR-NAV-ICON-RAIL-002)"
    )
}

/// `{# askama #}` and `<!-- HTML -->` comment bodies blanked, so a tag NAMED in
/// prose cannot be mistaken for a tag the shell declares. `base.html`'s own
/// comment above the theme tag writes `<script>` twice, in exactly the sentence
/// that explains why it must not defer.
pub(super) fn strip_markup_comments(markup: &str) -> String {
    let mut out = String::with_capacity(markup.len());
    let mut rest = markup;
    loop {
        let askama = rest.find("{#");
        let html = rest.find("<!--");
        let (start, close) = match (askama, html) {
            (Some(a), Some(h)) if a < h => (a, "#}"),
            (Some(_), Some(h)) => (h, "-->"),
            (Some(a), None) => (a, "#}"),
            (None, Some(h)) => (h, "-->"),
            (None, None) => {
                out.push_str(rest);
                return out;
            }
        };
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        match after.find(close) {
            Some(end) => {
                for ch in after[..end + close.len()].chars() {
                    out.push(if ch == '\n' { '\n' } else { ' ' });
                }
                rest = &after[end + close.len()..];
            }
            None => return out, // an unterminated comment hides nothing after it
        }
    }
}

/// The `<head>…</head>` slice of a comment-stripped document shell.
fn head_region(markup: &str) -> Option<&str> {
    let open = markup.find("<head")?;
    let start = open + markup[open..].find('>')? + 1;
    let end = markup[start..].find("</head>")? + start;
    Some(&markup[start..end])
}

/// Every `<script src=…>` the head declares, paired with the attributes that
/// would DEFER its execution past parsing. All three defeat the render-blocking
/// property, so all three are collected together — the same triple the browser
/// lane reads off the served markup.
fn head_script_tags(head: &str) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    let mut rest = head;
    while let Some(found) = rest.find("<script") {
        let after = &rest[found + "<script".len()..];
        let Some(close) = after.find('>') else {
            break;
        };
        let tag = &after[..close];
        rest = &after[close + 1..];
        let Some(src) = tag_attribute(tag, "src") else {
            continue;
        };
        let mut deferring = Vec::new();
        if has_bare_attribute(tag, "defer") {
            deferring.push("defer".to_string());
        }
        if has_bare_attribute(tag, "async") {
            deferring.push("async".to_string());
        }
        if tag_attribute(tag, "type").is_some_and(|value| value.eq_ignore_ascii_case("module")) {
            deferring.push("type=\"module\"".to_string());
        }
        out.push((src, deferring));
    }
    out
}

/// The value of `name="…"` (or `name='…'`) inside one tag's attribute text.
pub(super) fn tag_attribute(tag: &str, name: &str) -> Option<String> {
    let mut cursor = 0;
    while let Some(found) = tag[cursor..].find(name) {
        let at = cursor + found;
        cursor = at + name.len();
        let before_is_boundary = tag[..at]
            .chars()
            .next_back()
            .is_none_or(|ch| ch.is_whitespace());
        let after = tag[cursor..].trim_start();
        if !before_is_boundary || !after.starts_with('=') {
            continue;
        }
        let value = after[1..].trim_start();
        let quote = value.chars().next()?;
        if quote != '"' && quote != '\'' {
            continue;
        }
        let end = value[1..].find(quote)?;
        return Some(value[1..1 + end].to_string());
    }
    None
}

/// True when the tag carries `name` as a valueless attribute (`defer`,
/// `async`), including the `defer=""` spelling.
fn has_bare_attribute(tag: &str, name: &str) -> bool {
    let mut cursor = 0;
    while let Some(found) = tag[cursor..].find(name) {
        let at = cursor + found;
        cursor = at + name.len();
        let before_is_boundary = tag[..at]
            .chars()
            .next_back()
            .is_none_or(|ch| ch.is_whitespace());
        let after_is_boundary = tag[cursor..]
            .chars()
            .next()
            .is_none_or(|ch| ch.is_whitespace() || ch == '=' || ch == '/');
        if before_is_boundary && after_is_boundary {
            return true;
        }
    }
    false
}

/// True when an asset NAMES a browser store AND NAMES the document element —
/// the pair that makes a script pre-paint. The property is what the asset
/// REACHES FOR, so the test is over the NAMES and not over a spelling: a bracket
/// access, a local alias of the store or a stamp through an element reference
/// names the same two things as `localStorage.getItem` and
/// `documentElement.setAttribute`, and a classifier that decided the spelling
/// let each of those through with `defer` and the flash back with the gate green
/// (ADR-NAV-ICON-RAIL-003).
///
/// WHAT IT CANNOT DECIDE, kept out of the name of the thing: source cannot show
/// WHEN the asset touches what it names, so this is a one-sided test. It misses
/// no asset that names the pair, which is the direction the pre-paint promise
/// needs; it also recognises a settled-DOM neighbour that merely names the pair,
/// which the single refusal text answers by stating what it decided from; and an
/// asset that builds its identifiers at run time names nothing it can see.
///
/// Comments are stripped first, so the prose that explains the mechanism — in
/// this gate, in `base.html`, in the two assets themselves — cannot classify a
/// file that implements none of it.
fn paints_stored_state_onto_the_document(source: &str) -> bool {
    let code = strip_js_comments(source);
    let names_a_store = code.contains("localStorage") || code.contains("sessionStorage");
    let names_the_document_element = code.contains("documentElement");
    names_a_store && names_the_document_element
}

#[cfg(test)]
mod pre_paint_script_tests {
    //! THE PRE-PAINT LAW'S ORACLE — what a contributor who touches the head of
    //! the document shell is answered, and what she is answered it WITH.
    //!
    //! The driving port is the rule function over a staged tree, as everywhere
    //! else in this module: a contributor runs `cargo xtask check-arch` over a
    //! repository, and what she observes is the exit status plus, on refusal,
    //! one entry per refused script saying what failed, why it matters and how
    //! to fix it. The staged trees are the heads she cannot produce in the live
    //! repository without breaking it.
    //!
    //! THE LAW HAS TWO ARMS AND MUST BE TOTAL. A head script whose asset NAMES
    //! stored state and NAMES the document element must carry none of `defer`,
    //! `async`, `type="module"`; every other head script must carry `defer`.
    //! Every head script therefore gets exactly one verdict and exactly one
    //! message. A rule that answers "no verdict" for a shape is the defect this
    //! oracle exists to catch: the contributor reads silence as permission.
    //!
    //! MEMBERSHIP IS A NAMES TEST AND IT OVER-APPROXIMATES ON PURPOSE. No
    //! source test can decide WHEN an asset touches what it names, so a true
    //! stamper spelled through an alias and a settled-DOM neighbour that merely
    //! names the same pair are ONE INPUT CLASS. They get ONE refusal text, with
    //! the five clauses that let the contributor — not the gate — make the
    //! judgement only she can make. The oracle asserts that identity, because a
    //! gate that split the class would be guessing at an intent its input does
    //! not contain.
    //!
    //! WHAT THIS ORACLE DOES NOT CLAIM. It observes what the gate ANSWERS, not
    //! what a browser does: the paint-order reasoning behind the law lives in
    //! the design's model, and the served head is observed a second time, by
    //! the acceptance suite, against the same written table.
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;

    // ---- the assets the staged heads name --------------------------------

    /// A TRUE pre-paint stamper, spelled the way the two shipped ones are: it
    /// reads the operator's stored choice and stamps the document element.
    const PLAINLY_SPELLED_STAMPER: &str = "(function () {\n  \
         var v = window.localStorage.getItem(\"foundry.nav\");\n  \
         document.documentElement.setAttribute(\"data-nav-collapsed\", \"\");\n})();\n";

    /// A TRUE pre-paint stamper spelled in the idioms a narrow spelling test
    /// MISSES — the store reached through a LOCAL ALIAS, the document element
    /// held in an ELEMENT REFERENCE. It stamps the document from stored state
    /// exactly as the shipped pair does, and a search for
    /// `localStorage.getItem` or `documentElement.setAttribute` finds neither
    /// in it. Accepted with `defer`, it brings the flash back with the gate
    /// green, which is the hole this change closes.
    const ALIASED_STAMPER: &str = "(function () {\n  \
         var store = window.localStorage;\n  \
         var root = document.documentElement;\n  \
         var v = store.getItem(\"foundry.nav\");\n  \
         if (v) { root.setAttribute(\"data-nav-collapsed\", \"\"); }\n})();\n";

    /// A SETTLED-DOM asset that NAMES the very same pair and touches it only
    /// once the DOM is settled. From SOURCE it is the same shape as the aliased
    /// stamper above — nothing a source test can read tells the two apart — so
    /// the two are one input class and must be answered with one text.
    const SETTLED_DOM_NAMING_BOTH: &str = "document.addEventListener(\
         \"DOMContentLoaded\", function () {\n  \
         var store = window.localStorage;\n  \
         var root = document.documentElement;\n  \
         root.dataset.lastBoard = store.getItem(\"foundry.board\") || \"\";\n});\n";

    /// A neighbour that works on the settled document and reads NO stored
    /// state, so it is not a pre-paint script and `defer` on it is correct.
    const NON_STAMPING_NEIGHBOUR: &str = "(function () {\n  \
         document.documentElement.dataset.kbReady = \"1\";\n})();\n";

    /// Where a staged asset lives, from the `src` its tag carries.
    fn asset_path(src: &str) -> String {
        format!(
            "crates/foundry-app/static/{}",
            src.strip_prefix("/static/").expect("a /static/ src")
        )
    }

    fn stage(files: &[(String, String)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        for (rel_path, body) in files {
            let path = dir.path().join(rel_path);
            std::fs::create_dir_all(path.parent().unwrap()).expect("mkdir");
            std::fs::write(&path, body).expect("write fixture");
        }
        dir
    }

    /// A tree whose document shell declares exactly `tags` in its head, beside
    /// the assets they name. The head carries the kind of COMMENT the shipped
    /// shell carries — one that writes `<script>` in prose, in the sentence
    /// explaining why the pre-paint tags must not defer — so a parse that
    /// stopped stripping comments is caught here and not in production.
    fn stage_head(tags: &[String], assets: &[(&str, &str)]) -> tempfile::TempDir {
        let mut files = vec![(
            "crates/foundry-app/templates/base.html".to_string(),
            format!(
                "<!doctype html>\n<html>\n<head>\n\
                 {{# a plain external <script> in <head> is render-blocking #}}\n\
                 {}\n</head>\n<body></body>\n</html>\n",
                tags.join("\n")
            ),
        )];
        for (src, body) in assets {
            files.push((asset_path(src), (*body).to_string()));
        }
        stage(&files)
    }

    /// One head script tag, with whatever attributes it carries.
    fn tag(src: &str, attributes: &[&str]) -> String {
        if attributes.is_empty() {
            format!("<script src=\"{src}\"></script>")
        } else {
            format!("<script src=\"{src}\" {}></script>", attributes.join(" "))
        }
    }

    /// The gate's answer over a staged tree: the entries a contributor reads.
    fn answers(tree: &tempfile::TempDir) -> Vec<String> {
        check_pre_paint_scripts_are_render_blocking(tree.path())
    }

    /// The entries that name `src`. The gate's observable surface is ONE entry
    /// per refused script, so "exactly one verdict, exactly one message" is
    /// read here as the number of entries naming that script.
    fn entries_naming<'a>(found: &'a [String], src: &str) -> Vec<&'a String> {
        found.iter().filter(|entry| entry.contains(src)).collect()
    }

    /// The three attributes a head script can carry that defer its execution
    /// past parsing, each of which moves a pre-paint stamp past the first
    /// paint.
    const DEFERRING_ATTRIBUTES: [&str; 3] = ["defer", "async", "type=\"module\""];

    /// Wordings that CLAIM the gate observed what it cannot observe. The gate
    /// reads names out of source; it never watches the asset read and stamp.
    /// An entry that says otherwise sends a contributor looking for a
    /// behaviour the gate never measured.
    const OBSERVATION_CLAIMS: [&str; 4] = [
        "reads the operator's stored choice and stamps",
        "reads site storage and stamps",
        "observed to read",
        "was seen to stamp",
    ];

    /// The clauses of the ONE refusal text the names-both-and-defers class
    /// gets, each identified by the smallest machine-checkable part of its
    /// MEANING rather than by a sentence to copy — the wording stays the
    /// crafter's, the clause stays the contributor's. Returns the clauses the
    /// entry does not carry.
    fn clauses_missing_from(entry: &str, src: &str, attributes: &[&str]) -> Vec<&'static str> {
        let lower = entry.to_lowercase();
        let mut missing = Vec::new();
        if !(entry.contains(src)
            && attributes
                .iter()
                .all(|carried| lower.contains(&carried.to_lowercase())))
        {
            missing.push("C1 — the src and the attributes the tag carries");
        }
        if !(lower.contains("name")
            && (entry.contains("localStorage") || entry.contains("sessionStorage"))
            && entry.contains("documentElement")
            && lower.contains("when"))
        {
            missing.push(
                "C2 — that the gate decided BY NAME, the asset naming stored state and the \
                 document element, and that source cannot show WHEN it touches them",
            );
        }
        if !(lower.contains("remove") && lower.contains("render-blocking")) {
            missing.push(
                "C3 — case one: remove the attributes, a plain external script in the head being \
                 render-blocking by specification",
            );
        }
        if !(lower.contains("split") && lower.contains("exception")) {
            missing.push(
                "C4 — case two: split the stored-state read into its own deferred asset, or \
                 record a deliberate exception",
            );
        }
        if !(lower.contains("do not drop") && lower.contains("accept")) {
            missing.push(
                "C5 — the warning: do not drop the attributes to satisfy this refusal, because a \
                 plain tag puts a non-pre-paint script on the render-blocking path and this gate \
                 would then accept it",
            );
        }
        missing
    }

    /// True when the entry tells the contributor the one thing a refused
    /// neighbour needs to be told: add `defer`.
    fn tells_her_to_add_defer(entry: &str) -> bool {
        let plain = entry.replace('`', "").to_lowercase();
        plain.contains("add defer") || plain.contains("add the defer")
    }

    /// Assert one entry of the single refusal text the names-both class gets.
    fn assert_one_refusal_text(found: &[String], src: &str, attributes: &[&str], idiom: &str) {
        let entries = entries_naming(found, src);
        assert_eq!(
            entries.len(),
            1,
            "{idiom} carrying {attributes:?} must receive EXACTLY ONE entry naming `{src}`, and \
             it received {}. A shape with no entry is a shape the contributor reads as permitted, \
             and a shape with two entries tells her the gate holds two opinions about one tag. \
             All {} entry/entries: {found:?}",
            entries.len(),
            found.len()
        );
        let entry = entries[0];
        let missing = clauses_missing_from(entry, src, attributes);
        assert!(
            missing.is_empty(),
            "the refusal for {idiom} is missing {} of its five required clauses: {missing:?}. \
             This refusal is the only thing the contributor gets: the gate decided by NAME, so it \
             cannot know which of the two legitimate cases she is in, and each missing clause \
             either hides that or leaves her one of the two remedies short. Say all five. The \
             entry was:\n{entry}",
            missing.len()
        );
        let claimed: Vec<&&str> = OBSERVATION_CLAIMS
            .iter()
            .filter(|claim| entry.to_lowercase().contains(&claim.to_lowercase()))
            .collect();
        assert!(
            claimed.is_empty(),
            "the refusal for {idiom} claims an observation the gate never made: {claimed:?}. It \
             read NAMES out of comment-stripped source; it did not watch the asset read stored \
             state or stamp the document, and for a settled-DOM neighbour that claim is simply \
             false. Say the asset NAMES them. The entry was:\n{entry}"
        );
    }

    // ---- (a) the head this repository ships -------------------------------

    /// The shipped head, through the rule, over the REAL tree: two plain
    /// stampers above seven deferred neighbours, accepted. This is the arm that
    /// keeps the widened membership test honest — three of the shipped
    /// neighbours already name the document element, so a membership test
    /// widened carelessly refuses the head foundry ships and the contributor
    /// cannot run the gate at all.
    #[test]
    fn the_head_this_repository_ships_is_accepted() {
        let found = check_pre_paint_scripts_are_render_blocking(&workspace_root());
        assert!(
            found.is_empty(),
            "the gate refuses the head this repository SHIPS: {found:?}. Either the shell changed \
             without its scripts' loading being reconsidered, or the rule now refuses a \
             legitimate neighbour — several of them name the document element already, and one \
             added storage name would class a settled-DOM neighbour as a pre-paint script. A gate \
             that refuses the shipped tree is a gate nobody can run."
        );
    }

    /// THE PAIRED READING — the gate's half of it. The gate keeps its own parse
    /// of the head so it can CONTRADICT the acceptance suite; until something
    /// compared the two, "they are independent" was a claim with nothing behind
    /// it. Each side is compared with the same independently written table, so
    /// a reader that drifts fails on exactly the side that drifted. HONEST
    /// LIMIT: a drift that changes BOTH readers identically is not caught, and
    /// the two inputs differ by construction — template source here, served
    /// markup there — which is what makes the pairing worth having rather than
    /// a tautology.
    #[test]
    fn the_gate_reads_the_shipped_head_as_the_pre_paint_family_above_its_deferred_neighbours() {
        let shell = workspace_root()
            .join("crates")
            .join("foundry-app")
            .join("templates")
            .join("base.html");
        let markup = std::fs::read_to_string(&shell).expect("the document shell must be readable");
        let stripped = strip_markup_comments(&markup);
        let head = head_region(&stripped).expect("the shell must declare a head");
        let read = head_script_tags(head);

        let expected: Vec<(String, Vec<String>)> = [
            ("/static/js/theme.js", vec![]),
            ("/static/js/nav-collapse.js", vec![]),
            ("/static/vendor/htmx.min.js", vec!["defer"]),
            ("/static/js/board-dnd.js", vec!["defer"]),
            ("/static/js/board-lane-dnd.js", vec!["defer"]),
            ("/static/js/board-live.js", vec!["defer"]),
            // bulk-move-issues: board-select.js only reacts to clicks after
            // paint — the server already renders the move form, its hidden
            // tick boxes and the "0 selected" counter — so it defers with its
            // board neighbours and never sits on the render-blocking path.
            ("/static/js/board-select.js", vec!["defer"]),
            ("/static/js/csrf-upload.js", vec!["defer"]),
            ("/static/js/keyboard.js", vec!["defer"]),
            ("/static/js/form-errors.js", vec!["defer"]),
        ]
        .into_iter()
        .map(|(src, deferring)| {
            (
                src.to_string(),
                deferring.into_iter().map(str::to_string).collect(),
            )
        })
        .collect();

        assert_eq!(
            read, expected,
            "the gate reads a different head from the one both it and the acceptance suite were \
             written against. Either the shell changed — a script added, removed, reordered, or a \
             loading attribute altered — or this parse has drifted and no longer understands a \
             quoting form or an attribute it is shown. Both matter: the promise is kept by WHICH \
             scripts are plain and which defer, and a parse that mis-reads an attribute makes \
             every verdict about this head vacuous. If the shell genuinely changed, change the \
             table on BOTH sides and say in the head why the new script belongs where it is."
        );
    }

    /// A staged head in the shipped ARRANGEMENT is accepted, and the same head
    /// with the attribute planted is refused — so the acceptance above cannot
    /// be the silence of a rule that sees nothing.
    #[test]
    fn a_plain_pre_paint_tag_beside_deferred_neighbours_is_accepted() {
        let assets = [
            ("/static/js/nav-collapse.js", PLAINLY_SPELLED_STAMPER),
            ("/static/js/keyboard.js", NON_STAMPING_NEIGHBOUR),
        ];
        let clean = stage_head(
            &[
                tag("/static/js/nav-collapse.js", &[]),
                tag("/static/js/keyboard.js", &["defer"]),
            ],
            &assets,
        );
        let found = answers(&clean);
        assert!(
            found.is_empty(),
            "a pre-paint tag carrying none of the three attributes, beside a deferred neighbour \
             that reads no stored state, is the shape the promise asks for and must be accepted: \
             {found:?}"
        );
        let planted = stage_head(
            &[
                tag("/static/js/nav-collapse.js", &["defer"]),
                tag("/static/js/keyboard.js", &["defer"]),
            ],
            &assets,
        );
        assert_eq!(
            answers(&planted).len(),
            1,
            "the rule answers nothing when the pre-paint tag is deferred, so the acceptance above \
             proves nothing"
        );
    }

    // ---- (b), (c), (f) one input class, one refusal text ------------------

    /// A true stamper is refused whichever idiom it is spelled in and whichever
    /// deferring attribute it carries — and the settled-DOM neighbour that
    /// merely NAMES the same pair gets the very same refusal, because source
    /// cannot tell the two apart.
    #[test]
    fn a_script_that_names_stored_state_and_the_document_element_is_refused_with_one_text() {
        for (idiom, asset) in [
            ("a stamper spelled plainly", PLAINLY_SPELLED_STAMPER),
            (
                "a stamper spelled through an alias and an element reference",
                ALIASED_STAMPER,
            ),
            (
                "a settled-DOM neighbour that only NAMES the pair",
                SETTLED_DOM_NAMING_BOTH,
            ),
        ] {
            for attribute in DEFERRING_ATTRIBUTES {
                let src = "/static/js/nav-state.js";
                let tree = stage_head(
                    &[
                        tag(src, &[attribute]),
                        tag("/static/js/keyboard.js", &["defer"]),
                    ],
                    &[
                        (src, asset),
                        ("/static/js/keyboard.js", NON_STAMPING_NEIGHBOUR),
                    ],
                );
                assert_one_refusal_text(&answers(&tree), src, &[attribute], idiom);
            }
        }
    }

    /// ONE INPUT CLASS, ONE TEXT — asserted by comparing the texts. The gate
    /// decides by names alone, so the aliased true stamper and the settled-DOM
    /// neighbour are the same input: same src, same attribute, therefore the
    /// SAME entry, byte for byte. Two different texts would mean the gate had
    /// guessed which of the two intents the asset had, from a source that does
    /// not contain the answer — the class of defect this oracle exists to remove.
    #[test]
    fn the_same_refusal_text_serves_a_true_stamper_and_a_settled_dom_neighbour() {
        let src = "/static/js/nav-state.js";
        for attribute in DEFERRING_ATTRIBUTES {
            let refusal_for = |asset: &str| {
                let tree = stage_head(
                    &[
                        tag(src, &[attribute]),
                        tag("/static/js/keyboard.js", &["defer"]),
                    ],
                    &[
                        (src, asset),
                        ("/static/js/keyboard.js", NON_STAMPING_NEIGHBOUR),
                    ],
                );
                let found = answers(&tree);
                let entries = entries_naming(&found, src);
                assert_eq!(
                    entries.len(),
                    1,
                    "one entry must name `{src}` carrying {attribute}, not {}: {found:?}",
                    entries.len()
                );
                entries[0].clone()
            };
            let for_the_stamper = refusal_for(ALIASED_STAMPER);
            let for_the_neighbour = refusal_for(SETTLED_DOM_NAMING_BOTH);
            assert_eq!(
                for_the_stamper, for_the_neighbour,
                "the gate answers a true stamper and a settled-DOM neighbour with DIFFERENT texts \
                 for the same tag carrying {attribute}. Their sources name the same two things \
                 and differ only in WHEN they touch them, which no source test can read — so a \
                 difference here is the gate guessing at an intent its input does not contain, \
                 and half its guesses send the contributor the wrong way. One class, one text, \
                 five clauses, and she picks the case."
            );
        }
    }

    // ---- (g) the plain settled-DOM asset ----------------------------------

    /// THE HAZARD THIS GATE CARRIES RATHER THAN CLOSES, asserted rather than
    /// hoped for. The settled-DOM asset made PLAIN is ACCEPTED: it names the
    /// same pair as a true stamper, so refusing it would also refuse the two
    /// legitimate pre-paint scripts, and the gate cannot tell them apart. The
    /// refusal's own warning clause is what steers a contributor away from
    /// reaching this state, and this test records that the gate does not catch
    /// her if she ignores it — an accepted, unobserved state, not a passing
    /// check.
    #[test]
    fn the_settled_dom_neighbour_made_plain_is_accepted() {
        let src = "/static/js/last-board.js";
        let tree = stage_head(
            &[
                tag("/static/js/nav-collapse.js", &[]),
                tag(src, &[]),
                tag("/static/js/keyboard.js", &["defer"]),
            ],
            &[
                ("/static/js/nav-collapse.js", PLAINLY_SPELLED_STAMPER),
                (src, SETTLED_DOM_NAMING_BOTH),
                ("/static/js/keyboard.js", NON_STAMPING_NEIGHBOUR),
            ],
        );
        let found = answers(&tree);
        assert!(
            found.is_empty(),
            "the gate refuses a PLAIN head script whose asset names stored state and the document \
             element: {found:?}. It cannot: from source that asset is the same shape as the two \
             legitimate pre-paint scripts, so this refusal would refuse them too. The plain \
             settled-DOM script stays an accepted and unobserved hazard, guarded by the refusal's \
             warning clause and by a reviewer, and this test exists to say so plainly rather than \
             to pretend the gate catches it."
        );
    }

    // ---- (d) a neighbour that lost its defer ------------------------------

    /// A head in which ONE deferred neighbour has quietly lost its `defer` is
    /// refused and the neighbour is NAMED — not accepted because the other
    /// neighbours still defer. That weakness is exactly what the delivered
    /// oracle had, and it let a head script sit on the render-blocking path
    /// with nothing in the repository observing it.
    #[test]
    fn a_neighbour_that_quietly_lost_its_defer_is_refused_by_name() {
        let undeferred = "/static/js/board-live.js";
        let still_deferred = ["/static/js/keyboard.js", "/static/js/form-errors.js"];
        let mut tags = vec![tag("/static/js/nav-collapse.js", &[]), tag(undeferred, &[])];
        let mut assets = vec![
            ("/static/js/nav-collapse.js", PLAINLY_SPELLED_STAMPER),
            (undeferred, NON_STAMPING_NEIGHBOUR),
        ];
        for src in still_deferred {
            tags.push(tag(src, &["defer"]));
            assets.push((src, NON_STAMPING_NEIGHBOUR));
        }

        let found = answers(&stage_head(&tags, &assets));
        let entries = entries_naming(&found, undeferred);
        assert_eq!(
            entries.len(),
            1,
            "of {} head script(s), one neighbour lost its `defer` and the gate answered {} \
             entry/entries naming it. A head script that is not a pre-paint script and does not \
             defer sits on the render-blocking path, delaying the paint the operator waits for, \
             and it does so silently — every settled-page assertion still passes. It must be \
             refused by NAME, and the other neighbours still deferring must not earn it a pass. \
             All answers: {found:?}",
            tags.len(),
            entries.len()
        );
        assert!(
            tells_her_to_add_defer(entries[0]),
            "the entry names the undeferred neighbour but does not tell the contributor the one \
             thing she needs to be told — add `defer`. A refusal without its remedy sends her \
             guessing, and the guess that satisfies this gate fastest is deleting the tag. The \
             entry was:\n{}",
            entries[0]
        );
        for src in still_deferred {
            assert!(
                entries_naming(&found, src).is_empty(),
                "the gate also names `{src}`, which carries `defer` and is therefore correct as \
                 it stands. A refusal that sweeps up the compliant neighbours tells the \
                 contributor nothing about which tag to fix. All answers: {found:?}"
            );
        }
    }

    // ---- (e) a non-stamping script loaded async or as a module ------------

    /// A head script that stamps nothing from stored state and is loaded
    /// `async`, or as `type="module"`, is refused and told to add `defer` —
    /// instead of being answered nothing at all. "Defers" said nothing about
    /// either shape, so eight of the twenty-four shapes had no verdict, and a
    /// contributor reads no verdict as permission.
    #[test]
    fn a_non_stamping_head_script_loaded_async_or_as_a_module_is_told_to_add_defer() {
        for attribute in ["async", "type=\"module\""] {
            let src = "/static/js/board-live.js";
            let tree = stage_head(
                &[
                    tag("/static/js/nav-collapse.js", &[]),
                    tag(src, &[attribute]),
                ],
                &[
                    ("/static/js/nav-collapse.js", PLAINLY_SPELLED_STAMPER),
                    (src, NON_STAMPING_NEIGHBOUR),
                ],
            );
            let found = answers(&tree);
            let entries = entries_naming(&found, src);
            assert_eq!(
                entries.len(),
                1,
                "a non-stamping head script loaded with {attribute} received {} entry/entries. \
                 Neither shape is `defer`, and neither is safe: an `async` head script may run \
                 before the first paint and a module script runs after it, so the one loading the \
                 head promises is the one it must carry. Answering nothing leaves the contributor \
                 reading silence as permission. All answers: {found:?}",
                entries.len()
            );
            assert!(
                tells_her_to_add_defer(entries[0]),
                "the entry refuses {attribute} but does not tell the contributor to add `defer`, \
                 so she cannot tell whether the gate wants the attribute changed, the tag moved, \
                 or the script deleted. The entry was:\n{}",
                entries[0]
            );
        }
    }

    // ---- every shape gets exactly one verdict -----------------------------

    /// EXHAUSTIVE over the head-script shapes: three storage values (named in
    /// `localStorage`, in `sessionStorage`, named in neither) by the document
    /// element named or not, by the four loading modes (plain, `defer`,
    /// `async`, `type="module"`). Twenty-four shapes, one head, and every shape
    /// must come back with exactly one verdict and, when refused, exactly one
    /// message. The domain is closed and small, so it is enumerated rather than
    /// sampled; this crate vendors no property-test library and needs none for
    /// twenty-four members.
    ///
    /// The expected verdict is computed from the shape, never by asking the
    /// rule: a script that names BOTH must be plain, every other script must
    /// carry `defer`.
    #[test]
    fn every_head_script_shape_gets_exactly_one_verdict_and_one_message() {
        let storages = [
            ("names localStorage", Some("localStorage")),
            ("names sessionStorage", Some("sessionStorage")),
            ("names no store", None),
        ];
        let loadings: [(&str, Vec<&str>); 4] = [
            ("loaded plain", vec![]),
            ("loaded with defer", vec!["defer"]),
            ("loaded with async", vec!["async"]),
            ("loaded as a module", vec!["type=\"module\""]),
        ];

        let mut tags = Vec::new();
        let mut assets: Vec<(String, String)> = Vec::new();
        // (src, shape in words, expected verdict, the attributes it carries)
        let mut shapes: Vec<(String, String, Verdictish, Vec<&str>)> = Vec::new();
        for (storage_words, storage) in storages {
            for names_document_element in [true, false] {
                for (loading_words, attributes) in &loadings {
                    let index = shapes.len();
                    let src = format!("/static/js/shape-{index:02}.js");
                    let body = format!(
                        "(function () {{\n  {}\n  {}\n}})();\n",
                        match storage {
                            Some(store) => {
                                format!("var v = window.{store}.getItem(\"foundry.nav\");")
                            }
                            None => "var v = 0;".to_string(),
                        },
                        if names_document_element {
                            "document.documentElement.setAttribute(\"data-x\", \"1\");"
                        } else {
                            "var ready = true;"
                        }
                    );
                    let names_both = storage.is_some() && names_document_element;
                    let expected = match (names_both, attributes.is_empty()) {
                        (true, true) => Verdictish::Accepted,
                        (true, false) => Verdictish::RefusedAsAPrePaintScript,
                        (false, _) if attributes == &vec!["defer"] => Verdictish::Accepted,
                        (false, _) => Verdictish::RefusedForNotDeferring,
                    };
                    let words = format!(
                        "a head script that {storage_words}, {} the document element, \
                         {loading_words}",
                        if names_document_element {
                            "names"
                        } else {
                            "does not name"
                        }
                    );
                    tags.push(tag(&src, attributes));
                    assets.push((asset_path(&src), body));
                    shapes.push((src, words, expected, attributes.clone()));
                }
            }
        }
        assert_eq!(
            shapes.len(),
            24,
            "the sweep must visit all twenty-four shapes — three storage values by the document \
             element named or not by four loading modes — and it built {}",
            shapes.len()
        );

        let mut files = vec![(
            "crates/foundry-app/templates/base.html".to_string(),
            format!(
                "<!doctype html>\n<html>\n<head>\n\
                 {{# a plain external <script> in <head> is render-blocking #}}\n\
                 {}\n</head>\n<body></body>\n</html>\n",
                tags.join("\n")
            ),
        )];
        files.extend(assets);
        let found = answers(&stage(&files));

        let mut unanswered = Vec::new();
        let mut wrongly_refused = Vec::new();
        let mut doubly_answered = Vec::new();
        let mut wrong_kind = Vec::new();
        for (src, words, expected, attributes) in &shapes {
            let entries = entries_naming(&found, src);
            if entries.len() > 1 {
                doubly_answered.push(format!("{words} ({} entries)", entries.len()));
                continue;
            }
            match (expected, entries.first()) {
                (Verdictish::Accepted, Some(entry)) => {
                    wrongly_refused.push(format!("{words} — answered: {entry}"));
                }
                (Verdictish::Accepted, None) => {}
                (_, None) => unanswered.push(words.clone()),
                (Verdictish::RefusedAsAPrePaintScript, Some(entry)) => {
                    let missing = clauses_missing_from(entry, src, attributes);
                    if !missing.is_empty() {
                        wrong_kind.push(format!("{words} — clauses missing: {missing:?}"));
                    }
                }
                (Verdictish::RefusedForNotDeferring, Some(entry)) => {
                    if !tells_her_to_add_defer(entry) {
                        wrong_kind.push(format!("{words} — not told to add defer: {entry}"));
                    }
                }
            }
        }

        assert!(
            unanswered.is_empty(),
            "{} of the twenty-four head-script shapes got NO VERDICT: {unanswered:?}. A gate must \
             never answer nothing: the contributor reads silence as permission, and the shapes \
             with no verdict are precisely the ones nobody has thought about yet. Every head \
             script either stamps the document from stored state — and must then be plain — or it \
             does not, and must then carry `defer`.",
            unanswered.len()
        );
        assert!(
            wrongly_refused.is_empty(),
            "{} of the twenty-four shapes were refused although the head promises them: \
             {wrongly_refused:?}. A script that names both must be PLAIN and a script that does \
             not must carry `defer`; refusing either leaves the contributor unable to write a \
             correct head at all.",
            wrongly_refused.len()
        );
        assert!(
            doubly_answered.is_empty(),
            "{} of the twenty-four shapes received MORE THAN ONE message: {doubly_answered:?}. \
             One tag, one verdict, one message — two tell her the gate holds two opinions about \
             the same tag and leave her guessing which to act on.",
            doubly_answered.len()
        );
        assert!(
            wrong_kind.is_empty(),
            "{} of the twenty-four shapes were refused with the WRONG MESSAGE: {wrong_kind:?}. A \
             script refused for naming both needs all five clauses, because the gate cannot know \
             which of the two legitimate cases she is in; a script refused for not deferring needs \
             the one remedy that fixes it.",
            wrong_kind.len()
        );
    }

    /// What a shape is answered, computed from the shape rather than read off
    /// the rule.
    #[derive(Debug, PartialEq)]
    enum Verdictish {
        Accepted,
        RefusedAsAPrePaintScript,
        RefusedForNotDeferring,
    }

    // ---- membership is a names test, in every idiom ------------------------

    /// The segment kinds an asset can be built from, with what each one NAMES
    /// in comment-stripped source: a store, the document element, or neither.
    /// The two comment kinds name both IN PROSE and must therefore name
    /// nothing — the gate's own explanation of the mechanism must not classify
    /// a file that does not implement it.
    const SEGMENT_KINDS: [(&str, &str, bool, bool); 11] = [
        (
            "a direct getItem read",
            "var a = localStorage.getItem(\"foundry.nav\");",
            true,
            false,
        ),
        (
            "a bracket read of the store",
            "var b = window.localStorage[\"foundry.nav\"];",
            true,
            false,
        ),
        (
            "a local alias of the store",
            "var store = window.sessionStorage; var c = store.getItem(\"foundry.nav\");",
            true,
            false,
        ),
        (
            "a destructured read",
            "var { getItem } = window.localStorage; var d = getItem(\"foundry.nav\");",
            true,
            false,
        ),
        (
            "a direct stamp of the document element",
            "document.documentElement.setAttribute(\"data-x\", \"1\");",
            false,
            true,
        ),
        (
            "a stamp through an element reference",
            "var root = document.documentElement; root.setAttribute(\"data-x\", \"1\");",
            false,
            true,
        ),
        (
            "a dataset stamp",
            "document.documentElement.dataset.x = \"1\";",
            false,
            true,
        ),
        (
            "a settled-DOM line naming the document element",
            "document.addEventListener(\"DOMContentLoaded\", function () { \
             document.documentElement.classList.add(\"ready\"); });",
            false,
            true,
        ),
        (
            "a line comment mentioning both",
            "// localStorage.getItem and document.documentElement.setAttribute, explained",
            false,
            false,
        ),
        (
            "a block comment mentioning both",
            "/* localStorage and documentElement are named here only in prose */",
            false,
            false,
        ),
        ("a line naming neither", "var n = 0;", false, false),
    ];

    /// MEMBERSHIP IS A NAMES TEST, AND IT IS EXHAUSTIVELY OBSERVED over every
    /// asset built from one, two or three of the segment kinds above — 1463
    /// assets, every one of them declared with `defer` in one head, so the
    /// gate's answer for each is its membership verdict.
    ///
    /// The expected verdict is computed from the KINDS the asset was built
    /// from, never by calling the classifier: an asset is a member exactly when
    /// some code segment names a store and some code segment names the document
    /// element. That makes three facts observations rather than hopes: the
    /// alias-plus-element-reference idiom IS recognised, so no true stamp is
    /// missed whatever it is spelled like; the settled-DOM segment paired with
    /// a read IS recognised too, which is the deliberate over-approximation,
    /// refused loudly rather than accepted silently; and a mention in a comment
    /// alone is NOT recognised.
    ///
    /// LIMIT, stated rather than claimed away: the enumeration is total over
    /// its bound and therefore needs no seed and no shrinker, and this crate
    /// vendors neither. It visits one-segment assets before two and three, so
    /// the smallest failing asset is reported first.
    #[test]
    fn membership_follows_what_the_asset_names_in_every_idiom_and_ignores_its_comments() {
        let mut tags = Vec::new();
        let mut files: Vec<(String, String)> = Vec::new();
        let mut expected_members: BTreeSet<String> = BTreeSet::new();
        let mut words: BTreeMap<String, String> = BTreeMap::new();
        let mut sequences: Vec<Vec<usize>> = Vec::new();
        for first in 0..SEGMENT_KINDS.len() {
            sequences.push(vec![first]);
        }
        for first in 0..SEGMENT_KINDS.len() {
            for second in 0..SEGMENT_KINDS.len() {
                sequences.push(vec![first, second]);
            }
        }
        for first in 0..SEGMENT_KINDS.len() {
            for second in 0..SEGMENT_KINDS.len() {
                for third in 0..SEGMENT_KINDS.len() {
                    sequences.push(vec![first, second, third]);
                }
            }
        }

        for (index, sequence) in sequences.iter().enumerate() {
            let src = format!("/static/js/named-{index:04}.js");
            let body = sequence
                .iter()
                .map(|kind| format!("  {}\n", SEGMENT_KINDS[*kind].1))
                .collect::<String>();
            let names_a_store = sequence.iter().any(|kind| SEGMENT_KINDS[*kind].2);
            let names_the_document = sequence.iter().any(|kind| SEGMENT_KINDS[*kind].3);
            if names_a_store && names_the_document {
                expected_members.insert(src.clone());
            }
            words.insert(
                src.clone(),
                sequence
                    .iter()
                    .map(|kind| SEGMENT_KINDS[*kind].0)
                    .collect::<Vec<&str>>()
                    .join(" then "),
            );
            tags.push(tag(&src, &["defer"]));
            files.push((asset_path(&src), format!("(function () {{\n{body}}})();\n")));
        }

        // The three witnesses this law exists for must be IN the enumeration,
        // or it could lose them and stay green.
        let alias_and_element_reference = "a local alias of the store then a stamp through an \
                                           element reference";
        let settled_dom_and_a_read = "a settled-DOM line naming the document element then a \
                                      direct getItem read";
        let comment_only = "a line comment mentioning both";
        for (witness, must_be_a_member) in [
            (alias_and_element_reference, true),
            (settled_dom_and_a_read, true),
            (comment_only, false),
        ] {
            let built = words
                .iter()
                .find(|(_, description)| *description == witness)
                .map(|(src, _)| src.clone())
                .unwrap_or_else(|| {
                    panic!(
                        "the enumeration no longer builds the asset this law exists for: \
                         {witness}. Without it the law holds over a domain that excludes its own \
                         witness."
                    )
                });
            assert_eq!(
                expected_members.contains(&built),
                must_be_a_member,
                "the expected classification of `{witness}` is wrong in this test itself, so the \
                 comparison below would measure the test rather than the gate"
            );
        }

        let mut shell = vec![(
            "crates/foundry-app/templates/base.html".to_string(),
            format!(
                "<!doctype html>\n<html>\n<head>\n{}\n</head>\n<body></body>\n</html>\n",
                tags.join("\n")
            ),
        )];
        shell.extend(files);
        let found = answers(&stage(&shell));

        let refused: BTreeSet<String> = words
            .keys()
            .filter(|src| !entries_naming(&found, src).is_empty())
            .cloned()
            .collect();
        let missed: Vec<String> = expected_members
            .difference(&refused)
            .map(|src| words[src].clone())
            .collect();
        let over_reached: Vec<String> = refused
            .difference(&expected_members)
            .map(|src| words[src].clone())
            .collect();

        assert!(
            missed.is_empty(),
            "{} of the {} assets that NAME a store and the document element were accepted with \
             `defer`, so the gate does not recognise them: {missed:?}. Membership is what the \
             source NAMES, in whatever idiom it spells it — an asset read through an alias and \
             stamped through an element reference is a pre-paint script exactly as much as one \
             spelled `localStorage.getItem` and `documentElement.setAttribute`, and accepting it \
             deferred puts the stamp after the first paint with the gate green, which is the \
             flash this law exists to prevent.",
            missed.len(),
            expected_members.len()
        );
        assert!(
            over_reached.is_empty(),
            "{} of the {} assets were refused although they name a store or the document element \
             but NOT BOTH — or name them only in a comment: {over_reached:?}. The gate's own \
             prose explaining the mechanism names both, so a classifier that reads comments \
             classifies files that implement nothing, and a contributor refused for a sentence \
             she wrote cannot act on the refusal.",
            over_reached.len(),
            words.len()
        );
    }

    // ---- the fail-closed arm ----------------------------------------------

    /// A head that declares scripts and yields NO pre-paint script at all is
    /// reported, even though every tag in it is correctly deferred. The shell
    /// carries at least the theme stamp and the nav-collapse stamp, so an empty
    /// pre-paint set means the rule has stopped seeing the family it governs —
    /// and from then on it would hold over nothing, with the gate green.
    #[test]
    fn a_head_that_yields_no_pre_paint_script_at_all_is_reported() {
        let tree = stage_head(
            &[
                tag("/static/js/keyboard.js", &["defer"]),
                tag("/static/js/form-errors.js", &["defer"]),
            ],
            &[
                ("/static/js/keyboard.js", NON_STAMPING_NEIGHBOUR),
                ("/static/js/form-errors.js", NON_STAMPING_NEIGHBOUR),
            ],
        );
        let found = answers(&tree);
        assert_eq!(
            found.len(),
            1,
            "a head whose scripts are all correctly deferred and which holds NO pre-paint script \
             must still be reported exactly once — blindness is the one failure a rule cannot \
             report on itself. Answers: {found:?}"
        );
        assert!(
            found[0].contains("pre-paint-script:"),
            "the blindness report must be attributed to this rule, or a reader cannot tell which \
             layer stopped seeing its subject: {}",
            found[0]
        );
    }
}
