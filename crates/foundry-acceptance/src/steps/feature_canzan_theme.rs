//! canzan-theme-system — the theme lane's step definitions.
//!
//! FULLY IMPLEMENTED as of step 05-03. DISTILL authored the scenarios and left
//! every step standing on a `scaffold()` panic behind an `@pending` tag, which
//! `acceptance.rs::filter_run` excludes from EVERY lane; DELIVER un-pended them
//! ONE AT A TIME, in slice order, starting with the oracle probe. The last two
//! (the degraded lanes) went green in 05-03, the `@pending` tags are gone, and
//! the `scaffold()` helper is gone with them — its removal is the compiler's own
//! proof that no step is still standing on it.
//!
//! `fail_on_skipped()` is on, so an undefined step FAILS the run rather than
//! silently skipping. That is the property that stops this lane going green over
//! nothing, and it stays on.
//!
//! The DISTILL obligations below are kept as the record of WHY the three
//! instruments are built the way they are — each one names a way this lane could
//! have gone green while measuring nothing.
//!
//! ==========================================================================
//! DELIVER OBLIGATION 1 — THE DEVICE-PREFERENCE ORACLE (blocking, do first)
//! ==========================================================================
//!
//! `support/browser_harness.rs` today has NO way to give a session a device
//! colour preference. Without one, a "dark mode" scenario can only drive dark by
//! stamping an explicit choice on the document — and then the
//! `@media (prefers-color-scheme: dark)` block is GREEN WHETHER OR NOT IT
//! EXISTS, because the attribute selector alone satisfies the assertion. The
//! media path is the DEFAULT state, the one most operators get. That is
//! pwa-mobile-rendering's ADR-003 trap one layer over, and it is the reason this
//! obligation blocks the slice rather than trailing it.
//!
//! MECHANISM — empirically verified, twice. Inject `--force-dark-mode` into
//! `goog:chromeOptions.args` at SESSION CREATION, the same idiom
//! `open_mobile_session` already establishes for `mobileEmulation.deviceMetrics`.
//! Measured against raw headless Chrome (`--dump-dom`) and against chromedriver
//! 151.0.7922.138 over W3C `POST /session` + `execute/sync`:
//!
//! ```text
//!   flags: <none>                                  matchMedia=false  cssvar=LIGHT
//!   flags: --force-dark-mode                       matchMedia=true   cssvar=DARK
//!   flags: --enable-features=WebContentsForceDark  matchMedia=false  cssvar=LIGHT
//! ```
//!
//! BOTH the `matchMedia` result AND the computed CSS custom property flip, so the
//! media block genuinely applies — not merely the JS API reporting a preference.
//!
//! `--enable-features=WebContentsForceDark` measurably does NOT work. It is
//! Chrome's auto-darkening feature, a DIFFERENT thing. Do not "fix" the flag to
//! it: that would silently return this lane to green-over-nothing.
//!
//! NOT CDP. `POST /session/{id}/goog/cdp/execute` was considered and rejected.
//! fantoccini 0.21.5 does expose `Client::issue_cmd` (`session.rs:338`) and
//! `session_id` (`client.rs:110`), so CDP was reachable — recorded here so nobody
//! reopens this as a discovery. It was rejected on DETERMINISM, not availability:
//! a runtime call can race page load where a session capability cannot, and the
//! capability needs no side-channel HTTP client and no new dependency.
//!
//! HELPERS TO ADD, as siblings of `new_session` / `open_mobile_session`. The
//! existing `Scripting` enum gets a `ColorScheme` peer and `open_session` takes
//! both, so the four combinations the feature file needs are expressible:
//!
//! ```text
//!   new_session()                            light device, scripting on   (SHIPPED, unchanged)
//!   new_session_without_scripting()          light device, scripting off  (SHIPPED, unchanged)
//!   new_dark_session()                       dark  device, scripting on   (NEW)
//!   new_dark_session_without_scripting()     dark  device, scripting off  (NEW)
//!   device_prefers_dark(&client) -> bool     the anti-vacuity probe       (NEW)
//! ```
//!
//! ANTI-VACUITY GUARD, MANDATORY. The baseline is `false`/LIGHT, so the guard
//! discriminates. `device_prefers_dark` reads
//! `window.matchMedia('(prefers-color-scheme: dark)').matches` and every
//! dark-by-device Given asserts it BEFORE asserting anything about foundry's own
//! rendering. If the flag ever stops taking effect the guard fails loudly instead
//! of the suite silently measuring the light palette twice. The `@oracle-probe`
//! scenario asserts both arms — dark session true, default session false — so the
//! probe itself cannot pass vacuously.
//!
//! ==========================================================================
//! DELIVER OBLIGATION 2 — THE STORAGE-REFUSED SESSION (measured, resolved)
//! ==========================================================================
//!
//! MEASURED, not assumed. Chrome's site-data content setting
//! (`profile.default_content_setting_values.cookies = 2`, applied through
//! `goog:chromeOptions.prefs`) makes stored-state access throw, against a real
//! `http://` origin under chromedriver 151 — `file://` would not have exercised
//! content settings at all:
//!
//! ```text
//!   no prefs (baseline)                     READ=ok              WRITE=ok
//!   cookies=2                               READ=SecurityError   WRITE=SecurityError
//!   cookies=2 + block_third_party_cookies   READ=SecurityError   WRITE=SecurityError
//! ```
//!
//! BOTH arms throw, not just the write. For `theme.js` that means the stored-choice
//! read throws, its catch returns "follow the device", and the page themes from the
//! device — a genuine, observable behaviour. Build the helper with this pref; there
//! is no fallback to take and none is documented, because none is needed.
//!
//! THE WRITE GUARD HAS NO SCENARIO, AND CANNOT. Blocking site data also blocks the
//! session cookie, so no signed-in screen is reachable. And the control mounts only
//! at `.sidebar__user` (`templates/partials/sidebar.html:10`), inside
//! `partials/sidebar.html`, which is included by `templates/app_shell.html:4` and
//! nothing else. `templates/signin.html:1` extends `base.html`, as do 14 other
//! templates; only 11 extend `app_shell.html`. So under this pref every reachable
//! page has no toggle: "storage is refused" and "the control exists" are mutually
//! exclusive BY CONSTRUCTION, not by harness limitation.
//!
//! Do NOT stub a throwing storage accessor by script injection to get around this.
//! It would test the stub, not the browser, and it would be the only assertion in
//! this lane that does not exercise a real substrate. Filling storage to its quota
//! was also considered and rejected: it is a real exception, but quota semantics
//! vary by platform and a short value overwriting an existing short key may not
//! throw at all — a flaky oracle for a failure mode with no user-visible symptom.
//!
//! The read guard covers the path that has a real consequence (script dies at parse
//! time -> no theming anywhere). The write guard's only symptom is an uncaught error
//! in a console no operator reads. See feature-delta § Divergences.
//!
//! ==========================================================================
//! DELIVER OBLIGATION 3 — CONTRAST IS COMPUTED, NEVER RESTATED
//! ==========================================================================
//!
//! The contrast scenarios must COMPUTE the ratio from colours resolved in the
//! live browser: read the foreground, resolve the effective background by walking
//! ancestors for the first non-transparent value, convert to relative luminance,
//! and compare. They must NOT restate the six figures recorded in the token
//! comments — a test that asserts a human's arithmetic against itself proves
//! nothing, and KPI 3 explicitly requires re-verification in DELIVER.
//!
//! The ancestor walk is also WHY the opaque-surface rule exists: a translucent
//! tinted surface resolves to its unblended colour under that algorithm and reads
//! as a failure on a perfectly legible page. The dashboard scenario asserts the
//! project key chip is opaque for exactly this reason.
//!
//! ==========================================================================
//! KNOWN GAP — THE FIRST-FRAME COLOUR IS NOT OBSERVABLE HERE
//! ==========================================================================
//!
//! The flash scenario cannot sample the painted colours of the FIRST frame. Doing
//! that soundly needs a paint-level capture surface this suite deliberately does
//! not use. What it asserts instead is layered, and the layering is deliberate:
//!
//!   (a) LOAD-BEARING, deterministic — the theme script is fetched and executed
//!       before the browser is permitted to paint. A source-level fact: the tag
//!       sits in the head and carries no attribute that would defer it. Goes RED
//!       the instant the tag is moved to the foot of the body or given
//!       defer/async/module, which DISCUSS names as the single most likely
//!       regression in this feature.
//!   (b) SUPPORTING, measured — the script's fetch completed before the page's
//!       first contentful paint, read from the browser's own paint timing.
//!
//! (b) can pass BY LUCK on a fast loopback even with a deferred script, so it can
//! produce a false GREEN. It cannot produce a false RED. It is recorded as a
//! supporting measurement, not the guarantee. Do not promote it to load-bearing
//! and do not delete (a) in favour of it.
//!
//! ==========================================================================
//! WHY ITS OWN STEP MODULE
//! ==========================================================================
//!
//! The acceptance crate carries one `feature_*.rs` step module per feature.
//! cucumber-rs requires globally-unique step text, so each feature owns its
//! phrases. The Background lines are the SHIPPED HTTP-lane seed steps
//! (`feature_board_new_issue.rs`): they seed Acme / Mei / Backend / Sandbox and
//! spawn the ONE shared `InProcHarness`. The browser Givens below open a
//! fantoccini session against THAT SAME in-process origin, so both lanes exercise
//! one app — the same choice `feature_pwa_mobile.rs` made.

use crate::support::browser_harness;
use crate::support::harness::signed_in_get;
use crate::support::rail_reading;
use crate::support::served_markup::head_scripts;
use crate::world::FoundryWorld;
use cucumber::{given, then, when};
use fantoccini::Locator;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Open a DARK-DEVICE session and REFUSE to continue unless the browser agrees.
///
/// The guard is the load-bearing part, not the constructor. Nine scenarios (the
/// dark-by-device ones) carry no explicit Then-step re-assertion and rely
/// ENTIRELY on this: if `--force-dark-mode` ever stops taking effect, without the
/// guard all nine would pass while rendering LIGHT — the suite measuring the light
/// palette twice and calling it dark-mode coverage. So this fails the scenario
/// BEFORE staging anything.
#[given(regex = r"^a browser session whose device preference is dark$")]
async fn given_a_browser_session_whose_device_preference_is_dark(world: &mut FoundryWorld) {
    let browser = browser_harness::new_dark_session().await;
    assert!(
        browser_harness::device_prefers_dark(&browser).await,
        "the device-preference oracle is BROKEN: a session opened with --force-dark-mode \
         reports window.matchMedia('(prefers-color-scheme: dark)').matches == false, so the \
         @media (prefers-color-scheme: dark) block would never apply and every dark-by-device \
         scenario would silently measure the LIGHT palette. Do NOT weaken this assertion and do \
         NOT substitute --enable-features=WebContentsForceDark (Chrome's auto-darkening feature \
         — measured, it flips neither matchMedia nor the computed custom property). See \
         support/browser_harness.rs::ColorScheme."
    );
    world.browser = Some(browser);
}

#[given(regex = r"^the browser reports that its device prefers dark$")]
#[then(regex = r"^the browser reports that its device prefers dark$")]
async fn given_the_browser_reports_that_its_device_prefers_dark(world: &mut FoundryWorld) {
    let browser = world
        .browser
        .as_ref()
        .expect("a browser session must have been opened first");
    assert!(
        browser_harness::device_prefers_dark(browser).await,
        "the browser does not report a dark device preference"
    );
}

/// The SECOND arm of the probe, and the reason it cannot pass vacuously: the
/// baseline is `false`, so "dark session reports true" only means something
/// alongside "unstated session reports false". Without this arm a `matchMedia`
/// shim that always answered `true` would satisfy the first arm.
#[then(
    regex = r"^a browser session with no stated device preference reports that it prefers light$"
)]
async fn then_a_browser_session_with_no_stated_device_preference_reports(
    _world: &mut FoundryWorld,
) {
    let browser = browser_harness::new_session().await;
    let prefers_dark = browser_harness::device_prefers_dark(&browser).await;
    assert!(
        !prefers_dark,
        "a session with NO stated device preference reports it prefers dark — the oracle no \
         longer discriminates, so a dark assertion would hold against any session and every \
         dark-by-device scenario would be green over nothing"
    );
}

#[given(regex = r#"^the operator opens the "Sandbox" board$"#)]
#[when(regex = r#"^the operator opens the "Sandbox" board$"#)]
async fn given_the_operator_opens_the_sandbox_board(world: &mut FoundryWorld) {
    open_the_board(world).await;
}

#[then(
    regex = r"^the page frame, the rail, the lane columns and every issue card render in the dark palette$"
)]
async fn then_the_page_frame_the_rail_the_lane_columns_and(world: &mut FoundryWorld) {
    assert_renders_in(browser_of(world), DARK).await;
}

/// The sweep, and the oracle for "a light-palette colour" is COMPUTED rather
/// than enumerated: render the SAME board on a light device, collect every
/// opaque colour it paints, and assert the dark render shares none of them.
///
/// Enumerating the light values by hand would only catch the ones the author
/// remembered — and the defect this scenario exists to catch is precisely the
/// rule the author FORGOT (the rail carried fifteen literals and no tokens).
/// Any rule left un-re-pointed paints the same colour on both devices, so it
/// lands in the intersection whether or not anyone anticipated it.
#[then(regex = r"^no surface on the screen renders in a light-palette colour$")]
async fn then_no_surface_on_the_screen_renders_in_a_light(world: &mut FoundryWorld) {
    // Painted ELEMENT BY ELEMENT, not as a set of colours. The brand palette
    // shares tokens between its two faces (white is the light page and the dark
    // text, graphite the light text and the dark card), so a colour-set
    // intersection would flag the brand itself. What a rule left off the seam
    // does is paint the SAME element the SAME colour on both devices — that is
    // the comparison.
    let dark_paint = painted_by_element(browser_of(world)).await;
    let light = light_device_board(world).await;
    let light_paint = painted_by_element(&light).await;
    light.close().await.ok();

    let unmoved = unmoved_surfaces(&dark_paint, &light_paint);
    assert!(
        unmoved.is_empty(),
        "the dark board paints {} surface(s) in the same colour the LIGHT board paints them, so \
         those surfaces never moved onto the token seam:\n  - {}",
        unmoved.len(),
        unmoved.join("\n  - ")
    );
}

/// A session with NO stated device preference — and the probe is asserted here
/// too, in the same shape as the dark Given. The light arm is the baseline the
/// dark arm discriminates against; if it ever started reporting dark, the
/// "explicit dark choice overrules a LIGHT device" scenario would be green
/// without the attribute block existing at all.
#[given(regex = r"^a browser session whose device preference is light$")]
async fn given_a_browser_session_whose_device_preference_is_light(world: &mut FoundryWorld) {
    let browser = browser_harness::new_session().await;
    assert!(
        !browser_harness::device_prefers_dark(&browser).await,
        "a session with NO stated device preference reports that it prefers dark — the oracle no \
         longer discriminates, so a scenario that means to drive a LIGHT device would be driving \
         a dark one and asserting nothing about the explicit-choice path"
    );
    world.browser = Some(browser);
}

#[then(regex = r"^the page renders on canzan's white background with canzan's black accent$")]
async fn then_the_page_renders_on_canzan_s_paper_background_with(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    assert_renders_in(browser, LIGHT).await;
    let painted = painted_opaque_colours(browser).await;
    assert!(
        painted.contains_key(&LIGHT.black),
        "canzan's black accent ({}) is painted nowhere on the light board — it was retired \
         without a replacement reaching the screen. Painted: {:?}",
        hex(LIGHT.black),
        painted.values().collect::<Vec<_>>()
    );
}

#[then(regex = r"^foundry's former blue and indigo accents appear nowhere on the screen$")]
async fn then_foundry_s_former_blue_and_indigo_accents_appear_nowhere(world: &mut FoundryWorld) {
    let painted = painted_opaque_colours(browser_of(world)).await;
    for (label, retired) in RETIRED_ACCENTS {
        assert!(
            !painted.contains_key(&retired),
            "the retired accent {label} still paints `{}` on the light board — three competing \
             hues were supposed to collapse into one accent (D-02)",
            painted[&retired]
        );
    }
}

#[given(regex = r"^the operator has already chosen the dark theme$")]
async fn given_the_operator_has_already_chosen_the_dark_theme(world: &mut FoundryWorld) {
    store_theme_choice(world, "dark").await;
}

#[then(regex = r"^the board renders in the dark palette$")]
async fn then_the_board_renders_in_the_dark_palette(world: &mut FoundryWorld) {
    assert_renders_in(browser_of(world), DARK).await;
}

#[given(regex = r"^the operator has already chosen the light theme$")]
async fn given_the_operator_has_already_chosen_the_light_theme(world: &mut FoundryWorld) {
    store_theme_choice(world, "light").await;
}

/// The assertion the `:not([data-theme="light"])` guard exists for. The device
/// says dark (the Given asserted the browser agrees) and the operator said
/// light; delete the guard from the media block and this is the only thing in
/// the suite that goes red.
#[then(regex = r"^the board renders in the light palette$")]
async fn then_the_board_renders_in_the_light_palette(world: &mut FoundryWorld) {
    assert_renders_in(browser_of(world), LIGHT).await;
}

#[when(regex = r"^the operator selects an issue card with the keyboard$")]
async fn when_the_operator_selects_an_issue_card_with_the_keyboard(world: &mut FoundryWorld) {
    select_first_card_with_the_keyboard(browser_of(world)).await;
}

#[then(regex = r"^the selected card carries the selection ring as an outline$")]
async fn then_the_selected_card_carries_the_selection_ring_as_an(world: &mut FoundryWorld) {
    assert_selection_ring_is_an_outline(browser_of(world), DARK).await;
}

#[then(regex = r"^the ring is present in the light palette as well as the dark one$")]
async fn then_the_ring_is_present_in_the_light_palette_as(world: &mut FoundryWorld) {
    let light = light_device_board(world).await;
    select_first_card_with_the_keyboard(&light).await;
    assert_selection_ring_is_an_outline(&light, LIGHT).await;
    light.close().await.ok();
}

#[then(regex = r"^every body-size text pair on the board and rail reaches at least 4\.5 to 1$")]
async fn then_every_body_size_text_pair_on_the_board_and(world: &mut FoundryWorld) {
    assert_text_contrast(browser_of(world), "dark", true).await;
}

#[then(regex = r"^every large-text pair reaches at least 3 to 1$")]
async fn then_every_large_text_pair_reaches_at_least_3_to_1(world: &mut FoundryWorld) {
    assert_text_contrast(browser_of(world), "dark", false).await;
}

#[then(
    regex = r"^every control outside the left nav is identified by its own fill or border at 3 to 1$"
)]
async fn then_every_control_outside_the_rail_is_identified_by_its_shape(world: &mut FoundryWorld) {
    assert_shape_identifies_controls_outside_the_rail(browser_of(world), "dark").await;
}

#[then(
    regex = r"^a control inside the left nav is read for the word it draws instead, legible at 4\.5 to 1$"
)]
async fn then_a_rail_control_is_read_for_the_word_it_draws(world: &mut FoundryWorld) {
    assert_rail_words_are_legible(browser_of(world), "dark", Some("Sign out")).await;
}

#[then(regex = r"^the same holds when the device preference is light$")]
async fn then_the_same_holds_when_the_device_preference_is_light(world: &mut FoundryWorld) {
    let light = light_device_board(world).await;
    assert_text_contrast(&light, "light", true).await;
    assert_text_contrast(&light, "light", false).await;
    assert_shape_identifies_controls_outside_the_rail(&light, "light").await;
    assert_rail_words_are_legible(&light, "light", Some("Sign out")).await;
    light.close().await.ok();
}

// ----- the nav's other two layouts: narrowed to icons, and a phone ----------

/// The narrowed layout, reached the operator's own way: one press of the control
/// that narrows the nav, then the keyboard onto Sign out, which is what reveals
/// the word in its own box beside the strip.
async fn narrow_the_nav_and_stop_on_sign_out(client: &fantoccini::Client) {
    client
        .find(Locator::Css(rail_reading::NAV_CONTROL))
        .await
        .expect("the control that narrows the left nav")
        .click()
        .await
        .expect("press the control that narrows the left nav");
    let reading = rail_reading::read_nav(client).await;
    assert!(
        reading["marked"].as_bool().unwrap_or(false),
        "the nav did not narrow when its control was pressed, so this scenario would read the open \
         layout and call it the narrowed one"
    );
    let focus = rail_reading::tab_until_this_member_holds_focus(client, "Sign out").await;
    assert!(
        focus["labelPresent"].as_bool().unwrap_or(false),
        "Sign out holds the keyboard but carries no word to reveal at all: {focus}"
    );
}

#[when(regex = r"^the operator narrows the nav and stops on Sign out with the keyboard$")]
async fn when_the_operator_narrows_the_nav_and_stops_on_sign_out(world: &mut FoundryWorld) {
    narrow_the_nav_and_stop_on_sign_out(browser_of(world)).await;
}

#[then(regex = r"^no control inside the left nav is asked for a fill or an outline of its own$")]
async fn then_no_rail_control_owes_an_outline(world: &mut FoundryWorld) {
    assert_the_rail_controls_owe_no_boundary(browser_of(world), "dark").await;
}

#[then(
    regex = r"^a control outside the left nav is still read for its own fill or outline at 3 to 1$"
)]
async fn then_a_control_outside_the_rail_is_still_read(world: &mut FoundryWorld) {
    assert_shape_identifies_controls_outside_the_rail(browser_of(world), "dark").await;
}

#[then(
    regex = r"^the word the narrowed nav shows her reaches 4\.5 to 1 against the box it is drawn in$"
)]
async fn then_the_revealed_word_is_legible(world: &mut FoundryWorld) {
    assert_rail_words_are_legible(browser_of(world), "dark", Some("Sign out")).await;
}

#[then(regex = r"^the same holds with the nav narrowed in the light palette$")]
async fn then_the_same_holds_with_the_nav_narrowed_in_light(world: &mut FoundryWorld) {
    let light = light_device_board(world).await;
    narrow_the_nav_and_stop_on_sign_out(&light).await;
    assert_the_rail_controls_owe_no_boundary(&light, "light").await;
    assert_shape_identifies_controls_outside_the_rail(&light, "light").await;
    assert_rail_words_are_legible(&light, "light", Some("Sign out")).await;
    light.close().await.ok();
}

/// Her phone, in the palette she chose for herself: the emulated device carries
/// no device preference, so the palette comes from the choice the application
/// remembers for her, which is the operator's own public way to either one.
async fn phone_board_in(world: &FoundryWorld, choice: &str) -> fantoccini::Client {
    let browser = browser_harness::open_mobile_session().await;
    let base = world.harness.as_ref().expect("harness").base_url();
    browser
        .goto(&format!("{base}/sign-in"))
        .await
        .expect("reach the origin so a choice can be stored against it");
    browser
        .execute(
            "try { window.localStorage.setItem(arguments[0], arguments[1]); } catch (err) {}
             return true;",
            vec![
                serde_json::Value::String(THEME_STORAGE_KEY.to_string()),
                serde_json::Value::String(choice.to_string()),
            ],
        )
        .await
        .expect("store the palette the operator chose");
    land_on_board(&browser, world).await;
    let painted = browser
        .execute(
            "return document.documentElement.getAttribute('data-theme');",
            Vec::new(),
        )
        .await
        .expect("read the palette the phone is in");
    assert_eq!(
        painted.as_str(),
        Some(choice),
        "the phone is in the {:?} palette instead of the {choice:?} one this row is about, so \
         whatever it measures is the other palette",
        painted.as_str().unwrap_or("none at all")
    );
    browser
}

