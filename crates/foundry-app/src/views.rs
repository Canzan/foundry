//! Askama view-models for the htmx web tier (Feature B / ADR-B01).
//!
//! These typed `#[derive(Template)]` structs are the rendering seam: handlers
//! materialize a fully-resolved view-model from the `foundry-services` data
//! (NEVER the DB directly — NFR-WEBB-BND-01) and hand it to Askama, which
//! compiles `templates/*.html` into the binary at build time. The render
//! contract is **selector-and-substring-identical** to the previous `format!`
//! markup (design/render-contract.md): same elements, CSS classes/ids,
//! `data-column` / `data-issue-key` markers, and literal copy;
//! incidental whitespace is free because the acceptance suite parses the DOM
//! via `scraper`.
//!
//! Askama auto-escapes `{{ … }}` for `.html` templates (matching the previous
//! `html_escape` calls), so view-model fields carry raw, un-escaped values.

use askama::Template;

/// The release this binary was built as — foundry-app's crate version, compiled
/// in (release-version-footer D2). The crates are bumped together at release, so
/// it equals the git tag without the build pipeline passing anything in.
/// `base.html` reads it by path, so no page struct carries a version field.
pub const RELEASE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The short id of the commit this binary was built from (`git rev-parse
/// --short=7 HEAD`, or the `FOUNDRY_STAMP_SHA` build-arg), stamped by `build.rs`
/// (release-version-footer DDD-7). A compile-time string that is printed, never
/// parsed; `unknown` when the build machine could not answer.
pub const BUILD_SHA: &str = env!("FOUNDRY_BUILD_SHA");

/// The commit date of that build (`git log -1 --format=%cd --date=short`, or the
/// `FOUNDRY_STAMP_DATE` build-arg) — the COMMIT's date, never the build time.
/// Printed, never parsed; `unknown` when nobody could answer.
pub const BUILD_DATE: &str = env!("FOUNDRY_BUILD_DATE");

/// What the footer says for a build field nobody could answer. The same word as
/// `build.rs`'s `UNKNOWN`, pinned equal by a unit test (DDD-5).
pub const BUILD_FIELD_UNKNOWN: &str = "unknown";

/// The site footer on every full page: the release, the commit date and — on
/// the element, not in the painted text — the commit id (DDD-8/DDD-9):
/// `<footer class="site-footer" data-commit="{sha}">Foundry v{version} · {date}</footer>`.
///
/// Every field is HTML-escaped by askama in `partials/site_footer.html`, so the
/// one `|safe` in `base.html` only ever passes this struct's escaped render
/// (DDD-10).
#[derive(Debug, Clone, Template)]
#[template(path = "partials/site_footer.html")]
pub struct SiteFooter<'a> {
    version: &'a str,
    sha: &'a str,
    date: &'a str,
}

impl<'a> SiteFooter<'a> {
    /// The footer for explicit field values — the pure seam the degraded and
    /// hostile examples drive. A blank `sha` or `date` reads as `unknown`, never
    /// as an empty attribute or a bare trailing separator. The version is not
    /// normalised: it is `CARGO_PKG_VERSION`, never blank, so `vunknown` cannot
    /// occur (AC-6).
    pub fn of(version: &'a str, sha: &'a str, date: &'a str) -> Self {
        Self {
            version,
            sha: answered_or_unknown(sha),
            date: answered_or_unknown(date),
        }
    }
}

/// The footer this binary renders: its release and its build stamp. `base.html`
/// calls it as `{{ crate::views::site_footer()|safe }}` (DDD-8, revised).
pub fn site_footer() -> SiteFooter<'static> {
    SiteFooter::of(RELEASE_VERSION, BUILD_SHA, BUILD_DATE)
}

/// A build field, trimmed, or `unknown` when blank: the renderer does not
/// assume its input is well-formed just because a machine wrote it.
fn answered_or_unknown(field: &str) -> &str {
    match field.trim() {
        "" => BUILD_FIELD_UNKNOWN,
        answered => answered,
    }
}

/// The project-create full page (US-R01). Extends `base.html`, which links the
/// vendored `/static` stylesheet + htmx script (US-B01/B02) — replacing
/// the previous bare-`<head>` `format!` markup (`projects.rs::render_create_form`).
/// The render contract is selector-and-substring-identical to the prior form:
/// `method="post"`, `action="/team/{slug}/projects"`, the hidden `_csrf` field,
/// the `name` + `key_prefix` required text inputs with their repopulated values,
/// and the optional `.error` paragraph. CSRF/sessions are csrf.rs invariants —
/// the template emits ONLY the hidden field (auto-escaped, matching the previous
/// `html_escape`).
#[derive(Debug, Clone, Template)]
#[template(path = "project_create.html")]
pub struct ProjectCreatePage {
    pub team_name: String,
    /// `/team/{slug}/projects` — the form POST action.
    pub action: String,
    /// The double-submit CSRF token, rendered into the hidden `_csrf` field.
    pub csrf: String,
    /// Conflict/validation copy shown in the `.error` slot; `None` on initial GET.
    pub error: Option<String>,
    /// Repopulated project-name input value (empty on initial GET).
    pub raw_name: String,
    /// Repopulated key-prefix input value (empty on initial GET).
    pub raw_key: String,
    /// navigation-bar-linear-ui (step 02-01): the shared sidebar carrier,
    /// assembled once per page via `NavContext::home_for`. `app_shell.html`
    /// injects `partials/sidebar.html`, which reads `nav.*`.
    pub nav: crate::nav::NavContext,
}

/// A SHARED bare error fragment (US-R01 / US-R03 / US-R05). Emits
/// `<div class="error" data-hx-fragment="{marker}">{message}</div>` — a BARE
/// fragment that MUST NOT extend `base.html` (extending it double-wraps the
/// htmx swap, NFR-WEBB-COMPAT-02 fragment-vs-full-page rule). The
/// `fragment_marker` is the byte-stable `data-hx-fragment` scraper marker
/// (`project-create-error`, `issue-create-error`, `attachment-upload-error`);
/// `message` is auto-escaped (matching the previous `html_escape`). Parameterized
/// so later steps reuse this ONE template instead of three per-surface copies.
#[derive(Debug, Clone, Template)]
#[template(path = "error_fragment.html")]
pub struct ErrorFragment {
    /// The byte-stable `data-hx-fragment` marker for this surface.
    pub fragment_marker: String,
    /// The user-facing error copy (auto-escaped).
    pub message: String,
}

/// The new-issue modal FRAGMENT (US-R02 / US-12). A BARE htmx fragment — it
/// MUST NOT extend `base.html` (htmx swaps it into the live page DOM; extending
/// base double-wraps the swap, NFR-WEBB-COMPAT-02). Renders the ONE shared
/// `partials/new_issue_modal.html` partial directly (the one-partial rule,
/// NFR-WEBB-MAINT-02) — the SAME partial the full-page fallback includes. The
/// render contract is selector-and-substring-identical to the previous
/// `keyboard.rs::render_modal_fragment` `format!`: `data-modal="new-issue"`,
/// `role="dialog"`, `aria-modal`, `method="post"` with the identical `action`,
/// the hidden `_csrf` field, and `input[name=title][autofocus]`. Fields are
/// auto-escaped (matching the previous `html_escape`).
#[derive(Debug, Clone, Template)]
#[template(
    source = r#"{% include "partials/new_issue_modal.html" %}"#,
    ext = "html"
)]
pub struct NewIssueModal {
    /// Project name shown in the modal header (auto-escaped).
    pub project_name: String,
    /// `/team/{slug}/project/{slug}/issues` — the form POST action.
    pub action: String,
    /// The double-submit CSRF token, rendered into the hidden `_csrf` field.
    pub csrf: String,
    /// The pre-filled description textarea (new-issue-dialog-description). Empty
    /// on a normal dialog open; bound by the SHARED `new_issue_modal.html`
    /// partial, so BOTH `NewIssueModal` and `NewIssueModalPage` must carry it.
    pub description: String,
}

/// The no-JS new-issue FULL-PAGE fallback (US-R02). Extends `base.html`, which
/// links the vendored content-hashed `/static` stylesheet (ADR-B03) + the
/// htmx script (US-B01/B02) — replacing the previous bare-`<head>`
/// `format!` markup (`keyboard.rs::render_modal_full_page`). It `{% include %}`s
/// the SAME `partials/new_issue_modal.html` partial the htmx fragment renders
/// (the one-partial rule, NFR-WEBB-MAINT-02), so a no-script submit posts to the
/// identical `action`, carries the identical `data-modal`/`role=dialog`/
/// `aria-modal`/`_csrf`/`input[name=title][autofocus]`. The included partial
/// resolves its `project_name`/`action`/`csrf` from these same-named fields.
#[derive(Debug, Clone, Template)]
#[template(path = "new_issue_modal_page.html")]
pub struct NewIssueModalPage {
    /// Project name shown in the modal header + page title (auto-escaped).
    pub project_name: String,
    /// `/team/{slug}/project/{slug}/issues` — the form POST action.
    pub action: String,
    /// The double-submit CSRF token, rendered into the hidden `_csrf` field.
    pub csrf: String,
    /// Team slug shown in the full-page `<h1>` header (auto-escaped).
    pub team_slug: String,
    /// The pre-filled description textarea (new-issue-dialog-description). Empty
    /// on a normal open; the `{% include %}`d `new_issue_modal.html` partial
    /// binds this same-named field, so the no-JS fallback must carry it too.
    pub description: String,
}

/// A single keyboard search result row. The `key` is the canonical
/// `{PREFIX}-{N}` issue key (e.g. `AUTH-4`) — both the `data-issue-key`
/// attribute and the visible `.key` span; `title` is the issue title shown in
/// the `.title` span. Both auto-escaped (matching the previous `html_escape`).
#[derive(Debug, Clone)]
pub struct SearchResultRow {
    pub key: String,
    pub title: String,
    /// `Some` ONLY on a pointer row: the issue is not on the board being
    /// searched any more, and `key` is the key it answers to now
    /// (bulk-move-issues K16). `None` is a row of this board's own issues,
    /// which renders byte-identically to what it always did.
    pub formerly: Option<FormerKeyPointer>,
}

/// What a pointer row adds to a search result: the key the searcher typed,
/// which the issue has LEFT, and the address it answers to now.
///
/// ONE optional field carries both, because neither is meaningful without the
/// other: a former key with no address reaches nothing, and an address with no
/// former key never tells the searcher this is the issue she was looking for.
#[derive(Debug, Clone)]
pub struct FormerKeyPointer {
    /// The key she searched for, e.g. `WEB-1`.
    pub former_key: String,
    /// The issue's address today, e.g. `/team/general/project/platform/issues/5`.
    pub address: String,
}

/// The keyboard `/`-search results FRAGMENT (US-K01 / US-12). A BARE fragment —
/// it MUST NOT extend `base.html` (it is swapped into the live page DOM;
/// extending base double-wraps the swap, NFR-WEBB-COMPAT-02). The constraint is
/// real, but nothing swaps this fragment today: `/` is unbound until slice 04. Renders `partials/search_results.html`. The render
/// contract is selector-and-substring-identical to the previous
/// `keyboard.rs::render_search_fragment` `format!`: the `ul.search-results`
/// wrapper with one `li.search-result[data-issue-key="{PREFIX}-{N}"]` per match
/// (each with its `.key` + `.title` spans), AND the empty
/// `ul.search-results[data-empty="true"]` no-match state. Fields are
/// auto-escaped (matching the previous `html_escape`).
#[derive(Debug, Clone, Template)]
#[template(path = "partials/search_results.html")]
pub struct SearchResults {
    pub items: Vec<SearchResultRow>,
}

/// A single keyboard-help shortcut entry. `key` is the shortcut key (the
/// `dt[data-shortcut]` attribute + the visible `<dt>` text); `label` is the
/// human description in the `<dd>`. Both auto-escaped.
#[derive(Debug, Clone)]
pub struct ShortcutEntry {
    pub key: String,
    pub label: String,
}

