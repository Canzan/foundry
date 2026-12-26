//! check-arch rules: rail-member and mark-carrier of the left-nav partial.

use super::*;
use std::path::Path;

/// LAYER 1k — the rail-member law (nav-quick-actions T1 / L4, C2).
///
/// Every member of `templates/partials/sidebar.html` — each `a.sidebar__item`
/// and the sign-out button — carries EXACTLY ONE inline `svg.sidebar__icon` and
/// EXACTLY ONE `span.sidebar__label` holding its whole word, and carries no
/// `aria-label`.
///
/// WHY A GATE AND NOT A TYPE: the partial is text. A member with no word
/// compiles, renders and looks right at desk width, where the word is drawn
/// anyway. Folded, the stylesheet CLIPS the word instead of hiding it precisely
/// so each member's accessible name is computed from its own text — so a member
/// with no word is a silent icon for a screen-reader operator and a blank
/// sliver for a sighted one, and a second name channel (an `aria-label`, a
/// `<title>`, any text beside the word) drifts from the word the operator and
/// the oracle both read.
///
/// IT ENUMERATES, IT DOES NOT COUNT: the members come from the file, so the law
/// governs members added after this rule was written — the next destination is
/// checked without touching this function. An unreadable or memberless partial
/// is itself the violation: a law that holds over nothing passes for nothing.
pub(super) fn check_sidebar_rail_members(root: &Path) -> Vec<String> {
    let partial = root
        .join("crates")
        .join("foundry-app")
        .join("templates")
        .join("partials")
        .join("sidebar.html");
    let file = rel(root, &partial);
    let Ok(markup) = std::fs::read_to_string(&partial) else {
        return vec![format!(
            "rail-member: {file} cannot be read, so the glyph-and-word law holds over no member \
             at all. WHY: that is the same green as a rail of silent icons, reached from the \
             other end — the gate would pass a nav it never looked at. FIX: restore the sidebar \
             partial at that path, or point this rule at wherever the rail members now live."
        )];
    };

    let members = rail_members(&markup);
    if members.is_empty() {
        return vec![format!(
            "rail-member: {file} declares no rail member — no `<a>` carrying `sidebar__item` and \
             no sign-out `<button>`. WHY: every law below quantifies over the members found here, \
             so an empty set makes all of them pass while the operator is offered nothing. FIX: \
             if the rail moved, point this rule at its new owner; if the members were lost, \
             restore them."
        )];
    }

    let mut violations = Vec::new();
    for member in &members {
        let name = member_name(member);
        let glyphs = member.matches("<svg").count();
        let rail_glyphs = member.matches("class=\"sidebar__icon\"").count();
        if glyphs != 1 || rail_glyphs != 1 {
            violations.push(format!(
                "rail-member: {file} — {name} carries {glyphs} inline <svg>(s), {rail_glyphs} of \
                 them `class=\"sidebar__icon\"`, not exactly one of each. WHY: folded, the nav \
                 shows the glyph ALONE, so a member with none is an invisible gap in the rail \
                 and one with two is a double glyph the stylesheet sizes twice. FIX: give it \
                 exactly one inline `<svg class=\"sidebar__icon\" aria-hidden=\"true\" \
                 focusable=\"false\">`; copy the shape children of the Lucide icon verbatim, \
                 following `static/VENDOR.md`."
            ));
        }

        let words = labels(member);
        if words.len() != 1 || words.first().is_some_and(String::is_empty) {
            violations.push(format!(
                "rail-member: {file} — {name} carries {} `span.sidebar__label`(s) holding {words:?}, \
                 not exactly one non-empty word. WHY: the collapsed stylesheet clips that span \
                 instead of hiding it, so it is where the member's spoken name comes from in \
                 BOTH geometries; with none the member announces nothing, with two it announces \
                 itself twice. FIX: give it exactly one `<span class=\"sidebar__label\">` holding \
                 its whole word.",
                words.len()
            ));
        }

        if member.contains("aria-label") {
            violations.push(format!(
                "rail-member: {file} — {name} carries an `aria-label`. WHY: it is a second name \
                 channel beside the word, and the two drift — the operator hears one name and \
                 reads another, and the oracle reads the word. FIX: remove the `aria-label`; the \
                 word in `span.sidebar__label` is the one owner of the name."
            ));
        }

        let whole = collapsed(&strip_tags(member));
        if let [word] = words.as_slice() {
            if &whole != word {
                violations.push(format!(
                    "rail-member: {file} — {name} reads {whole:?} in total but only {word:?} \
                     inside its word, so it carries text outside `span.sidebar__label` (a \
                     `<title>` in the glyph, or a bare text node). WHY: the extra text node \
                     joins the computed name, and the member announces itself twice (\"Home \
                     Home\"). FIX: keep the word the member's only text and give the glyph no \
                     `<title>`."
                ));
            }
        }
    }
    violations
}