#[given(
    regex = r#"^the operator opens the "Sandbox" board on her phone, in the (dark|light) palette$"#
)]
async fn given_the_board_on_her_phone(world: &mut FoundryWorld, palette: String) {
    seed_sandbox_issue(world).await;
    let browser = phone_board_in(world, &palette).await;
    world.browser = Some(browser);
}

#[then(regex = r"^no ratio is read for a nav control that draws no word there$")]
async fn then_no_ratio_is_read_for_a_wordless_rail_control(world: &mut FoundryWorld) {
    assert_no_word_is_drawn_by_sign_out(browser_of(world), "dark").await;
}

#[then(regex = r"^the same holds on her phone in the light palette$")]
async fn then_the_same_holds_on_her_phone_in_light(world: &mut FoundryWorld) {
    let light = phone_board_in(world, "light").await;
    assert_the_rail_controls_owe_no_boundary(&light, "light").await;
    assert_shape_identifies_controls_outside_the_rail(&light, "light").await;
    assert_no_word_is_drawn_by_sign_out(&light, "light").await;
    light.close().await.ok();
}

/// THE LAYOUT THAT DRAWS NO WORD, asserted rather than assumed. On a phone the
/// bar is a row of glyphs and the word of each member is clipped out of it, so
/// there is no drawn word to read a ratio off — which is exactly why the
/// exemption cannot be keyed on one. The glyph is asserted present with it: a
/// member that drew neither a word nor a glyph would satisfy "no word read"
/// while showing the operator nothing.
async fn assert_no_word_is_drawn_by_sign_out(client: &fantoccini::Client, palette_name: &str) {
    let read = assert_rail_words_are_legible(client, palette_name, None).await;
    assert!(
        !read.iter().any(|word| word == "Sign out"),
        "{palette_name} palette, her phone: the bar draws the word {:?} for a nav control, so a \
         ratio was read where this row says none is owed. On a phone every member of the bar is a \
         glyph with its word clipped out of it; a drawn word here means the bar is laid out as the \
         desk nav is, and the bar-height promise is being measured on the wrong layout. Words \
         read: {read:?}",
        read.first().cloned().unwrap_or_default()
    );
    let glyphs = client
        .find_all(Locator::Css(
            ".sidebar form[action='/sign-out'] button svg.sidebar__icon",
        ))
        .await
        .expect("look for the glyph the way out draws on a phone");
    assert_eq!(
        glyphs.len(),
        1,
        "{palette_name} palette, her phone: the way out draws {} glyph(s) in the bar. With its \
         word clipped out of the bar the glyph is the only thing left to find it by, so a member \
         that draws neither is one the operator cannot use at all.",
        glyphs.len()
    );
}

/// KPI 4's render-contract half. These selectors are the acceptance suite's own
/// vocabulary across ~66 feature files, so a restyle that renamed one would take
/// the whole suite with it — this asserts the guarantee directly rather than
/// leaving it to be discovered as collateral damage.
#[then(regex = r"^every semantic surface the board is built from is still present$")]
async fn then_every_semantic_surface_the_board_is_built_from_is(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    for selector in [
        ".app-shell",
        ".app-shell__content",
        ".sidebar",
        ".sidebar__brand",
        ".sidebar__monogram",
        ".sidebar__workspace",
        ".sidebar__nav",
        ".sidebar__item",
        ".sidebar__item--active",
        ".sidebar__user",
        ".board",
        ".column",
        ".issue-card",
    ] {
        let count = count_of(browser, selector).await;
        assert!(
            count > 0,
            "`{selector}` is no longer on the board — the restyle churned a render-contract \
             selector the acceptance suite selects on (D-11). Restyle, never rename."
        );
    }
}

#[then(regex = r"^every lane column still declares which lane it is$")]
async fn then_every_lane_column_still_declares_which_lane_it_is(world: &mut FoundryWorld) {
    assert_every_marker_present(browser_of(world), ".column", "data-column").await;
}

#[then(regex = r"^every issue card still declares which issue it is$")]
async fn then_every_issue_card_still_declares_which_issue_it_is(world: &mut FoundryWorld) {
    assert_every_marker_present(browser_of(world), ".issue-card", "data-issue-key").await;
}

// ---------------------------------------------------------------------------
// BRAND CHROME — the HTTP lane. The ONE scenario in this feature with no browser.
//
// The three literals this scenario governs live OUTSIDE the stylesheet and
// outside the `--cz-*` contract: `base.html`'s `theme-color` meta and the
// manifest's `theme_color` / `background_color`. They are MARKUP FACTS, present
// in the bytes foundry serves, so a fantoccini session would add a chromedriver
// dependency and buy nothing.
//
// The oracle for "a canzan contract value" is READ FROM THE SERVED STYLESHEET,
// never enumerated here. Hard-coding `#fbfbf9` / `#0a0c0b` into these steps
// would let the markup and the token seam drift apart while both halves of the
// suite stayed green — the test would pin the literal instead of the contract.
// Fetching the stylesheet the page actually links, and demanding the meta values
// BE `--cz-bg` bindings, is the assertion the criterion asks for.
// ---------------------------------------------------------------------------

/// The board page over real HTTP, signed in as Mei. Stored in `last_body`, the
/// shared HTTP-lane slot every other feature's Then-steps read.
#[given(regex = r#"^the operator requests the "Sandbox" board page$"#)]
async fn given_the_operator_requests_the_sandbox_board_page(world: &mut FoundryWorld) {
    let outcome = {
        let harness = world.harness.as_ref().expect("harness");
        let http = world.http.as_ref().expect("http");
        signed_in_get(
            harness,
            http,
            MEI_EMAIL,
            MEI_PASSWORD,
            &format!("/team/{TEAM_SLUG}/project/{PROJECT_SLUG}"),
        )
        .await
    };
    assert_eq!(
        outcome.status,
        reqwest::StatusCode::OK,
        "requesting the Sandbox board page returned {} instead of 200 — nothing below can read \
         the served markup",
        outcome.status
    );
    world.last_body = Some(outcome.body);
}

#[then(regex = r"^the page states one brand colour for a light device and another for a dark one$")]
async fn then_the_page_states_one_brand_colour_for_a_light(world: &mut FoundryWorld) {
    let metas = theme_color_metas(served_page(world));
    assert_eq!(
        metas.len(),
        2,
        "the page declares {} theme-color meta(s), not the light/dark pair: {metas:?}. A single \
         meta paints ONE brand colour on every device, which is the off-contract literal this \
         step retires.",
        metas.len()
    );
    let light = media_scoped(&metas, "light");
    let dark = media_scoped(&metas, "dark");
    assert_ne!(
        light, dark,
        "both theme-color metas carry {light} — the pair is media-scoped but states one colour \
         twice, so the browser chrome cannot follow the device"
    );
}

#[then(regex = r"^both brand colours are canzan contract values$")]
async fn then_both_brand_colours_are_canzan_contract_values(world: &mut FoundryWorld) {
    let metas = theme_color_metas(served_page(world));
    let light = media_scoped(&metas, "light");
    let dark = media_scoped(&metas, "dark");
    let bindings = cz_bg_bindings(&served_stylesheet(world).await);
    assert_eq!(
        light, bindings.light,
        "the light theme-color meta states {light}, but the token seam binds --cz-bg to {} in \
         :root — the browser chrome and the page it frames would paint different colours",
        bindings.light
    );
    assert!(
        bindings.dark.contains(&dark),
        "the dark theme-color meta states {dark}, which no dark region of the stylesheet binds \
         --cz-bg to ({:?}) — it is off the canzan contract",
        bindings.dark
    );
}

#[then(
    regex = r"^the installable app description still declares its brand and background colours$"
)]
async fn then_the_installable_app_description_still_declares_its_brand_and(
    world: &mut FoundryWorld,
) {
    let manifest = served_manifest(world).await;
    let bindings = cz_bg_bindings(&served_stylesheet(world).await);
    let on_contract = bindings.all();
    // The KEYS are load-bearing beyond this feature: pwa-mobile-rendering asserts
    // their presence, so the values may move and the keys may not (D-07).
    for key in ["theme_color", "background_color"] {
        let declared = manifest
            .get(key)
            .and_then(|v| v.as_str())
            .map(normalise_colour)
            .unwrap_or_else(|| {
                panic!(
                    "the web app manifest no longer declares `{key}` — pwa-mobile-rendering \
                     asserts both keys are present. Move the VALUE onto the contract; never drop \
                     the key."
                )
            });
        assert!(
            on_contract.contains(&declared),
            "the manifest declares `{key}: {declared}`, which no region of the stylesheet binds \
             --cz-bg to ({on_contract:?}) — the installed app's brand colour is off the canzan \
             contract"
        );
    }
}

fn served_page(world: &FoundryWorld) -> &str {
    world
        .last_body
        .as_deref()
        .expect("the board page must have been requested first")
}

/// Every `<meta name="theme-color">` the served page declares, as
/// `(media attribute, normalised content)`, in document order.
fn theme_color_metas(body: &str) -> Vec<(String, String)> {
    let doc = scraper::Html::parse_document(body);
    let selector = scraper::Selector::parse(r#"meta[name="theme-color"]"#).expect("valid selector");
    doc.select(&selector)
        .map(|el| {
            (
                el.value().attr("media").unwrap_or_default().to_string(),
                normalise_colour(el.value().attr("content").unwrap_or_default()),
            )
        })
        .collect()
}

/// The single meta scoped to `prefers-color-scheme: <scheme>`, or a loud failure
/// naming what the page declares instead.
fn media_scoped(metas: &[(String, String)], scheme: &str) -> String {
    let needle = format!("prefers-color-scheme: {scheme}");
    let compact = needle.replace(' ', "");
    let matched: Vec<&(String, String)> = metas
        .iter()
        .filter(|(media, _)| {
            let flat = media.replace(' ', "");
            flat.contains(&compact)
        })
        .collect();
    assert_eq!(
        matched.len(),
        1,
        "the page declares {} theme-color meta(s) scoped to `{needle}`, not exactly one: \
         {metas:?}",
        matched.len()
    );
    matched[0].1.clone()
}

/// The `--cz-bg` bindings the served stylesheet actually carries, split into the
/// `:root` (light) one and the dark-region ones. `--cz-bg-2` is a DIFFERENT
/// token and is excluded by matching the colon.
struct CzBackgrounds {
    light: String,
    dark: Vec<String>,
}

impl CzBackgrounds {
    fn all(&self) -> Vec<String> {
        let mut all = vec![self.light.clone()];
        all.extend(self.dark.iter().cloned());
        all
    }
}

fn cz_bg_bindings(css: &str) -> CzBackgrounds {
    let mut values: Vec<(usize, String)> = Vec::new();
    let mut cursor = 0usize;
    while let Some(offset) = css[cursor..].find("--cz-bg:") {
        let at = cursor + offset;
        let rest = &css[at + "--cz-bg:".len()..];
        let end = rest
            .find(';')
            .expect("a custom property ends in a semicolon");
        values.push((
            at,
            normalise_colour(&resolve_brand_token(css, &rest[..end])),
        ));
        cursor = at + "--cz-bg:".len();
    }
    assert!(
        values.len() >= 2,
        "the stylesheet binds --cz-bg {} time(s); the token seam binds it in a light region and \
         at least one dark region, so there is nothing to check the brand chrome against",
        values.len()
    );
    // The seam's :root region comes first, before any dark block — assert that
    // rather than assume it, so a reordered stylesheet fails loudly instead of
    // silently swapping the two arms of this scenario.
    let first_dark_region = css
        .find("prefers-color-scheme: dark")
        .expect("the stylesheet must carry a device-driven dark region");
    assert!(
        values[0].0 < first_dark_region,
        "the first --cz-bg binding sits inside a dark region — the light arm of the brand chrome \
         would be checked against a dark value"
    );
    CzBackgrounds {
        light: values[0].1.clone(),
        dark: values[1..].iter().map(|(_, v)| v.clone()).collect(),
    }
}

/// The stylesheet the served page ACTUALLY links, fetched over HTTP — so a
/// re-hash never touches this glue and the bytes checked are the bytes shipped.
async fn served_stylesheet(world: &FoundryWorld) -> String {
    let href = linked_href(served_page(world), "link[rel=\"stylesheet\"]");
    fetch_text(world, &href).await
}

/// The web app manifest the served page ACTUALLY links, parsed as JSON.
async fn served_manifest(world: &FoundryWorld) -> serde_json::Value {
    let href = linked_href(served_page(world), "link[rel=\"manifest\"]");
    let body = fetch_text(world, &href).await;
    serde_json::from_str(&body)
        .unwrap_or_else(|e| panic!("the served web app manifest at {href} is not valid JSON: {e}"))
}

fn linked_href(body: &str, css_selector: &str) -> String {
    let doc = scraper::Html::parse_document(body);
    let selector = scraper::Selector::parse(css_selector).expect("valid selector");
    doc.select(&selector)
        .next()
        .and_then(|el| el.value().attr("href"))
        .unwrap_or_else(|| panic!("the served page declares no `{css_selector}`"))
        .to_string()
}

async fn fetch_text(world: &FoundryWorld, path: &str) -> String {
    let base = world.harness.as_ref().expect("harness").base_url();
    let http = world.http.as_ref().expect("http");
    let resp = http
        .get(format!("{base}{path}"))
        .send()
        .await
        .unwrap_or_else(|e| panic!("GET {path} failed to send: {e}"));
    assert_eq!(
        resp.status(),
        reqwest::StatusCode::OK,
        "GET {path} returned {} instead of 200",
        resp.status()
    );
    resp.text().await.unwrap_or_default()
}

/// A seam role binds to a brand token (`--cz-bg: var(--color-white)`); the
/// brand token holds the literal. Resolve one level of `var(--color-*)` to the
/// literal the stylesheet declares for it, so the chrome is compared with the
/// colour the page actually paints.
fn resolve_brand_token(css: &str, raw: &str) -> String {
    let value = raw.trim();
    let Some(name) = value
        .strip_prefix("var(")
        .and_then(|v| v.strip_suffix(')'))
        .map(str::trim)
    else {
        return value.to_string();
    };
    let declaration = format!("{name}:");
    let at = css.find(&declaration).unwrap_or_else(|| {
        panic!("the stylesheet binds a seam role to {name}, which it never declares")
    });
    let rest = &css[at + declaration.len()..];
    let end = rest
        .find(';')
        .expect("a custom property ends in a semicolon");
    rest[..end].trim().to_string()
}

/// Colours are compared as normalised text: trimmed and lower-cased, so
/// `#FFFFFF` and `#ffffff` are the same contract value.
fn normalise_colour(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
}

// ===========================================================================
// S02 — the remaining surfaces (US-CTS-02)
//
// Four surface groups S01 deliberately left alone BECAUSE none of them used a
// token: the dashboard (21 literals), the dialog (2), the shortcut overlay (7)
// and the fifteen chrome-less templates, which own no rules at all and are
// therefore proved by `body` being tokenised rather than by anything of their
// own. Every assertion below reads the LIVE browser; every ratio is COMPUTED
// from resolved colours (DELIVER obligation 3), never restated.
// ===========================================================================

/// The shortcut overlay, in the ADR-003 host that is DISTINCT from `#modal-root`.
const OVERLAY_SELECTOR: &str = "#kb-overlay-root .keyboard-help";
/// The new-issue dialog's raised card, and the scrim it floats on.
const DIALOG_SELECTOR: &str = "#modal-root [data-modal='new-issue'] .modal-dialog";
const DIALOG_SCRIM_SELECTOR: &str = "#modal-root [data-modal='new-issue']";
const DIALOG_TITLE_FIELD: &str = "#modal-root [data-modal='new-issue'] input[name='title']";

/// `?` — the shipped binding — rather than injecting the fragment, so an
/// overlay that stopped opening fails HERE instead of being simulated into
/// existence and then measured.
#[when(regex = r"^the operator opens the keyboard shortcut list$")]
async fn when_the_operator_opens_the_keyboard_shortcut_list(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    browser_harness::wait_for_kb_ready(browser).await;
    browser_harness::press_key(browser, "?").await;
    browser
        .wait()
        .at_most(WAIT_TIMEOUT)
        .for_element(Locator::Css(OVERLAY_SELECTOR))
        .await
        .expect("pressing `?` must render GET /keyboard-help into #kb-overlay-root");
}

#[then(regex = r"^the list, its keycaps and the layer behind it all render in the dark palette$")]
async fn then_the_list_its_keycaps_and_the_layer_behind_it(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    assert_resolved_colours(
        browser,
        DARK,
        &[
            (OVERLAY_SELECTOR, "background-color", DARK.surface),
            (OVERLAY_SELECTOR, "color", DARK.text),
            (OVERLAY_SELECTOR, "border-top-color", DARK.line),
            (
                "#kb-overlay-root .keyboard-help dt",
                "background-color",
                DARK.bg_2,
            ),
            (
                "#kb-overlay-root .keyboard-help dt",
                "border-top-color",
                DARK.line,
            ),
            ("#kb-overlay-root .keyboard-help dd", "color", DARK.muted),
        ],
    )
    .await;
    assert_scrim_deepens(browser, "#kb-overlay-root", DARK, "the shortcut overlay").await;
}

#[then(
    regex = r"^the shortcut text and the keycap text each reach at least 4\.5 to 1 against the surface behind them$"
)]
async fn then_the_shortcut_text_and_the_keycap_text_each_reach(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    // At least three body-size pairs: the heading, a keycap `dt` and its `dd`.
    assert_text_contrast_within(browser, OVERLAY_SELECTOR, "dark", true, 3).await;
    assert_text_contrast_within(browser, OVERLAY_SELECTOR, "dark", false, 0).await;
}

/// The signed-in landing "/". The Background already seeded the Sandbox project,
/// so the card grid the scenario measures is real data rather than staged
/// markup.
#[when(regex = r"^the operator opens the dashboard$")]
async fn when_the_operator_opens_the_dashboard(world: &mut FoundryWorld) {
    let browser = world
        .browser
        .take()
        .expect("a browser session must have been opened before the dashboard");
    land_on_dashboard(&browser, world).await;
    world.browser = Some(browser);
}

#[then(regex = r"^the project cards and the section labels render in the dark palette$")]
async fn then_the_project_cards_and_the_section_labels(world: &mut FoundryWorld) {
    assert_resolved_colours(
        browser_of(world),
        DARK,
        &[
            (".dash", "color", DARK.text),
            (".dash__welcome", "color", DARK.muted),
            (".dash__workspace", "color", DARK.muted),
            (".dash__section h2", "color", DARK.muted),
            (".card a", "background-color", DARK.surface),
            (".card a", "border-top-color", DARK.line),
            (".card a", "color", DARK.text),
        ],
    )
    .await;
}

/// D-05, asserted where the contrast algorithm makes it matter. The oracle's
/// ancestor walk stops at the first FULLY OPAQUE background, so a chip carrying
/// a translucent accent tint would resolve to its unblended colour and read as a
/// failure on a perfectly legible page. The chip therefore declares an opaque
/// `background-color` — and its own text is measured against exactly that
/// surface, so the assertion is the algorithm's own question, not a proxy.
#[then(regex = r"^the project key chip sits on an opaque surface, not a translucent one$")]
async fn then_the_project_key_chip_sits_on_an_opaque_surface(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    let surfaces = resolve_all(browser, ".card__key", "background-color").await;
    let inks = resolve_all(browser, ".card__key", "color").await;
    assert!(
        !surfaces.is_empty(),
        "no `.card__key` is on the dashboard, so D-05's opaque-surface rule cannot be asserted — \
         the render contract has to be PRESENT for this scenario to mean anything"
    );
    for (index, (raw_surface, raw_ink)) in surfaces.iter().zip(inks.iter()).enumerate() {
        let (surface, alpha) = parse_colour(raw_surface)
            .unwrap_or_else(|| panic!("`.card__key` #{index} reported {raw_surface:?}"));
        assert!(
            (alpha - 1.0).abs() < f64::EPSILON,
            "`.card__key` #{index} sits on {raw_surface:?}, which is TRANSLUCENT. The contrast \
             oracle walks ancestors for the first fully-opaque background, so a translucent tint \
             resolves to its unblended colour and reads as a failure on a legible page (D-05). \
             Declare an opaque background-color."
        );
        let (ink, _) = parse_colour(raw_ink)
            .unwrap_or_else(|| panic!("`.card__key` #{index} reported colour {raw_ink:?}"));
        let ratio = contrast_ratio(ink, surface);
        assert!(
            ratio >= 4.5,
            "`.card__key` #{index} computes {ratio:.2}:1 — {} on {} — below the 4.5:1 the key \
             glyph owes at label size (WCAG 1.4.3), measured in the live browser",
            hex(ink),
            hex(surface)
        );
    }
}

/// `c` — the shipped binding — which clicks the board's own `[data-action='new-issue']`
/// trigger, so the htmx swap that really ships is the one under measurement.
#[when(regex = r"^the operator opens the new-issue dialog$")]
async fn when_the_operator_opens_the_new_issue_dialog(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    browser_harness::wait_for_kb_ready(browser).await;
    browser_harness::press_key(browser, "c").await;
    browser
        .wait()
        .at_most(WAIT_TIMEOUT)
        .for_element(Locator::Css(DIALOG_TITLE_FIELD))
        .await
        .expect("pressing `c` must swap the new-issue dialog into #modal-root");
}

#[then(
    regex = r"^the dialog, its label, its text field and the layer behind it all render in the dark palette$"
)]
async fn then_the_dialog_its_label_its_text_field_and_the(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    assert_resolved_colours(
        browser,
        DARK,
        &[
            (DIALOG_SELECTOR, "background-color", GRAPHITE),
            (DIALOG_SELECTOR, "border-top-color", DARK.line),
            (".modal-dialog label", "color", DARK.text),
            (DIALOG_TITLE_FIELD, "background-color", DARK.surface),
            (DIALOG_TITLE_FIELD, "color", DARK.text),
            (DIALOG_TITLE_FIELD, "border-top-color", DARK.muted),
        ],
    )
    .await;
    assert_scrim_deepens(browser, DIALOG_SCRIM_SELECTOR, DARK, "the dialog backdrop").await;
}