/// The keyboard-help overlay FRAGMENT (US-K02 / US-12). A BARE fragment — it
/// MUST NOT extend `base.html` (`keyboard.js` fetches it on `?` and assigns it
/// into `#kb-overlay-root`; extending base double-wraps the swap,
/// NFR-WEBB-COMPAT-02). Staying bare is also what lets the sidebar's no-JS link
/// serve this same markup as its own page (ADR-003). The fetch is on demand;
/// nothing caches it. Renders `partials/keyboard_help.html`. The render
/// contract is selector-and-substring-identical to the previous
/// `keyboard.rs::show_keyboard_help` `format!`:
/// `section.keyboard-help[role="dialog"][aria-label="Keyboard shortcuts"]` with
/// a `header>h2` "Keyboard shortcuts" heading and one
/// `dt[data-shortcut="{key}"]` then `dd` pair per shortcut. Fields are
/// auto-escaped (matching the previous `html_escape`).
#[derive(Debug, Clone, Template)]
#[template(path = "partials/keyboard_help.html")]
pub struct KeyboardHelp {
    pub entries: Vec<ShortcutEntry>,
    /// The ADR-006 selection instruction ("Tab to focus the board first, then
    /// j/k"), rendered as `p.kb-selection-instruction` after the shortcut list.
    /// Its copy is `keyboard.rs::SELECTION_INSTRUCTION` — the same table that owns
    /// `SHORTCUTS`, because it is part of what the help advertises. A field rather
    /// than template-literal prose for the same reason the shortcut labels are:
    /// the help's contents must not be able to drift from the server's own source
    /// of truth (BR-1).
    pub selection_instruction: String,
}

/// The SIGNED-IN page arm of `GET /keyboard-help` (ui-bare-pages
/// ADR-BARE-PAGES-002): the shortcut list inside the ordinary application
/// frame, with the rail, the workspace and the way back. It carries the SAME
/// two row fields as its two siblings, so all three renders come from the one
/// `partials/keyboard_shortcut_rows.html` owner, plus the nav carrier
/// `app_shell.html` injects.
#[derive(Debug, Clone, Template)]
#[template(path = "keyboard_help_app_page.html")]
pub struct KeyboardHelpAppPage {
    pub entries: Vec<ShortcutEntry>,
    pub selection_instruction: String,
    /// Assembled by `NavContext::home_for` with the SAME per-request token the
    /// handler minted, so the rail footer's sign-out form is cookie-matched.
    pub nav: crate::nav::NavContext,
}

/// The SIGNED-OUT page arm of `GET /keyboard-help` (ui-bare-pages ADR-002) — the framed
/// document a top-level navigation lands on. A SIBLING of [`KeyboardHelp`],
/// carrying the identical two fields, because both arms render the ONE
/// `partials/keyboard_shortcut_rows.html` row owner: neither arm holds a copy
/// of the row shape, so the two can never advertise different keys. It extends
/// `card_page.html` (not the dialog container) — a page is not a dialog, and a
/// `role="dialog"` on a whole document is what including the overlay partial
/// here would produce.
#[derive(Debug, Clone, Template)]
#[template(path = "keyboard_help_page.html")]
pub struct KeyboardHelpPage {
    pub entries: Vec<ShortcutEntry>,
    /// `keyboard.rs::SELECTION_INSTRUCTION`, rendered by the shared rows
    /// partial as `p.kb-selection-instruction` below the list — the same copy,
    /// from the same owner, as the overlay's.
    pub selection_instruction: String,
}

/// The state-change chip FRAGMENT (US-R03). A BARE htmx fragment — it MUST NOT
/// extend `base.html` (htmx swaps it into the live board DOM; extending base
/// double-wraps the swap, NFR-WEBB-COMPAT-02). Renders the `partials/state_chip.html`
/// partial directly. The render contract is selector-and-substring-identical to
/// the previous `issues.rs::submit_state_change` `format!`:
/// `<span class="state" data-state="{normalized}">{normalized}</span>`, where
/// `normalized` is the underscore-normalized state value (e.g. `in_progress`).
/// The field is auto-escaped (matching the previous output — the normalized
/// value is byte-stable and carries no markup-significant characters).
#[derive(Debug, Clone, Template)]
#[template(path = "partials/state_chip.html")]
pub struct StateChip {
    /// The underscore-normalized state value (`in_progress`, `done`, …) — the
    /// `data-state` marker AND the visible chip text (auto-escaped).
    pub normalized: String,
}

/// A single issue card. One definition, included by every board column that
/// has cards (the one-partial rule, NFR-WEBB-MAINT-02).
#[derive(Debug, Clone)]
pub struct IssueCard {
    /// Canonical `{PREFIX}-{N}` key (e.g. `AUTH-2`).
    pub key: String,
    /// The issue's per-project number — the value its bulk-move tick box
    /// submits (`input[name="issue"]`). The number, not the key: the move form
    /// names issues of ONE board, and the number is what the store resolves
    /// them by.
    pub number: i32,
    pub title: String,
    /// `GET …/issues/{n}/edit` — the card's `hx-get` to open the edit dialog
    /// (issue-edit-dialog, R1). The card targets `#modal-root` so a click
    /// swaps the pre-filled dialog in.
    pub edit_url: String,
    /// `POST …/issues/{n}/state` — the endpoint the DnD drop handler
    /// (`board-dnd.js`, issue-status-move slice 02) posts the target column's
    /// slug to. Rendered as `data-state-url` so the client script can read it
    /// off the dragged card without a server round-trip.
    pub state_url: String,
}

/// The issue-edit dialog FRAGMENT (issue-edit-dialog). A BARE htmx fragment — it
/// MUST NOT extend `base.html` (htmx swaps it into `#modal-root`; extending base
/// double-wraps the swap, NFR-WEBB-COMPAT-02). Mirrors `NewIssueModal` (reuses
/// the board-new-issue `.modal`/`.modal-dialog` styling) plus a pre-filled
/// description `<textarea>`. Carries `method="post"`/`action` for the no-JS
/// fallback AND `hx-post` to the save endpoint targeting `#modal-root`. Fields
/// are auto-escaped (safe pre-fill of user-entered title/description).
#[derive(Debug, Clone, Template)]
#[template(path = "partials/issue_edit_modal.html")]
pub struct IssueEditModal {
    /// `/team/{slug}/project/{slug}/issues/{n}/edit` — the save POST action.
    pub action: String,
    /// The double-submit CSRF token, rendered into the hidden `_csrf` field.
    pub csrf: String,
    /// The issue key shown in the dialog header (e.g. `GEN-1`).
    pub key: String,
    /// The current title, pre-filled into the title input (auto-escaped).
    pub title: String,
    /// The current markdown description, pre-filled into the textarea
    /// (auto-escaped).
    pub description: String,
    /// The issue's current state slug — the status `<select>` pre-selects the
    /// matching option (issue-status-move slice 01).
    pub selected_state: String,
    /// The project's lanes in board order (board-lane-management D8) — the
    /// Status `<select>` renders one option per lane row, never a static list.
    pub lanes: Vec<foundry_services::BoardLane>,
    /// `GET …/issues/{n}` — the full issue-detail page. Rendered as an explicit
    /// "open full page" link in the dialog (issue-change-history ADR-002 §1): the
    /// board card itself no longer navigates, so this is the recipient's route
    /// from the quick-edit dialog to the full view.
    pub detail_url: String,
    /// `GET …/issues/{n}/delete` — the confirm-dialog route the dialog's Delete
    /// control opens (issue-card-delete D5, ADR-ISSUE-DELETE-002). Carried the
    /// same way `detail_url` is; the control that reads it renders OUTSIDE the
    /// edit `<form>` (adr-modal-close-001 D-12) so it can never submit the edit.
    pub delete_url: String,
}

/// The lane-delete confirm dialog FRAGMENT (board-lane-management US-BLM-03/04,
/// component-boundaries.md §4). A BARE htmx fragment swapped into `#modal-root`
/// — MUST NOT extend `base.html`. Scraper markers pinned by DESIGN:
/// `[data-modal="delete-lane"]`, `[data-lane]`, `[data-lane-count]`,
/// `select[name="destination"]` (survivors in board order, leftmost
/// preselected), `button[name="fate"][value="move"|"delete"]`,
/// `[data-action="close-modal"]` (BR-4: attribute-only close, no new
/// listener), `[data-error-slot]` (form-errors.js contract).
#[derive(Debug, Clone, Template)]
#[template(path = "partials/delete_lane_modal.html")]
pub struct DeleteLaneModal {
    /// `/team/{slug}/project/{slug}/lanes/{slug}/delete` — the confirm POST.
    pub action: String,
    /// The double-submit CSRF token, rendered into the hidden `_csrf` field
    /// (the confirm POST is the mutating leg; the dialog GET carries none).
    pub csrf: String,
    /// The dying lane's immutable slug identity (D9).
    pub lane_slug: String,
    /// The dying lane's display label (auto-escaped).
    pub lane_label: String,
    /// LIVE advisory card count (the fate binds at confirm time — D7).
    pub card_count: i64,
    /// Surviving lanes in board order; `[0]` is the picker preselect.
    pub survivors: Vec<foundry_services::BoardLane>,
}

/// The issue-delete confirm dialog FRAGMENT (issue-card-delete, feature-delta
/// DDD-5/DDD-6, `adr-issue-delete-002`). A BARE htmx fragment swapped into
/// `#modal-root` — MUST NOT extend `base.html`. Same destructive frame as
/// [`DeleteLaneModal`]: `[data-modal="delete-issue"]` root, the declarative
/// `[data-action="close-modal"]` trigger as the ONLY close affordance (BR-4),
/// the hidden `_csrf` field on the confirm POST, `[data-error-slot]` for the
/// refusal fragment, and the shipped "This cannot be undone." sentence.
///
/// The two counts are COPY, read once at dialog-GET time (D13) — the confirm
/// binds whatever exists when it is submitted, so they are never a
/// precondition. The SAME field names are carried by
/// [`IssueDeleteModalPage`], which `{% include %}`s this partial.
#[derive(Debug, Clone, Template)]
#[template(path = "partials/delete_issue_modal.html")]
pub struct IssueDeleteModal {
    /// EMPTY on this carrier, and that is what selects the popup's close
    /// control: the partial renders the shipped
    /// `[data-action="close-modal"]` button, whose mechanism —
    /// `keyboard.js::closeModal()` emptying `#modal-root` — is exactly right
    /// here, because this fragment IS what `#modal-root` is holding. See
    /// [`IssueDeleteModalPage::close_href`] for why the page carrier cannot
    /// use it.
    pub close_href: String,
    /// `/team/{slug}/project/{slug}/issues/{n}/delete` — the confirm POST.
    pub action: String,
    /// The double-submit CSRF token, rendered into the hidden `_csrf` field.
    pub csrf: String,
    /// The issue key the dialog names (e.g. `AUTH-42`), so she knows what she
    /// is deleting. Auto-escaped.
    pub key: String,
    /// Advisory count of comments that go with the issue.
    pub comment_count: i64,
    /// Advisory count of attachments that go with the issue.
    pub attachment_count: i64,
}

/// The issue-delete confirm FULL PAGE (issue-card-delete, ADR-ISSUE-DELETE-002)
/// — the carrier for a DIRECT navigation, which is how the delete works with
/// scripting switched off. Extends `base.html` (page chrome + the vendored
/// content-hashed stylesheet) and `{% include %}`s the SAME
/// `partials/delete_issue_modal.html` the htmx fragment renders (the
/// one-partial rule, NFR-WEBB-MAINT-02, DDD-6), so the popup and the page can
/// never disagree. Returning the bare fragment to a direct navigation would
/// render an unstyled floating div — the outcome that ADR explicitly rejected.
///
/// Mirrors [`NewIssueModalPage`]: the included partial resolves its
/// `action`/`csrf`/`key`/`comment_count`/`attachment_count` from these
/// same-named fields, so this view-model must carry every field the partial
/// binds.
#[derive(Debug, Clone, Template)]
#[template(path = "delete_issue_modal_page.html")]
pub struct IssueDeleteModalPage {
    /// `/team/{slug}/project/{slug}/issues/{n}` — the issue's own page, and the
    /// ONLY field on which this carrier differs from [`IssueDeleteModal`].
    ///
    /// NON-EMPTY selects an ANCHOR as the dialog's close control instead of the
    /// popup's button, and it must stay non-empty. This page has no
    /// `#modal-root`; that host is declared in `board.html` alone. The button's
    /// `[data-action="close-modal"]` names ONE mechanism — empty `#modal-root`
    /// — so rendering it here produced a × that fired the listener, found a
    /// null host, and did nothing at all. A destructive dialog whose only exit
    /// was the browser Back button.
    ///
    /// An anchor also keeps the carrier's whole reason for existing intact: it
    /// is the scripting-OFF path, where a button is inert and an `href` is the
    /// only thing a browser can follow on its own.
    pub close_href: String,
    /// `/team/{slug}/project/{slug}/issues/{n}/delete` — the confirm POST.
    pub action: String,
    /// The double-submit CSRF token, rendered into the hidden `_csrf` field.
    pub csrf: String,
    /// The issue key, shown in both the page `<h1>` and the dialog header.
    pub key: String,
    /// Advisory count of comments that go with the issue.
    pub comment_count: i64,
    /// Advisory count of attachments that go with the issue.
    pub attachment_count: i64,
}