/// LAYER 1l — the mark-comes-from-the-carrier law (ui-nav-polish T1 / L1, C1).
///
/// In `templates/partials/sidebar.html` the current-page mark comes from the
/// carrier and from nowhere else: every `aria-current` and every
/// `sidebar__item--active` sits inside an `{% if nav.is_…() %}` condition, none
/// is written literally, and no two members share one condition.
///
/// WHY A GATE AND NOT A TYPE. `NavContext.active` is ONE field of a five-member
/// sum, so Rust already refuses a carrier that names two sections. What Rust
/// cannot see is the TEMPLATE: an `aria-current="page"` typed into a member
/// unconditionally marks that member on every page, and one condition reused on
/// two members marks both. Either emits the second or wrong mark the carrier
/// exists to exclude, and the operator then cannot tell where she is — or
/// believes she is somewhere she is not.
///
/// A PREDICATE CALL, NOT A FACT. The guard must be a method call on the carrier
/// (`nav.is_teams()`), which is what the active-section predicates are; the
/// rail's rights facts (`nav.is_workspace_admin`, `nav.is_instance_admin`) are
/// plain bool fields and read without parentheses. So a mark guarded by a rights
/// fact instead of by the page the operator is on is refused by the same rule:
/// the two questions are "where is she" and "what may she open", and only the
/// first one decides a mark.
///
/// IT ENUMERATES, IT DOES NOT COUNT, and it fails closed on a partial it cannot
/// read or one with no member at all — a law that holds over nothing passes for
/// nothing, which is the same green as a rail of unconditional marks reached
/// from the other end.
pub(super) fn check_sidebar_mark_carrier(root: &Path) -> Vec<String> {
    let partial = root
        .join("crates")
        .join("foundry-app")
        .join("templates")
        .join("partials")
        .join("sidebar.html");
    let file = rel(root, &partial);
    let Ok(markup) = std::fs::read_to_string(&partial) else {
        return vec![format!(
            "mark-carrier: {file} cannot be read, so the mark-comes-from-the-carrier law holds \
             over no member at all. WHY: that is the same green as a rail whose marks are typed \
             in by hand — the gate would pass a nav it never looked at. FIX: restore the sidebar \
             partial at that path, or point this rule at wherever the rail members now live."
        )];
    };

    let members = rail_members(&markup);
    if members.is_empty() {
        return vec![format!(
            "mark-carrier: {file} declares no rail member, so the law quantifies over an empty \
             set and passes while the operator is offered nothing to be marked. FIX: if the rail \
             moved, point this rule at its new owner; if the members were lost, restore them."
        )];
    }

    let mut violations = Vec::new();
    let mut owner: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    for member in &members {
        let name = member_name(member);
        let guards = carrier_guards(member);
        for marker in ["aria-current", "sidebar__item--active"] {
            for at in occurrences(member, marker) {
                if !guards.iter().any(|(body, _)| body.contains(&at)) {
                    violations.push(format!(
                        "mark-carrier: {file} — {name} carries `{marker}` outside any \
                         `{{% if nav.is_…() %}}` condition over the carrier's active section. \
                         WHY: a mark written literally, or guarded by a rights fact rather than \
                         by the page the operator is on, marks that member wherever it is \
                         rendered — so two members are marked at once, or she reads her place \
                         off a member that does not own the page she opened. FIX: wrap it in \
                         `{{% if nav.is_X() %}}`, where `is_X()` is the predicate of the \
                         `NavSection` variant this member owns, and let the handler of that page \
                         family name the variant."
                    ));
                }
            }
        }
        let mine: std::collections::BTreeSet<&str> =
            guards.iter().map(|(_, condition)| *condition).collect();
        if mine.len() > 1 {
            violations.push(format!(
                "mark-carrier: {file} — {name} is marked by {} different conditions ({mine:?}), \
                 not by one. WHY: the mark is ONE equality on ONE field, so a member marked by \
                 two predicates claims to own two page families and is drawn current on both. \
                 FIX: give the member the single predicate of the variant it owns.",
                mine.len()
            ));
        }
        for condition in mine {
            if let Some(previous) = owner.insert(condition.to_string(), name.clone()) {
                violations.push(format!(
                    "mark-carrier: {file} — {previous} and {name} are both marked by \
                     `{condition}`. WHY: the predicate says which ONE member owns the page the \
                     operator is on, so two members behind it are two marks on every page of \
                     that family, and the nav contradicts itself. FIX: give each member the \
                     predicate of its own `NavSection` variant, adding the variant and its \
                     predicate to `crates/foundry-app/src/nav.rs` if the page family has none."
                ));
            }
        }
    }
    violations
}