/// The MECHANISM is `color-scheme: dark`, declared in both dark regions — it is
/// what makes the UA paint the caret and the selection highlight in the dark
/// scheme, so text is readable as it is typed rather than only once selected.
///
/// Verified three ways, and the third is the one that stops this passing for the
/// wrong reason: the root really computes `dark`; the typed text really reaches
/// 4.5:1 against the field it sits in; and the stylesheet declares NO
/// `caret-color` and NO `::placeholder` rule — because papering the symptom over
/// per-property would satisfy the first two while leaving `color-scheme` broken
/// for every UA affordance nobody thought to override.
#[then(regex = r"^the text the operator types is legible without selecting the field$")]
async fn then_the_text_the_operator_types_is_legible_without_selecting(world: &mut FoundryWorld) {
    let browser = browser_of(world);

    let scheme = resolve_all(browser, ":root", "color-scheme").await;
    assert_eq!(
        scheme.first().map(String::as_str),
        Some("dark"),
        "the document root computes color-scheme {scheme:?} rather than `dark`, so the UA paints \
         the caret and the selection highlight in the LIGHT scheme — an operator types invisible \
         text into a dark field and only sees it by selecting it"
    );

    let field = browser
        .find(Locator::Css(DIALOG_TITLE_FIELD))
        .await
        .expect("the dialog's title field");
    field
        .send_keys("Wears the canzan palette")
        .await
        .expect("type into the dialog's title field");
    let typed = field.prop("value").await.expect("read back what was typed");
    assert_eq!(
        typed.as_deref(),
        Some("Wears the canzan palette"),
        "the field did not take the text, so nothing about its legibility was measured"
    );

    let raw_ink = resolve_all(browser, DIALOG_TITLE_FIELD, "color").await;
    let raw_field = resolve_all(browser, DIALOG_TITLE_FIELD, "background-color").await;
    let (ink, _) = parse_colour(raw_ink.first().map(String::as_str).unwrap_or_default())
        .expect("the field resolves a foreground");
    let (surface, _) = parse_colour(raw_field.first().map(String::as_str).unwrap_or_default())
        .expect("the field resolves a background");
    let ratio = contrast_ratio(ink, surface);
    assert!(
        ratio >= 4.5,
        "the text the operator just typed computes {ratio:.2}:1 — {} on {} — below 4.5:1",
        hex(ink),
        hex(surface)
    );

    let css = served_stylesheet_text(browser).await;
    for paper_over in [
        "caret-color",
        "::placeholder",
        "::-webkit-input-placeholder",
    ] {
        assert!(
            !css.contains(paper_over),
            "the stylesheet declares `{paper_over}`. The dark caret and the dark selection are \
             `color-scheme: dark`'s job, declared once in each dark region; a per-property \
             override papers over the symptom for the ONE affordance somebody remembered and \
             leaves every other UA-painted affordance in the light scheme."
        );
    }
}

/// One of the fifteen templates that extend `base.html` directly: no rail, no
/// theme control, and no rules of its own. Everything it renders comes from the
/// tokenised element rules, which is precisely what makes it the right witness
/// for "the theme is stamped on the DOCUMENT, not mounted in the chrome".
#[when(regex = r"^the operator opens the sign-in screen, which has no rail and no theme control$")]
async fn when_the_operator_opens_the_sign_in_screen_which_has(world: &mut FoundryWorld) {
    let browser = world
        .browser
        .take()
        .expect("a browser session must have been opened first");
    land_on_sign_in(&browser, world).await;
    world.browser = Some(browser);
}

#[then(regex = r"^the sign-in screen renders in the dark palette$")]
async fn then_the_sign_in_screen_renders_in_the_dark_palette(world: &mut FoundryWorld) {
    assert_resolved_colours(
        browser_of(world),
        DARK,
        &[
            ("html", "background-color", DARK.bg),
            ("html", "color", DARK.text),
            ("body", "background-color", DARK.bg),
            ("h1", "color", DARK.text),
            ("label", "color", DARK.muted),
            ("input[type=\"email\"]", "background-color", DARK.surface),
            ("input[type=\"email\"]", "color", DARK.text),
            ("input[type=\"email\"]", "border-top-color", DARK.muted),
            ("input[type=\"password\"]", "background-color", DARK.surface),
            ("button[type=\"submit\"]", "background-color", PARTNER_BLUE),
            ("button[type=\"submit\"]", "color", BRAND_WHITE),
            ("a", "color", DARK.link),
        ],
    )
    .await;
}

/// D-08: the control appears on the eleven app-shell screens and nowhere else.
/// That is DELIBERATE, so it is asserted rather than merely true. The rail is
/// the load-bearing witness — the toggle's only mount point is
/// `.sidebar__user` — and the accessible-name sweep is the arm that would catch
/// a control mounted somewhere new.
#[then(regex = r"^no theme control is present on it$")]
async fn then_no_theme_control_is_present_on_it(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    assert_eq!(
        count_of(browser, ".sidebar").await,
        0,
        "the sign-in screen grew a rail — the fifteen chrome-less templates extend base.html and \
         must not pick up app_shell.html's sidebar (D-08)"
    );
    for selector in [
        "[data-theme-control]",
        ".theme-toggle",
        "[data-action='cycle-theme']",
    ] {
        assert_eq!(
            count_of(browser, selector).await,
            0,
            "`{selector}` is present on the sign-in screen — the theme control mounts on the \
             eleven app-shell screens only (D-08)"
        );
    }
    let named = browser
        .execute(
            "var hits = [];
             var nodes = document.querySelectorAll('button, a, [role=button], input');
             for (var i = 0; i < nodes.length; i++) {
               var name = ((nodes[i].getAttribute('aria-label') || '') + ' ' + nodes[i].textContent).toLowerCase();
               if (name.indexOf('theme') !== -1) { hits.push(name.trim().slice(0, 60)); }
             }
             return hits;",
            Vec::new(),
        )
        .await
        .expect("sweep the sign-in screen for a theme-named control");
    let named = named.as_array().expect("the sweep returns an array");
    assert!(
        named.is_empty(),
        "the sign-in screen carries {} control(s) whose accessible name names the theme: {:?} — \
         the control belongs to the app shell only (D-08)",
        named.len(),
        named
    );
}

/// The sweep's WHEN: prove all five surfaces are REACHABLE and rendered in this
/// session before anything measures them. Without that, a surface that 404'd or
/// redirected away would contribute no colours and the sweep would pass by
/// having looked at nothing.
#[when(
    regex = r"^the operator visits the board, the dashboard, an issue, the shortcut list and the sign-in screen$"
)]
async fn when_the_operator_visits_the_board_the_dashboard_an_issue(world: &mut FoundryWorld) {
    seed_sandbox_issue(world).await;
    let browser = world
        .browser
        .take()
        .expect("a browser session must have been opened first");
    sign_in_and_settle(&browser, world).await;
    walk_every_surface(&browser, world).await;
    world.browser = Some(browser);
}

/// The backstop, and the oracle for "a light-palette colour" is COMPUTED rather
/// than enumerated — the same argument as US-CTS-01's single-screen sweep, over
/// all five surface groups at once. Render every surface on a LIGHT device,
/// collect every opaque colour per element, and assert the dark render paints
/// no element the colour the light render gives it.
///
/// Enumerating the light values by hand would only catch the ones the author
/// remembered, and the defect this exists to catch is precisely the rule the
/// author FORGOT. Any rule left un-re-pointed paints the same colour on both
/// devices, so it lands in the intersection whether or not anyone anticipated
/// it — which is why leaving ANY ONE of the four surface groups un-retired
/// fails here.
#[then(regex = r"^no element on any of those screens renders in a light-palette colour$")]
async fn then_no_element_on_any_of_those_screens_renders_in(world: &mut FoundryWorld) {
    let dark_paint = walk_every_surface(browser_of(world), world).await;

    let light = browser_harness::new_session().await;
    assert!(
        !browser_harness::device_prefers_dark(&light).await,
        "the light arm of the sweep reports a dark device preference — the oracle no longer \
         discriminates and the comparison would be dark against dark"
    );
    sign_in_and_settle(&light, world).await;
    let light_paint = walk_every_surface(&light, world).await;
    light.close().await.ok();

    // Element by element, for the reason the single-screen sweep gives: the
    // brand shares tokens between its two faces.
    let shared = unmoved_surfaces(&dark_paint, &light_paint);
    assert!(
        shared.is_empty(),
        "walking the board, the dashboard, an issue, the shortcut list and the sign-in screen \
         finds {} surface(s) the DARK walk and the LIGHT walk paint in the same colour, so those \
         surfaces never moved onto the token seam — the light rectangle in a dark app:\n  - {}",
        shared.len(),
        shared.join("\n  - ")
    );
}