/// board-lane-overflow-menu — the Edit list dialog. Same frame as
/// [`DeleteLaneModal`]: bare fragment into `#modal-root`, declarative close,
/// `_csrf` on the confirm, refusals into `[data-error-slot]`.
#[derive(Debug, Clone, Template)]
#[template(path = "partials/edit_lane_modal.html")]
pub struct EditLaneModal {
    /// `/team/{slug}/project/{slug}/lanes/{slug}/edit` — the confirm POST.
    pub action: String,
    pub csrf: String,
    /// The lane's immutable slug identity — addressed, never changed.
    pub lane_slug: String,
    /// Current label, pre-filled into the name field (auto-escaped).
    pub lane_label: String,
}

/// board-lane-overflow-menu — the Insert list before/after dialog.
#[derive(Debug, Clone, Template)]
#[template(path = "partials/insert_lane_modal.html")]
pub struct InsertLaneModal {
    /// `/team/{slug}/project/{slug}/lanes/{slug}/insert/{side}` — the confirm.
    pub action: String,
    pub csrf: String,
    /// The lane the new one lands beside, by identity.
    pub anchor_slug: String,
    pub anchor_label: String,
    /// `before` | `after`, rendered into the heading.
    pub side: String,
}

/// The out-of-band board-columns refresh a successful lane or issue delete
/// confirm carries (`hx-swap-oob="true"` on `#board-columns` — the house OOB
/// idiom). The primary `#modal-root` innerHTML swap receives the EMPTY
/// remainder, so the dialog closes while the columns update in place (no full
/// reload). Materialized by [`board_columns_oob_response`].
#[derive(Debug, Clone, Template)]
#[template(path = "partials/oob/board_columns_oob.html")]
pub struct BoardColumnsOob {
    pub team_slug: String,
    pub project_slug: String,
    pub columns: Vec<BoardColumn>,
}

/// The board's columns from a [`foundry_services::BoardView`] — the ONE
/// builder both the full board page (`projects::build_board_page`) and the
/// out-of-band refresh ([`board_columns_oob_response`]) materialize from, so
/// the OOB fragment and the next full render stay byte-identical
/// (board-lane-management, architecture-design.md §5.3).
///
/// Column slug = `lane.slug`, header = `lane.label`, card filter
/// `issue.state == lane.slug` (D8). Card URLs are built from the request-path
/// slugs — never a render-time name derivation (D2). `BoardIssue.key` is
/// already the canonical `{PREFIX}-{N}` string the services layer derived, so
/// no key re-derivation here.
pub(crate) fn board_columns(
    team_slug: &str,
    project_slug: &str,
    view: &foundry_services::BoardView,
) -> Vec<BoardColumn> {
    let last_index = view.lanes.len().saturating_sub(1);
    view.lanes
        .iter()
        .enumerate()
        .map(|(index, lane)| BoardColumn {
            slug: lane.slug.clone(),
            label: lane.label.clone(),
            move_url: format!(
                "/team/{team_slug}/project/{project_slug}/lanes/{}/move",
                lane.slug
            ),
            // "Move left" lands immediately before the lane to our left.
            move_left_before: index
                .checked_sub(1)
                .and_then(|i| view.lanes.get(i))
                .map(|l| l.slug.clone()),
            // "Move right" lands immediately before the lane TWO to our right —
            // or last, when the lane to our right is already the final one.
            move_right_before: view.lanes.get(index + 2).map(|l| l.slug.clone()),
            is_first: index == 0,
            is_last: index == last_index,
            edit_url: format!(
                "/team/{team_slug}/project/{project_slug}/lanes/{}/edit",
                lane.slug
            ),
            insert_before_url: format!(
                "/team/{team_slug}/project/{project_slug}/lanes/{}/insert/before",
                lane.slug
            ),
            insert_after_url: format!(
                "/team/{team_slug}/project/{project_slug}/lanes/{}/insert/after",
                lane.slug
            ),
            delete_url: format!(
                "/team/{team_slug}/project/{project_slug}/lanes/{}/delete",
                lane.slug
            ),
            cards: view
                .issues
                .iter()
                .filter(|issue| issue.state == lane.slug)
                .map(|issue| IssueCard {
                    key: issue.key.clone(),
                    number: issue.number,
                    title: issue.title.clone(),
                    edit_url: format!(
                        "/team/{team_slug}/project/{project_slug}/issues/{}/edit",
                        issue.number
                    ),
                    state_url: format!(
                        "/team/{team_slug}/project/{project_slug}/issues/{}/state",
                        issue.number
                    ),
                })
                .collect(),
        })
        .collect()
}

/// THE out-of-band board refresh — the ONE success body every mutation that
/// changes what the board shows without navigating away returns: all four lane
/// operations (`lanes::submit_delete_lane` / `submit_edit_lane` / the two
/// inserts) and the issue-delete confirm (`issues::submit_delete`).
///
/// Re-reads through the SAME authz-gated `board_view` the board page renders
/// from and materializes through the SAME [`board_columns`] builder, so the
/// fragment and the next full render stay byte-identical — which is what keeps
/// the `⋯` overflow menu's six lane operations intact across a refresh
/// (`board-lane-overflow-menu` D14, issue-card-delete AC-2.5).
///
/// The body is the `hx-swap-oob="true"` `#board-columns` envelope and NOTHING
/// outside it: htmx lifts the envelope out and applies the EMPTY remainder to
/// the primary `#modal-root` target, which is what closes the open dialog. There
/// is deliberately no "empty modal" template.
///
/// Lives HERE rather than in either caller because it was a verbatim twin in
/// `lanes.rs` and `issues.rs` — one copy per feature that happened to need it,
/// which is exactly how the fragment and the page drift apart.
pub(crate) async fn board_columns_oob_response(
    state: &crate::AppState,
    principal: &foundry_services::Principal,
    team_slug: &str,
    project_slug: &str,
) -> axum::response::Response {
    use axum::response::IntoResponse as _;

    let view =
        match foundry_services::board::board_view(&state.store, principal, team_slug, project_slug)
            .await
        {
            Ok(view) => view,
            Err(err) => {
                tracing::error!(error = %err, "board_view (out-of-band board refresh) failed");
                return (
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                    "internal error",
                )
                    .into_response();
            }
        };
    let body = BoardColumnsOob {
        team_slug: team_slug.to_string(),
        project_slug: project_slug.to_string(),
        columns: board_columns(team_slug, project_slug, &view),
    }
    .render()
    .expect("board_columns_oob partial renders from a fully-resolved, infallible view-model");
    (axum::http::StatusCode::OK, axum::response::Html(body)).into_response()
}

/// A board column with its (already state-filtered) cards in display order.
#[derive(Debug, Clone)]
pub struct BoardColumn {
    /// Scraper marker slug: lowercased label with `-` → `_` (`in-progress`
    /// → `in_progress`). Also the `hx-swap-oob` target for the backlog column.
    pub slug: String,
    /// Visible heading text: `Backlog`, `Todo`, `In-Progress`, `Done`.
    pub label: String,
    pub cards: Vec<IssueCard>,
    /// board-lane-overflow-menu: the four ⋯ menu destinations, built ONCE here
    /// from the VALIDATED request-path slugs — never a render-time
    /// `slugify(name)` derivation (ADR-PROJECT-RENAME-001; `fn slugify(` under
    /// `crates/foundry-app/src` is a check-arch build failure). Same idiom as
    /// `IssueCard::edit_url` above.
    pub edit_url: String,
    pub insert_before_url: String,
    pub insert_after_url: String,
    pub delete_url: String,
    /// board-lane-reorder: the move confirm's POST target. One route, two
    /// callers — the ⋯ menu's Move items and the column-header drag (DDD-8).
    pub move_url: String,
    /// The neighbour slug each Move item names as its destination, resolved
    /// HERE from the lane list rather than in the template, so the "before
    /// which lane" addressing (D7) has exactly one implementation. `None` on
    /// the item that is disabled, and on a right-move that lands last.
    pub move_left_before: Option<String>,
    pub move_right_before: Option<String>,
    /// Whether this lane sits at a board end. Computed per render from the
    /// lane rows already read — never cached, never a static list (D5 + the
    /// check-arch no-static-lane-list rule). The end items are RENDERED and
    /// DISABLED rather than omitted, so every column's menu has the same six
    /// items at the same indices.
    pub is_first: bool,
    pub is_last: bool,
}

/// The full board page. Extends `base.html`, which links the vendored
/// `/static` stylesheet + htmx script (US-B01/B02).
#[derive(Debug, Clone, Template)]
#[template(path = "board.html")]
pub struct BoardPage {
    pub team_name: String,
    pub project_name: String,
    /// Team slug for board-scoped links (e.g. `hx-get` to the new-issue modal).
    pub team_slug: String,
    /// Project slug for board-scoped links (e.g. `hx-get` to the new-issue modal).
    pub project_slug: String,
    /// The project key prefix shown in the header (e.g. `AUTH`).
    pub key_prefix: String,
    pub columns: Vec<BoardColumn>,
    /// external-integration-plugins: the viewer may manage this team (a lead,
    /// or a workspace admin), so the board links the project's integrations
    /// page, which answers anyone else with not-found.
    pub can_manage: bool,
    /// navigation-bar-linear-ui (step 02-01): the shared sidebar carrier,
    /// assembled once per page via `NavContext::home_for`. `app_shell.html`
    /// injects `partials/sidebar.html`, which reads `nav.*`.
    pub nav: crate::nav::NavContext,
    /// project-switcher: the other boards THIS viewer can open, resolved by
    /// `project_switcher::resolve_project_switcher` and carried exactly as
    /// `nav` is — one more projected carrier, not a second view model. EMPTY is
    /// a value, not an absence: `board.html` always renders the labelled
    /// switcher region and, with nothing to offer, says so in words, so an
    /// empty switcher and a forgotten one never read the same.
    pub project_switcher: Vec<crate::project_switcher::ProjectSwitcherOption>,
    /// bulk-move-issues: the boards this mover may move issues TO, each option
    /// valued at that board's own `{team_slug}/{project_slug}` address (L7).
    /// EMPTY is a value: the move form says so in words instead of offering a
    /// picker with nothing in it.
    pub move_targets: Vec<crate::projects::MoveTargetOption>,
    /// The reason a bulk move was refused, rendered in the house `.error`
    /// element on HER OWN board (D15). `None` on a plain board read — silence
    /// is never a refusal, and a refusal never strands her on another page.
    pub move_error: Option<String>,
}

/// The sign-in page. Extends `base.html`, which links the vendored `/static`
/// stylesheet + htmx script (US-B01/B02) — replacing the previous bare
/// `<head>` `format!` markup (US-B04). The render contract is
/// selector-and-substring-identical to the prior form: same `method="post"`
/// `action="/sign-in"`, the hidden `_csrf` field (DD12 — the template emits ONLY
/// this; the cookie/header/middleware are csrf.rs invariants), and the
/// non-enumerable `GENERIC_SIGNIN_ERROR` copy in the `.error` slot. The auth
/// logic in `signin.rs` is UNCHANGED (markup only, DB7).
#[derive(Debug, Clone, Template)]
#[template(path = "signin.html")]
pub struct SigninPage {
    /// The double-submit CSRF token, rendered into the hidden `_csrf` field
    /// (auto-escaped — matches the previous `html_escape`).
    pub csrf_token: String,
    /// The non-enumerable error copy (`GENERIC_SIGNIN_ERROR`), shown in the
    /// `.error` slot on a failed sign-in; `None` on the initial GET.
    pub error: Option<String>,
    /// keycloak-sso — where the federated control points, or `None` when no
    /// identity provider is configured, in which case no control is rendered
    /// at all (AC-5.2).
    pub oidc_start: Option<String>,
}