/// Every `{% if nav.is_…() %} … {% endif %}` run inside one member: the byte
/// range of its BODY — where a mark may sit — and the predicate that guards it.
///
/// A condition that is not a call (`nav.is_workspace_admin`, a rights fact) is
/// not a guard over the active section, so it is skipped rather than followed;
/// the scan then resumes INSIDE it, so a mark condition nested in a rights
/// condition is still seen.
fn carrier_guards(member: &str) -> Vec<(std::ops::Range<usize>, &str)> {
    const OPEN: &str = "{% if nav.";
    const CLOSE: &str = "{% endif %}";
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = member
        .get(from..)
        .and_then(|rest| rest.find(OPEN))
        .map(|at| from + at)
    {
        let Some(head_end) = member.get(at..).and_then(|rest| rest.find("%}")) else {
            break;
        };
        let body_start = at + head_end + 2;
        let condition = member
            .get(at + 2..at + head_end)
            .unwrap_or_default()
            .trim()
            .trim_start_matches("if ")
            .trim();
        if !condition.ends_with("()") {
            from = body_start;
            continue;
        }
        let Some(body_end) = member
            .get(body_start..)
            .and_then(|rest| rest.find(CLOSE))
            .map(|end| body_start + end)
        else {
            break;
        };
        found.push((body_start..body_end, condition));
        from = body_end;
    }
    found
}

/// Every byte index of `needle` in `haystack`, in order.
fn occurrences(haystack: &str, needle: &str) -> Vec<usize> {
    haystack.match_indices(needle).map(|(at, _)| at).collect()
}

/// Every member of the sidebar partial, as its own markup run: the `<a>`
/// elements carrying `sidebar__item`, then the sign-out `<button>`. Both are
/// authored unnested, so the first closing tag after an opening one closes it.
fn rail_members(markup: &str) -> Vec<String> {
    let mut members: Vec<String> = elements(markup, "<a ", "</a>")
        .into_iter()
        .filter(|element| element.contains("class=\"sidebar__item"))
        .collect();
    members.extend(elements(markup, "<button", "</button>"));
    members
}

/// Each non-overlapping `open ..= close` run of `markup`, in document order.
fn elements(markup: &str, open: &str, close: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = markup;
    while let Some(start) = rest.find(open) {
        let tail = &rest[start..];
        let Some(end) = tail.find(close) else {
            break;
        };
        found.push(tail[..end + close.len()].to_string());
        rest = &tail[end + close.len()..];
    }
    found
}

/// What the refusal calls the offending member: its own word when it has one,
/// else the page it opens, else the sign-out control.
fn member_name(member: &str) -> String {
    match labels(member).first() {
        Some(word) if !word.is_empty() => format!("the {word:?} member"),
        _ => match tag_attribute(member, "href") {
            Some(href) => format!("the member linking {href:?}"),
            None => "the sign-out control".to_string(),
        },
    }
}

/// The text of every `span.sidebar__label` of one member, whitespace collapsed
/// so a word authored across lines reads as the operator reads it.
fn labels(member: &str) -> Vec<String> {
    const OPEN: &str = "class=\"sidebar__label\">";
    let mut words = Vec::new();
    let mut rest = member;
    while let Some(at) = rest.find(OPEN) {
        let tail = &rest[at + OPEN.len()..];
        let Some(end) = tail.find("</span>") else {
            break;
        };
        words.push(collapsed(&strip_tags(&tail[..end])));
        rest = &tail[end..];
    }
    words
}

/// `markup` with every tag removed, which also removes the Askama `{% if %}`
/// conditions the partial writes INSIDE its tags.
fn strip_tags(markup: &str) -> String {
    let mut text = String::new();
    let mut inside_tag = false;
    for ch in markup.chars() {
        match ch {
            '<' => inside_tag = true,
            '>' => inside_tag = false,
            _ if !inside_tag => text.push(ch),
            _ => {}
        }
    }
    text
}

/// One text run, whitespace collapsed — the text as it is read, not as it is
/// indented.
fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