/// LOADED, not merely DECLARED. `document.fonts` holds one `FontFace` per
/// `@font-face` rule, and its `status` is the browser's own report of whether
/// the blob was fetched and PARSED. A face whose `src` 404s, or whose bytes are
/// not valid woff2, sits at `unloaded`/`error` forever — so this is the
/// assertion that cannot be satisfied by a declaration alone, which is the
/// green-over-nothing the scenario's RED-trigger names.
///
/// Faces load lazily, on first use, so this polls rather than sampling once.
#[then(regex = r"^the canzan display, body and mono typefaces all report as loaded$")]
async fn then_the_canzan_display_body_and_mono_typefaces_all_report(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    let deadline = Instant::now() + WAIT_TIMEOUT;
    let mut observed;
    loop {
        observed = declared_faces(browser).await;
        let all_loaded = CANZAN_FACES
            .iter()
            .all(|(family, _)| observed.get(*family).map(String::as_str) == Some("loaded"));
        if all_loaded || Instant::now() >= deadline {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    for (family, role) in CANZAN_FACES {
        match observed.get(family).map(String::as_str) {
            Some("loaded") => {}
            Some(status) => panic!(
                "the canzan {role} face `{family}` is declared but reports status `{status}` — \
                 the blob was not fetched or did not parse, so every surface bound to it is \
                 silently rendering the fallback stack. Declared faces: {observed:?}"
            ),
            None => panic!(
                "no `@font-face` for the canzan {role} face `{family}` reached the browser at \
                 all. Declared faces: {observed:?}"
            ),
        }
    }
}

#[then(regex = r"^the project heading is set in the canzan display typeface$")]
async fn then_the_project_heading_is_set_in_the_canzan_display(world: &mut FoundryWorld) {
    assert_face_resolves(browser_of(world), "h1", "Inter", "the project heading").await;
}

#[then(regex = r"^the card titles are set in the canzan body typeface$")]
async fn then_the_card_titles_are_set_in_the_canzan_body(world: &mut FoundryWorld) {
    assert_face_resolves(
        browser_of(world),
        ".issue-card .title",
        "Inter",
        "the issue card titles",
    )
    .await;
}

#[then(regex = r"^the issue key is set in the canzan mono typeface$")]
async fn then_the_issue_key_is_set_in_the_canzan_mono(world: &mut FoundryWorld) {
    assert_face_resolves(
        browser_of(world),
        ".issue-card .key",
        "JetBrains Mono",
        "the issue key",
    )
    .await;
}

/// Walk both pages, stashing each one's resource timings in `sessionStorage`
/// before navigating away — the entries are per-document and would be lost
/// otherwise, and `sessionStorage` survives a same-origin navigation.
#[when(regex = r"^the operator opens the board and then the dashboard$")]
async fn when_the_operator_opens_the_board_and_then_the_dashboard(world: &mut FoundryWorld) {
    seed_sandbox_issue(world).await;
    let browser = world
        .browser
        .take()
        .expect("a browser session must have been opened first");
    land_on_board(&browser, world).await;
    settle_fonts(&browser).await;
    stash_requests(&browser, "the board").await;
    land_on_dashboard(&browser, world).await;
    settle_fonts(&browser).await;
    stash_requests(&browser, "the dashboard").await;
    world.browser = Some(browser);
}

/// Every typeface the two pages FETCHED came from foundry. The oracle is the
/// browser's own resource timing, not the stylesheet: a `@font-face` pointing at
/// Google would be invisible to a source-level check the moment it moved into a
/// media query or a second sheet, and an air-gapped operator experiences the
/// fetch, not the declaration.
#[then(regex = r"^every typeface the pages requested was served by foundry itself$")]
async fn then_every_typeface_the_pages_requested_was_served_by_foundry(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    let origin = page_origin(browser).await;
    let requests = stashed_requests(browser).await;

    let fonts: Vec<&(String, String)> = requests
        .iter()
        .filter(|(url, _)| url.contains(".woff2") || url.contains(".woff") || url.contains(".ttf"))
        .collect();
    assert!(
        fonts.len() >= CANZAN_FACES.len(),
        "the two pages fetched only {} typeface(s) ({fonts:?}) — fewer than the {} canzan faces \
         they are built from, so this assertion would be passing over pages that requested no \
         type at all",
        fonts.len(),
        CANZAN_FACES.len()
    );
    for (url, surface) in fonts {
        assert!(
            url.starts_with(&origin),
            "{surface} fetched the typeface `{url}` from outside foundry's own origin \
             ({origin}). `VENDOR.md:4` prohibits a runtime CDN outright rather than \
             discouraging it, and an air-gapped operator sees this as missing type."
        );
    }
}

/// The stronger half: NOTHING either page fetched left the origin — not a font,
/// not a stylesheet, not a script, not an icon.
#[then(regex = r"^no request made by either page left foundry's own origin$")]
async fn then_no_request_made_by_either_page_left_foundry_s(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    let origin = page_origin(browser).await;
    let requests = stashed_requests(browser).await;
    assert!(
        requests.len() >= 5,
        "only {} subresource request(s) were observed across both pages — the probe is not \
         seeing the network and a 'nothing left the origin' claim built on it would be vacuous",
        requests.len()
    );
    let strayed: Vec<String> = requests
        .iter()
        .filter(|(url, _)| !url.starts_with(&origin))
        .map(|(url, surface)| format!("{surface} -> {url}"))
        .collect();
    assert!(
        strayed.is_empty(),
        "{} request(s) left foundry's own origin ({origin}):\n  - {}",
        strayed.len(),
        strayed.join("\n  - ")
    );
}

/// The eyebrow is the reason the faint tier had to be argued about, so its
/// legibility is COMPUTED here from the live browser — foreground resolved on
/// the real lane header, background resolved by walking to the first opaque
/// ancestor — never restated from the ratios in the stylesheet's comments.
///
/// The selector is `h3` AND `h2`: the board renders `section.column > h3`, and
/// asserting only `h2` would measure an element that is not on the page.
#[then(regex = r"^each lane header reaches at least 4\.5 to 1 against the surface behind it$")]
async fn then_each_lane_header_reaches_at_least_4_5_to(world: &mut FoundryWorld) {
    assert_lane_headers_legible(browser_of(world), "dark").await;
}

/// D-14, and the assertion is on the DECLARATION because the failure it guards
/// is a declaration: the browser's default `font-display` is a block period
/// during which the text is INVISIBLE. A blank board is a worse failure than an
/// unstyled one.
#[then(regex = r"^every canzan typeface is declared to swap in rather than hold the text back$")]
async fn then_every_canzan_typeface_is_declared_to_swap_in_rather(world: &mut FoundryWorld) {
    let declared = font_face_display_policies(browser_of(world)).await;
    assert_eq!(
        declared.len(),
        CANZAN_FACES.len(),
        "the CSSOM carries {} `@font-face` rule(s), not the {} canzan faces — the swap assertion \
         would be measuring the wrong set. Found: {declared:?}",
        declared.len(),
        CANZAN_FACES.len()
    );
    for (family, policy) in &declared {
        assert_eq!(
            policy, "swap",
            "`{family}` is declared with `font-display: {policy}` — anything but `swap` gives the \
             browser a block period in which this face's text is INVISIBLE, so a face that has \
             not arrived costs a WORD rather than a typeface (D-14)"
        );
    }
}

/// The other half of D-14, and it is about the FALLBACK: text occupies space
/// from the first frame only if the stack it swaps out of is a real one. So
/// every canzan face must sit in front of a fallback, and every string the board
/// paints must have a non-empty box.
#[then(regex = r"^every string on the board occupies space from the first frame$")]
async fn then_every_string_on_the_board_occupies_space_from_the(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    let observed = browser
        .execute(FIRST_FRAME_PROBE, Vec::new())
        .await
        .expect("measure every string on the board against its fallback stack");
    let rows = observed.as_array().expect("the probe returns an array");
    assert!(
        rows.len() >= 8,
        "only {} string(s) were measured on the board — the probe is not seeing the page",
        rows.len()
    );
    for row in rows {
        let where_ = row["where"].as_str().unwrap_or_default();
        let text = row["text"].as_str().unwrap_or_default();
        let families = row["families"].as_u64().unwrap_or(0);
        let width = row["width"].as_f64().unwrap_or(0.0);
        let height = row["height"].as_f64().unwrap_or(0.0);
        assert!(
            families >= 2,
            "`{where_}` ({text:?}) names {families} font family and no fallback behind it — while \
             the canzan face is in flight there is nothing to paint this string with, so it holds \
             no space until the blob lands"
        );
        assert!(
            width > 0.0 && height > 0.0,
            "`{where_}` ({text:?}) occupies {width}x{height} — the string is not taking up space"
        );
    }
}

/// This scenario states no device preference — it is about METRICS, not
/// palette — so it opens its own session rather than assuming an earlier Given
/// left one.
#[given(regex = r#"^the operator opens the "Sandbox" board in the canzan typefaces$"#)]
async fn given_the_operator_opens_the_sandbox_board_in_the_canzan(world: &mut FoundryWorld) {
    if world.browser.is_none() {
        world.browser = Some(browser_harness::new_session().await);
    }
    open_the_board(world).await;
    let browser = browser_of(world);
    settle_fonts(browser).await;
    let canzan = board_geometry(browser).await;
    stash(browser, GEOMETRY_KEY, &canzan).await;
}

/// FORCE the fallback rather than race the real faces: overriding the three
/// tokens with their own fallback tails is deterministic, where waiting to
/// sample "before the fonts arrive" is a race that would flake on a loopback.
#[when(regex = r"^the same board is rendered in the fallback typefaces instead$")]
async fn when_the_same_board_is_rendered_in_the_fallback_typefaces(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    let applied = browser
        .execute(FORCE_FALLBACK_SCRIPT, Vec::new())
        .await
        .expect("force the board onto its fallback stacks");
    assert_eq!(
        applied.as_bool(),
        Some(true),
        "the fallback override did not take effect, so the comparison would be canzan against \
         canzan and could not fail"
    );
}

#[then(regex = r"^the lane columns and the issue cards occupy the same positions in both$")]
async fn then_the_lane_columns_and_the_issue_cards_occupy_the(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    let fallback = board_geometry(browser).await;
    let canzan = unstash(browser, GEOMETRY_KEY).await;

    let canzan = canzan.as_array().expect("the stashed geometry is an array");
    let fallback = fallback
        .as_array()
        .expect("the measured geometry is an array");
    assert!(
        canzan.len() >= 2,
        "only {} lane/card box(es) were measured — the comparison would be vacuous",
        canzan.len()
    );
    assert_eq!(
        canzan.len(),
        fallback.len(),
        "the board renders {} boxes in the canzan faces and {} in the fallback — a surface \
         appeared or vanished with the typeface, which is a bigger move than any shift",
        canzan.len(),
        fallback.len()
    );

    let mut shifted = Vec::new();
    for (before, after) in canzan.iter().zip(fallback.iter()) {
        let where_ = before["where"].as_str().unwrap_or_default();
        for axis in ["x", "y", "width"] {
            let one = before[axis].as_f64().unwrap_or_default();
            let other = after[axis].as_f64().unwrap_or_default();
            if (one - other).abs() > POSITION_TOLERANCE_PX {
                shifted.push(format!(
                    "`{where_}` {axis}: {one:.2} in the canzan faces, {other:.2} in the fallback \
                     ({:.2}px)",
                    (one - other).abs()
                ));
            }
        }
    }
    assert!(
        shifted.is_empty(),
        "{} lane/card position(s) move when the typefaces arrive, past the {POSITION_TOLERANCE_PX}px \
         tolerance — the fallback stack's metrics are far enough off that the board reflows under \
         the operator:\n  - {}",
        shifted.len(),
        shifted.join("\n  - ")
    );
}

/// A PRECONDITION, asserted rather than assumed. A fresh session starts with an
/// empty origin, but "starts empty" is exactly the kind of thing that quietly
/// stops being true (a reused profile, a shared user-data-dir); if it ever did,
/// this scenario would be measuring the stored-choice path while claiming to
/// measure the never-chosen one. The origin has to be reached before
/// `localStorage` exists at all, hence the navigation.
#[given(regex = r"^the operator has never used the theme control$")]
async fn given_the_operator_has_never_used_the_theme_control(world: &mut FoundryWorld) {
    let stored = read_stored_choice_at_the_origin(world).await;
    assert!(
        stored.is_none(),
        "the origin already holds the theme choice {stored:?} before the operator has touched \
         the control, so this scenario would exercise the stored-choice path instead of the \
         never-chosen one it is written for"
    );
}

/// THE assertion this scenario exists for. "Following the device" must be the
/// ABSENCE of `data-theme`, not a third written value: the stylesheet's dark
/// block is `@media (prefers-color-scheme: dark) { :root:not([data-theme="light"]) }`,
/// so a document carrying `data-theme="system"` would still match it TODAY and
/// look correct — while `:root[data-theme="light"]` would silently stop being
/// reachable the day anyone tightened the guard. Absence is the mechanism, so
/// absence is what is asserted.
#[then(regex = r"^the document records no theme choice at all$")]
async fn then_the_document_records_no_theme_choice_at_all(world: &mut FoundryWorld) {
    let recorded = document_theme_choice(browser_of(world)).await;
    assert!(
        recorded.is_none(),
        "the document carries data-theme={recorded:?}. Following the device has to be the ABSENCE \
         of the attribute — that absence is what re-arms the stylesheet's \
         `@media (prefers-color-scheme: dark)` block, and a third written value looks right in \
         the control while breaking dark-by-device for every operator who never touched it \
         (theme.js `apply()`)"
    );
}

#[given(regex = r"^the control shows that foundry is following her device$")]
async fn given_the_control_shows_that_foundry_is_following_her_device(world: &mut FoundryWorld) {
    assert_control_follows_the_device(browser_of(world)).await;
}

/// Three REAL activations of the REAL control, each followed by a full reading
/// of what the operator can observe: the recorded choice, the word the control
/// shows, its accessible name, and the colours seven surfaces resolve to.
///
/// The colours are the load-bearing half and they are captured HERE, per press,
/// rather than re-read at the end: a cycle test that kept only the labels would
/// stay green with the stylesheet's dark block deleted — the control would say
/// "Dark" over a white board and nothing in the suite would notice.
#[when(regex = r"^she activates it once, then again, then a third time$")]
async fn when_she_activates_it_once_then_again_then_a_third(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    let mut readings = Vec::new();
    for press in 1..=3 {
        press_the_theme_control(browser, press).await;
        readings.push(read_theme_control(browser).await);
    }
    stash(browser, CYCLE_KEY, &serde_json::Value::Array(readings)).await;
}

/// THREE states, not two. The third press is the one a two-state toggle can
/// never make: it hands the decision back to the device by REMOVING the
/// attribute, which is why the expectation for it is an absence rather than a
/// third written value.
#[then(regex = r"^it moves to light, then to dark, then back to following her device$")]
async fn then_it_moves_to_light_then_to_dark_then_back(world: &mut FoundryWorld) {
    let readings = unstash(browser_of(world), CYCLE_KEY).await;
    let readings = readings
        .as_array()
        .expect("the cycle stash is an array")
        .clone();
    assert_eq!(
        readings.len(),
        CYCLE.len(),
        "the cycle recorded {} press(es) instead of {} — the When step did not run to completion",
        readings.len(),
        CYCLE.len()
    );
    for (index, mode) in CYCLE.iter().enumerate() {
        assert_control_shows(
            &readings[index],
            *mode,
            &format!("after press {}", index + 1),
        );
    }
}

/// The arm that makes the scenario worth running. The device in this scenario
/// prefers LIGHT, so the palette each press owes is light, then dark, then light
/// again — and the middle one can only come from the stylesheet's dark block
/// being reachable by an explicit choice. Assert the LABEL alone and this passes
/// with every dark rule deleted.
#[then(regex = r"^on each step the page repaints to the palette the control names$")]
async fn then_on_each_step_the_page_repaints_to_the_palette(world: &mut FoundryWorld) {
    let readings = unstash(browser_of(world), CYCLE_KEY).await;
    let readings = readings
        .as_array()
        .expect("the cycle stash is an array")
        .clone();
    let owed: [Palette; 3] = [LIGHT, DARK, LIGHT];
    for (index, palette) in owed.iter().enumerate() {
        assert_repaints_to(
            &readings[index],
            *palette,
            &format!(
                "after press {} the control shows `{}`",
                index + 1,
                readings[index]["word"].as_str().unwrap_or("?")
            ),
        );
    }
}

/// A LIGHT device plus a stored dark choice — the combination that makes both
/// scenarios discriminate. On a dark device the media block alone would paint
/// ink and the assertions would hold whether or not the stored choice was ever
/// read, so the light baseline is re-asserted here for the same reason the
/// oracle probe exists.
#[given(regex = r"^the operator has chosen dark while her device prefers light$")]
async fn given_the_operator_has_chosen_dark_while_her_device_prefers(world: &mut FoundryWorld) {
    let browser = browser_harness::new_session().await;
    assert!(
        !browser_harness::device_prefers_dark(&browser).await,
        "a session with NO stated device preference reports that it prefers dark — this scenario \
         means to drive a LIGHT device, and on a dark one the media block would paint ink whether \
         or not the operator's stored choice was ever read"
    );
    world.browser = Some(browser);
    store_theme_choice(world, "dark").await;
    let stored = read_stored_choice_at_the_origin(world).await;
    assert_eq!(
        stored.as_deref(),
        Some("dark"),
        "the dark choice did not survive being written to the origin, so nothing below would be \
         measuring persistence"
    );
}

/// Three real navigations on one session: a template that is NOT the board, the
/// signed-in landing, and a full reload. Each is a fresh document, so each one
/// re-runs `theme.js` from `<head>` against the choice held on the origin — the
/// point being that nothing carries the theme between them except localStorage.
#[when(regex = r"^she opens the change report, then the dashboard, then reloads$")]
async fn when_she_opens_the_change_report_then_the_dashboard_then(world: &mut FoundryWorld) {
    let browser = world
        .browser
        .take()
        .expect("a browser session must have been opened first");
    sign_in_and_settle(&browser, world).await;
    open_the_change_report(&browser, world).await;
    open_the_signed_in_dashboard(&browser, world).await;
    browser.refresh().await.expect("reload the dashboard");
    wait_for(&browser, DASHBOARD_WITNESS, "the reloaded dashboard").await;
    world.browser = Some(browser);
}

/// The reloaded dashboard is measured LIVE, exactly as the `When` left it — that
/// is the reload arm. The change report is then re-opened and measured in its
/// own right rather than remembered from the `When`, which is sound precisely
/// because the claim under test is that the choice lives on the ORIGIN: every
/// load of every screen is independent and must reach the same answer.
#[then(regex = r"^every one of those screens renders in the dark palette$")]
async fn then_every_one_of_those_screens_renders_in_the_dark(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    assert_document_renders_in(browser, DARK, "the dashboard after a reload").await;
    open_the_change_report(browser, world).await;
    assert_document_renders_in(browser, DARK, "the change report").await;
}

#[when(regex = r"^she navigates to any foundry screen$")]
async fn when_she_navigates_to_any_foundry_screen(world: &mut FoundryWorld) {
    let browser = world
        .browser
        .take()
        .expect("a browser session must have been opened first");
    sign_in_and_settle(&browser, world).await;
    open_the_signed_in_dashboard(&browser, world).await;
    world.browser = Some(browser);
}

/// ASSERTION (a) — THE LOAD-BEARING ONE, AND IT IS A SOURCE-LEVEL FACT.
///
/// It reads the SERVED HTML and asserts the shape of the tag: a `<script>` in
/// `<head>` pointing at `theme.js`, carrying none of `defer`, `async`,
/// `type="module"`. Every one of those three defers execution past parsing;
/// every one of them reintroduces the flash; and every one of them does so
/// while leaving the settled page — and therefore every other assertion in this
/// suite — completely green. Copying the deferred neighbours in the same head is
/// how that regression arrives.
///
/// It is deliberately NOT written as a timing measurement. Implemented that way
/// it would be indistinguishable from assertion (b) below, and the only
/// DETERMINISTIC guard against that regression would be gone: (b) passes by luck
/// on a fast loopback even with a deferred script. Do not "unify" the two.
///
/// THE NEIGHBOURS ARE ASSERTED IN THE OPPOSITE DIRECTION, OVER THE WHOLE SET.
/// Every head script that is NOT one of the pre-paint family must carry a
/// deferring attribute, and the assertion NAMES the ones that do not. It used to
/// read "at least one other head script defers", and that arm passed on a head
/// in which all but one of the neighbours had silently lost their defer — a head
/// script on the render-blocking path that nothing in this repository observed.
/// The pre-paint family is the small set this head declares plain ON PURPOSE,
/// listed here rather than counted, so a third one added later is a change to
/// this list and not a number that goes stale.
#[then(regex = r"^the theme is settled before the browser is permitted to paint$")]
async fn then_the_theme_is_settled_before_the_browser_is_permitted(world: &mut FoundryWorld) {
    let served = served_dashboard_html(world).await;
    let head_scripts = head_scripts(&served);
    assert!(
        head_scripts.len() >= 2,
        "the served page declares {} script(s) in <head> — the parse is not seeing the document \
         shell, so anything asserted about the theme tag would be vacuous",
        head_scripts.len()
    );

    let (src, deferring_attributes) = head_scripts
        .iter()
        .find(|(src, _)| src.ends_with(THEME_SCRIPT_PATH))
        .unwrap_or_else(|| {
            panic!(
                "no <script> in <head> references {THEME_SCRIPT_PATH}. The theme attribute has to \
                 be stamped on <html> BEFORE first paint, which is what a render-blocking tag in \
                 the head buys; moved to the foot of the body it lands after the page is already \
                 painted and a dark-preferring operator sees a white flash on every navigation. \
                 Head scripts found: {head_scripts:?}"
            )
        });
    assert!(
        deferring_attributes.is_empty(),
        "the `{src}` tag carries {deferring_attributes:?} — each of those defers execution past \
         parsing, so the attribute lands AFTER the browser has painted and the flash this \
         scenario exists to forbid is back. It is one of the few scripts in this head that must \
         not have them ({PRE_PAINT_SCRIPT_PATHS:?}); the comment above the tag in base.html says \
         why. Do not copy its deferred neighbours."
    );

    let neighbours: Vec<&(String, Vec<String>)> = head_scripts
        .iter()
        .filter(|(src, _)| !PRE_PAINT_SCRIPT_PATHS.iter().any(|pre| src.ends_with(pre)))
        .collect();
    assert!(
        !neighbours.is_empty(),
        "the served head declares {} script(s) and every one of them is in the pre-paint family, \
         so the reading above cannot tell a render-blocking tag from a deferred one and this \
         assertion held by blindness. Head scripts found: {head_scripts:?}",
        head_scripts.len()
    );
    let undeferred: Vec<&String> = neighbours
        .iter()
        .filter(|(_, attrs)| attrs.is_empty())
        .map(|(src, _)| src)
        .collect();
    assert!(
        undeferred.is_empty(),
        "of the {} head script(s) outside the pre-paint family, these carry no deferring \
         attribute: {undeferred:?}. A head script that is not a pre-paint script sits on the \
         render-blocking path for nothing: it delays the first paint the operator waits for, and \
         it does so silently, because every settled-page assertion in this suite still passes. \
         Give each named script `defer`, or — if it really does stamp the document from stored \
         state before paint — add it to the pre-paint family here and say so in the head. The \
         pre-paint family is {PRE_PAINT_SCRIPT_PATHS:?}; head scripts found: {head_scripts:?}",
        neighbours.len()
    );

    let recorded = document_theme_choice(browser_of(world)).await;
    assert_eq!(
        recorded.as_deref(),
        Some("dark"),
        "the served tag is right but the document does not carry the operator's dark choice, so \
         the script is in the head and doing nothing"
    );
}

/// THE PAIRED READING — this suite's half of it.
///
/// Two readings of one head exist on purpose: this crate's, over the markup
/// foundry SENDS, and the project gate's, over the template it sends it from.
/// The gate must be able to CONTRADICT this suite, so it keeps its own parse —
/// and until something compared the two, "they are independent" was a claim
/// with nothing behind it. Each side is now compared with the SAME
/// independently written table, so a reader that drifts fails on exactly the
/// side that drifted, and whichever side is wrong says so instead of quietly
/// agreeing.
#[then(regex = r"^the served head declares exactly the scripts the pre-paint promise names$")]
async fn then_the_served_head_declares_exactly_the_promised_scripts(world: &mut FoundryWorld) {
    let served = served_dashboard_html(world).await;
    let read: Vec<(String, Vec<String>)> = head_scripts(&served);
    let expected: Vec<(String, Vec<String>)> = SHIPPED_HEAD_SCRIPTS
        .iter()
        .map(|(src, deferring)| {
            (
                (*src).to_string(),
                deferring.iter().map(|a| (*a).to_string()).collect(),
            )
        })
        .collect();
    assert_eq!(
        read, expected,
        "the head foundry serves is not the head this suite and the project gate were both \
         written against. Either the document shell changed — a script added, removed, reordered, \
         or a loading attribute altered — or this reading of the served markup has drifted from \
         the gate's reading of the template. Both matter: the pre-paint promise is kept by WHICH \
         scripts are plain and which defer, and a reader that mis-reads an attribute makes every \
         other assertion about this head vacuous. If the shell genuinely changed, change the \
         table on BOTH sides and say in the head why the new script belongs where it is."
    );
}

/// ASSERTION (b) — A SUPPORTING MEASUREMENT, AND IT STAYS ONE.
///
/// Reads the browser's own resource timing and paint timing: the theme script's
/// `responseEnd` against the `first-contentful-paint` entry. HONEST LIMIT: on a
/// loopback origin this can pass BY LUCK even with a deferred script, so it can
/// produce a false GREEN. It cannot produce a false RED, which is why it is
/// worth having — but it is never promoted to load-bearing, and assertion (a)
/// above is never deleted in its favour. See feature-delta
/// § Flash-of-wrong-theme oracle: the first-frame gap is recorded, not papered
/// over.
#[then(regex = r"^the theme script finished loading before the screen first painted$")]
async fn then_the_theme_script_finished_loading_before_the_screen_first(world: &mut FoundryWorld) {
    let timings = browser_of(world)
        .execute(
            "var needle = arguments[0];
             var script = performance.getEntriesByType('resource').filter(function (entry) {
               return entry.name.indexOf(needle) !== -1;
             });
             var paint = performance.getEntriesByType('paint').filter(function (entry) {
               return entry.name === 'first-contentful-paint';
             });
             return [
               script.length ? script[0].responseEnd : null,
               paint.length ? paint[0].startTime : null
             ];",
            vec![serde_json::Value::String(THEME_SCRIPT_PATH.to_string())],
        )
        .await
        .expect("read the browser's resource and paint timing");
    let row = timings.as_array().expect("the probe returns a pair");
    let fetched = row[0].as_f64().unwrap_or_else(|| {
        panic!(
            "the browser recorded no resource-timing entry for {THEME_SCRIPT_PATH} — the script \
             was never fetched on this navigation, so it cannot have settled the theme"
        )
    });
    let painted = row[1].as_f64().unwrap_or_else(|| {
        panic!(
            "the browser recorded no first-contentful-paint entry, so this supporting measurement \
             could not be taken at all"
        )
    });
    assert!(
        fetched <= painted,
        "the theme script finished at {fetched:.1}ms but the screen first painted at \
         {painted:.1}ms — it arrived {:.1}ms too late, so the operator saw a frame in the wrong \
         palette. (Supporting measurement; the deterministic guard is the served-tag shape \
         asserted above.)",
        fetched - painted
    );
}

/// The no-JS × dark corner. The DARK half is what makes the scenario
/// discriminate at all: with a light device it would pass whether or not the
/// device-driven palette works, because the light palette is what an unthemed
/// page renders anyway.
///
/// Both capabilities are PROBED, not believed, and the two probes fail for
/// different reasons on purpose. `device_prefers_dark` is the oracle guard every
/// dark-by-device Given carries. The scripting guard is asserted on the page
/// itself in the Then, where `[data-kb-ready]` can be looked for — asserting it
/// here would need a navigation the When owns.
#[given(regex = r"^a browser session with scripting disabled whose device preference is dark$")]
async fn given_a_browser_session_with_scripting_disabled_whose_device_preference(
    world: &mut FoundryWorld,
) {
    let browser = browser_harness::new_dark_session_without_scripting().await;
    assert!(
        browser_harness::device_prefers_dark(&browser).await,
        "a scripting-disabled session opened with --force-dark-mode reports \
         window.matchMedia('(prefers-color-scheme: dark)').matches == false. The two capabilities \
         must COMPOSE: without the dark half this scenario would render the light palette and \
         pass anyway, since an unthemed page is light. Do NOT weaken this assertion. See \
         support/browser_harness.rs::ColorScheme."
    );
    world.browser = Some(browser);
}

/// The control is built in JS (`static/js/theme.js:100` creates the button and
/// mounts it at `.sidebar__user`), so with scripting off it is ABSENT rather than
/// present-but-dead — which would be the worse outcome, an affordance that looks
/// live and does nothing.
///
/// Two anti-vacuity guards, because "no control" is trivially satisfiable by a
/// screen that failed to render. The rail must be PRESENT (the shell is
/// server-rendered and does not depend on script to exist, NFR-4), and
/// `[data-kb-ready]` must be ABSENT (`keyboard.js` never ran, so scripting is
/// really off). Without the second, a session that silently kept scripting on
/// would fail here loudly instead of greening a no-JS claim it never tested.
///
/// D-01b: this is foundry's SECOND scripting-disabled scenario. It asserts what
/// this screen does, not a blanket no-JS guarantee the project has never made.
#[then(regex = r"^no theme control is present anywhere on the screen$")]
async fn then_no_theme_control_is_present_anywhere_on_the_screen(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    assert!(
        count_of(browser, ".sidebar__user").await > 0,
        "the rail did not render, so `no theme control` would hold over a screen that has no \
         chrome at all — the app shell is server-rendered and must exist with scripting off (NFR-4)"
    );
    assert_eq!(
        count_of(browser, browser_harness::KB_READY_SELECTOR).await,
        0,
        "{} is present with scripting disabled — the browser ran keyboard.js, so scripting is NOT \
         actually off and this scenario would prove nothing about the no-JS path",
        browser_harness::KB_READY_SELECTOR
    );
    for selector in [
        ".theme-toggle",
        "[data-theme-control]",
        "[data-action='cycle-theme']",
    ] {
        assert_eq!(
            count_of(browser, selector).await,
            0,
            "`{selector}` is present with scripting disabled — the control is built in JS and \
             mounted at `.sidebar__user`, so switching scripting off must leave it ABSENT. A \
             server-rendered control would sit there looking live and do nothing, which is worse \
             than not being there."
        );
    }
    let named = browser
        .execute(
            "var hits = [];
             var nodes = document.querySelectorAll('button, a, [role=button], input');
             for (var i = 0; i < nodes.length; i++) {
               var name = ((nodes[i].getAttribute('aria-label') || '') + ' ' + nodes[i].textContent).toLowerCase();
               if (name.indexOf('theme') !== -1) { hits.push(name.trim().slice(0, 60)); }
             }
             return hits;",
            Vec::new(),
        )
        .await
        .expect("sweep the no-JS board for a theme-named control");
    let named = named.as_array().expect("the sweep returns an array");
    assert!(
        named.is_empty(),
        "the no-JS board carries {} control(s) whose accessible name names the theme: {:?} — the \
         selector sweep above would have missed a control mounted under a different class",
        named.len(),
        named
    );
}

/// The storage-refused session: scripting stays ON so `theme.js` genuinely runs
/// and its stored-choice READ genuinely throws. That read is the guard with a
/// real consequence — unguarded, the script dies where it stands and takes the
/// device-driven palette down on EVERY page for that operator.
///
/// THE REFUSAL IS PROBED AGAINST THE REAL ORIGIN, and it has to be: Chrome's
/// site-data setting is per-origin, so a probe on `about:blank` would exercise no
/// content setting at all and report success. Hence the navigation here — without
/// this guard the scenario degrades into a second copy of the plain dark sign-in
/// scenario, passing whether or not storage is refused.
#[given(
    regex = r"^a browser session that refuses access to site storage, whose device preference is dark$"
)]
async fn given_a_browser_session_that_refuses_access_to_site_storage(world: &mut FoundryWorld) {
    let browser = browser_harness::new_dark_session_refusing_site_storage().await;
    assert!(
        browser_harness::device_prefers_dark(&browser).await,
        "a storage-refused session opened with --force-dark-mode reports \
         window.matchMedia('(prefers-color-scheme: dark)').matches == false. The two capabilities \
         must COMPOSE — measured together, they do. See support/browser_harness.rs::SiteStorage."
    );
    let base = world
        .harness
        .as_ref()
        .expect("the HTTP Background must have spawned the harness")
        .base_url()
        .to_string();
    browser
        .goto(&format!("{base}/sign-in"))
        .await
        .expect("navigate to the origin so the site-data content setting is in force");
    let outcome = browser
        .execute(
            "try { localStorage.getItem('probe'); return 'READ_OK'; }
             catch (err) { return 'THREW:' + err.name; }",
            Vec::new(),
        )
        .await
        .expect("probe stored-state access at the real origin");
    assert_eq!(
        outcome.as_str(),
        Some("THREW:SecurityError"),
        "reading stored state at the origin returned {outcome:?} instead of throwing \
         SecurityError, so site storage is NOT actually refused and this scenario would be a \
         second copy of the plain dark sign-in one — green whether or not the read guard exists. \
         The pref is `profile.default_content_setting_values.cookies = 2`, measured under \
         chromedriver 151 against a real http:// origin."
    );
    world.browser = Some(browser);
}

/// The sign-in screen, reached BY NECESSITY: refusing site data also refuses the
/// session cookie, so no signed-in screen exists under this capability. That is
/// the same construction that leaves the WRITE guard with no scenario at all —
/// the control mounts only inside the rail, the rail renders only when signed in.
/// See the feature-delta § Divergences.
#[when(regex = r"^the operator opens the sign-in screen$")]
async fn when_the_operator_opens_the_sign_in_screen(world: &mut FoundryWorld) {
    let browser = world
        .browser
        .take()
        .expect("a browser session must have been opened first");
    land_on_sign_in(&browser, world).await;
    world.browser = Some(browser);
}

/// "Nothing is reported" — asserted against the browser's OWN record of unhandled
/// script errors, armed as a session capability before the first navigation so it
/// sees an error thrown while `theme.js` is still being parsed.
///
/// THEN THE RECORDER IS PROVED TO WORK, on this very session, right after the
/// assertion it just satisfied. "No errors were recorded" is exactly what a
/// recorder that records nothing at all would say, so a deliberate uncaught throw
/// follows and must come back. Without that second arm this Then is the emptiest
/// kind of green.
#[then(regex = r"^nothing is reported to the operator$")]
async fn then_nothing_is_reported_to_the_operator(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    let reported = browser_harness::unhandled_script_errors(browser).await;
    assert!(
        reported.is_empty(),
        "the browser recorded {} unhandled script error(s) while the storage-refused screen \
         loaded:\n  - {}\nThe stored-choice read is supposed to be guarded: it throws, the catch \
         returns \"follow the device\", and nothing surfaces. An unguarded read kills the script \
         where it stands and takes the device-driven palette down on every page for this operator.",
        reported.len(),
        reported.join("\n  - ")
    );

    browser
        .execute(
            "setTimeout(function () { throw new Error('__RECORDER_PROBE__'); }, 0); return null;",
            Vec::new(),
        )
        .await
        .expect("fire a deliberate uncaught error at the recorder");
    let deadline = Instant::now() + WAIT_TIMEOUT;
    let mut seen: Vec<String> = Vec::new();
    while Instant::now() < deadline {
        seen.extend(browser_harness::unhandled_script_errors(browser).await);
        if seen.iter().any(|line| line.contains("__RECORDER_PROBE__")) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!(
        "a deliberate uncaught error was thrown and the recorder did not report it, so the \
         assertion above passed over an instrument that records NOTHING — `nothing was reported` \
         would hold on a page that reported everything. Recorded instead: {seen:?}"
    );
}

/// A value outside the three-word vocabulary — the shape a stale release, a
/// hand-edited origin or a future rename would leave behind. Read back after
/// writing: if the write had silently failed the origin would hold nothing, and
/// the scenario would collapse into the never-chosen one while still passing.
#[given(regex = r"^the stored theme choice is a value foundry does not recognise$")]
async fn given_the_stored_theme_choice_is_a_value_foundry_does(world: &mut FoundryWorld) {
    store_theme_choice(world, UNRECOGNISED_THEME_CHOICE).await;
    let stored = read_stored_choice_at_the_origin(world).await;
    assert_eq!(
        stored.as_deref(),
        Some(UNRECOGNISED_THEME_CHOICE),
        "the unrecognised choice is not on the origin, so this scenario would be exercising the \
         never-chosen path and asserting nothing about normalisation"
    );
}

#[given(regex = r"^the control shows that foundry is following the device$")]
async fn given_the_control_shows_that_foundry_is_following_the_device(world: &mut FoundryWorld) {
    assert_control_follows_the_device(browser_of(world)).await;
}

#[when(regex = r"^its accessible name is read$")]
async fn when_its_accessible_name_is_read(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    let reading = read_theme_control(browser).await;
    stash(browser, NAME_KEY, &reading).await;
}

/// STATE PLUS NEXT ACTION, and asserted as two separate obligations because a
/// name that carries only one of them is the defect: "Theme: dark" leaves an
/// operator unable to predict the press, and "Switch to light" leaves her unable
/// to tell where she already is.
#[then(
    regex = r"^it states that foundry is following the device and names the theme the next press selects$"
)]
async fn then_it_states_that_foundry_is_following_the_device_and(world: &mut FoundryWorld) {
    let reading = unstash(browser_of(world), NAME_KEY).await;
    assert_accessible_name(
        &reading,
        SYSTEM_MODE,
        "while the control follows the device",
    );
}

/// The name is not written once: it is re-derived on every press. Each reading
/// is asserted against the state it should now describe AND against the previous
/// name, so a control that computed its name once at build time — the shape that
/// looks right on first render and lies forever after — goes red on press one.
#[then(regex = r"^after each press the name describes the new state and the next one$")]
async fn then_after_each_press_the_name_describes_the_new_state(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    let mut previous = accessible_name_of(&unstash(browser, NAME_KEY).await);
    for (index, mode) in CYCLE.iter().enumerate() {
        press_the_theme_control(browser, index + 1).await;
        let reading = read_theme_control(browser).await;
        let when = format!("after press {}", index + 1);
        assert_accessible_name(&reading, *mode, &when);
        let name = accessible_name_of(&reading);
        assert_ne!(
            name, previous,
            "the accessible name is still `{previous}` {when} — it is written once and never \
             re-derived, so it describes the state the control USED to be in"
        );
        previous = name;
    }
}

/// REACHABLE IN READING ORDER means exactly that: walked to with the Tab key
/// from a cleared focus, in document order, with no positive `tabindex` bending
/// the sequence. The walk is recorded so a failure names every stop it did make.
#[then(regex = r"^the theme control is reachable in reading order with a visible focus indicator$")]
async fn then_the_theme_control_is_reachable_in_reading_order_with(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    wait_for(browser, THEME_TOGGLE, "the rail").await;
    assert_no_positive_tabindex(browser).await;
    tab_until_the_control_is_focused(browser).await;
    assert_focus_ring(browser, LIGHT, "on paper").await;
}