/// The forgot-password page. Extends `base.html` (US-B04) — same vendored
/// `/static` stylesheet link as the board, replacing the prior bare `<head>`.
/// Render contract is selector-and-substring-identical to the prior form:
/// `method="post"` `action="/forgot-password"` with the hidden `_csrf` field.
#[derive(Debug, Clone, Template)]
#[template(path = "forgot.html")]
pub struct ForgotPage {
    /// The double-submit CSRF token, rendered into the hidden `_csrf` field.
    pub csrf_token: String,
}

/// The password-reset set-password page. Extends `base.html`. Rendered for a
/// LIVE reset token only: carries the hidden `_csrf` (double-submit) plus the
/// raw `token` so the POST re-verifies the same link, and the password + confirm
/// inputs. The optional `.error` slot shows the inline recovery message (weak /
/// mismatch) on re-render, matching `InviteAcceptPage`'s contract.
///
/// The token is echoed into a hidden field rather than carried in the POST's
/// query string: a form action keeps it out of the referrer and out of any
/// access log that records query strings.
#[derive(Debug, Clone, Template)]
#[template(path = "reset_password.html")]
pub struct ResetPasswordPage {
    /// The double-submit CSRF token, rendered into the hidden `_csrf` field.
    pub csrf_token: String,
    /// The raw reset token, echoed into the hidden `token` field for the POST.
    pub token: String,
    /// Inline recovery copy (weak / mismatch); `None` on the initial GET render.
    pub error: Option<String>,
}

/// The invite-accept set-password page (invite-accept-flow, ADR-001/003/004).
/// Extends `base.html`. Renders for a LIVE invite only: names the workspace,
/// carries the hidden `_csrf` (double-submit) + `id` + `sig` so the POST
/// re-verifies the same token, and the password + confirm inputs. The optional
/// `.error` slot shows the inline recovery message (weak / mismatch) on re-render.
#[derive(Debug, Clone, Template)]
#[template(path = "invite_accept.html")]
pub struct InviteAcceptPage {
    /// The double-submit CSRF token, rendered into the hidden `_csrf` field.
    pub csrf_token: String,
    /// The invite row id, echoed into the hidden `id` field for the POST.
    pub invite_id: String,
    /// The HMAC signature, echoed into the hidden `sig` field for the POST.
    pub sig: String,
    /// The workspace name the form is setting a password for.
    pub workspace_name: String,
    /// Inline recovery copy (weak / mismatch); `None` on the initial GET render.
    pub error: Option<String>,
}

/// The member-invite ISSUANCE form (workspace-member-invites US-01). Extends
/// `base.html`. Rendered for a signed-in WORKSPACE ADMIN: names the workspace,
/// carries the hidden double-submit `_csrf`, and a single email field posting to
/// `/workspace/invites`. The optional `.error` slot shows the inline blank-email
/// recovery message on re-render.
#[derive(Debug, Clone, Template)]
#[template(path = "member_invite_form.html")]
pub struct MemberInviteForm {
    /// The double-submit CSRF token, rendered into the hidden `_csrf` field.
    pub csrf_token: String,
    /// The workspace name the admin is inviting a member to.
    pub workspace_name: String,
    /// Inline recovery copy (blank email); `None` on the initial GET render.
    pub error: Option<String>,
    /// navigation-bar-linear-ui (step 02-01): the shared sidebar carrier,
    /// assembled once per page via `NavContext::home_for`. `app_shell.html`
    /// injects `partials/sidebar.html`, which reads `nav.*`.
    pub nav: crate::nav::NavContext,
}

/// The "invite sent" FRAGMENT returned by `POST /workspace/invites`
/// (workspace-member-invites US-01). Reports the invitee email + the shareable
/// signed `/invites/accept` link (valid 7 days). The signed `invite_url` is already
/// URL-encoded and embedded verbatim via `|safe` so the signature stays byte-stable;
/// the invitee email is auto-escaped.
#[derive(Debug, Clone, Template)]
#[template(path = "member_invite_sent.html")]
pub struct MemberInviteSent {
    /// The email the invite was issued to (auto-escaped).
    pub invitee_email: String,
    /// The signed, already-URL-encoded accept link; embedded verbatim via `|safe`.
    pub invite_url: String,
    /// navigation-bar-linear-ui (step 02-01): the shared sidebar carrier,
    /// assembled once per page via `NavContext::home_for`. `app_shell.html`
    /// injects `partials/sidebar.html`, which reads `nav.*`.
    pub nav: crate::nav::NavContext,
}

/// team-membership `GET /teams` (DDD-17): the teams the caller sees, each linking
/// to its members page. A caller on no team who is not a workspace admin gets the
/// shipped no-team copy instead.
#[derive(Debug, Clone, Template)]
#[template(path = "teams_index.html")]
pub struct TeamsIndexPage {
    pub nav: crate::nav::NavContext,
    pub csrf: String,
    pub is_workspace_admin: bool,
    pub teams: Vec<TeamIndexRow>,
    /// The "Default team for new members" setting; `Some` only for a workspace
    /// admin (OQ-3, DDD-17).
    pub default_form: Option<DefaultTeamForm>,
    /// The create form (team-lifecycle DDD-17); `Some` only for a workspace
    /// admin.
    pub create_form: Option<CreateTeamForm>,
    /// The no-teams-yet copy for a workspace admin of a workspace with no team.
    pub no_teams_yet: Option<String>,
    pub notice: Option<String>,
}

/// The team create form: the text typed (kept on a 422) and the refusal copy.
#[derive(Debug, Clone, Default)]
pub struct CreateTeamForm {
    pub typed: String,
    pub error: Option<String>,
}

/// The default-team select (DDD-14): "No team" (empty value), then every team
/// of the workspace by slug, with the current default selected.
#[derive(Debug, Clone)]
pub struct DefaultTeamForm {
    pub options: Vec<DefaultTeamOption>,
}

/// One option of the default-team select.
#[derive(Debug, Clone)]
pub struct DefaultTeamOption {
    pub value: String,
    pub label: String,
    pub selected: bool,
}

/// One row of the teams page: "{team} · {n} member(s)".
#[derive(Debug, Clone)]
pub struct TeamIndexRow {
    pub slug: String,
    pub name: String,
    pub member_count: i64,
}

impl TeamIndexRow {
    /// "General · 1 member" / "Backend · 3 members".
    pub fn label(&self) -> String {
        let noun = if self.member_count == 1 {
            "member"
        } else {
            "members"
        };
        format!("{} · {} {noun}", self.name, self.member_count)
    }
}

/// team-membership `GET|POST /team/{slug}/members` (DDD-17): who is on the team,
/// and, when the caller may manage it, the Add form (or the D15 copy that
/// replaces it when nobody is left to add).
#[derive(Debug, Clone, Template)]
#[template(path = "team_members.html")]
pub struct TeamMembersPage {
    pub nav: crate::nav::NavContext,
    pub csrf: String,
    pub team_slug: String,
    pub team_name: String,
    /// The Rename field's text: the team's name, or the text typed on a 422.
    pub rename_typed: String,
    /// The `TeamNameError` copy of a refused rename (DDD-18), if any.
    pub rename_error: Option<String>,
    pub can_manage: bool,
    /// The caller is a workspace admin: offer Delete team
    /// (ADR-TEAM-LIFECYCLE-004 decision 5).
    pub can_delete: bool,
    /// The caller is on the team: offer New project (DDD-21).
    pub on_team: bool,
    pub members: Vec<TeamMemberLine>,
    pub candidates: Vec<TeamCandidateOption>,
    /// The D15 copy for the write just made, if any.
    pub notice: Option<String>,
    /// The D15 copy shown instead of the Add form when nobody is left to add.
    pub nobody_to_add: Option<String>,
    /// project-lifecycle DDD-25: the team's live projects, by name then key.
    pub projects: Vec<TeamProjectLine>,
    /// "{team} has no projects yet." when the team has none (DDD-25).
    pub no_projects: Option<String>,
}

/// A Projects-section row: "{project} · {KEY}" (DDD-25), linked to its board
/// only when the viewer is on the team (OQ-U1 = (b)). `typed` fills the row's
/// Project name field: the current name, or — on a refused rename of THIS row
/// (DDD-24) — the text typed, with the rule's words in `error`.
#[derive(Debug, Clone)]
pub struct TeamProjectLine {
    pub name: String,
    pub slug: String,
    pub key: String,
    pub typed: String,
    pub error: Option<String>,
}

impl TeamProjectLine {
    /// This project's board address on `team_slug`, from the one
    /// board-address owner.
    pub fn board_href(&self, team_slug: &str) -> String {
        crate::nav::board_href(team_slug, &self.slug)
    }
}

/// team-lifecycle `GET /team/{slug}/delete` (DDD-10, D12): the question, what
/// goes with the team, the Delete team form and Cancel back to the members page.
#[derive(Debug, Clone, Template)]
#[template(path = "team_delete.html")]
pub struct TeamDeletePage {
    pub nav: crate::nav::NavContext,
    pub csrf: String,
    pub team_slug: String,
    /// "Delete {team}?"
    pub question: String,
    /// "{team} has {n} member(s) and no projects. ..."
    pub member_line: String,
    /// "{team} is the default team for new members. ..." when it is the default.
    pub default_line: Option<String>,
    /// "{k} machine token(s) scoped to {team} will stop working." when k > 0.
    pub token_line: Option<String>,
    /// "{team} also has {k} deleted project(s): ..." when no live project
    /// remains and k > 0 (DDD-21, D14).
    pub deleted_projects_line: Option<String>,
    /// "{team} still has {n} project(s): {list}. ..." when the team has
    /// projects: the page then offers no Delete team (DDD-10).
    pub refusal: Option<String>,
}

/// project-lifecycle `GET /team/{t}/project/{p}/delete` (DDD-12, D7, D14): the
/// question, the issue-count line, the nothing-erased line, the Delete project
/// form and Cancel back to the members page. No typed name (OQ-5).
#[derive(Debug, Clone, Template)]
#[template(path = "project_delete.html")]
pub struct ProjectDeletePage {
    pub nav: crate::nav::NavContext,
    pub csrf: String,
    pub team_slug: String,
    pub project_slug: String,
    /// "Delete {project}?"
    pub heading: String,
    /// "{project} ({KEY}) has {n} issue(s). After it is deleted, ..."
    pub count_line: String,
    /// "Nothing is erased. The instance operator can restore {project} ..."
    pub nothing_erased_line: String,
}

/// A members-page row: "{name} · {email} · {Lead|Member}" (D8).
#[derive(Debug, Clone)]
pub struct TeamMemberLine {
    pub user_id: String,
    pub name: String,
    pub email: String,
    pub role_label: &'static str,
}

/// An Add-list option: "{name} — {email}", valued by the person's id.
#[derive(Debug, Clone)]
pub struct TeamCandidateOption {
    pub user_id: String,
    pub name: String,
    pub email: String,
}

/// The POST /forgot-password success page. Extends `base.html` (Phase-4 FIX 3)
/// so the confirmation links the same vendored `/static` stylesheet as every
/// other surface, replacing the prior inline `format!` bare-`<head>` HTML.
/// The confirmation copy ("If that email is on file, a reset link has been
/// sent.") is preserved byte-identically (NFR-WEBB-COMPAT-02) — it is a static
/// constant in the template, so there is no field. The response stays uniform
/// regardless of whether the email was on file (no enumeration leak).
#[derive(Debug, Clone, Template)]
#[template(path = "forgot_sent.html")]
pub struct ForgotSentPage;

/// A single comment card. One definition, included by every render path
/// (full issue page, single-comment re-render, edit-cancel) — the
/// one-partial rule (NFR-WEBB-MAINT-02 / DD10). The OOB live-append wrapper
/// (step 02-02) will include this SAME partial.
///
/// **Sanitization stays in `foundry_core`**: `body_html` is the ALREADY-
/// sanitized HTML from `foundry_core::render_comment_markdown`; the template
/// embeds it through Askama's `|safe` (no-escape) filter so the rendered
/// tags survive, while every OTHER field (`author`, urls) stays
/// auto-escaped. Affordance flags (`can_edit`/`can_delete`) are computed in
/// the handler (NFR-WEBB-BND-03); the template only renders them.
#[derive(Debug, Clone)]
pub struct CommentCard {
    /// Comment uuid as a string — the `id="comment-{id}"` anchor + the
    /// `data-comment-id` marker + the `#comment-{id}` hx-target.
    pub id: String,
    /// Author's `email_display`, the `data-author` scraper marker + the
    /// visible author in `.comment-author` (auto-escaped — it is user input).
    pub author: String,
    /// Pre-sanitized comment HTML from core; embedded verbatim via `|safe`.
    pub body_html: String,
    /// Whether the `(edited)` marker shows (Q4 = A; surfaces on any edit).
    pub edited: bool,
    /// Author-only edit affordance (ADR-006), computed in the handler.
    pub can_edit: bool,
    /// Author-or-admin delete affordance (ADR-007), computed in the handler.
    pub can_delete: bool,
    /// `GET …/comments/{id}/edit` — the Edit button `hx-get` target.
    pub edit_url: String,
    /// `DELETE …/comments/{id}` — the Delete button `hx-delete` target.
    pub delete_url: String,
}

/// Standalone single-card render (PATCH edit re-render, GET cancel /
/// single-comment) — reuses the SAME `comment_card.html` partial as the
/// issue-page loop (the one-partial rule). The inline source binds the
/// wrapped card to `card` so the included partial resolves identically to
/// the `{% for card in comments %}` path in `issue.html`.
#[derive(Debug, Clone, Template)]
#[template(source = r#"{% include "partials/comment_card.html" %}"#, ext = "html")]
pub struct CommentCardFragment {
    pub card: CommentCard,
}

/// htmx OOB live-append wrapper (step 02-02 / DD10). Wraps the SAME
/// `comment_card.html` partial in the `hx-swap-oob="beforeend:[data-comment-list]"`
/// envelope the POST-comment handler returns. Because it `{% include %}`s the
/// shared partial — instead of re-emitting a divergent, affordance-less card —
/// the live-appended card is SELECTOR-IDENTICAL to the same card after a full
/// page reload, including the Edit/Delete affordances (the omission at
/// comments.rs:841 is gone). The `card` field binds identically to the
/// issue-page loop and the single-card fragment paths.
#[derive(Debug, Clone, Template)]
#[template(path = "partials/oob/comment_card_oob.html")]
pub struct CommentCardOob {
    pub card: CommentCard,
}

/// The comment-create error fragment (400) — literal copy preserved
/// byte-identically (`data-hx-fragment="comment-create-error"`).
#[derive(Debug, Clone, Template)]
#[template(path = "partials/errors/issue_400.html")]
pub struct CommentCreateError {
    /// Validation message — auto-escaped (matches the previous `html_escape`).
    pub message: String,
}

/// The comment-edit-form fragment, rendered into `#comment-{id}` when the
/// author clicks Edit (ADR-009 — CSRF rides in the body on PATCH).
#[derive(Debug, Clone, Template)]
#[template(path = "partials/comment_edit_form.html")]
pub struct CommentEditForm {
    pub id: String,
    /// `PATCH …/comments/{id}` — the form `hx-patch` target.
    pub patch_url: String,
    /// `GET …/comments/{id}` — the Cancel button `hx-get` (single-card re-render).
    pub cancel_url: String,
    /// The current raw markdown, pre-filled into the `<textarea>` (auto-escaped).
    pub body_markdown: String,
    /// The CSRF double-submit token, rendered into the hidden `_csrf` field so the
    /// urlencoded PATCH clears `csrf_middleware` (ADR-009). Mirrors every other
    /// write form (issue_edit_modal, new_issue_modal), replacing the interim
    /// hx-headers cookie→header echo.
    pub csrf: String,
}

/// A single attachment row on the issue page.
#[derive(Debug, Clone)]
pub struct AttachmentItem {
    pub filename: String,
    pub href: String,
    /// Human-readable size string (already humanized in the handler).
    pub size: String,
}

/// htmx OOB live-append wrapper for a newly-uploaded attachment (US-R05 / US-11).
/// A BARE htmx fragment — it MUST NOT extend `base.html` (htmx swaps it into the
/// live issue-page DOM; extending base double-wraps the swap, NFR-WEBB-COMPAT-02).
/// Renders the ONE `partials/attachment_row.html` partial wrapped in the
/// `hx-swap-oob="beforeend:[data-attachment-list]"` envelope the POST-upload
/// handler returns (the one-partial rule, NFR-WEBB-MAINT-02 — mirrors Feature B's
/// `CommentCardOob`). The render contract is selector-and-substring-identical to
/// the previous `attachments.rs::render_attachment_row_oob` `format!`:
/// `hx-swap-oob="beforeend:[data-attachment-list]"`, `<li class="attachment"
/// data-filename="…">`, the `.filename` + `.size` spans. Both fields are
/// auto-escaped (matching the previous `html_escape`).
#[derive(Debug, Clone, Template)]
#[template(path = "partials/oob/attachment_row_oob.html")]
pub struct AttachmentRow {
    /// The uploaded filename — the `data-filename` marker + visible `.filename`.
    pub filename: String,
    /// The humanized size string (e.g. `9 MB`), shown in the `.size` span.
    pub size_label: String,
}

/// The over-limit (413) too-large FULL PAGE (US-R05). Extends `base.html`, which
/// links the vendored content-hashed `/static` stylesheet (ADR-B03) — replacing
/// the previous bare-`<head>` `format!` markup (`attachments.rs::payload_too_large`).
/// The render contract is selector-and-substring-identical to the prior page: the
/// literal "Upload too large" `<h1>` copy and the "exceeds the configured limit of
/// {limit_mb} megabytes. Reduce the file size and try again." `<p>` are preserved
/// byte-identically. The handler keeps its `413 PAYLOAD_TOO_LARGE` status
/// (UNCHANGED, DB7) — only the rendered body is templated.
#[derive(Debug, Clone, Template)]
#[template(path = "payload_too_large.html")]
pub struct PayloadTooLarge {
    /// The configured megabyte cap, rendered into the limit copy.
    pub limit_mb: u64,
}

/// The issue-detail page. Extends `base.html`; shows the attachments
/// section, the comment thread (one `comment_card.html` per comment), and
/// the add-comment + upload forms. Render contract is selector-and-
/// substring-identical to the previous `render_issue_page` `format!`.
#[derive(Debug, Clone, Template)]
#[template(path = "issue.html")]
pub struct IssuePage {
    /// Canonical issue key (e.g. `AUTH-3`) — page title + `<h1>`.
    ///
    /// IT STAYS ALONE IN THE `<h1>` (ui-bare-pages L5): a shipped browser read
    /// asserts the heading text EQUALS the key, so the title takes its own
    /// `<h2>` below it rather than joining it here.
    pub issue_key: String,
    pub project_slug: String,
    /// The stored issue title (ui-bare-pages P3), shown in its own `<h2>` under
    /// the key. Auto-escaped by Askama.
    pub title: String,
    /// The stored description, EXACTLY as she wrote it (ui-bare-pages L6). It
    /// is auto-escaped by Askama and wrapped with its line breaks preserved by
    /// the stylesheet; it is never truncated, because no authority bounds its
    /// length. The comment markdown sanitizer is deliberately NOT consumed
    /// here — rendering issue markdown is a product promise this visual pass
    /// does not hold. Empty when nothing is stored; the region is drawn either
    /// way, with its empty copy.
    pub description: String,
    /// The SHIPPED status chip, already rendered by the ONE owner of that
    /// markup (`issues.rs::render_state_chip`) and embedded with `|safe`,
    /// exactly as `base.html` embeds the site footer. One renderer means the
    /// page and the board's drag-and-drop swap can never draw two chips that
    /// drift apart. The renderer escapes its own field, which is why this
    /// field is filled at ONE site only.
    pub status_chip: String,
    /// `POST …/issues/{n}/comments` — the add-comment form action.
    pub post_url: String,
    /// CSRF double-submit token minted by `show_issue` — rendered into the
    /// add-comment form's hidden `_csrf` field so the urlencoded POST clears
    /// `csrf_middleware` (comment-add-csrf 01-01).
    pub csrf: String,
    /// `POST …/issues/{n}/attachments` — the upload form action.
    pub upload_url: String,
    /// `GET …/issues/{n}/delete` — the confirm-dialog route the header's Delete
    /// control pulls into `#modal-root` (issue-card-delete D8). The SAME string
    /// the dialog form's `action` uses, so the page control and the confirm POST
    /// can never point at different issues.
    pub delete_url: String,
    pub attachments: Vec<AttachmentItem>,
    pub comments: Vec<CommentCard>,
    /// The change timeline (issue-change-history ADR-002 §1), NEWEST-first.
    /// Empty for an unchanged issue (genesis = start empty, UC-1).
    pub timeline: Vec<TimelineEntry>,
    /// navigation-bar-linear-ui (step 02-01): the shared sidebar carrier,
    /// assembled once per page via `NavContext::home_for`. `app_shell.html`
    /// injects `partials/sidebar.html`, which reads `nav.*`.
    pub nav: crate::nav::NavContext,
}

/// One rendered change-timeline entry (issue-change-history ADR-002 §1). Carries
/// the raw `field` + `new_value` slug as scraper-stable `data-` markers plus the
/// plain-language `summary` a reader sees (e.g. `Mei moved status Todo → In
/// Progress`). Built in the handler from `IssueChangeRow`; the template only
/// loops.
#[derive(Debug, Clone)]
pub struct TimelineEntry {
    /// The changed field slug (`status`, …) — the `data-change-field` marker.
    pub field: String,
    /// The raw new-value slug (`in_progress`, `todo`, …) — the `data-new-value`
    /// marker used for order + presence assertions.
    pub new_value: String,
    /// The attributed, plain-language sentence (auto-escaped by Askama).
    pub summary: String,
}

/// The project change-report page (issue-change-history ADR-002 §3, US-04).
/// Extends `base.html`. Renders a table of change events across the project's
/// issues (newest-first) plus two summaries — status-flow transition counts and
/// per-actor change counts — all from the SAME `list_project_changes` events the
/// CSV export serializes (one source of truth). Workspace-scoped by
/// `project_id`, so a foreign issue never appears. The handler builds every
/// view-model (grouping + ordering); the template only loops.
#[derive(Debug, Clone, Template)]
#[template(path = "report.html")]
pub struct ReportPage {
    pub team_name: String,
    pub project_name: String,
    pub key_prefix: String,
    /// `GET …/project/{p}` — back-link to the board.
    pub board_url: String,
    /// `GET …/report?format=csv` — the Export → CSV action.
    pub csv_url: String,
    /// The change events across the project, NEWEST-first.
    pub events: Vec<ReportEvent>,
    /// Status-flow transition counts (`old → new` for `field=status`), ordered.
    pub transitions: Vec<TransitionCount>,
    /// Per-actor change counts, ordered.
    pub actor_counts: Vec<ActorCount>,
    /// navigation-bar-linear-ui (step 02-01): the shared sidebar carrier,
    /// assembled once per page via `NavContext::home_for`. `app_shell.html`
    /// injects `partials/sidebar.html`, which reads `nav.*`.
    pub nav: crate::nav::NavContext,
}

/// One row of the project change-report table. `issue_key` rides through as the
/// scraper-stable `data-issue-key` marker; `old_display`/`new_display` are the
/// human-facing values (auto-escaped).
#[derive(Debug, Clone)]
pub struct ReportEvent {
    pub issue_key: String,
    pub field: String,
    pub old_display: String,
    pub new_display: String,
    pub actor: String,
    pub when: String,
}

/// One status-flow transition tally (`old → new` for `field=status`).
#[derive(Debug, Clone)]
pub struct TransitionCount {
    /// Human label, e.g. `Todo → In Progress` (auto-escaped).
    pub label: String,
    pub count: u32,
}

/// One per-actor change tally.
#[derive(Debug, Clone)]
pub struct ActorCount {
    pub actor: String,
    pub count: u32,
}