/// BOTH palettes, in ONE session, driven through production code: the control
/// already holds keyboard focus from the previous step, so two `Enter` presses
/// walk it system -> light -> dark while `:focus-visible` stays armed and the
/// page repaints underneath the ring.
///
/// The last assertion is the one that catches a hard-coded indicator: a literal
/// resolves to the SAME colour on paper and on ink, and would satisfy every
/// other assertion here while being a fixed hue the dark palette never chose.
#[then(regex = r"^its focus indicator is visible in both palettes$")]
async fn then_its_focus_indicator_is_visible_in_both_palettes(world: &mut FoundryWorld) {
    let browser = browser_of(world);
    let on_paper = assert_focus_ring(browser, LIGHT, "on paper").await;
    for _ in 0..2 {
        browser_harness::press_key(browser, "Enter").await;
    }
    let reading = read_theme_control(browser).await;
    assert_eq!(
        reading["choice"].as_str(),
        Some("dark"),
        "two presses from the keyboard did not reach the dark theme — the focused control is not \
         being activated by Enter, so the second half of this assertion would measure paper twice"
    );
    let on_ink = assert_focus_ring(browser, DARK, "on ink").await;
    assert_ne!(
        on_paper,
        on_ink,
        "the focus indicator resolves to {} in BOTH palettes — it is a literal rather than a \
         token, so one of the two palettes is wearing the other's ring",
        hex(on_paper)
    );
}

#[then(regex = r"^its target is at least 24 by 24 at desktop width$")]
async fn then_its_target_is_at_least_24_by_24_at(world: &mut FoundryWorld) {
    let (width, height, viewport) = theme_control_target(browser_of(world)).await;
    assert!(
        viewport > MOBILE_BREAKPOINT_PX,
        "this session lays out at {viewport}px, at or below the {MOBILE_BREAKPOINT_PX}px mobile \
         breakpoint — the DESKTOP floor would be measured against the phone rule and prove nothing"
    );
    assert!(
        width >= 24.0 && height >= 24.0,
        "the theme control measures {width}x{height} at {viewport}px — under WCAG 2.5.8's 24x24 \
         floor (NFR-WEBB-A11Y-02)"
    );
}

/// The phone arm needs a REAL emulated phone viewport, not a narrow window:
/// headless Chrome lays out at the OS window width regardless of the viewport
/// meta, so a resized desktop session would measure the desktop rule and pass
/// whether or not the control ever joined the mobile touch-target list (ADR-003).
#[then(regex = r"^its target is at least 44 by 44 at phone width$")]
async fn then_its_target_is_at_least_44_by_44_at(world: &mut FoundryWorld) {
    let phone = browser_harness::open_mobile_session().await;
    land_on_board(&phone, world).await;
    wait_for(&phone, THEME_TOGGLE, "the rail on a phone").await;
    let (width, height, viewport) = theme_control_target(&phone).await;
    phone.close().await.ok();
    assert!(
        viewport <= MOBILE_BREAKPOINT_PX,
        "the emulated phone lays out at {viewport}px, above the {MOBILE_BREAKPOINT_PX}px \
         breakpoint — the mobile block never applied, so the 44px floor would be measured against \
         the desktop rule"
    );
    assert!(
        width >= 44.0 && height >= 44.0,
        "the theme control measures {width}x{height} at {viewport}px — under the 44px thumb target \
         `pwa-mobile-rendering` established. It has not joined the mobile touch-target selector \
         list, and `button` alone cannot carry it: `.theme-toggle`'s own `min-height` outranks a \
         bare element selector inside the media query as much as outside it"
    );
}

// ============================================================================
// THE PALETTE ORACLE — resolved colours and COMPUTED ratios, never restated
// ============================================================================
//
// Everything below reads the LIVE browser. Two kinds of fact are asserted and
// they are deliberately different in kind:
//
//   * IDENTITY — "this surface resolves to canzan's paper" — compares against
//     the token CONTRACT (intake.md's table), because "is it the canzan
//     palette?" is a question about an agreed set of values.
//   * LEGIBILITY — "this pair reaches 4.5:1" — is COMPUTED here from the
//     resolved foreground and the resolved ancestor background. It is NEVER
//     compared against the six ratios recorded in the stylesheet's token
//     comments: those are one human's arithmetic, and asserting them against
//     themselves would prove nothing (DELIVER obligation 3).

const MEI_EMAIL: &str = "mei@acme.com";
const MEI_PASSWORD: &str = "mei-correct-horse-battery-staple";
const TEAM_SLUG: &str = "backend";
const PROJECT_SLUG: &str = "sandbox";
const PROJECT_KEY_PREFIX: &str = "GEN";
const WAIT_TIMEOUT: Duration = Duration::from_secs(10);

/// The key `static/js/theme.js` reads and writes — one of the TWO values that
/// differ between foundry's copy and canzan-lift's (D-06). Every step below
/// writes the operator's choice through this key and then lets the PRODUCTION
/// script apply it: the harness shim that used to re-stamp `data-theme` after
/// each navigation was DELETED at 05-01, when theme.js started doing it for
/// real from `<head>` before first paint. Nothing in this module writes the
/// attribute any more, so "the document records a theme choice" is an outcome
/// of production code rather than of the test.
const THEME_STORAGE_KEY: &str = "foundry.theme";

/// The Canzan brand contract (`DESIGN.md`, generated from the brand's
/// `canzan.tokens.json`): which brand token each surface role takes in each
/// palette. These are CONTRACT values, transcribed from the brand colour table
/// — not read back out of the stylesheet, which would make the assertion
/// circular.
#[derive(Clone, Copy)]
struct Palette {
    name: &'static str,
    bg: Rgb,
    bg_2: Rgb,
    surface: Rgb,
    line: Rgb,
    text: Rgb,
    muted: Rgb,
    black: Rgb,
    /// Link text, the secondary outline and the focus ring.
    link: Rgb,
}

pub(crate) type Rgb = (u8, u8, u8);

/// Brand tokens (DESIGN.md colour table).
const BRAND_BLACK: Rgb = (0x00, 0x00, 0x00);
const BRAND_WHITE: Rgb = (0xff, 0xff, 0xff);
const PAPER: Rgb = (0xf5, 0xf5, 0xf7);
const HAIRLINE: Rgb = (0xd2, 0xd2, 0xd7);
const HAIRLINE_DARK: Rgb = (0x42, 0x42, 0x45);
const SLATE: Rgb = (0x6e, 0x6e, 0x73);
const SILVER: Rgb = (0x86, 0x86, 0x8b);
const PARTNER_BLUE_LIGHT: Rgb = (0x29, 0x97, 0xff);

/// Partner Blue: the one interactive colour, and the primary button fill in
/// BOTH palettes (white on it is 5.57:1).
const PARTNER_BLUE: Rgb = (0x00, 0x66, 0xcc);

/// Graphite: the dark dialog surface, and in the brand the dark card.
const GRAPHITE: Rgb = (0x1d, 0x1d, 0x1f);

const LIGHT: Palette = Palette {
    name: "light",
    bg: BRAND_WHITE,
    bg_2: PAPER,
    surface: BRAND_WHITE,
    line: HAIRLINE,
    text: GRAPHITE,
    muted: SLATE,
    black: BRAND_BLACK,
    link: PARTNER_BLUE,
};

const DARK: Palette = Palette {
    name: "dark",
    bg: BRAND_BLACK,
    bg_2: GRAPHITE,
    surface: GRAPHITE,
    line: HAIRLINE_DARK,
    text: BRAND_WHITE,
    muted: SILVER,
    black: BRAND_WHITE,
    link: PARTNER_BLUE_LIGHT,
};

/// The three accent hues this feature retires (D-02) and the two tinted
/// surfaces that carried them. None may survive anywhere on a rendered board.
const RETIRED_ACCENTS: [(&str, Rgb); 6] = [
    ("--accent #2452c9", (0x24, 0x52, 0xc9)),
    ("rail indigo #5b5bd6", (0x5b, 0x5b, 0xd6)),
    ("rail indigo #3a3ad1", (0x3a, 0x3a, 0xd1)),
    ("rail tint #ecedff", (0xec, 0xed, 0xff)),
    ("card-key indigo #4f46e5", (0x4f, 0x46, 0xe5)),
    ("card-key tint #eef2ff", (0xee, 0xf2, 0xff)),
];

/// Every colour the browser actually PAINTS with, per visible element: its text
/// colour, its background, each border side that has a width, and its outline.
/// Returned as `[where, property, resolved-value]`.
const PAINT_PROBE: &str = r#"
var out = [];
var nodes = document.querySelectorAll('*');
for (var i = 0; i < nodes.length; i++) {
  var el = nodes[i];
  if (!el.getClientRects().length) { continue; }
  var cs = window.getComputedStyle(el);
  var where = el.tagName.toLowerCase() + (el.className && typeof el.className === 'string' ? '.' + el.className.trim().split(/\s+/).join('.') : '');
  out.push([where, 'color', cs.color]);
  out.push([where, 'background-color', cs.backgroundColor]);
  var sides = ['Top', 'Right', 'Bottom', 'Left'];
  for (var s = 0; s < sides.length; s++) {
    if (parseFloat(cs['border' + sides[s] + 'Width']) > 0 && cs['border' + sides[s] + 'Style'] !== 'none') {
      out.push([where, 'border-' + sides[s].toLowerCase() + '-color', cs['border' + sides[s] + 'Color']]);
    }
  }
  if (cs.outlineStyle !== 'none' && parseFloat(cs.outlineWidth) > 0) {
    out.push([where, 'outline-color', cs.outlineColor]);
  }
}
return out;
"#;

/// Every text-bearing element inside `arguments[0]` — the app shell for the
/// board and rail, the overlay or the dialog for the surfaces S02 adds — with
/// its resolved foreground and the EFFECTIVE background found by walking
/// ancestors to the first fully-opaque one. The ancestor walk is why D-05 bars
/// a translucent tint from carrying text on its own: such a surface resolves to
/// its unblended colour and reads as a failure on a legible page.
const TEXT_PAIR_PROBE: &str = r#"
function opaqueBackgroundOf(node) {
  while (node) {
    var value = window.getComputedStyle(node).backgroundColor;
    var parts = value.match(/[\d.]+/g);
    if (parts && (parts.length < 4 || parseFloat(parts[3]) === 1)) { return value; }
    node = node.parentElement;
  }
  return window.getComputedStyle(document.documentElement).backgroundColor;
}
var out = [];
var shell = document.querySelector(arguments[0]);
if (!shell) { return out; }
var nodes = shell.querySelectorAll('*');
for (var i = 0; i < nodes.length; i++) {
  var el = nodes[i];
  if (!el.getClientRects().length) { continue; }
  var owns = false;
  for (var c = 0; c < el.childNodes.length; c++) {
    var child = el.childNodes[c];
    if (child.nodeType === 3 && child.textContent.trim().length) { owns = true; }
  }
  if (!owns) { continue; }
  var cs = window.getComputedStyle(el);
  out.push({
    where: el.tagName.toLowerCase() + (el.className && typeof el.className === 'string' ? '.' + el.className.trim().split(/\s+/).join('.') : ''),
    text: el.textContent.trim().slice(0, 40),
    foreground: cs.color,
    background: opaqueBackgroundOf(el),
    fontSize: parseFloat(cs.fontSize),
    fontWeight: parseInt(cs.fontWeight, 10) || 400
  });
}
return out;
"#;

/// Every interactive control on the shell with everything that IDENTIFIES it to
/// the operator: its own fill, its border, the surface it sits on, whether it
/// sits in the left nav, whether it draws a glyph, and the visible word it
/// draws for itself with the colours that word resolves to.
///
/// A control the operator finds by its own word, drawn beside its glyph in the
/// nav, is identified by that word; the reading that applies to it is the 4.5:1
/// legibility of the word (WCAG 1.4.3). Every other control is found by its
/// shape, so the better of its fill and its border must reach 3:1 (WCAG
/// 1.4.11). The split is keyed on the WORD the control actually draws — a glyph
/// character is not a word — so it cannot widen to the quiet or transparent
/// controls of the rest of the shell.
const CONTROL_BOUNDARY_PROBE: &str = r#"
function opaqueBackgroundOf(node) {
  while (node) {
    var value = window.getComputedStyle(node).backgroundColor;
    var parts = value.match(/[\d.]+/g);
    if (parts && (parts.length < 4 || parseFloat(parts[3]) === 1)) { return value; }
    node = node.parentElement;
  }
  return window.getComputedStyle(document.documentElement).backgroundColor;
}
function drawn(node) {
  if (!node.getClientRects || !node.getClientRects().length) { return false; }
  var cs = window.getComputedStyle(node);
  if (cs.visibility === 'hidden' || cs.display === 'none' || parseFloat(cs.opacity) === 0) { return false; }
  if (cs.clipPath && cs.clipPath !== 'none') { return false; }
  var box = node.getBoundingClientRect();
  return box.width >= 4 && box.height >= 4;
}
function announced(node, control) {
  for (var walk = node; walk; walk = walk.parentElement) {
    if (walk.getAttribute && walk.getAttribute('aria-hidden') === 'true') { return false; }
    if (!drawn(walk)) { return false; }
    if (walk === control) { return true; }
  }
  return true;
}
function wordOf(control) {
  var nodes = [control].concat(Array.prototype.slice.call(control.querySelectorAll('*')));
  for (var k = 0; k < nodes.length; k++) {
    var node = nodes[k];
    var own = '';
    for (var c = 0; c < node.childNodes.length; c++) {
      if (node.childNodes[c].nodeType === 3) { own += node.childNodes[c].textContent; }
    }
    own = own.trim();
    if (!own || !/[A-Za-z0-9]/.test(own)) { continue; }
    if (!announced(node, control)) { continue; }
    var cs = window.getComputedStyle(node);
    return { text: own.slice(0, 40), colour: cs.color, behind: opaqueBackgroundOf(node) };
  }
  return null;
}
function carriesAGlyph(control) {
  // THE GLYPH IS THE MEMBER'S SHAPE, NOT A PAINTED FACT OF ONE WIDTH. The rail
  // carries a glyph for every member in both geometries and the stylesheet
  // decides which of the two draws it: narrowed to icons the glyph is painted
  // and the word is clipped, open the word carries the member and the glyph is
  // left out. What the exemption turns on is the WORD, read below; this only
  // tells a rail member apart from a plain control.
  return control.querySelectorAll('svg, [aria-hidden="true"]').length > 0;
}
var out = [];
var shell = document.querySelector('.app-shell');
if (!shell) { return out; }
var nodes = shell.querySelectorAll('button, .button, input[type=submit], input[type=text], input[type=email], input[type=password], textarea');
for (var i = 0; i < nodes.length; i++) {
  var el = nodes[i];
  if (!el.getClientRects().length) { continue; }
  var cs = window.getComputedStyle(el);
  var border = null;
  var sides = ['Top', 'Right', 'Bottom', 'Left'];
  for (var s = 0; s < sides.length; s++) {
    if (parseFloat(cs['border' + sides[s] + 'Width']) > 0 && cs['border' + sides[s] + 'Style'] !== 'none') {
      border = cs['border' + sides[s] + 'Color'];
      break;
    }
  }
  var word = wordOf(el);
  out.push({
    where: el.tagName.toLowerCase() + (el.className && typeof el.className === 'string' ? '.' + el.className.trim().split(/\s+/).join('.') : '') + '[' + (el.textContent.trim().slice(0, 20)) + ']',
    fill: cs.backgroundColor,
    border: border,
    adjacent: opaqueBackgroundOf(el.parentElement),
    inTheNav: !!(el.closest && el.closest('.sidebar')),
    glyph: carriesAGlyph(el),
    word: word ? word.text : '',
    wordColour: word ? word.colour : null,
    wordBehind: word ? word.behind : null
  });
}
return out;
"#;

/// `rgb(r, g, b)` / `rgba(r, g, b, a)` as the browser reports them, and
/// `color(srgb r g b / a)`, which is how a browser serialises a `color-mix()`.
pub(crate) fn parse_colour(raw: &str) -> Option<(Rgb, f64)> {
    let text = raw.trim();
    if let Some(body) = text
        .strip_prefix("color(srgb ")
        .and_then(|b| b.strip_suffix(')'))
    {
        let (channels, alpha) = match body.split_once('/') {
            Some((channels, alpha)) => (channels, alpha.trim().parse::<f64>().ok()?),
            None => (body, 1.0),
        };
        let mut parts = channels.split_whitespace().map(|v| v.parse::<f64>().ok());
        let mut next =
            || -> Option<u8> { Some((parts.next()??.clamp(0.0, 1.0) * 255.0).round() as u8) };
        let colour = (next()?, next()?, next()?);
        return Some((colour, alpha));
    }
    let body = text
        .strip_prefix("rgba(")
        .or_else(|| text.strip_prefix("rgb("))?;
    let mut parts = body.strip_suffix(')')?.split(',').map(str::trim);
    let red = parts.next()?.parse::<f64>().ok()?;
    let green = parts.next()?.parse::<f64>().ok()?;
    let blue = parts.next()?.parse::<f64>().ok()?;
    let alpha = match parts.next() {
        Some(value) => value.parse::<f64>().ok()?,
        None => 1.0,
    };
    Some(((red as u8, green as u8, blue as u8), alpha))
}

pub(crate) fn hex(colour: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", colour.0, colour.1, colour.2)
}