/// The signed-in dashboard landing page served at `GET /` (US-R04 / US-01). Extends
/// `base.html`, which links the vendored content-hashed `/static` stylesheet
/// (ADR-B03). The `<h1>Foundry</h1>` heading is preserved (US-R04); the prior
/// "You are signed in. Welcome back." copy is REPLACED by the personalized
/// greeting (US-01 / D1): "Welcome back, {display_name}" + "Workspace:
/// {workspace_name}". Both fields are auto-escaped by Askama (a `display_name`
/// carrying `<`/`&` renders inert, AC-01.3). The signed-out `/` branch keeps its
/// `303 SEE_OTHER → /sign-in` control flow (UNCHANGED).
#[derive(Debug, Clone, Template)]
#[template(path = "dashboard_root.html")]
pub struct DashboardRoot {
    /// The signed-in user's display name (auto-escaped) — the greeting subject.
    /// A neutral fallback when the identity lookup yields nothing (AC-01.4 / D1).
    pub display_name: String,
    /// The acting workspace's name (auto-escaped) — resolved from the SESSION
    /// `workspace_id`. A neutral fallback on lookup failure (AC-01.4 / D1).
    pub workspace_name: String,
    /// Projects of the teams the SESSION user is on in the acting workspace,
    /// rendered as board links (fix-hide-unreachable-boards).
    pub projects: Vec<ProjectLink>,
    /// What "Your projects" shows: the list, or one of its empty states.
    pub section: DashboardProjectsSection,
    /// nav-quick-actions: `is_instance_admin`, `is_workspace_admin` and `csrf`
    /// are NOT fields here. They gated the Quick actions links and minted that
    /// section's sign-out token; the owner moved every one of those links into
    /// the left nav, so `nav` below is the page's ONE carrier of all three facts.
    /// A reintroduced link that reads a rights fact from this struct again is a
    /// second carrier that drifts from the nav — put it in the nav instead.
    ///
    /// navigation-bar-linear-ui (US-01): the shared sidebar carrier, assembled
    /// once per page. The dashboard is the `Home` section; `base.html` →
    /// `app_shell.html` injects `partials/sidebar.html`, which reads `nav.*`.
    pub nav: crate::nav::NavContext,
}

/// The dashboard's "Your projects" section (fix-hide-unreachable-boards, D14).
/// An empty list has three meanings, and the create link may only ever name a
/// team the SESSION user is on (DDD-21).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DashboardProjectsSection {
    /// The user's projects, rendered as board links.
    Listed,
    /// On no team: ask a workspace admin (no create link — it would dead-end).
    NoTeam,
    /// On a team with no projects: link that team's new project form.
    CreateOn(String),
    /// The first-team lookup failed (OQ-D3): keep the "create" sentence, but
    /// with no link, since the team is unknown.
    CreateUnlinked,
}

/// One project row on the dashboard project index.
#[derive(Debug, Clone)]
pub struct ProjectLink {
    pub team_slug: String,
    pub project_slug: String,
    pub name: String,
    pub key_prefix: String,
}

impl ProjectLink {
    /// This project's board address, from the one board-address owner.
    pub fn board_href(&self) -> String {
        crate::nav::board_href(&self.team_slug, &self.project_slug)
    }
}

/// The events sign-in-required page served when an unauthenticated request hits
/// the SSE stream (US-R04). Extends `base.html` so it links the vendored
/// `/static` stylesheet, replacing the previous bare-`<head>` `format!` markup
/// (`events.rs::unauthorized_response`). The render contract is selector-and-
/// substring-identical to the prior page: the "Sign-in required to subscribe to
/// events." copy and the `<a href="/sign-in">Sign in</a>` link are preserved.
/// The handler keeps its `401 UNAUTHORIZED` status (UNCHANGED, DB7) — only the
/// rendered body is templated.
#[derive(Debug, Clone, Template)]
#[template(path = "events_signin_required.html")]
pub struct EventsSigninRequired;

/// The bootstrap workspace dashboard served at `GET /dashboard` (US-R06). Extends
/// `base.html`, which links the vendored `/static` stylesheet — replacing the prior
/// bare-`<head>` `format!` markup (`bootstrap.rs::dashboard`). The render contract is
/// selector-and-substring-identical to the prior page: the `<h1>Workspace dashboard</h1>`
/// heading, the `Signed in: {signed_in}` line, and the "Invite teammates from the
/// invite-teammates panel." copy are preserved byte-identically.
#[derive(Debug, Clone, Template)]
#[template(path = "bootstrap_dashboard.html")]
pub struct BootstrapDashboard {
    /// Whether a session is present — rendered into the `Signed in: {…}` line.
    pub signed_in: bool,
}

/// The bootstrap claim form served by `GET /bootstrap?token=…` (US-R06). Extends
/// `base.html`, which links the vendored `/static` stylesheet — replacing the prior
/// bare-`<head>` `format!` markup (`bootstrap.rs::render_claim_form`). The render
/// contract is selector-and-substring-identical to the prior form: the
/// `method="post"` `action="/bootstrap?token={token}"`, the email/password/
/// display_name/workspace_name required inputs, and the Claim button. The
/// `/bootstrap` POST is **CSRF-EXEMPT** — the form carries NO `_csrf` field; this is
/// preserved exactly (do NOT add CSRF). The `token` is auto-escaped (matching the
/// previous `html_escape`).
///
/// instance-workspace-name-rule (D9, ADR-WORKSPACE-NAME-002): a live-link claim
/// refused for its workspace name re-renders this page with one `.error` and the
/// three non-secret fields retained. The password is never a field here, so it can
/// never be echoed. `GET /bootstrap` renders every field empty and no error slot.
#[derive(Debug, Clone, Template)]
#[template(path = "bootstrap_claim.html")]
pub struct BootstrapClaim {
    /// The bootstrap token, rendered into the form `action` (auto-escaped).
    pub token: String,
    /// The refusal reason (the D3 copy via `err.to_string()`); `None` renders no slot.
    pub error: Option<String>,
    /// The submitted email, retained on a refusal (auto-escaped).
    pub email: String,
    /// The submitted display name, retained on a refusal (auto-escaped).
    pub display_name: String,
    /// The submitted workspace name, retained as typed on a refusal (auto-escaped).
    pub workspace_name: String,
}

/// The invite-link page returned by `POST /invites` (US-R06). Extends `base.html`,
/// which links the vendored `/static` stylesheet — replacing the prior bare-`<head>`
/// `format!` markup (`bootstrap.rs::create_invite`). The render contract is
/// selector-and-substring-identical to the prior page: the "Invite link" `<h1>`, the
/// "Share this URL…" copy, and the `<a href="{invite_url}">{invite_url}</a>`. The
/// signed `invite_url` is already URL-encoded and was embedded RAW (unescaped) by the
/// prior `format!`; it is rendered through `|safe` to keep the signed URL
/// byte-stable.
#[derive(Debug, Clone, Template)]
#[template(path = "bootstrap_invite.html")]
pub struct BootstrapInvite {
    /// The signed, already-URL-encoded invite URL; embedded verbatim via `|safe`.
    pub invite_url: String,
}

/// A SHARED full-page invalid/error page (US-R05 not-found + US-R06 ~17 call
/// sites). Extends `base.html` so it links the vendored `/static` stylesheet,
/// replacing the prior bare-`<head>` `format!` markup (`bootstrap.rs::invalid_page`).
/// The render contract is the byte-stable `<h1>{heading}</h1><p>{message}</p>`
/// shape; both fields are auto-escaped (matching the previous `html_escape`).
/// Created here so US-R05 (05-01) + US-R06 (06-01) reuse this ONE template
/// instead of per-surface copies; the ~17 callers are rewired in 06-01.
#[derive(Debug, Clone, Template)]
#[template(path = "invalid_page.html")]
pub struct InvalidPage {
    /// The `<h1>` heading text (auto-escaped).
    pub heading: String,
    /// The `<p>` body copy (auto-escaped).
    pub message: String,
}

/// A single workspace row on the SIGNED-IN notification status page
/// (recipient-notification-preferences US-05). `muted` selects the row's
/// `data-status="muted"`/`"subscribed"` scraper marker (the prose-immune oracle
/// the acceptance suite asserts against) and the visible `— Muted`/`— Subscribed`
/// suffix; `name` is auto-escaped (matching the previous `html_escape`).
#[derive(Debug, Clone)]
pub struct NotificationRow {
    /// The workspace name (auto-escaped) — visible in the `<li>`.
    pub name: String,
    /// Whether the caller has muted this workspace's suppressible invitations.
    pub muted: bool,
}

/// The SIGNED-IN per-workspace notification status page (US-05, ADR-006). Extends
/// `base.html`, which links the vendored content-hashed `/static` stylesheet —
/// replacing the prior bare-`<head>` `format!` markup
/// (`unsubscribe.rs::render_notifications_page`). The render contract is preserved
/// byte-stably: one `<li data-status="muted|subscribed">{name} — {Muted|Subscribed}</li>`
/// per membership plus the descriptive lead copy.
#[derive(Debug, Clone, Template)]
#[template(path = "notifications.html")]
pub struct NotificationsPage {
    /// One row per workspace the caller belongs to.
    pub rows: Vec<NotificationRow>,
}

/// A single workspace row on the SIGNED-IN notification settings surface
/// (notification-preferences-ui US-02/US-03). `muted` selects the row's
/// `data-status="muted"/"subscribed"` scraper marker (the prose-immune oracle the
/// acceptance suite asserts against) AND which control renders — a Mute form when
/// subscribed, a Resubscribe form when muted — each carrying the hidden `_csrf` +
/// `workspace_id`. `name` is auto-escaped; `workspace_id` is the stringified uuid
/// the mute/resubscribe POST targets.
#[derive(Debug, Clone)]
pub struct SettingsRow {
    /// The workspace name (auto-escaped) — visible in the `<li>`.
    pub name: String,
    /// Whether the caller has muted this workspace's suppressible invitations.
    pub muted: bool,
    /// The stringified workspace uuid, rendered into the row form's hidden
    /// `workspace_id` field so the mute/resubscribe POST targets this row.
    pub workspace_id: String,
}

/// The SIGNED-IN notification settings surface served at `GET /account/settings`
/// (notification-preferences-ui, FR-1/FR-3/FR-4). Extends `app_shell.html` so the
/// shared sidebar rail renders (Home stays the active primary — settings is a
/// footer destination, NFR-3). Renders one
/// `<li data-status="muted|subscribed">{name} — {Muted|Subscribed}</li>` per
/// membership, each with a per-row CSRF-protected control: Mute
/// (`POST /account/settings/mute`) when subscribed, Resubscribe
/// (`POST /account/notifications/resubscribe`) when muted — so the surface is a
/// complete subscribe/unsubscribe control, not resubscribe-only.
#[derive(Debug, Clone, Template)]
#[template(path = "settings.html")]
pub struct SettingsPage {
    /// One row per workspace the caller belongs to.
    pub rows: Vec<SettingsRow>,
    /// The double-submit CSRF token, rendered into each row form's hidden `_csrf`.
    pub csrf: String,
    /// navigation-bar-linear-ui: the shared sidebar carrier, assembled once per
    /// page via `NavContext::home_for`. `app_shell.html` injects
    /// `partials/sidebar.html`, which reads `nav.*`.
    pub nav: crate::nav::NavContext,
    /// external-integration-plugins (US-EIP-10): the Project emails section.
    pub project_emails: crate::integrations::project_emails::ProjectEmailsSection,
}

/// The htmx fragment returned by the in-place mute/resubscribe POSTs
/// (notification-preferences-ui, SPA enhancement). Rendered ONLY when the request
/// carries `HX-Request`; a non-htmx POST (no-JS fallback + the acceptance suite)
/// still gets the byte-stable full `UnsubscribeResultPage`. Two swaps in one
/// response: the toggled row replaces `#ws-{workspace_id}` (`hx-swap="outerHTML"`),
/// and — out-of-band — `message` replaces the `#toast` status region (the on-page
/// notification, deliberately distinct from the per-workspace mute state).
#[derive(Debug, Clone, Template)]
#[template(path = "partials/settings_action_result.html")]
pub struct SettingsActionFragment {
    /// The toggled row in its NEW state — carries the opposite control (so the next
    /// toggle works) and the same `data-status` marker the GET page renders.
    pub row: SettingsRow,
    /// The double-submit CSRF token (read back from the request cookie) rendered into
    /// the swapped-in row's form so the follow-up toggle re-authenticates.
    pub csrf: String,
    /// The on-page notification message shown in the out-of-band `#toast` region.
    pub message: String,
}

/// The STATE-AWARE unsubscribe confirm page (US-01/US-06, ADR-006). Extends
/// `base.html` — replacing the prior bare-`<head>` `format!` markup
/// (`unsubscribe.rs::render_confirm_page`). `already_unsubscribed` flips the page
/// between the Unsubscribe offer (subscribed) and the Resubscribe offer (muted),
/// keeping the hidden `_csrf`/`t`/`sig`/`action` fields the CSRF POST re-verifies.
/// All fields are auto-escaped (matching the previous `html_escape`).
#[derive(Debug, Clone, Template)]
#[template(path = "unsubscribe_confirm.html")]
pub struct UnsubscribeConfirmPage {
    /// The double-submit CSRF token, rendered into the hidden `_csrf` field.
    pub csrf: String,
    /// The opaque `t` param, echoed into the hidden `t` field for the POST.
    pub t: String,
    /// The HMAC signature, echoed into the hidden `sig` field for the POST.
    pub sig: String,
    /// The workspace name the token authorizes (auto-escaped).
    pub workspace_name: String,
    /// True when the pair is already muted — offers Resubscribe instead of Unsubscribe.
    pub already_unsubscribed: bool,
}

/// The post-action unsubscribe RESULT page (US-01/US-06, ADR-006). Extends
/// `base.html` — replacing the prior bare-`<head>` `format!` markup
/// (`unsubscribe.rs::render_result_page`). `resubscribed` selects the "subscribed
/// again" vs "invitations are stopped" confirmation; `workspace_name` is
/// auto-escaped (matching the previous `html_escape`).
#[derive(Debug, Clone, Template)]
#[template(path = "unsubscribe_result.html")]
pub struct UnsubscribeResultPage {
    /// The workspace name the action applied to (auto-escaped).
    pub workspace_name: String,
    /// True after a resubscribe (clear), false after an unsubscribe (opt-out).
    pub resubscribed: bool,
}

/// A single issued-token row on the `/admin/tokens` list (US-MT01/US-MT06).
/// There is deliberately NO value field (NFR-MT-SEC-02) — no surface ever
/// re-displays a token value. The `data-token-*` markers are the scraper
/// contract the acceptance suite asserts against (`feature_machine_token_admin`).
#[derive(Debug, Clone)]
pub struct TokenRow {
    /// The credential id — `data-token-jti` marker + the visible id.
    pub jti: String,
    /// Human label the admin gave the token (auto-escaped) — `data-token-label`.
    pub label: String,
    /// Scope label: "Whole workspace" or a team name — `data-token-scope`.
    pub scope_label: String,
    /// Human expiry timestamp — `data-token-expiry`.
    pub expires_at: String,
    /// `active` or `revoked` — the lowercase `data-token-status` marker.
    pub status: String,
    /// The minting admin's email (US-MT06); "—" when unattributed.
    pub minted_by: String,
    /// Human last-used timestamp, or "never" — `data-token-last-used`.
    pub last_used: String,
}

/// The `/admin/tokens` index (US-MT01 mint form + US-MT02/US-MT06 list).
/// Extends `base.html` (vendored `/static`). On an issuer-configured server
/// `mint_enabled` is true and the mint form (`form[data-mint-form]`) renders;
/// on a verifier-only server it is false and an "issuing not enabled" notice
/// renders instead (OD1/DD2 graceful degradation, signer.md). The token list
/// shows METADATA ONLY — there is no value field anywhere (NFR-MT-SEC-02), so
/// a minted token's value is never re-retrievable (us-mt-display-once).
#[derive(Debug, Clone, Template)]
#[template(path = "token_mint_form.html")]
pub struct TokenListPage {
    /// True on an issuer binary (signer present) — gates the mint form.
    pub mint_enabled: bool,
    /// The double-submit CSRF token, rendered into the hidden `_csrf` field.
    pub csrf: String,
    /// Validation copy shown in the `.error` slot; `None` on a clean GET.
    pub error: Option<String>,
    /// The workspace's issued tokens, newest first (metadata only).
    pub tokens: Vec<TokenRow>,
    /// navigation-bar-linear-ui (step 02-01): the shared sidebar carrier,
    /// assembled once per page via `NavContext::home_for`. `app_shell.html`
    /// injects `partials/sidebar.html`, which reads `nav.*`.
    pub nav: crate::nav::NavContext,
}

/// The one-time token-display page (US-MT01, DD7 / NFR-MT-SEC-01). This is the
/// ONLY view-model that ever carries a token value: `value_once` is exposed
/// EXACTLY ONCE here (via `expose_secret()` in the handler) and dropped with
/// the response — never stored, never logged, never re-displayed. Renders the
/// `[data-token-value]` + `[data-copy-token]` markers and the unmistakable
/// "only time you'll see this" warning + revoke-and-reissue guidance.
#[derive(Debug, Clone, Template)]
#[template(path = "token_minted.html")]
pub struct TokenMintedPage {
    /// The one-time token value, exposed once into `[data-token-value]`.
    pub value_once: String,
    /// The credential id — `data-token-jti` marker.
    pub jti: String,
    /// The label the admin gave — `data-token-label`.
    pub label: String,
    /// Scope label ("Whole workspace" / team name) — `data-token-scope`.
    pub scope_label: String,
    /// Human expiry timestamp — `data-token-expiry`.
    pub expires_at: String,
    /// navigation-bar-linear-ui (step 02-01): the shared sidebar carrier,
    /// assembled once per page via `NavContext::home_for`. `app_shell.html`
    /// injects `partials/sidebar.html`, which reads `nav.*`.
    pub nav: crate::nav::NavContext,
}

/// One project row on the instance dashboard (instance-admin-project-rename
/// 01-01) — rendered by the dashboard's per-workspace loop AND (02-02, the
/// one-partial rule) returned verbatim as the rename-success fragment. A BARE
/// fragment: it MUST NOT extend `base.html` (htmx swaps it into the live
/// dashboard row; extending base double-wraps the swap). The
/// `data-project-row` / `data-project-id` / `data-project-name` /
/// `[data-error-slot]` markers are the acceptance scraper contract
/// (design/component-boundaries.md). The row's rename form posts to
/// `POST /admin/instance/projects/{project_id}/rename` and carries the hidden
/// double-submit `_csrf` field the shipped `csrf_middleware` enforces.
#[derive(Debug, Clone, Template)]
#[template(path = "partials/instance_project_row.html")]
pub struct InstanceProjectRowView {
    /// The project id — `data-project-id` marker + the rename form's action URL.
    pub project_id: String,
    /// The display name (auto-escaped) — visible via `data-project-name` and
    /// pre-filling the rename input.
    pub name: String,
    /// The immutable key prefix (D1) — visible in the row.
    pub key_prefix: String,
    /// The owning team's name (auto-escaped) — visible in the row.
    pub team_name: String,
    /// The double-submit CSRF token — hidden `_csrf` in the row's rename form.
    pub csrf: String,
}

/// The head of one workspace row on the instance dashboard
/// (instance-admin-workspace-rename DDD-7): the name, the rename form, and its
/// error slot. Rendered by the dashboard loop AND returned bare as the rename's
/// 200 fragment, swapped by `outerHTML` so nested project rows are untouched.
/// The `data-workspace-head` / `data-workspace-name` markers and the
/// `workspace-rename-error-{id}` slot are the acceptance scraper contract.
#[derive(Debug, Clone, Template)]
#[template(path = "partials/instance_workspace_head.html")]
pub struct InstanceWorkspaceHeadView {
    /// The workspace id — the form's action URL and the error-slot id.
    pub workspace_id: String,
    /// The display name (auto-escaped) — `data-workspace-name` and the input.
    pub name: String,
    /// The double-submit CSRF token — hidden `_csrf` in the rename form.
    pub csrf: String,
}

/// A single existing-workspace row on the instance dashboard
/// (`GET /admin/instance/workspaces`, web-provisioning-flow 01-02). Carries the
/// workspace id + name the thin `list_workspaces` read returned; both rendered
/// into the `data-workspace-row` list (the `data-workspace-id` marker + the
/// visible name). The name is auto-escaped (it is operator-entered).
#[derive(Debug, Clone)]
pub struct InstanceWorkspaceRow {
    /// The workspace id — `data-workspace-id` marker + visible id.
    pub workspace_id: String,
    /// The row's head (name, rename form, error slot) — the SAME partial the
    /// rename answers with as its 200 fragment (instance-admin-workspace-rename
    /// DDD-7, the one-partial rule).
    pub head: InstanceWorkspaceHeadView,
    /// Every project in this workspace, ordered by name — the per-workspace
    /// slice of the ONE instance-wide `list_projects_for_instance` read
    /// (instance-admin-project-rename 01-01; no per-workspace N+1). Empty
    /// renders the explicit `data-project-empty` state.
    pub projects: Vec<InstanceProjectRowView>,
}

/// The instance super-admin DASHBOARD full page served by
/// `GET /admin/instance/workspaces` (web-provisioning-flow 01-02, ADR-001 / D1).
/// Extends `base.html` (the no-JS entry point of the surface). Renders the
/// existing-workspace list (the thin `list_workspaces` read, D4) plus BOTH
/// state-changing forms — a provision-workspace form (`POST
/// /admin/instance/workspaces`) and a grant-super-admin form (`POST
/// /admin/instance/super-admins`) — each carrying the hidden double-submit
/// `_csrf` field the shipped `csrf_middleware` enforces on the POST. The grant
/// POST route lands in a later step (01-03/04); this GET only RENDERS its form
/// action. The `data-*` markers are the scraper contract the acceptance suite
/// asserts against (`feature_web_provisioning_flow`).
#[derive(Debug, Clone, Template)]
#[template(path = "instance_dashboard.html")]
pub struct InstanceDashboardPage {
    /// The double-submit CSRF token, rendered into BOTH forms' hidden `_csrf`.
    pub csrf: String,
    /// Every existing workspace (newest first) — listed for the super-admin.
    pub workspaces: Vec<InstanceWorkspaceRow>,
    /// navigation-bar-linear-ui (step 02-01): the shared sidebar carrier,
    /// assembled once per page via `NavContext::home_for`. `app_shell.html`
    /// injects `partials/sidebar.html`, which reads `nav.*`.
    pub nav: crate::nav::NavContext,
    /// The workspace-name refusal shown in the Provision form's
    /// `[data-provision-error]` slot on the 422 re-render
    /// (instance-workspace-name-rule D9/DDD-8); `None` on the GET.
    pub provision_error: Option<String>,
    /// The Provision form's name, kept as submitted on a refusal; empty on the GET.
    pub provision_name: String,
    /// The Provision form's first-admin email, kept as submitted; empty on the GET.
    pub provision_email: String,
}

/// The success PAGE returned by `POST /admin/instance/workspaces`
/// (web-provisioning-flow, US-MWT07 web leg). The provision form posts as a
/// plain full-page submit (no htmx), so — like `MemberInviteSent` — this
/// extends `app_shell.html` and carries the shared sidebar. Reports the
/// newly-provisioned workspace's id + name + first-admin email and the
/// first-admin invite link (also emailed best-effort to the first admin).
/// The `data-*` markers are the scraper contract the acceptance suite asserts
/// against (`feature_web_provisioning_flow`). The signed `invite_link` is
/// already URL-encoded and embedded verbatim via `|safe` so the signature
/// stays byte-stable; every other field is auto-escaped.
#[derive(Debug, Clone, Template)]
#[template(path = "instance_provisioned.html")]
pub struct InstanceProvisionedFragment {
    /// The new workspace's id — `data-provisioned-workspace-id` marker + visible.
    pub workspace_id: String,
    /// The new workspace's name (auto-escaped) — `data-provisioned-workspace-name`.
    pub workspace_name: String,
    /// The first admin's email (auto-escaped) — `data-first-admin-email`.
    pub first_admin_email: String,
    /// The signed, already-URL-encoded first-admin invite link; embedded verbatim
    /// via `|safe` — `data-first-admin-invite-link` marker. `None` when the email
    /// already had an account: that user signs in with it, and no invite exists.
    pub invite_link: Option<String>,
    /// navigation-bar-linear-ui: the shared sidebar carrier, assembled once per
    /// page via `NavContext::home_for`. `app_shell.html` injects
    /// `partials/sidebar.html`, which reads `nav.*`.
    pub nav: crate::nav::NavContext,
}