/// WCAG 2.1 relative luminance (1.4.3 / 1.4.11), computed here rather than
/// quoted from anywhere.
fn relative_luminance(colour: Rgb) -> f64 {
    fn channel(value: u8) -> f64 {
        let srgb = f64::from(value) / 255.0;
        if srgb <= 0.03928 {
            srgb / 12.92
        } else {
            ((srgb + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(colour.0) + 0.7152 * channel(colour.1) + 0.0722 * channel(colour.2)
}

/// A translucent ink as it is actually painted: blended over the opaque surface
/// behind it. An alpha of 1 answers the ink itself.
pub(crate) fn blend_over(ink: Rgb, behind: Rgb, alpha: f64) -> Rgb {
    let alpha = alpha.clamp(0.0, 1.0);
    let channel = |over: u8, under: u8| {
        (f64::from(over) * alpha + f64::from(under) * (1.0 - alpha)).round() as u8
    };
    (
        channel(ink.0, behind.0),
        channel(ink.1, behind.1),
        channel(ink.2, behind.2),
    )
}

pub(crate) fn contrast_ratio(one: Rgb, other: Rgb) -> f64 {
    let (first, second) = (relative_luminance(one), relative_luminance(other));
    let (lighter, darker) = if first >= second {
        (first, second)
    } else {
        (second, first)
    };
    (lighter + 0.05) / (darker + 0.05)
}

/// WCAG 1.4.3's "large text": >= 24px, or >= 18.66px at weight >= 700.
fn is_large_text(font_size: f64, font_weight: i64) -> bool {
    font_size >= 24.0 || (font_size >= 18.66 && font_weight >= 700)
}

/// Every OPAQUE colour the page paints with. Translucent values are excluded
/// deliberately: a translucent literal is identical in both palettes, so it
/// cannot discriminate one from the other. That hole is the seam scanner's
/// (check-arch S1), not this sweep's.
async fn painted_opaque_colours(client: &fantoccini::Client) -> BTreeMap<Rgb, String> {
    let observations = client
        .execute(PAINT_PROBE, Vec::new())
        .await
        .expect("sweep every painted colour on the page");
    let mut painted = BTreeMap::new();
    let observed = observations
        .as_array()
        .expect("the probe returns an array")
        .len();
    for entry in observations.as_array().expect("the probe returns an array") {
        let row = entry.as_array().expect("each observation is a triple");
        let where_ = row[0].as_str().unwrap_or_default();
        let property = row[1].as_str().unwrap_or_default();
        let raw = row[2].as_str().unwrap_or_default();
        if let Some((colour, alpha)) = parse_colour(raw) {
            if alpha == 1.0 {
                painted
                    .entry(colour)
                    .or_insert_with(|| format!("{where_} {{ {property} }}"));
            }
        }
    }
    // ANTI-VACUITY, anchored on the PROBE rather than on the palette.
    //
    // This floor used to read `painted.len() >= 5`, which silently made probe
    // health a function of how many hues the palette happened to carry: when the
    // accent was rebound from jade to the ink it already uses for text, the page
    // painted four distinct opaque colours instead of five and a perfectly
    // healthy sweep reported that it "is not seeing the page". A count of
    // distinct colours cannot tell a blind probe from a monochrome design.
    //
    // What the assertion downstream actually needs is that the sweep REACHED the
    // document and resolved real values, so checks it: a page's worth of
    // observations, the body's own resolved text colour among them, and some
    // opaque ground for the page to be drawn on. All three are true of any
    // rendered page and none of them is true of a probe that saw nothing.
    assert!(
        observed >= 20,
        "the paint sweep returned only {observed} observations — the probe is not seeing the \
         page, so any 'no light colour here' assertion built on it would be vacuous"
    );
    let body_text = client
        .execute(
            "return window.getComputedStyle(document.body).color;",
            Vec::new(),
        )
        .await
        .ok()
        .and_then(|v| v.as_str().and_then(parse_colour).map(|(c, _)| c));
    if let Some(body_text) = body_text {
        assert!(
            painted.contains_key(&body_text),
            "the paint sweep never observed the body's own text colour {} — it did not reach the \
             document, so any assertion built on it would be vacuous",
            hex(body_text)
        );
    }
    assert!(
        !painted.is_empty(),
        "the paint sweep resolved no opaque colour at all — the page has no ground to be drawn on"
    );
    painted
}

/// The elements the dark render paints in the SAME colour as the light render,
/// property by property. The one palette-invariant pairing the brand defines is
/// exempt: the primary button is a Partner Blue fill with a white label in both
/// palettes (DESIGN.md `button-primary`). Everything else must move.
fn unmoved_surfaces(
    dark_paint: &BTreeMap<(String, String), Rgb>,
    light_paint: &BTreeMap<(String, String), Rgb>,
) -> Vec<String> {
    let is_primary_button = |where_: &str| {
        dark_paint.get(&(where_.to_string(), "background-color".to_string())) == Some(&PARTNER_BLUE)
    };
    dark_paint
        .iter()
        .filter(|((where_, property), colour)| {
            light_paint.get(&(where_.clone(), property.clone())) == Some(*colour)
                && !(is_primary_button(where_)
                    && (**colour == PARTNER_BLUE || **colour == BRAND_WHITE))
        })
        .map(|((where_, property), colour)| {
            format!("{} at `{where_} {{ {property} }}`", hex(*colour))
        })
        .collect()
}

/// Every OPAQUE colour the page paints, keyed by the element (tag and classes,
/// first match in document order) and the property that paints it. The same
/// anti-vacuity floor as [`painted_opaque_colours`] applies: that sweep runs
/// first and refuses a probe that saw nothing.
async fn painted_by_element(client: &fantoccini::Client) -> BTreeMap<(String, String), Rgb> {
    painted_opaque_colours(client).await;
    let observations = client
        .execute(PAINT_PROBE, Vec::new())
        .await
        .expect("sweep every painted colour on the page");
    let mut painted = BTreeMap::new();
    for entry in observations.as_array().expect("the probe returns an array") {
        let row = entry.as_array().expect("each observation is a triple");
        let where_ = row[0].as_str().unwrap_or_default().to_string();
        let property = row[1].as_str().unwrap_or_default().to_string();
        if let Some((colour, alpha)) = parse_colour(row[2].as_str().unwrap_or_default()) {
            if alpha == 1.0 {
                painted.entry((where_, property)).or_insert(colour);
            }
        }
    }
    painted
}

/// Assert every surface named by US-CTS-01 resolves to `palette`.
async fn assert_renders_in(client: &fantoccini::Client, palette: Palette) {
    let expectations: [(&str, &str, Rgb); 10] = [
        ("html", "background-color", palette.bg),
        ("html", "color", palette.text),
        ("body", "background-color", palette.bg),
        (".sidebar", "background-color", palette.bg_2),
        (".sidebar", "border-right-color", palette.line),
        (".column", "background-color", palette.bg_2),
        (".issue-card", "background-color", palette.surface),
        (".issue-card", "color", palette.text),
        (
            ".sidebar__item:not(.sidebar__item--active)",
            "color",
            palette.muted,
        ),
        (".sidebar__item--active", "color", palette.black),
    ];
    assert_resolved_colours(client, palette, &expectations).await;
}

/// Every `(selector, property, expected)` triple resolves to `expected` for
/// EVERY matching element, and at least one element matches each selector — the
/// anti-vacuity half, without which a renamed surface would pass by matching
/// nothing.
async fn assert_resolved_colours(
    client: &fantoccini::Client,
    palette: Palette,
    expectations: &[(&str, &str, Rgb)],
) {
    for (selector, property, expected) in expectations {
        let resolved = resolve_all(client, selector, property).await;
        assert!(
            !resolved.is_empty(),
            "no element matched `{selector}` — the {} palette assertion would be vacuous. The \
             render contract must still be on the page.",
            palette.name
        );
        for (index, raw) in resolved.iter().enumerate() {
            let (colour, _) = parse_colour(raw)
                .unwrap_or_else(|| panic!("`{selector}` #{index} reported {property} as {raw:?}"));
            assert_eq!(
                colour,
                *expected,
                "`{selector}` #{index} resolved {property} to {} — the {} palette binds it to {}. \
                 A surface still painting its other-palette value is the light stripe down a dark \
                 app this scenario exists to catch.",
                hex(colour),
                palette.name,
                hex(*expected)
            );
        }
    }
}

/// A scrim DEEPENS the page it covers; it never hazes it. Two facts, and both
/// are needed: it is TRANSLUCENT (so the board stays visible behind it — an
/// opaque backdrop is a different design, not a themed one), and its own colour
/// is no lighter than the page, so over ink it darkens rather than lifting a
/// grey veil over the surface it is meant to recede.
///
/// This is the assertion that discriminates: the retired literals
/// `rgba(28, 28, 34, .45)` and `rgba(17, 17, 26, .45)` are both LIGHTER than
/// the dark page, so both fail here.
async fn assert_scrim_deepens(
    client: &fantoccini::Client,
    selector: &str,
    palette: Palette,
    what: &str,
) {
    let resolved = resolve_all(client, selector, "background-color").await;
    assert!(
        !resolved.is_empty(),
        "no element matched `{selector}`, so {what}'s scrim was never measured"
    );
    for (index, raw) in resolved.iter().enumerate() {
        let (colour, alpha) = parse_colour(raw)
            .unwrap_or_else(|| panic!("{what} #{index} reported a scrim of {raw:?}"));
        assert!(
            alpha > 0.0 && alpha < 1.0,
            "{what} #{index} paints an OPAQUE scrim ({raw}) — the page it covers has to stay \
             visible behind it"
        );
        assert!(
            relative_luminance(colour) <= relative_luminance(palette.bg),
            "{what} #{index} lays {} over the {} page ({}) — a scrim lighter than the surface it \
             covers is the grey haze a white card used to float in, not a layer that recedes",
            hex(colour),
            palette.name,
            hex(palette.bg)
        );
    }
}

/// The stylesheet AS THE BROWSER PARSED IT, read back out of the CSSOM rather
/// than off disk: the subject of the assertion is what foundry SERVES over the
/// link `base.html` carries, not a file a test happened to open.
async fn served_stylesheet_text(client: &fantoccini::Client) -> String {
    let text = client
        .execute(
            "var out = [];
             for (var i = 0; i < document.styleSheets.length; i++) {
               var rules;
               try { rules = document.styleSheets[i].cssRules; } catch (err) { continue; }
               if (!rules) { continue; }
               for (var r = 0; r < rules.length; r++) { out.push(rules[r].cssText); }
             }
             return out.join('\\n');",
            Vec::new(),
        )
        .await
        .expect("read the served stylesheet back out of the CSSOM");
    let text = text.as_str().unwrap_or_default().to_string();
    assert!(
        text.contains("--cz-bg"),
        "the CSSOM read back {} characters and none of the token seam — the stylesheet the page \
         links did not load, so anything asserted about its text would be vacuous",
        text.len()
    );
    text
}

/// The resolved value of `property` for EVERY element matching `selector`.
async fn resolve_all(client: &fantoccini::Client, selector: &str, property: &str) -> Vec<String> {
    let script = "var property = arguments[1];
         return Array.prototype.map.call(
             document.querySelectorAll(arguments[0]),
             function (el) { return window.getComputedStyle(el).getPropertyValue(property); }
         );";
    let values = client
        .execute(
            script,
            vec![
                serde_json::Value::String(selector.to_string()),
                serde_json::Value::String(property.to_string()),
            ],
        )
        .await
        .unwrap_or_else(|err| panic!("resolve {property} for {selector}: {err}"));
    values
        .as_array()
        .expect("the resolver returns an array")
        .iter()
        .map(|value| value.as_str().unwrap_or_default().to_string())
        .collect()
}

/// The Sandbox board URL on the shared origin.
fn board_url(world: &FoundryWorld) -> String {
    let harness = world.harness.as_ref().expect("harness");
    format!(
        "{}/team/{TEAM_SLUG}/project/{PROJECT_SLUG}",
        harness.base_url()
    )
}

/// Seed GEN-1 into the Sandbox project the HTTP Background created, so the board
/// has a card. Mirrors `feature_pwa_mobile.rs::seed_sandbox_issue` — the store
/// pool directly, no HTTP round-trip. A PRECONDITION, not an outcome: no
/// assertion below reads anything this writes except "a card exists".
async fn seed_sandbox_issue(world: &FoundryWorld) {
    let harness = world.harness.as_ref().expect("harness");
    let pool = harness.app.state.store.pool();
    let project: (uuid::Uuid, uuid::Uuid) =
        sqlx::query_as("SELECT id, workspace_id FROM projects WHERE key_prefix = $1")
            .bind(PROJECT_KEY_PREFIX)
            .fetch_one(pool)
            .await
            .expect("fetch the Sandbox project seeded by the Background");
    let author: (uuid::Uuid,) = sqlx::query_as("SELECT id FROM users WHERE email_lower = $1")
        .bind(MEI_EMAIL)
        .fetch_one(pool)
        .await
        .expect("fetch Mei");
    sqlx::query(
        "INSERT INTO issues (id, project_id, workspace_id, number, title, description_md, state, author_id)
              VALUES ($1, $2, $3, 1, 'Wears the canzan palette', '', 'backlog', $4)",
    )
    .bind(uuid::Uuid::now_v7())
    .bind(project.0)
    .bind(project.1)
    .bind(author.0)
    .execute(pool)
    .await
    .expect("insert the Sandbox issue");
}

/// Sign in through the REAL form and settle on the post-sign-in navigation.
async fn sign_in_and_settle(browser: &fantoccini::Client, world: &FoundryWorld) {
    let harness = world
        .harness
        .as_ref()
        .expect("the HTTP Background must have spawned the harness");
    browser_harness::sign_in_through_browser(browser, harness, MEI_EMAIL, MEI_PASSWORD).await;
    let deadline = Instant::now() + WAIT_TIMEOUT;
    loop {
        let current = browser
            .current_url()
            .await
            .map(|url| url.to_string())
            .unwrap_or_default();
        if (!current.is_empty() && !current.contains("/sign-in")) || Instant::now() >= deadline {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Record the operator's explicit choice on the origin, before she navigates.
async fn store_theme_choice(world: &mut FoundryWorld, choice: &str) {
    let browser = world
        .browser
        .take()
        .expect("a browser session must have been opened first");
    let base = world.harness.as_ref().expect("harness").base_url();
    browser
        .goto(&format!("{base}/sign-in"))
        .await
        .expect("reach the origin so a choice can be stored against it");
    browser
        .execute(
            "try { window.localStorage.setItem(arguments[0], arguments[1]); } catch (err) {}
             return true;",
            vec![
                serde_json::Value::String(THEME_STORAGE_KEY.to_string()),
                serde_json::Value::String(choice.to_string()),
            ],
        )
        .await
        .expect("store the operator's theme choice");
    world.browser = Some(browser);
}

/// The served path of the theme control, as `base.html` references it. The tag
/// carrying it is one of the head scripts that must stay render-blocking.
const THEME_SCRIPT_PATH: &str = "/static/js/theme.js";

/// THE PRE-PAINT FAMILY: the head scripts that stamp the document from the
/// operator's stored choice and must therefore run before the browser is
/// permitted to paint. Each is served PLAIN — none of `defer`, `async`,
/// `type="module"` — and every other head script is a neighbour that must
/// defer. Listed rather than counted: a count goes stale the moment the family
/// grows, which is exactly how the stale sentences in this repository arrived.
const PRE_PAINT_SCRIPT_PATHS: [&str; 2] = ["/static/js/theme.js", "/static/js/nav-collapse.js"];

/// THE HEAD FOUNDRY SENDS, written out here INDEPENDENTLY of any reader: every
/// head script, in document order, with the attributes that would defer it.
///
/// The gate in `xtask` reads the same head out of the template with its own
/// parse and is compared with the same table on its own side. That is what
/// turns "the two readers are independent implementations" from a claim into an
/// observation: a reader that drifts — a fourth deferring attribute it does not
/// know, a quoting form it mis-reads, a tag it skips — fails on exactly the
/// side that drifted. HONEST LIMIT: a drift that changes BOTH readers
/// identically is not caught. The two inputs differ by construction (template
/// source on one side, served markup on the other), which is what makes the
/// pairing worth having rather than a tautology.
const SHIPPED_HEAD_SCRIPTS: [(&str, &[&str]); 10] = [
    ("/static/js/theme.js", &[]),
    ("/static/js/nav-collapse.js", &[]),
    ("/static/vendor/htmx.min.js", &["defer"]),
    ("/static/js/board-dnd.js", &["defer"]),
    ("/static/js/board-lane-dnd.js", &["defer"]),
    ("/static/js/board-live.js", &["defer"]),
    // board-select.js defers: the server already renders the move form, its
    // hidden tick boxes and the "0 selected" counter, so this script only
    // reacts to clicks after paint.
    ("/static/js/board-select.js", &["defer"]),
    ("/static/js/csrf-upload.js", &["defer"]),
    ("/static/js/keyboard.js", &["defer"]),
    ("/static/js/form-errors.js", &["defer"]),
];

/// A stored value outside `theme.js`'s three-word vocabulary
/// (`system` / `light` / `dark`), which `ORDER.indexOf(value) === -1`
/// normalises back to "system".
const UNRECOGNISED_THEME_CHOICE: &str = "midnight-neon";

/// The witness each screen is waited on before anything is measured, so a
/// navigation that 404'd or redirected away fails HERE rather than contributing
/// a blank document to a palette assertion.
const DASHBOARD_WITNESS: &str = ".dash .card-grid .card a";
const REPORT_WITNESS: &str = "section.change-report[data-change-report]";

/// The project change report — a template that is NOT the board and NOT the
/// dashboard, which is the whole reason the persistence scenario visits it.
fn report_url(world: &FoundryWorld) -> String {
    format!("{}/report", board_url(world))
}

async fn wait_for(browser: &fantoccini::Client, selector: &str, what: &str) {
    browser
        .wait()
        .at_most(WAIT_TIMEOUT)
        .for_element(Locator::Css(selector))
        .await
        .unwrap_or_else(|err| panic!("{what} never rendered `{selector}`: {err}"));
}

async fn open_the_change_report(browser: &fantoccini::Client, world: &FoundryWorld) {
    let url = report_url(world);
    browser
        .goto(&url)
        .await
        .expect("navigate to the project change report");
    wait_for(browser, REPORT_WITNESS, "the change report").await;
}

/// The signed-in landing, for a session that is ALREADY signed in — unlike
/// [`land_on_dashboard`], which signs in first.
async fn open_the_signed_in_dashboard(browser: &fantoccini::Client, world: &FoundryWorld) {
    let base = world
        .harness
        .as_ref()
        .expect("harness")
        .base_url()
        .to_string();
    browser
        .goto(&format!("{base}/"))
        .await
        .expect("navigate to the dashboard");
    wait_for(browser, DASHBOARD_WITNESS, "the dashboard").await;
}

/// The choice `theme.js` will read on the next navigation, read back out of the
/// origin's own storage. Reaches the origin first when the session is not on it
/// — `localStorage` does not exist before a document does.
async fn read_stored_choice_at_the_origin(world: &FoundryWorld) -> Option<String> {
    let browser = world
        .browser
        .as_ref()
        .expect("a browser session must have been opened first");
    let base = world
        .harness
        .as_ref()
        .expect("harness")
        .base_url()
        .to_string();
    let here = browser
        .current_url()
        .await
        .map(|url| url.to_string())
        .unwrap_or_default();
    if !here.starts_with(&base) {
        browser
            .goto(&format!("{base}/sign-in"))
            .await
            .expect("reach the origin before reading the storage bound to it");
    }
    let value = browser
        .execute(
            "try { return window.localStorage.getItem(arguments[0]); } catch (err) { return null; }",
            vec![serde_json::Value::String(THEME_STORAGE_KEY.to_string())],
        )
        .await
        .expect("read the stored theme choice");
    value.as_str().map(str::to_string)
}

/// What the DOCUMENT says the operator chose — `None` when the attribute is
/// absent, which is `theme.js`'s "follow the device" state and the thing the
/// stylesheet's `:not([data-theme="light"])` guard is written against.
async fn document_theme_choice(client: &fantoccini::Client) -> Option<String> {
    let value = client
        .execute(
            "return document.documentElement.getAttribute('data-theme');",
            Vec::new(),
        )
        .await
        .expect("read data-theme off the document");
    value.as_str().map(str::to_string)
}

/// The palette assertion for a screen that has no rail and no lanes: the
/// DOCUMENT frame, which every one of foundry's templates shares. Asserts the
/// recorded choice as well as the resolved colours — on its own, "the page is
/// dark" would also hold for a dark DEVICE, and these scenarios drive a light
/// one precisely so the stored choice is the only thing that can explain it.
async fn assert_document_renders_in(client: &fantoccini::Client, palette: Palette, what: &str) {
    let recorded = document_theme_choice(client).await;
    assert_eq!(
        recorded.as_deref(),
        Some(palette.name),
        "{what} carries data-theme={recorded:?} instead of the {} the operator chose — the choice \
         is being held in the page rather than on the origin, so it evaporates on the first \
         navigation",
        palette.name
    );
    assert_resolved_colours(
        client,
        palette,
        &[
            ("html", "background-color", palette.bg),
            ("html", "color", palette.text),
            ("body", "background-color", palette.bg),
        ],
    )
    .await;
}

/// The dashboard AS SERVED, over HTTP — raw markup, not the browser's
/// serialisation of it. Assertion (a) is a claim about what foundry SENDS.
async fn served_dashboard_html(world: &FoundryWorld) -> String {
    let outcome = {
        let harness = world.harness.as_ref().expect("harness");
        let http = world.http.as_ref().expect("http");
        signed_in_get(harness, http, MEI_EMAIL, MEI_PASSWORD, "/").await
    };
    assert_eq!(
        outcome.status,
        reqwest::StatusCode::OK,
        "requesting the signed-in dashboard returned {} instead of 200 — nothing below can read \
         the served markup",
        outcome.status
    );
    outcome.body
}

/// Sign in and land on the Sandbox board in `browser`, with any stored choice
/// re-applied.
async fn land_on_board(browser: &fantoccini::Client, world: &FoundryWorld) {
    sign_in_and_settle(browser, world).await;
    let url = board_url(world);
    browser.goto(&url).await.expect("navigate to the board");
    browser
        .wait()
        .at_most(WAIT_TIMEOUT)
        .for_element(Locator::Css(".app-shell .board .column"))
        .await
        .expect("the board must render the authed shell, the rail and its lanes");
    let landed = browser
        .current_url()
        .await
        .map(|url| url.to_string())
        .unwrap_or_default();
    assert!(
        landed.starts_with(&url),
        "opening the board landed on {landed} instead of {url} — the surface redirected away."
    );
}

/// The board, opened in the session the scenario's Given already created — or,
/// for the two scenarios that state NO device preference (the accessible-name
/// and reachability ones, which are about the control rather than about the
/// palette), in a fresh session with none stated. The oracle is asserted on that
/// path too: a session that silently reported dark would put those scenarios in
/// the other palette from the one their assertions name.
async fn open_the_board(world: &mut FoundryWorld) {
    seed_sandbox_issue(world).await;
    let browser = match world.browser.take() {
        Some(browser) => browser,
        None => session_with_no_stated_device_preference().await,
    };
    land_on_board(&browser, world).await;
    world.browser = Some(browser);
}

async fn session_with_no_stated_device_preference() -> fantoccini::Client {
    let browser = browser_harness::new_session().await;
    assert!(
        !browser_harness::device_prefers_dark(&browser).await,
        "a session with NO stated device preference reports it prefers dark — the oracle no \
         longer discriminates, so a scenario that names the light palette would be measuring the \
         dark one"
    );
    browser
}

/// The signed-in landing "/", with any stored choice re-applied. The Background
/// already seeded the Sandbox project, so `.card a` is real data — waiting for
/// it is what stops the dashboard assertions passing over an empty grid.
async fn land_on_dashboard(browser: &fantoccini::Client, world: &FoundryWorld) {
    sign_in_and_settle(browser, world).await;
    let base = world
        .harness
        .as_ref()
        .expect("harness")
        .base_url()
        .to_string();
    browser
        .goto(&format!("{base}/"))
        .await
        .expect("navigate to the dashboard");
    browser
        .wait()
        .at_most(WAIT_TIMEOUT)
        .for_element(Locator::Css(".dash .card-grid .card a"))
        .await
        .expect("the dashboard must render the project card the Background seeded");
}

/// The sign-in screen — one of the fifteen templates extending `base.html`
/// directly. Public, so no session is needed and none is assumed.
async fn land_on_sign_in(browser: &fantoccini::Client, world: &FoundryWorld) {
    let base = world
        .harness
        .as_ref()
        .expect("harness")
        .base_url()
        .to_string();
    browser
        .goto(&format!("{base}/sign-in"))
        .await
        .expect("navigate to the sign-in screen");
    browser
        .wait()
        .at_most(WAIT_TIMEOUT)
        .for_element(Locator::Css(
            "form[action='/sign-in'] input[type='password']",
        ))
        .await
        .expect("the sign-in screen must render its form");
}

/// Walk all five surface groups in ONE session and return every opaque colour
/// they paint, labelled by the surface that painted it.
///
/// Each surface waits on a WITNESS selector before anything is collected, so a
/// screen that 404'd or redirected away fails HERE rather than contributing no
/// colours and letting the sweep pass by having looked at nothing. The sign-in
/// screen is walked LAST because it is the only one that does not need the
/// session.
async fn walk_every_surface(
    browser: &fantoccini::Client,
    world: &FoundryWorld,
) -> BTreeMap<(String, String), Rgb> {
    let base = world
        .harness
        .as_ref()
        .expect("harness")
        .base_url()
        .to_string();
    let mut painted: BTreeMap<(String, String), Rgb> = BTreeMap::new();

    let board = format!("{base}/team/{TEAM_SLUG}/project/{PROJECT_SLUG}");
    let surfaces = [
        ("the board", board.clone(), ".app-shell .board .column"),
        (
            "the dashboard",
            format!("{base}/"),
            ".dash .card-grid .card a",
        ),
        (
            "an issue",
            format!("{base}/team/{TEAM_SLUG}/project/{PROJECT_SLUG}/issues/1"),
            ".app-shell",
        ),
        (
            "the sign-in screen",
            format!("{base}/sign-in"),
            "form[action='/sign-in'] input[type='password']",
        ),
    ];

    for (surface, url, witness) in surfaces {
        browser
            .goto(&url)
            .await
            .unwrap_or_else(|err| panic!("navigate to {surface} ({url}): {err}"));
        browser
            .wait()
            .at_most(WAIT_TIMEOUT)
            .for_element(Locator::Css(witness))
            .await
            .unwrap_or_else(|err| {
                panic!(
                    "{surface} never rendered `{witness}` — the sweep would have measured nothing \
                     there and passed over a surface it never saw: {err}"
                )
            });
        merge_painted(&mut painted, surface, painted_by_element(browser).await);

        // The shortcut list is not a URL: it is the overlay `?` lays over the
        // board, so it is collected while the board is the page underneath.
        if surface == "the board" {
            browser_harness::wait_for_kb_ready(browser).await;
            browser_harness::press_key(browser, "?").await;
            browser
                .wait()
                .at_most(WAIT_TIMEOUT)
                .for_element(Locator::Css(OVERLAY_SELECTOR))
                .await
                .expect("pressing `?` must render the shortcut list over the board");
            merge_painted(
                &mut painted,
                "the shortcut list",
                painted_by_element(browser).await,
            );
        }
    }
    painted
}

/// Fold one surface's paint into the walk, each element named by its screen so
/// the failure message names a real element on a real screen.
fn merge_painted(
    into: &mut BTreeMap<(String, String), Rgb>,
    surface: &str,
    observed: BTreeMap<(String, String), Rgb>,
) {
    for ((where_, property), colour) in observed {
        into.entry((format!("{surface}: {where_}"), property))
            .or_insert(colour);
    }
}

/// A SECOND session on a LIGHT device, on the same board — the "and the same
/// holds in the other palette" arm. Opened fresh rather than re-themed, because
/// the device preference is a session capability and cannot be changed on a
/// live session.
async fn light_device_board(world: &FoundryWorld) -> fantoccini::Client {
    let browser = browser_harness::new_session().await;
    assert!(
        !browser_harness::device_prefers_dark(&browser).await,
        "a session with no stated device preference reports it prefers dark — the oracle no \
         longer discriminates and the light arm would be measuring dark twice"
    );
    land_on_board(&browser, world).await;
    browser
}

fn browser_of(world: &FoundryWorld) -> &fantoccini::Client {
    world
        .browser
        .as_ref()
        .expect("a browser session must have been opened first")
}

/// COMPUTE every text pair's ratio from the live browser and assert the tier it
/// owes. `body_size` selects which half of WCAG 1.4.3 is being asserted.
async fn assert_text_contrast(client: &fantoccini::Client, palette_name: &str, body_size: bool) {
    let floor_pairs = if body_size { 8 } else { 0 };
    assert_text_contrast_within(client, ".app-shell", palette_name, body_size, floor_pairs).await;
}

/// The same computation, SCOPED to one root — the overlay and the dialog are
/// siblings of `.app-shell`, not descendants of it, so a shell-scoped probe
/// would silently measure nothing on them. `min_pairs` is the anti-vacuity
/// floor: it fails when the probe saw fewer text pairs than the surface
/// certainly has, rather than passing over an empty measurement.
async fn assert_text_contrast_within(
    client: &fantoccini::Client,
    root: &str,
    palette_name: &str,
    body_size: bool,
    min_pairs: usize,
) {
    let pairs = client
        .execute(
            TEXT_PAIR_PROBE,
            vec![serde_json::Value::String(root.to_string())],
        )
        .await
        .expect("measure every text pair under the scoped root");
    let pairs = pairs.as_array().expect("the probe returns an array");
    let mut measured = 0usize;
    for pair in pairs {
        let where_ = pair["where"].as_str().unwrap_or_default();
        let text = pair["text"].as_str().unwrap_or_default();
        let font_size = pair["fontSize"].as_f64().unwrap_or(0.0);
        let font_weight = pair["fontWeight"].as_i64().unwrap_or(400);
        if is_large_text(font_size, font_weight) == body_size {
            continue;
        }
        let Some((foreground, _)) = parse_colour(pair["foreground"].as_str().unwrap_or_default())
        else {
            continue;
        };
        let Some((background, _)) = parse_colour(pair["background"].as_str().unwrap_or_default())
        else {
            continue;
        };
        let ratio = contrast_ratio(foreground, background);
        let floor = if body_size { 4.5 } else { 3.0 };
        assert!(
            ratio >= floor,
            "{palette_name} palette: `{where_}` ({text:?}, {font_size}px/{font_weight}) computes \
             {ratio:.2}:1 — {} on {} — below the {floor}:1 this text size owes (WCAG 1.4.3). \
             Measured in the live browser from the resolved foreground and the first opaque \
             ancestor background; NOT read from the stylesheet's token comments.",
            hex(foreground),
            hex(background)
        );
        measured += 1;
    }
    assert!(
        measured >= min_pairs,
        "only {measured} text pair(s) were measured under `{root}` on the {palette_name} \
         surface, below the {min_pairs} it certainly has — the probe is not seeing the page and \
         the assertion would be vacuous"
    );
}

/// A control INSIDE THE LEFT NAV. That is the whole predicate: the nav the
/// control sits in identifies it, exactly as it identifies the plain links
/// around it, so such a control is read for the word it draws and never for a
/// fill or an outline of its own. Everything outside the nav is found by its own
/// shape and keeps the boundary reading, word or no word.
///
/// IT IS KEYED ON CONTAINMENT AND ON NOTHING ELSE. Keyed on a drawn word, the
/// exemption would come and go with the layout — the narrowed nav draws no word
/// at rest and a phone bar draws none at all — and the same control would owe an
/// outline in one geometry and not in another. Keyed on a fill or a class it
/// would widen to every quiet control of the shell.
fn inside_the_rail(control: &serde_json::Value) -> bool {
    control["inTheNav"].as_bool().unwrap_or(false)
}

async fn read_the_controls(
    client: &fantoccini::Client,
    palette_name: &str,
) -> Vec<serde_json::Value> {
    let controls = client
        .execute(CONTROL_BOUNDARY_PROBE, Vec::new())
        .await
        .expect("measure how every control on the board and rail identifies itself");
    let controls = controls
        .as_array()
        .expect("the probe returns an array")
        .clone();
    assert!(
        !controls.is_empty(),
        "no control was found on the {palette_name} board — any reading of how a control \
         identifies itself would be vacuous"
    );
    controls
}

/// COMPUTE the identifying contrast of every control OUTSIDE the left nav,
/// against the surface it sits on (WCAG 1.4.11): the better of its fill and its
/// border must reach 3:1.
async fn assert_shape_identifies_controls_outside_the_rail(
    client: &fantoccini::Client,
    palette_name: &str,
) {
    let controls = read_the_controls(client, palette_name).await;
    let mut read_outside: Vec<String> = Vec::new();
    for control in &controls {
        if inside_the_rail(control) {
            continue;
        }
        let where_ = control["where"].as_str().unwrap_or_default();
        let Some((adjacent, _)) = parse_colour(control["adjacent"].as_str().unwrap_or_default())
        else {
            continue;
        };
        let mut best = 0.0f64;
        let mut how = String::new();
        for (label, raw) in [("fill", &control["fill"]), ("border", &control["border"])] {
            let Some(text) = raw.as_str() else { continue };
            let Some((colour, alpha)) = parse_colour(text) else {
                continue;
            };
            if alpha < 1.0 {
                continue;
            }
            let ratio = contrast_ratio(colour, adjacent);
            if ratio > best {
                best = ratio;
                how = format!("{label} {}", hex(colour));
            }
        }
        assert!(
            best >= 3.0,
            "{palette_name} palette: `{where_}` computes only {best:.2}:1 ({how}) against {} — \
             this control sits outside the left nav, so nothing but its own fill or border \
             identifies it, and that owes WCAG 1.4.11's 3:1. A hairline divider is not a control \
             boundary.",
            hex(adjacent)
        );
        read_outside.push(where_.to_string());
    }
    // ANTI-VACUITY, anchored on the exemption's own boundary: at least one
    // control OUTSIDE the nav has to have been read. The exemption is keyed on
    // the nav a control sits in, so a predicate that widened — to a quiet fill,
    // to a class, to every button of the shell — would empty this reading
    // without failing anything, and the lane-actions trigger each lane of a
    // board renders would stop being read at all. The count cannot be of
    // glyph-only controls any more: outside the nav none answers that shape,
    // because the lane trigger draws an ellipsis character rather than a glyph
    // element and its word reads as non-empty.
    assert!(
        !read_outside.is_empty(),
        "not one control outside the left nav was read for the 3:1 boundary on the \
         {palette_name} board, so this reading protects nothing: the exemption has stopped being \
         the nav a control sits in and has swallowed the whole shell. A board page always renders \
         a lane, and a lane always renders its own actions trigger, so there is always at least \
         one such control to read."
    );
}

/// WHICH OF THE NAV'S THREE LAYOUTS the live document is in, for the failure
/// message: a phone bar, the nav narrowed to icons, or the open nav. Read off
/// the document rather than passed in, so a message can never name a layout the
/// reading was not taken in.
async fn describe_the_layout(client: &fantoccini::Client) -> String {
    let reading = rail_reading::read_nav(client).await;
    let across = reading["viewport"].as_f64().unwrap_or_default();
    if across <= 480.0 {
        return "her phone".to_string();
    }
    if reading["marked"].as_bool().unwrap_or(false) {
        return "the nav narrowed to icons".to_string();
    }
    "the open nav".to_string()
}

/// WHY NO CONTROL OF THE NAV OWES AN OUTLINE, read as two product facts rather
/// than as a classification of this walk's own making.
///
/// First: the two controls the operator meets at the foot of the nav are DOM
/// descendants of the nav the sidebar renders. That is what the exemption is
/// keyed on, so a control mounted anywhere else — the theme control is built by
/// a script and appended — would owe the boundary like any other control of the
/// shell.
///
/// Second: at least one of them computes BELOW 3:1 on its own fill and border.
/// That is what makes the exemption load-bearing in this layout: were these
/// controls read, the row would be red, so a green here is the exemption's doing
/// and not a quiet pass over controls that happen to carry an outline anyway.
async fn assert_the_rail_controls_owe_no_boundary(client: &fantoccini::Client, palette_name: &str) {
    let layout = &describe_the_layout(client).await;
    let controls = read_the_controls(client, palette_name).await;
    let in_the_rail: Vec<&serde_json::Value> =
        controls.iter().filter(|c| inside_the_rail(c)).collect();
    let named: Vec<String> = in_the_rail
        .iter()
        .map(|c| c["where"].as_str().unwrap_or_default().to_string())
        .collect();
    for owed in ["Sign out", "theme-toggle"] {
        assert!(
            named.iter().any(|where_| where_.contains(owed)),
            "{palette_name} palette, {layout}: no control matching {owed:?} was found inside the \
             left nav. The controls read inside it are {named:?}, and every control the page \
             carries is {:?}. WHY IT MATTERS: the exemption from the 3:1 outline rule is keyed on \
             the nav a control sits in, so a control of the nav mounted outside it — the theme \
             control is appended by a script — owes that outline like any other control of the \
             shell and this row would be green while the operator met a bordered chip in the nav.",
            controls
                .iter()
                .map(|c| c["where"].as_str().unwrap_or_default())
                .collect::<Vec<_>>()
        );
    }
    let mut quietest = f64::MAX;
    let mut quietest_name = String::new();
    for control in &in_the_rail {
        let Some((adjacent, _)) = parse_colour(control["adjacent"].as_str().unwrap_or_default())
        else {
            continue;
        };
        let mut best = 0.0f64;
        for raw in [&control["fill"], &control["border"]] {
            let Some(text) = raw.as_str() else { continue };
            let Some((colour, alpha)) = parse_colour(text) else {
                continue;
            };
            if alpha < 1.0 {
                continue;
            }
            best = best.max(contrast_ratio(colour, adjacent));
        }
        if best < quietest {
            quietest = best;
            quietest_name = control["where"].as_str().unwrap_or_default().to_string();
        }
    }
    assert!(
        quietest < 3.0,
        "{palette_name} palette, {layout}: every control inside the left nav identifies itself by \
         its own fill or border already — the quietest, `{quietest_name}`, computes \
         {quietest:.2}:1. WHY IT MATTERS: this row is green because a control of the nav is read \
         for its word and not for an outline, and that only means something while there is an \
         outline it does not have. A nav control that carries one is a presentation change the \
         operator can see, and the nav lane reads it as the heaviest thing in the nav."
    );
}

/// The other half: the word a nav control draws for itself has to be legible
/// against the surface behind it (WCAG 1.4.3's 4.5:1), which is the whole
/// reason the control may be as quiet as the links beside it. The surface is
/// whatever is behind the word WHERE IT IS DRAWN — the nav's own surface in the
/// open layout, the flyout's box where the narrowed nav reveals it.
///
/// `word_owed` is the word this layout must have read, or `None` for a layout
/// that draws no word at all; the words actually read come back either way.
async fn assert_rail_words_are_legible(
    client: &fantoccini::Client,
    palette_name: &str,
    word_owed: Option<&str>,
) -> Vec<String> {
    let controls = read_the_controls(client, palette_name).await;
    let mut read = Vec::new();
    for control in &controls {
        if !inside_the_rail(control)
            || control["word"]
                .as_str()
                .unwrap_or_default()
                .trim()
                .is_empty()
        {
            continue;
        }
        let where_ = control["where"].as_str().unwrap_or_default();
        let word = control["word"].as_str().unwrap_or_default().to_string();
        let Some((declared, alpha)) =
            parse_colour(control["wordColour"].as_str().unwrap_or_default())
        else {
            panic!("the word `{word}` on `{where_}` resolved no text colour at all");
        };
        let Some((behind, _)) = parse_colour(control["wordBehind"].as_str().unwrap_or_default())
        else {
            panic!("the word `{word}` on `{where_}` sits on no opaque surface at all");
        };
        // THE INK THE OPERATOR SEES, not the one declared. A translucent text
        // colour is painted thinner than its own value — partly the surface
        // behind it — so measuring the declared value would call a word legible
        // that she can barely read. It is blended over that surface first.
        let ink = blend_over(declared, behind, alpha);
        let ratio = contrast_ratio(ink, behind);
        assert!(
            ratio >= 4.5,
            "{palette_name} palette: the word `{word}` on `{where_}` computes only {ratio:.2}:1 \
             ({} on {}) — this control is as quiet as the links beside it, so its word is the one \
             thing that tells the operator it is there and the word has to be legible at WCAG \
             1.4.3's 4.5:1.",
            hex(ink),
            hex(behind)
        );
        read.push(word);
    }
    if let Some(owed) = word_owed {
        assert!(
            read.iter().any(|word| word == owed),
            "the word {owed:?} was not drawn by any control of the left nav on the \
             {palette_name} board, so this reading measured nothing. Words found: {read:?}. The \
             way out of the application draws its own word in this layout and is read here."
        );
    }
    read
}

/// Press `j` — the shipped board shortcut — and wait for the ring to land.
/// Driven through the REAL keyboard layer rather than by adding the class, so a
/// ring that stopped being applied fails here instead of being simulated.
async fn select_first_card_with_the_keyboard(client: &fantoccini::Client) {
    browser_harness::wait_for_kb_ready(client).await;
    browser_harness::press_key(client, "j").await;
    client
        .wait()
        .at_most(WAIT_TIMEOUT)
        .for_element(Locator::Css(".issue-card.kb-selected"))
        .await
        .expect("pressing `j` must ring the first issue card");
}

/// The ring is a SHAPE, not a colour swap: an outline, present, 2px, in the
/// palette's accent — and the card's fill and border must be UNCHANGED from an
/// unselected card, which is what distinguishes "an outline was added" from
/// "the background was repainted" or "the border colour was swapped". Both of
/// those look right on screen and both break forced-colours mode; the border
/// swap additionally costs no layout only by luck.
async fn assert_selection_ring_is_an_outline(client: &fantoccini::Client, palette: Palette) {
    let probe = client
        .execute(
            "var selected = document.querySelector('.issue-card.kb-selected');
             if (!selected) { throw new Error('no card carries the selection ring'); }
             var plain = null;
             var cards = document.querySelectorAll('.issue-card');
             for (var i = 0; i < cards.length; i++) {
               if (!cards[i].classList.contains('kb-selected')) { plain = cards[i]; }
             }
             var ring = window.getComputedStyle(selected);
             var base = plain ? window.getComputedStyle(plain) : null;
             return {
               outlineStyle: ring.outlineStyle,
               outlineWidth: ring.outlineWidth,
               outlineColor: ring.outlineColor,
               fill: ring.backgroundColor,
               border: ring.borderTopColor,
               plainFill: base ? base.backgroundColor : null,
               plainBorder: base ? base.borderTopColor : null
             };",
            Vec::new(),
        )
        .await
        .expect("read the selection ring");

    let outline_style = probe["outlineStyle"].as_str().unwrap_or_default();
    assert_ne!(
        outline_style, "none",
        "the {} selection ring is not an OUTLINE — a background fill or a border swap vanishes in \
         forced-colours mode and relies on colour alone (ADR-004 / NFR-7)",
        palette.name
    );
    let outline_width: f64 = probe["outlineWidth"]
        .as_str()
        .unwrap_or_default()
        .trim_end_matches("px")
        .parse()
        .unwrap_or(0.0);
    assert!(
        outline_width >= 2.0,
        "the {} selection ring is {outline_width}px — too thin to read as a shape change",
        palette.name
    );
    let (ring_colour, _) = parse_colour(probe["outlineColor"].as_str().unwrap_or_default())
        .expect("the ring has a resolved outline colour");
    assert_eq!(
        ring_colour,
        palette.black,
        "the {} selection ring resolves to {} rather than the palette's accent {}",
        palette.name,
        hex(ring_colour),
        hex(palette.black)
    );
    let ratio = contrast_ratio(ring_colour, palette.surface);
    assert!(
        ratio >= 3.0,
        "the {} selection ring computes {ratio:.2}:1 against the card it rings — below WCAG \
         1.4.11's 3:1 for a non-text indicator",
        palette.name
    );

    if let (Some(plain_fill), Some(plain_border)) =
        (probe["plainFill"].as_str(), probe["plainBorder"].as_str())
    {
        assert_eq!(
            probe["fill"].as_str().unwrap_or_default(),
            plain_fill,
            "the {} ringed card's BACKGROUND differs from an unringed card — the ring is a fill, \
             not an outline",
            palette.name
        );
        assert_eq!(
            probe["border"].as_str().unwrap_or_default(),
            plain_border,
            "the {} ringed card's BORDER differs from an unringed card — the ring is a border \
             swap, not an outline",
            palette.name
        );
    }
}

/// How many elements match `selector` right now.
async fn count_of(client: &fantoccini::Client, selector: &str) -> u64 {
    let count = client
        .execute(
            "return document.querySelectorAll(arguments[0]).length;",
            vec![serde_json::Value::String(selector.to_string())],
        )
        .await
        .unwrap_or_else(|err| panic!("count {selector}: {err}"));
    count.as_u64().unwrap_or_default()
}

/// Every element matching `selector` carries a NON-EMPTY `marker` attribute —
/// and there is at least one of them, so the assertion cannot pass on an empty
/// board.
async fn assert_every_marker_present(client: &fantoccini::Client, selector: &str, marker: &str) {
    let values = client
        .execute(
            "var marker = arguments[1];
             return Array.prototype.map.call(
                 document.querySelectorAll(arguments[0]),
                 function (el) { return el.getAttribute(marker); }
             );",
            vec![
                serde_json::Value::String(selector.to_string()),
                serde_json::Value::String(marker.to_string()),
            ],
        )
        .await
        .unwrap_or_else(|err| panic!("read {marker} from {selector}: {err}"));
    let values = values.as_array().expect("the reader returns an array");
    assert!(
        !values.is_empty(),
        "no `{selector}` is on the board, so `{marker}` cannot be asserted — the render contract \
         has to be PRESENT for this scenario to mean anything"
    );
    for (index, value) in values.iter().enumerate() {
        let declared = value.as_str().unwrap_or_default();
        assert!(
            !declared.trim().is_empty(),
            "`{selector}` #{index} no longer declares `{marker}` — the restyle dropped a data \
             marker the acceptance suite and the client layers both select on (D-11)"
        );
    }
}

// ============================================================================
// THE TYPE ORACLE — faces that LOADED, and metrics that actually changed
// ============================================================================
//
// The trap this section is built to avoid is named in the feature file: a test
// asserting that an `@font-face` rule EXISTS is green over nothing, because a
// declaration whose blob 404s renders exactly like no declaration at all. So
// nothing below reads the stylesheet's text for its verdict. It asks the
// browser three questions with three different failure modes:
//
//   * did the face LOAD?          `document.fonts` status — catches a bad path,
//                                 a corrupt blob, a wrong `format()`.
//   * did the element ASK for it? the computed `font-family`'s first entry.
//   * did it actually RENDER in    the advance width of the element's own text
//     it?                          measured in the resolved face versus the
//                                  fallback tail. This is the falsifiable one:
//                                  delete the three `@font-face` rules and the
//                                  two widths collapse to equal.

/// The three faces and the role each plays, in the order a reader meets them.
const CANZAN_FACES: [(&str, &str); 2] = [("Inter", "display and body"), ("JetBrains Mono", "mono")];

/// Where the cross-page observations are stashed. `sessionStorage` survives a
/// same-origin navigation, which is what lets a Then-step assert over resources
/// fetched by a page the browser has already left.
const REQUESTS_KEY: &str = "foundry.acceptance.requests";
const GEOMETRY_KEY: &str = "foundry.acceptance.geometry";

/// Sub-pixel layout differences are normal; a REFLOW is not. One CSS pixel is
/// tight enough to catch a column or card actually moving and loose enough not
/// to fail on a rounding difference in a flex track.
const POSITION_TOLERANCE_PX: f64 = 1.0;

/// Every `@font-face` the browser parsed, as `family -> status`.
async fn declared_faces(client: &fantoccini::Client) -> BTreeMap<String, String> {
    let observed = client
        .execute(
            "var out = [];
             document.fonts.forEach(function (face) { out.push([face.family, face.status]); });
             return out;",
            Vec::new(),
        )
        .await
        .expect("read the document's font faces");
    observed
        .as_array()
        .expect("the probe returns an array")
        .iter()
        .filter_map(|row| {
            let row = row.as_array()?;
            Some((row[0].as_str()?.to_string(), row[1].as_str()?.to_string()))
        })
        .collect()
}

/// Wait for every declared face to settle, so a measurement is not taken mid-swap.
async fn settle_fonts(client: &fantoccini::Client) {
    let deadline = Instant::now() + WAIT_TIMEOUT;
    loop {
        let faces = declared_faces(client).await;
        let settled = !faces.is_empty() && faces.values().all(|status| status == "loaded");
        if settled || Instant::now() >= deadline {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// `selector` renders in `family` — asked three ways, because each alone has a
/// way of being true while the operator still sees the fallback.
async fn assert_face_resolves(
    client: &fantoccini::Client,
    selector: &str,
    family: &str,
    what: &str,
) {
    let probe = client
        .execute(
            FACE_RESOLUTION_PROBE,
            vec![
                serde_json::Value::String(selector.to_string()),
                serde_json::Value::String(family.to_string()),
            ],
        )
        .await
        .unwrap_or_else(|err| panic!("measure the face rendering {what}: {err}"));

    assert_eq!(
        probe["found"].as_bool(),
        Some(true),
        "no element matched `{selector}`, so the claim that {what} is set in `{family}` would be \
         vacuous — the render contract has to be on the page for this to mean anything"
    );
    let requested = probe["requested"].as_str().unwrap_or_default();
    assert_eq!(
        requested, family,
        "{what} (`{selector}`) asks for `{requested}` first — the rule was never re-pointed at \
         the canzan {family} face"
    );
    assert_eq!(
        probe["loaded"].as_bool(),
        Some(true),
        "{what} asks for `{family}`, but that face is not loaded in this document — the element \
         is painting the fallback stack while the rule claims otherwise"
    );
    let with_face = probe["withFace"].as_f64().unwrap_or_default();
    let without_face = probe["withoutFace"].as_f64().unwrap_or_default();
    assert!(
        with_face > 0.0 && without_face > 0.0,
        "{what}'s text could not be measured ({with_face} / {without_face}) — the width oracle \
         saw nothing, so it could not have discriminated"
    );
    assert!(
        (with_face - without_face).abs() > 0.5,
        "{what}'s own text measures {with_face:.2}px in `{family}` and {without_face:.2}px in a \
         family that does not exist — identical advance widths mean `{family}` ALSO resolved to \
         the browser default, i.e. the blob never arrived and the element is not rendering the \
         canzan face whatever the declaration says. This is the assertion that goes red if the \
         three `@font-face` rules are deleted."
    );
}

/// Resolve `selector`'s first requested family, whether that face is loaded, and
/// the advance width of the element's OWN text in the face versus in the
/// fallback tail. Canvas `measureText` performs the same font matching the
/// layout engine does, so an unavailable face silently yields the fallback
/// width — which is exactly the collapse this compares against.
const FACE_RESOLUTION_PROBE: &str = r#"
var el = document.querySelector(arguments[0]);
if (!el) { return { found: false }; }
var family = arguments[1];
var cs = window.getComputedStyle(el);
var stack = cs.fontFamily.split(',').map(function (name) {
  return name.trim().replace(/^["']|["']$/g, '');
});
var text = (el.textContent || '').trim().slice(0, 60) || 'Hamburgefonstiv';
var canvas = document.createElement('canvas');
var ctx = canvas.getContext('2d');
var size = cs.fontWeight + ' ' + cs.fontSize + ' ';
// The named face ALONE, against a family that cannot exist. A missing face
// falls back to the browser default -- which is exactly what the sentinel
// resolves to -- so the two widths COLLAPSE TO EQUAL when the blob is absent.
// Comparing against the stack's own fallback tail instead would be a weaker
// question and, for mono, a meaningless one: two monospace faces agree on
// advance width BY CONSTRUCTION (measured: 45.00 vs 45.15px for an issue key).
ctx.font = size + '"' + family + '"';
var withFace = ctx.measureText(text).width;
ctx.font = size + '"__foundry_no_such_face__"';
var withoutFace = ctx.measureText(text).width;
return {
  found: true,
  requested: stack[0],
  loaded: document.fonts.check(size + '"' + family + '"'),
  withFace: withFace,
  withoutFace: withoutFace
};
"#;

/// Every `@font-face` rule in the CSSOM as `family -> font-display`.
async fn font_face_display_policies(client: &fantoccini::Client) -> Vec<(String, String)> {
    let observed = client
        .execute(
            "var out = [];
             for (var i = 0; i < document.styleSheets.length; i++) {
               var rules;
               try { rules = document.styleSheets[i].cssRules; } catch (err) { continue; }
               if (!rules) { continue; }
               for (var r = 0; r < rules.length; r++) {
                 var rule = rules[r];
                 if (rule.type === CSSRule.FONT_FACE_RULE) {
                   out.push([
                     rule.style.getPropertyValue('font-family').replace(/^[\"']|[\"']$/g, ''),
                     rule.style.getPropertyValue('font-display') || 'auto'
                   ]);
                 }
               }
             }
             return out;",
            Vec::new(),
        )
        .await
        .expect("read every @font-face rule out of the CSSOM");
    observed
        .as_array()
        .expect("the probe returns an array")
        .iter()
        .filter_map(|row| {
            let row = row.as_array()?;
            Some((
                row[0].as_str()?.trim().to_string(),
                row[1].as_str()?.trim().to_string(),
            ))
        })
        .collect()
}

/// Every string the board paints, with how many families back it and the box it
/// occupies.
const FIRST_FRAME_PROBE: &str = r#"
var out = [];
var shell = document.querySelector('.app-shell');
if (!shell) { return out; }
var nodes = shell.querySelectorAll('*');
for (var i = 0; i < nodes.length; i++) {
  var el = nodes[i];
  var rects = el.getClientRects();
  if (!rects.length) { continue; }
  var owns = false;
  for (var c = 0; c < el.childNodes.length; c++) {
    var child = el.childNodes[c];
    if (child.nodeType === 3 && child.textContent.trim().length) { owns = true; }
  }
  if (!owns) { continue; }
  var cs = window.getComputedStyle(el);
  out.push({
    where: el.tagName.toLowerCase() + (el.className && typeof el.className === 'string' ? '.' + el.className.trim().split(/\s+/).join('.') : ''),
    text: el.textContent.trim().slice(0, 40),
    families: cs.fontFamily.split(',').length,
    width: rects[0].width,
    height: rects[0].height
  });
}
return out;
"#;

/// Re-point the three type tokens at their own fallback tails. Returns `false`
/// if a token was not found, so a silently-ineffective override fails the step
/// instead of producing a comparison that cannot fail.
const FORCE_FALLBACK_SCRIPT: &str = r#"
var root = document.documentElement;
var applied = 0;
['--cz-display', '--cz-body', '--cz-mono'].forEach(function (token) {
  var stack = window.getComputedStyle(root).getPropertyValue(token).trim();
  if (!stack) { return; }
  var tail = stack.split(',').filter(function (name) {
    var bare = name.trim().replace(/^["']|["']$/g, '');
    return bare !== 'Inter' && bare !== 'JetBrains Mono';
  }).join(', ');
  if (!tail) { return; }
  root.style.setProperty(token, tail);
  applied += 1;
});
document.documentElement.getBoundingClientRect();
return applied === 3;
"#;

/// The board's lane and card boxes, in document order.
async fn board_geometry(client: &fantoccini::Client) -> serde_json::Value {
    client
        .execute(
            "var out = [];
             ['.column', '.issue-card'].forEach(function (selector) {
               var nodes = document.querySelectorAll(selector);
               for (var i = 0; i < nodes.length; i++) {
                 var box = nodes[i].getBoundingClientRect();
                 out.push({
                   where: selector + ' #' + i,
                   x: box.x, y: box.y, width: box.width, height: box.height
                 });
               }
             });
             return out;",
            Vec::new(),
        )
        .await
        .expect("measure the board's lane and card boxes")
}

/// The origin the page was served from, as the browser reports it.
async fn page_origin(client: &fantoccini::Client) -> String {
    let origin = client
        .execute("return window.location.origin;", Vec::new())
        .await
        .expect("read the page's own origin");
    let origin = origin.as_str().unwrap_or_default().to_string();
    assert!(
        origin.starts_with("http"),
        "the page reports its origin as {origin:?} — a cross-origin assertion against that would \
         be meaningless"
    );
    origin
}

/// Append this document's subresource requests to the cross-page stash.
async fn stash_requests(client: &fantoccini::Client, surface: &str) {
    client
        .execute(
            "var key = arguments[0];
             var surface = arguments[1];
             var seen = [];
             try { seen = JSON.parse(window.sessionStorage.getItem(key) || '[]'); } catch (e) {}
             performance.getEntriesByType('resource').forEach(function (entry) {
               seen.push([entry.name, surface]);
             });
             window.sessionStorage.setItem(key, JSON.stringify(seen));
             return seen.length;",
            vec![
                serde_json::Value::String(REQUESTS_KEY.to_string()),
                serde_json::Value::String(surface.to_string()),
            ],
        )
        .await
        .unwrap_or_else(|err| panic!("stash {surface}'s resource timings: {err}"));
}

/// Every `(url, surface)` observed across the walk.
async fn stashed_requests(client: &fantoccini::Client) -> Vec<(String, String)> {
    let raw = unstash(client, REQUESTS_KEY).await;
    raw.as_array()
        .expect("the stash holds an array")
        .iter()
        .filter_map(|row| {
            let row = row.as_array()?;
            Some((row[0].as_str()?.to_string(), row[1].as_str()?.to_string()))
        })
        .collect()
}

async fn stash(client: &fantoccini::Client, key: &str, value: &serde_json::Value) {
    client
        .execute(
            "window.sessionStorage.setItem(arguments[0], JSON.stringify(arguments[1]));
             return true;",
            vec![serde_json::Value::String(key.to_string()), value.clone()],
        )
        .await
        .unwrap_or_else(|err| panic!("stash {key}: {err}"));
}

async fn unstash(client: &fantoccini::Client, key: &str) -> serde_json::Value {
    let raw = client
        .execute(
            "return JSON.parse(window.sessionStorage.getItem(arguments[0]) || 'null');",
            vec![serde_json::Value::String(key.to_string())],
        )
        .await
        .unwrap_or_else(|err| panic!("read the {key} stash: {err}"));
    assert!(
        !raw.is_null(),
        "nothing was stashed under `{key}` — the earlier step in this scenario did not run, so \
         the comparison would be against nothing"
    );
    raw
}

/// COMPUTE each lane header's ratio against the first opaque surface behind it.
/// Both `h2` and `h3` are collected: the board renders `section.column > h3`,
/// and a probe that looked only for `h2` would measure an element that is not
/// there and pass by having measured nothing.
async fn assert_lane_headers_legible(client: &fantoccini::Client, palette_name: &str) {
    let headers = client
        .execute(LANE_HEADER_PROBE, Vec::new())
        .await
        .expect("measure every lane header against the surface behind it");
    let headers = headers.as_array().expect("the probe returns an array");
    assert!(
        !headers.is_empty(),
        "no lane header was found on the {palette_name} board — `.column` renders its label as \
         `h3`, so a claim about lane-header legibility here would be vacuous"
    );
    for header in headers {
        let where_ = header["where"].as_str().unwrap_or_default();
        let text = header["text"].as_str().unwrap_or_default();
        let size = header["fontSize"].as_f64().unwrap_or_default();
        let Some((foreground, _)) = parse_colour(header["foreground"].as_str().unwrap_or_default())
        else {
            continue;
        };
        let Some((background, _)) = parse_colour(header["background"].as_str().unwrap_or_default())
        else {
            continue;
        };
        let ratio = contrast_ratio(foreground, background);
        assert!(
            ratio >= 4.5,
            "{palette_name} palette: the lane header `{where_}` ({text:?}, {size}px) computes \
             {ratio:.2}:1 — {} on {} — below the 4.5:1 an eyebrow at label size owes (WCAG \
             1.4.3). Computed in the live browser from the resolved foreground and the first \
             opaque ancestor, NOT restated from the stylesheet's token comments.",
            hex(foreground),
            hex(background)
        );
    }
}

/// Every lane header with its resolved foreground and effective background.
const LANE_HEADER_PROBE: &str = r#"
function opaqueBackgroundOf(node) {
  while (node) {
    var value = window.getComputedStyle(node).backgroundColor;
    var parts = value.match(/[\d.]+/g);
    if (parts && (parts.length < 4 || parseFloat(parts[3]) === 1)) { return value; }
    node = node.parentElement;
  }
  return window.getComputedStyle(document.documentElement).backgroundColor;
}
var out = [];
var nodes = document.querySelectorAll('.column h2, .column h3');
for (var i = 0; i < nodes.length; i++) {
  var el = nodes[i];
  if (!el.getClientRects().length) { continue; }
  var cs = window.getComputedStyle(el);
  out.push({
    where: '.column ' + el.tagName.toLowerCase(),
    text: el.textContent.trim().slice(0, 40),
    foreground: cs.color,
    background: opaqueBackgroundOf(el),
    fontSize: parseFloat(cs.fontSize)
  });
}
return out;
"#;

// ============================================================================
// THE THREE-STATE CONTROL — what an operator can observe of it
// ============================================================================
//
// Everything here reads the control `static/js/theme.js` BUILDS and appends into
// `.sidebar__user`. Nothing here writes markup, writes `data-theme`, or knows
// the script's internals: a reading is the recorded choice, the word and glyph
// the control shows, its accessible name, and the colours the page resolves to.
// That is the whole observable surface, and it is deliberately captured as ONE
// reading per press so a label assertion and a repaint assertion can never drift
// apart into two different moments.

const THEME_TOGGLE: &str = ".theme-toggle";

/// Where the cycle scenario keeps its per-press readings between the When and
/// its two Thens, and where the accessible-name scenario keeps its first
/// reading. `sessionStorage`, so it cannot collide with the `localStorage` key
/// the production script owns.
const CYCLE_KEY: &str = "foundry.acceptance.theme-cycle";
const NAME_KEY: &str = "foundry.acceptance.theme-name";

/// The mobile breakpoint the stylesheet's touch-target block is guarded by. Used
/// to prove each size assertion is measured on the side of the breakpoint it
/// claims to be about — without which the desktop floor and the phone floor
/// could both be read off the same layout.
const MOBILE_BREAKPOINT_PX: f64 = 480.0;

/// One of the control's three states, in terms of what it OWES the operator:
/// the attribute the document must carry (an absence, for "follow the device"),
/// the word the control shows, the phrase its accessible name must use for this
/// state, and the theme the next press selects.
#[derive(Clone, Copy)]
struct ThemeMode {
    attribute: Option<&'static str>,
    word: &'static str,
    states: &'static str,
    next: &'static str,
}

const SYSTEM_MODE: ThemeMode = ThemeMode {
    attribute: None,
    word: "System",
    states: "following your device",
    next: "light",
};
const LIGHT_MODE: ThemeMode = ThemeMode {
    attribute: Some("light"),
    word: "Light",
    states: "theme: light",
    next: "dark",
};
const DARK_MODE: ThemeMode = ThemeMode {
    attribute: Some("dark"),
    word: "Dark",
    states: "theme: dark",
    next: "system",
};

/// What three presses from "following the device" must produce, in order. The
/// third entry is the state a two-state toggle cannot express.
const CYCLE: [ThemeMode; 3] = [LIGHT_MODE, DARK_MODE, SYSTEM_MODE];

/// Every observable the control and the page expose at one instant.
const CONTROL_PROBE: &str = r#"
var button = document.querySelector('.theme-toggle');
if (!button) {
  throw new Error('the theme control is not mounted in `.sidebar__user`');
}
var glyph = button.querySelector('.theme-toggle__glyph');
var word = button.querySelector('.theme-toggle__mode');
function resolved(selector, property) {
  var el = document.querySelector(selector);
  return el ? window.getComputedStyle(el).getPropertyValue(property) : null;
}
return {
  choice: document.documentElement.getAttribute('data-theme'),
  word: word ? word.textContent.trim() : null,
  glyph: glyph ? glyph.textContent.trim() : null,
  glyphHidden: glyph ? glyph.getAttribute('aria-hidden') : null,
  wordVisible: word ? (window.getComputedStyle(word).display !== 'none'
                       && word.getBoundingClientRect().width > 0) : false,
  name: button.getAttribute('aria-label'),
  paint: {
    'html background-color': resolved('html', 'background-color'),
    'html color': resolved('html', 'color'),
    'body background-color': resolved('body', 'background-color'),
    '.sidebar background-color': resolved('.sidebar', 'background-color'),
    '.column background-color': resolved('.column', 'background-color'),
    '.issue-card background-color': resolved('.issue-card', 'background-color'),
    '.theme-toggle background-color': resolved('.theme-toggle', 'background-color')
  }
};
"#;

async fn read_theme_control(client: &fantoccini::Client) -> serde_json::Value {
    client
        .execute(CONTROL_PROBE, Vec::new())
        .await
        .expect("read the theme control and the palette it sits over")
}

/// One real activation of the real control, through a real click.
async fn press_the_theme_control(client: &fantoccini::Client, press: usize) {
    client
        .find(Locator::Css(THEME_TOGGLE))
        .await
        .unwrap_or_else(|err| {
            panic!("press {press}: the theme control is not mounted in `.sidebar__user`: {err}")
        })
        .click()
        .await
        .unwrap_or_else(|err| {
            panic!("press {press}: the theme control could not be activated: {err}")
        });
}

fn accessible_name_of(reading: &serde_json::Value) -> String {
    reading["name"].as_str().unwrap_or_default().to_string()
}

/// The control's opening state, asserted as an ABSENCE plus a visible word. The
/// absence is what re-arms the media block; the visible word is what stops the
/// control being the bare glyph AC-3 exists to refuse.
async fn assert_control_follows_the_device(client: &fantoccini::Client) {
    wait_for(client, THEME_TOGGLE, "the rail").await;
    let reading = read_theme_control(client).await;
    assert_control_shows(&reading, SYSTEM_MODE, "before the operator touches it");
    assert!(
        reading["wordVisible"].as_bool().unwrap_or(false),
        "the control renders no visible `.theme-toggle__mode` — it is a bare glyph on screen, so \
         the state it is in has to be decoded from a symbol"
    );
}

/// A reading shows `mode`: the recorded choice, the word, and the name.
fn assert_control_shows(reading: &serde_json::Value, mode: ThemeMode, when: &str) {
    assert_eq!(
        reading["choice"].as_str(),
        mode.attribute,
        "{when} the document carries data-theme={:?} instead of {:?}. Following the device is the \
         ABSENCE of the attribute — a third written value looks right in the control while \
         breaking dark-by-device for every operator who never touched it",
        reading["choice"].as_str(),
        mode.attribute
    );
    assert_eq!(
        reading["word"].as_str(),
        Some(mode.word),
        "{when} the control shows `{:?}` instead of `{}`",
        reading["word"].as_str(),
        mode.word
    );
    assert_accessible_name(reading, mode, when);
}

/// STATE plus NEXT ACTION, asserted separately, and neither of them satisfied by
/// the glyph: the glyph is `aria-hidden`, so the name is the ONLY thing an
/// operator using assistive technology has.
fn assert_accessible_name(reading: &serde_json::Value, mode: ThemeMode, when: &str) {
    let name = accessible_name_of(reading);
    let glyph = reading["glyph"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_string();
    assert!(
        !name.trim().is_empty(),
        "{when} the control has NO accessible name — an operator using assistive technology hears \
         a nameless button and can tell neither what it does nor what pressing it will do"
    );
    assert_ne!(
        name.trim(),
        glyph,
        "{when} the control's accessible name IS its glyph (`{glyph}`) — a symbol is not a name"
    );
    assert_eq!(
        reading["glyphHidden"].as_str(),
        Some("true"),
        "{when} the glyph is not `aria-hidden` — it is announced alongside the name, so the \
         control reads as a symbol followed by a sentence"
    );
    let lowered = name.to_lowercase();
    assert!(
        lowered.contains(mode.states),
        "{when} the accessible name `{name}` does not say which theme is ACTIVE (expected it to \
         carry `{}`)",
        mode.states
    );
    let selects = format!("switch to {}", mode.next);
    assert!(
        lowered.contains(&selects),
        "{when} the accessible name `{name}` does not name the theme the NEXT press selects \
         (expected it to carry `{selects}`) — the operator can tell where she is but not where \
         one press would take her"
    );
}

/// The page in `reading` resolves to `palette` on every surface the reading
/// sampled — including the control's own fill, which is what makes these three
/// new rules token-bound rather than a pair of hand-written light and dark
/// blocks.
fn assert_repaints_to(reading: &serde_json::Value, palette: Palette, when: &str) {
    let owed: [(&str, Rgb); 7] = [
        ("html background-color", palette.bg),
        ("html color", palette.text),
        ("body background-color", palette.bg),
        (".sidebar background-color", palette.bg_2),
        (".column background-color", palette.bg_2),
        (".issue-card background-color", palette.surface),
        (".theme-toggle background-color", palette.bg_2),
    ];
    for (slot, expected) in owed {
        let raw = reading["paint"][slot].as_str().unwrap_or_else(|| {
            panic!("{when}: the probe resolved nothing for `{slot}` — the surface is not on screen")
        });
        let (resolved, _) = parse_colour(raw).unwrap_or_else(|| {
            panic!("{when}: `{slot}` resolved to `{raw}`, which is not a colour")
        });
        assert_eq!(
            resolved,
            expected,
            "{when}, `{slot}` paints {} but the {} palette owes {} — the page did not repaint to \
             the theme the control names, so the control is renaming itself over a stylesheet that \
             never moved",
            hex(resolved),
            palette.name,
            hex(expected)
        );
    }
}

/// The control takes its place in DOCUMENT order. A positive `tabindex` would
/// satisfy "reachable" while jumping the operator out of the reading order the
/// rest of the rail establishes.
async fn assert_no_positive_tabindex(client: &fantoccini::Client) {
    let declared = client
        .execute(
            "var el = document.querySelector('.theme-toggle');
             return el ? el.getAttribute('tabindex') : null;",
            Vec::new(),
        )
        .await
        .expect("read the theme control's tabindex");
    let declared = declared.as_str().unwrap_or("0");
    assert!(
        declared == "0" || declared == "-1" || declared.is_empty(),
        "the theme control declares tabindex=`{declared}` — a positive tabindex lifts it out of \
         the reading order the rest of the rail sits in"
    );
}

/// Walk the Tab key from a cleared focus until the control holds it. Returns the
/// stops made on the way, so a failure names the order that DID happen.
async fn tab_until_the_control_is_focused(client: &fantoccini::Client) -> Vec<String> {
    client
        .execute(
            "if (document.activeElement && document.activeElement.blur) {
               document.activeElement.blur();
             }
             return true;",
            Vec::new(),
        )
        .await
        .expect("clear focus before walking the reading order");
    let mut walked: Vec<String> = Vec::new();
    for _ in 0..MAX_TAB_STOPS {
        browser_harness::press_key(client, "Tab").await;
        let focused = client
            .execute(
                "var el = document.activeElement;
                 if (!el) { return ['', false]; }
                 var name = el.tagName.toLowerCase();
                 if (el.className && typeof el.className === 'string' && el.className.trim()) {
                   name += '.' + el.className.trim().split(/\\s+/).join('.');
                 }
                 return [name, el.classList ? el.classList.contains('theme-toggle') : false];",
                Vec::new(),
            )
            .await
            .expect("read the focused element");
        let stop = focused.as_array().expect("the focus probe returns a pair");
        walked.push(stop[0].as_str().unwrap_or_default().to_string());
        if stop[1].as_bool().unwrap_or(false) {
            return walked;
        }
    }
    panic!(
        "the theme control was never reached in {MAX_TAB_STOPS} Tab presses — it is not in the \
         reading order. The walk stopped at: {walked:?}"
    );
}

const MAX_TAB_STOPS: usize = 40;

/// The focused control wears a ring that is a SHAPE (an outline, >= 2px), in
/// this palette's accent, and that CLEARS 3:1 against the surface it is drawn
/// over — the measure of "visible", computed from the live browser rather than
/// asserted by the presence of a declaration. Returns the ring's colour.
async fn assert_focus_ring(client: &fantoccini::Client, palette: Palette, when: &str) -> Rgb {
    let probe = client
        .execute(
            "var el = document.querySelector('.theme-toggle');
             if (!el) { throw new Error('the theme control is not mounted'); }
             if (document.activeElement !== el) {
               throw new Error('the theme control does not hold focus; '
                               + 'the focused element is '
                               + (document.activeElement ? document.activeElement.tagName : 'nothing'));
             }
             var cs = window.getComputedStyle(el);
             // WALK for the first FULLY-OPAQUE ancestor background. Reading the
             // immediate parent alone was wrong: `.sidebar__user` paints no
             // background, so it computed to `rgba(0, 0, 0, 0)` and the ratio was
             // taken against PURE BLACK — a surface that is nowhere on the light
             // page. Jade cleared that phantom by 3.99:1 and the assertion passed
             // for a reason unrelated to what an operator can see; against the
             // real surface it measures 4.77:1. The same walk the dark-mode
             // contrast oracle already performs, for the same reason.
             var behind = null;
             for (var node = el.parentElement; node; node = node.parentElement) {
               var candidate = window.getComputedStyle(node).backgroundColor;
               var parts = candidate.match(/[0-9.]+/g);
               if (!parts) { continue; }
               var alpha = parts.length > 3 ? parseFloat(parts[3]) : 1;
               if (alpha === 1) { behind = candidate; break; }
             }
             if (!behind) {
               throw new Error('no opaque ancestor background behind the focus ring');
             }
             return {
               style: cs.outlineStyle,
               width: cs.outlineWidth,
               colour: cs.outlineColor,
               behind: behind
             };",
            Vec::new(),
        )
        .await
        .unwrap_or_else(|err| panic!("read the focus indicator {when}: {err}"));

    assert_ne!(
        probe["style"].as_str().unwrap_or("none"),
        "none",
        "{when} the focused theme control draws NO outline — an operator navigating by keyboard \
         cannot see where she is (NFR-WEBB-A11Y-02)"
    );
    let width: f64 = probe["width"]
        .as_str()
        .unwrap_or_default()
        .trim_end_matches("px")
        .parse()
        .unwrap_or(0.0);
    assert!(
        width >= 2.0,
        "{when} the focus ring is {width}px — too thin to read as an indicator"
    );
    let (ring, _) = parse_colour(probe["colour"].as_str().unwrap_or_default())
        .unwrap_or_else(|| panic!("{when} the focus ring has no resolved colour"));
    // DESIGN.md `focus-ring` / `focus-ring-on-dark`: Partner Blue on light,
    // Partner Blue Light on dark.
    let expected_ring = palette.link;
    assert_eq!(
        ring,
        expected_ring,
        "{when} the focus ring resolves to {} instead of the {} palette's ring {}",
        hex(ring),
        palette.name,
        hex(expected_ring)
    );
    let (behind, _) =
        parse_colour(probe["behind"].as_str().unwrap_or_default()).unwrap_or_else(|| {
            panic!("{when} the surface behind the focus ring has no resolved colour")
        });
    let ratio = contrast_ratio(ring, behind);
    assert!(
        ratio >= 3.0,
        "{when} the focus ring measures {ratio:.2}:1 against the {} it is drawn over — under \
         WCAG 1.4.11's 3:1, so the indicator is present but not visible",
        hex(behind)
    );
    ring
}

/// The control's hit target and the layout viewport it was measured in. The
/// viewport travels with the measurement so neither size assertion can be taken
/// on the wrong side of the mobile breakpoint.
async fn theme_control_target(client: &fantoccini::Client) -> (f64, f64, f64) {
    let probe = client
        .execute(
            "var el = document.querySelector('.theme-toggle');
             if (!el) { throw new Error('the theme control is not mounted in `.sidebar__user`'); }
             var rect = el.getBoundingClientRect();
             return [rect.width, rect.height, window.innerWidth];",
            Vec::new(),
        )
        .await
        .expect("measure the theme control's hit target");
    let row = probe.as_array().expect("the target probe returns a triple");
    (
        row[0].as_f64().unwrap_or_default(),
        row[1].as_f64().unwrap_or_default(),
        row[2].as_f64().unwrap_or_default(),
    )
}