/// The htmx confirmation FRAGMENT returned by `POST /admin/instance/super-admins`
/// (web-provisioning-flow 01-03, ADR-001 / D1). A BARE htmx fragment (it MUST NOT
/// extend `base.html` — htmx swaps it into the live dashboard). Confirms the grant
/// NON-COMMITTALLY: the same confirmation is rendered whether or not the email
/// belonged to a real user (D2 (g) — the grant form is not a user-enumeration
/// oracle). The `data-grant-confirmation` marker is the scraper contract the
/// acceptance suite asserts against; the operator-entered email is auto-escaped.
#[derive(Debug, Clone, Template)]
#[template(path = "instance_grant_confirmed.html")]
pub struct InstanceGrantConfirmedFragment {
    /// The operator email the grant was submitted for (auto-escaped) —
    /// `data-granted-email` marker + visible in the confirmation copy.
    pub email: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The delete confirm's page carrier (a direct navigation from the issue's
    /// own page) has no `#modal-root`, so its form must be a plain POST: htmx
    /// on that page raises `htmx:targetError`, cancels the native submit, and
    /// nothing is deleted. The popup keeps its htmx form.
    #[test]
    fn delete_confirm_page_form_is_a_plain_post_and_the_popup_stays_htmx() {
        let action = "/team/general/project/sandbox/issues/10/delete";
        let page = IssueDeleteModalPage {
            close_href: "/team/general/project/sandbox/issues/10".to_string(),
            action: action.to_string(),
            csrf: "csrf-token".to_string(),
            key: "GEN-10".to_string(),
            comment_count: 1,
            attachment_count: 0,
        }
        .render()
        .expect("page renders");
        assert!(
            page.contains(&format!(r#"<form method="post" action="{action}">"#)),
            "the page form posts natively: {page}"
        );
        assert!(
            !page.contains("hx-post"),
            "the page form is not htmx: {page}"
        );
        assert!(
            !page.contains("hx-target"),
            "the page form has no target: {page}"
        );

        let popup = IssueDeleteModal {
            close_href: String::new(),
            action: action.to_string(),
            csrf: "csrf-token".to_string(),
            key: "GEN-10".to_string(),
            comment_count: 1,
            attachment_count: 0,
        }
        .render()
        .expect("popup renders");
        assert!(
            popup.contains(&format!(r#"hx-post="{action}""#)),
            "the popup form stays htmx: {popup}"
        );
        assert!(popup.contains(r##"hx-target="#modal-root""##), "{popup}");
    }

    /// The htmx mute/resubscribe fragment must swap exactly the toggled row and
    /// carry an out-of-band toast. A MUTED result renders the row with
    /// `data-status="muted"`, targets `#ws-{id}`, offers the Resubscribe control
    /// (so the next toggle reverses it), and emits the `#toast` OOB notification.
    #[test]
    fn settings_action_fragment_muted_row_and_oob_toast() {
        let html = SettingsActionFragment {
            row: SettingsRow {
                name: "Northwind".to_string(),
                muted: true,
                workspace_id: "ws-uuid-1".to_string(),
            },
            csrf: "csrf-token".to_string(),
            message: "Muted Northwind.".to_string(),
        }
        .render()
        .expect("fragment renders");

        // Row swap: outerHTML replaces exactly this row.
        assert!(
            html.contains(r#"id="ws-ws-uuid-1""#),
            "row anchor id:\n{html}"
        );
        assert!(
            html.contains(r#"data-status="muted""#),
            "muted marker:\n{html}"
        );
        assert!(html.contains("Northwind"), "workspace name:\n{html}");
        // A muted row offers the REVERSE action so the toggle is repeatable.
        assert!(
            html.contains(r#"hx-post="/account/notifications/resubscribe""#),
            "muted row offers resubscribe:\n{html}"
        );
        assert!(
            html.contains("csrf-token"),
            "row form carries the csrf token:\n{html}"
        );
        // Out-of-band on-page notification (distinct from the mute state).
        assert!(html.contains(r#"id="toast""#), "toast region:\n{html}");
        assert!(
            html.contains(r#"hx-swap-oob="true""#),
            "toast is out-of-band:\n{html}"
        );
        assert!(html.contains("Muted Northwind."), "toast message:\n{html}");
    }

    /// A SUBSCRIBED result renders `data-status="subscribed"` and offers the Mute
    /// control — the mirror image, proving the fragment toggles both directions.
    #[test]
    fn settings_action_fragment_subscribed_row_offers_mute() {
        let html = SettingsActionFragment {
            row: SettingsRow {
                name: "Contoso".to_string(),
                muted: false,
                workspace_id: "ws-uuid-2".to_string(),
            },
            csrf: "csrf-token".to_string(),
            message: "Resubscribed to Contoso.".to_string(),
        }
        .render()
        .expect("fragment renders");

        assert!(
            html.contains(r#"id="ws-ws-uuid-2""#),
            "row anchor id:\n{html}"
        );
        assert!(
            html.contains(r#"data-status="subscribed""#),
            "subscribed marker:\n{html}"
        );
        assert!(
            html.contains(r#"hx-post="/account/settings/mute""#),
            "subscribed row offers mute:\n{html}"
        );
        assert!(
            html.contains(r#"hx-swap-oob="true""#),
            "toast is out-of-band:\n{html}"
        );
        assert!(
            html.contains("Resubscribed to Contoso."),
            "toast message:\n{html}"
        );
    }

    /// The ONE board-columns builder (board-lane-management): one column per
    /// lane in BOARD order, header = the lane's label, cards filtered by
    /// `issue.state == lane.slug`, card URLs built from the request-path
    /// slugs. Added at DELIVER Phase 5: mutation testing showed the builder
    /// was only pinned through the browser lane. Kills the state-filter
    /// `==`→`!=` inversion and the `vec![]`/`vec![Default]` replacements.
    #[test]
    fn board_columns_builds_one_column_per_lane_with_state_filtered_cards() {
        let view = foundry_services::BoardView {
            lanes: vec![
                foundry_services::BoardLane {
                    slug: "backlog".to_string(),
                    label: "Backlog".to_string(),
                },
                foundry_services::BoardLane {
                    slug: "done".to_string(),
                    label: "Done".to_string(),
                },
            ],
            issues: vec![
                foundry_services::BoardIssue {
                    key: "GEN-1".to_string(),
                    number: 1,
                    title: "First".to_string(),
                    state: "backlog".to_string(),
                },
                foundry_services::BoardIssue {
                    key: "GEN-2".to_string(),
                    number: 2,
                    title: "Second".to_string(),
                    state: "done".to_string(),
                },
                foundry_services::BoardIssue {
                    key: "GEN-3".to_string(),
                    number: 3,
                    title: "Third".to_string(),
                    state: "backlog".to_string(),
                },
            ],
        };

        let columns = board_columns("general", "sandbox", &view);

        let shape: Vec<(&str, &str, Vec<&str>)> = columns
            .iter()
            .map(|column| {
                (
                    column.slug.as_str(),
                    column.label.as_str(),
                    column.cards.iter().map(|card| card.key.as_str()).collect(),
                )
            })
            .collect();
        assert_eq!(
            shape,
            vec![
                ("backlog", "Backlog", vec!["GEN-1", "GEN-3"]),
                ("done", "Done", vec!["GEN-2"]),
            ],
            "one column per lane in board order, cards filtered to THEIR lane"
        );
        let first_card = &columns[0].cards[0];
        assert_eq!(
            first_card.edit_url, "/team/general/project/sandbox/issues/1/edit",
            "card edit URL is built from the REQUEST-PATH slugs"
        );
        assert_eq!(
            first_card.state_url, "/team/general/project/sandbox/issues/1/state",
            "card state URL is built from the REQUEST-PATH slugs"
        );
    }

    /// A four-lane board in the DISCUSS journey's exact wrong order.
    fn wrong_order_board() -> foundry_services::BoardView {
        foundry_services::BoardView {
            lanes: ["backlog", "done", "staging", "in_progress"]
                .iter()
                .map(|s| foundry_services::BoardLane {
                    slug: (*s).to_string(),
                    label: (*s).to_string(),
                })
                .collect(),
            issues: Vec::new(),
        }
    }

    /// board-lane-reorder D5. Mutation testing found `is_first` unpinned:
    /// flipping `index == 0` to `!=` survived the whole suite, because the only
    /// coverage was end-to-end. `is_first` decides whether "Move list left"
    /// renders DISABLED, so an inverted flag arms the one control that must not
    /// be armed and disables every one that must be.
    #[test]
    fn only_the_leftmost_lane_is_first_and_only_the_rightmost_is_last() {
        let cols = board_columns("general", "sandbox", &wrong_order_board());
        assert_eq!(cols.len(), 4);
        let firsts: Vec<bool> = cols.iter().map(|c| c.is_first).collect();
        let lasts: Vec<bool> = cols.iter().map(|c| c.is_last).collect();
        assert_eq!(
            firsts,
            vec![true, false, false, false],
            "exactly the leftmost lane is first"
        );
        assert_eq!(
            lasts,
            vec![false, false, false, true],
            "exactly the rightmost lane is last"
        );
    }

    /// A one-lane board is BOTH ends at once — the degenerate case where both
    /// Move items must be disabled, and the one an off-by-one is likeliest to
    /// get wrong.
    #[test]
    fn a_sole_lane_is_both_the_first_and_the_last() {
        let view = foundry_services::BoardView {
            lanes: vec![foundry_services::BoardLane {
                slug: "backlog".to_string(),
                label: "Backlog".to_string(),
            }],
            issues: Vec::new(),
        };
        let cols = board_columns("general", "sandbox", &view);
        assert!(cols[0].is_first && cols[0].is_last);
        assert_eq!(cols[0].move_left_before, None, "nowhere to the left");
        assert_eq!(cols[0].move_right_before, None, "nowhere to the right");
    }

    /// The move-right neighbour arithmetic (`index + 2`), which mutation
    /// testing found unpinned — `+` swapped for `*` survived.
    ///
    /// This is the highest-consequence arithmetic in the feature and its
    /// failure is SILENT: "move right" means landing immediately BEFORE the
    /// lane two to the right, because lifting the mover out shifts everything
    /// after it left by one. Naming the lane ONE to the right instead asks the
    /// store to put the lane exactly where it already is — a NoOp, HTTP 200,
    /// board unchanged, no error anywhere. That exact bug reached the browser
    /// lane during DELIVER (a drag posted `before=staging` for Staging's own
    /// left neighbour) and only a board-order oracle caught it.
    #[test]
    fn move_right_names_the_lane_two_to_the_right_not_one() {
        let cols = board_columns("general", "sandbox", &wrong_order_board());
        // backlog(0) done(1) staging(2) in_progress(3)
        assert_eq!(
            cols[0].move_right_before.as_deref(),
            Some("staging"),
            "backlog moving right lands before staging, NOT before done —              before-done would leave it exactly where it is"
        );
        assert_eq!(
            cols[1].move_right_before.as_deref(),
            Some("in_progress"),
            "done moving right lands before in_progress"
        );
        assert_eq!(
            cols[2].move_right_before, None,
            "staging moving right becomes LAST, so it names no neighbour"
        );
        assert_eq!(
            cols[3].move_right_before, None,
            "the rightmost lane has nowhere to go; the item renders disabled"
        );
    }

    /// The mirror direction. "Move left" lands immediately before the lane one
    /// to the left — no adjustment, because removing the mover does not shift
    /// anything to ITS left.
    #[test]
    fn move_left_names_the_immediate_left_neighbour() {
        let cols = board_columns("general", "sandbox", &wrong_order_board());
        assert_eq!(cols[0].move_left_before, None, "the leftmost has none");
        assert_eq!(cols[1].move_left_before.as_deref(), Some("backlog"));
        assert_eq!(cols[2].move_left_before.as_deref(), Some("done"));
        assert_eq!(cols[3].move_left_before.as_deref(), Some("staging"));
    }

    /// The move URL is built from the REQUEST-PATH slugs, like every other
    /// board URL — never re-derived from a name (ADR-PROJECT-RENAME-001).
    #[test]
    fn the_move_url_is_built_from_request_path_slugs() {
        let cols = board_columns("general", "sandbox", &wrong_order_board());
        assert_eq!(
            cols[1].move_url, "/team/general/project/sandbox/lanes/done/move",
            "POST-only move route, addressed by the lane's own slug"
        );
    }
}
