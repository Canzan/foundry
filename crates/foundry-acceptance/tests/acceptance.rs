//! Cucumber-rs entry point.
//!
//! Default invocation excludes `@manual` (cannot be automated),
//! `@manual-trigger` (slice-3 opt-in lane — docker-compose multi-replica),
//! `@docker-compose` (slow; requires Docker daemon + ports), and
//! `@slow` (slice-7 — single ~10-15s wall-clock cap scenario).
//!
//! To run the docker-compose set explicitly:
//!   FOUNDRY_ACCEPTANCE_TAGS=docker-compose \
//!     cargo test -p foundry-acceptance --test acceptance
//!
//! To run everything except @manual / @manual-trigger (includes @slow):
//!   FOUNDRY_ACCEPTANCE_TAGS=all \
//!     cargo test -p foundry-acceptance --test acceptance
//!
//! `@manual-trigger` (slice-3 US-02 docker-compose Caddy stack) is always
//! excluded by default — it requires the production-shaped Caddy +
//! 3-replica compose fixture and runs only on explicit selection.
//!
//! `@slow` (slice-7 introduction per D3 = A) gates scenarios whose
//! wall-clock cost (~10-15s) would dominate the fast-loop budget. The
//! single slice-7 `@slow` scenario is the 11k-row GC cap probe; it is
//! included in `FOUNDRY_ACCEPTANCE_TAGS=all` and any explicit `@slice7`
//! selection, but excluded from the default fast-loop.

use cucumber::writer::Stats as _;
use cucumber::World;
use foundry_acceptance::support::browser_harness;
use foundry_acceptance::support::compose_harness;
use foundry_acceptance::support::harness;
use foundry_acceptance::support::pg_backup;
use foundry_acceptance::world::FoundryWorld;

// The one-source steps for the project key rule are compiled straight into this
// binary from their step module, so their registrations are never stripped. The
// shim gives that module the `crate::world` path it reads the world through.
pub mod world {
    pub use foundry_acceptance::world::FoundryWorld;
}
#[path = "../src/steps/feature_project_key_length.rs"]
mod feature_project_key_length;

// Force-link the step modules so `inventory::submit!` items are not
// stripped from the static archive when the test binary is linked.
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_a_programmatic as _feature_a;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_api_openapi_document as _feature_aod;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_b_web_tier as _feature_b;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_board_lane_management as _feature_blm;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_board_lane_overflow_menu as _feature_blo;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_board_new_issue as _feature_board_new_issue;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_bootstrap_enum_oracle as _feature_bootstrap_enum_oracle;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_bulk_move_issues as _feature_bulk_move;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_canzan_theme as _feature_canzan_theme;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_card_drag_drop_feedback as _feature_cdf;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_card_pointer_drag as _feature_cpd;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_card_ranking_within_status as _feature_card_ranking;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_dashboard_enhancements as _feature_dashboard;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_discord_integration as _feature_discord;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_external_integration_plugins as _feature_eip;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_fix_comment_delete_csrf as _feature_fix_comment_delete_csrf;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_fix_hide_unreachable_boards as _feature_fix_hide_unreachable_boards;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_form_error_display as _feature_form_error_display;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_instance_admin_project_rename as _feature_iapr;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_instance_admin_workspace_rename as _feature_iawr;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_instance_workspace_name_rule as _feature_iwnr;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_invite_accept as _feature_invite_accept;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_issue_card_delete as _feature_icd;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_issue_change_history as _feature_issue_change_history;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_issue_edit_dialog as _feature_issue_edit_dialog;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_issue_edit_modal_close as _feature_issue_edit_modal_close;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_issue_status_move as _feature_issue_status_move;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_keycloak_sso as _kc_sso;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_keycloak_sso_provisioning as _kc_sso_provisioning;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_machine_token_admin as _feature_mt;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_member_invites as _feature_member_invites;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_mwt_slice_01_coexist as _feature_mwt_s01;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_mwt_slice_02_web_boundary as _feature_mwt_s02;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_mwt_slice_03_api_auth_boundary as _feature_mwt_s03;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_mwt_slice_04_non_enumerability as _feature_mwt_s04;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_mwt_slice_05_migration_guarantee as _feature_mwt_s05;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_mwt_slice_06_provision_and_prove as _feature_mwt_s06;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_name_db_checks as _feature_ndc;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_nav_collapse as _feature_nav_collapse;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_nav_icon_rail as _feature_nav_icon_rail;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_navigation_bar as _feature_navigation_bar;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_new_issue_dialog_description as _feature_new_issue_desc;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_notification_delivery_providers as _feature_notification;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_notification_preferences_ui as _feature_npui;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_per_workspace_backup as _feature_pwb;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_project_lifecycle as _feature_pl;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_project_name_rule as _feature_pnr;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_project_switcher as _feature_project_switcher;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_pwa_mobile as _feature_pwa_mobile;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_recipient_notification_preferences as _feature_recipient_unsub;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_release_version_footer as _feature_rvf;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_remaining_surfaces as _feature_remaining;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_shutdown_drain as _feature_shutdown_drain;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_team_lifecycle as _feature_tl;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_team_membership as _feature_tm;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_team_membership_default_team as _feature_tm_default;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_token_management_api as _feature_tma;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_ui_bare_pages as _feature_ui_bare_pages;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_ui_nav_polish as _feature_ui_nav_polish;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_ui_page_frame as _feature_ui_page_frame;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_web_provisioning_flow as _feature_web_provisioning;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_workspace_members_page as _feature_workspace_members_page;
#[allow(unused_imports)]
use foundry_acceptance::steps::feature_workspace_owner as _feature_workspace_owner;
#[allow(unused_imports)]
use foundry_acceptance::steps::handler_instrumentation as _slice6;
#[allow(unused_imports)]
use foundry_acceptance::steps::keyboard_fragments_templating as _keyboard_fragments;
#[allow(unused_imports)]
use foundry_acceptance::steps::keyboard_shortcut_bindings as _keyboard_shortcut_bindings;
#[allow(unused_imports)]
use foundry_acceptance::steps::slice_8_deferred_metrics as _slice8;
#[allow(unused_imports)]
use foundry_acceptance::steps::token_mutations_metric_export as _tmm;
#[allow(unused_imports)]
use foundry_acceptance::steps::us_01_install as _us_01;
#[allow(unused_imports)]
use foundry_acceptance::steps::us_02_multi_replica as _us_02;
#[allow(unused_imports)]
use foundry_acceptance::steps::us_03_backup_restore as _us_03;
#[allow(unused_imports)]
use foundry_acceptance::steps::us_04_rolling_upgrade as _us_04;
#[allow(unused_imports)]
use foundry_acceptance::steps::us_05_bootstrap as _us_05;
#[allow(unused_imports)]
use foundry_acceptance::steps::us_06_signin as _us_06;
#[allow(unused_imports)]
use foundry_acceptance::steps::us_07_project_create as _us_07;
#[allow(unused_imports)]
use foundry_acceptance::steps::us_08_file_issue as _us_08;
#[allow(unused_imports)]
use foundry_acceptance::steps::us_09_realtime_sse as _us_09;
#[allow(unused_imports)]
use foundry_acceptance::steps::us_10_comment_edit_delete as _us_10_edit;
#[allow(unused_imports)]
use foundry_acceptance::steps::us_10_comments as _us_10;
#[allow(unused_imports)]
use foundry_acceptance::steps::us_10_tombstone_gc as _us_10_gc;
#[allow(unused_imports)]
use foundry_acceptance::steps::us_11_attachments as _us_11;
#[allow(unused_imports)]
use foundry_acceptance::steps::us_12_keyboard_nav as _us_12;
#[allow(unused_imports)]
use foundry_acceptance::steps::us_13_contributor_onboarding as _us_13;

#[tokio::main]
async fn main() {
    let mode = std::env::var("FOUNDRY_ACCEPTANCE_TAGS").unwrap_or_default();
    let features_path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features");

    // The @docker-compose scenarios (US-01) build the foundry service image.
    // Build it ONCE into a single shared tag up front so every scenario reuses
    // one image instead of each leaving a `<project>-foundry` image behind;
    // remove that one image after the run. Lanes that exclude @docker-compose
    // never touch Docker, so the build/cleanup is skipped entirely.
    let runs_compose = matches!(mode.as_str(), "docker-compose" | "all");
    if runs_compose {
        compose_harness::build_shared_image().expect("build shared foundry acceptance image");
    }

    let writer = match mode.as_str() {
        "docker-compose" => {
            // Run only @docker-compose, exclude @manual / @manual-trigger.
            FoundryWorld::cucumber()
                .after(|_f, _r, _s, _ev, world| {
                    Box::pin(async move {
                        if let Some(w) = world {
                            w.close_us03_restored_pool().await;
                        }
                    })
                })
                // An undefined step is a FAILURE, not a skip. cucumber 0.21 emits
                // `Skipped` from exactly one site (runner/basic.rs — the "no step
                // definition matched" arm), so skipped ≡ undefined here; a panicking
                // step takes the StepPanicked branch instead. Without this, an
                // unskipped scenario whose steps are unwired executes NOTHING and the
                // run still exits 0 — green over absent, which is the precise bug this
                // feature exists to close (ADR-007 §4: probe, then refuse — never skip).
                .fail_on_skipped()
                .filter_run(features_path, |feat, _rule, scenario| {
                    let has = |t: &str| {
                        scenario.tags.iter().any(|x| x == t) || feat.tags.iter().any(|x| x == t)
                    };
                    has("docker-compose") && !has("manual") && !has("manual-trigger")
                })
                .await
        }
        "all" => {
            // Exclude @manual + @manual-trigger (slice-3 opt-in lane).
            // Cap scenario concurrency to 6 to mirror the default lane:
            // the slice-6 `db_connections_in_use` scenario relies on a
            // single subprocess saturating its own 10-conn sqlx pool with
            // 32 in-flight /readyz pounders. Under unbounded cucumber
            // concurrency, N×10 pool demand can exceed the shared
            // Postgres container's 100-connection ceiling — remote
            // acquires block, /readyz pounders hit their 2s timeout
            // before owning a connection, and the local `in_use` gauge
            // never rises above 0 across the scrape window. Matching the
            // default-lane cap restores the invariant that `@all` =
            // "default lane + the @slow + @docker-compose scenarios".
            FoundryWorld::cucumber()
                .max_concurrent_scenarios(foundry_acceptance::support::MAX_CONCURRENT_SCENARIOS)
                .after(|_f, _r, _s, _ev, world| {
                    Box::pin(async move {
                        if let Some(w) = world {
                            w.close_us03_restored_pool().await;
                        }
                    })
                })
                // See the default lane: an undefined step fails rather than skips.
                .fail_on_skipped()
                .filter_run(features_path, |feat, _rule, scenario| {
                    let has = |t: &str| {
                        scenario.tags.iter().any(|x| x == t) || feat.tags.iter().any(|x| x == t)
                    };
                    // @pending excluded everywhere: it marks a scenario whose
                    // production mechanism is an OPEN upstream decision (e.g. the
                    // token-management rate guardrail, OD-TMA-1). DELIVER removes
                    // the tag once the mechanism is ratified + wired.
                    !has("manual") && !has("manual-trigger") && !has("pending")
                })
                .await
        }
        tag if !tag.is_empty() => {
            // Positive single-tag selection (e.g. FOUNDRY_ACCEPTANCE_TAGS=us-01):
            // run ONLY scenarios carrying that tag, still excluding the always-off
            // manual lanes and @pending. Enables a fast, targeted DELIVER loop
            // over one slice without spinning the whole default lane.
            let wanted = tag.to_string();
            FoundryWorld::cucumber()
                .max_concurrent_scenarios(foundry_acceptance::support::MAX_CONCURRENT_SCENARIOS)
                .after(|_f, _r, _s, _ev, world| {
                    Box::pin(async move {
                        if let Some(w) = world {
                            w.close_us03_restored_pool().await;
                        }
                    })
                })
                // See the default lane: an undefined step fails rather than skips.
                .fail_on_skipped()
                .filter_run(features_path, move |feat, _rule, scenario| {
                    let has = |t: &str| {
                        scenario.tags.iter().any(|x| x == t) || feat.tags.iter().any(|x| x == t)
                    };
                    // external-integration-plugins: an eip selection applies the
                    // default lane's container and lane exclusions unless the
                    // requested tag is itself one of them (other features keep
                    // the shipped single-tag behaviour, e.g. aod-01's @slow drift).
                    const EIP_LANES: [&str; 6] = [
                        "slow",
                        "needs-matrix",
                        "needs-smtp",
                        "eip-replica",
                        "eip-metrics",
                        "eip-restart",
                    ];
                    let eip_selection =
                        wanted == "external-integration-plugins" || wanted.starts_with("eip-");
                    let lane_requested = EIP_LANES.contains(&wanted.as_str());
                    let skip_lane =
                        eip_selection && !lane_requested && EIP_LANES.iter().any(|t| has(t));
                    has(wanted.as_str())
                        && !skip_lane
                        && !has("manual")
                        && !has("manual-trigger")
                        && !has("pending")
                })
                .await
        }
        _ => {
            // Default: exclude @manual, @manual-trigger, @docker-compose,
            // @slow (slice-7 11k-row cap scenario; ~10-15s), and
            // @needs-pgclient (US-03 backup/restore — shells out to
            // pg_dump/pg_restore, which the lightweight quickstart should not
            // require; those run in the @all lane, which installs the client).
            // Cap scenario concurrency to 6 so the per-scenario
            // `LISTEN issue_events` listener tasks don't all pile up
            // on the shared Postgres container, AND the US-04
            // advisory-lock-race scenarios (which each spawn 2-replica
            // concurrent migration boots holding pool connections for
            // up to 2s) do not saturate the shared container. Slice 2
            // ran at 8; slice 3 dropped to 6 to amortise the new
            // contention.
            FoundryWorld::cucumber()
                .max_concurrent_scenarios(foundry_acceptance::support::MAX_CONCURRENT_SCENARIOS)
                .after(|_f, _r, _s, _ev, world| {
                    Box::pin(async move {
                        if let Some(w) = world {
                            w.close_us03_restored_pool().await;
                        }
                    })
                })
                // See the default lane: an undefined step fails rather than skips.
                .fail_on_skipped()
                .filter_run(features_path, |feat, _rule, scenario| {
                    let has = |t: &str| {
                        scenario.tags.iter().any(|x| x == t) || feat.tags.iter().any(|x| x == t)
                    };
                    !has("manual")
                        && !has("manual-trigger")
                        && !has("docker-compose")
                        && !has("slow")
                        && !has("needs-pgclient")
                        // @needs-browser (keyboard-shortcut-bindings, ADR-007):
                        // drives a REAL headless Chrome via chromedriver, a host
                        // prerequisite the lightweight quickstart should not
                        // require — same treatment as @needs-pgclient. It is
                        // excluded HERE ONLY. It stays INCLUDED in the `all` lane
                        // (= what `cargo xtask ci` runs, which preflights the
                        // driver): excluding it there would rebuild the exact bug
                        // it exists to catch — a suite green over an absent
                        // client keyboard layer, because it never presses a key.
                        && !has("needs-browser")
                        // external-integration-plugins (DEVOPS-3/-4): the pinned
                        // Synapse homeserver and the pinned mailpit relay are
                        // containers the quickstart should not require. Excluded
                        // HERE ONLY, exactly as @needs-browser; the `all` lane
                        // (= `cargo xtask ci`) and a single-tag selection run them.
                        && !has("needs-matrix")
                        && !has("needs-smtp")
                        // The replica and metrics lanes need two replicas or the
                        // warm prebuilt binary (DEVOPS C-2); run them by name.
                        && !has("eip-replica")
                        && !has("eip-metrics")
                        // @pending: production mechanism is an OPEN upstream
                        // decision (rate-guardrail OD-TMA-1). DELIVER unskips.
                        && !has("pending")
                })
                .await
        }
    };

    // Remove the single shared image now that every stack has been torn down.
    // Best-effort and a no-op when no @docker-compose scenario ran.
    if runs_compose {
        compose_harness::remove_shared_image();
    }

    // Remove the two process-wide testcontainers NOW, while the tokio runtime
    // is still alive. Their `Drop` cannot do it: testcontainers defers removal
    // to an async task, and a static drops at process exit once the runtime is
    // gone, so the task never runs — silently leaking a container per run, with
    // no reaper to catch it (Ryuk does not exist in testcontainers-rs). Must
    // stay ABOVE the failure panic below so a red run cleans up too.
    harness::shutdown_postgres().await;
    pg_backup::shutdown_restore_target().await;
    // external-integration-plugins: the run's Synapse homeserver (@needs-matrix);
    // a no-op when no Matrix scenario ran.
    foundry_acceptance::support::matrix_homeserver::shutdown_synapse().await;
    foundry_acceptance::support::matrix_homeserver::shutdown_mailpit().await;

    // Same reasoning, one layer down: the `@needs-browser` lane's chromedriver
    // is a raw `Command::spawn` child, and `std::process::Child` does NOT kill
    // on drop (nor does a `static`'s `Drop` ever run at process exit), so
    // nothing reaps it implicitly — it is reparented to init and outlives the
    // run. Called on EVERY lane, not just the browser one: it is a no-op when
    // no driver was started. Covers clean exits only; see
    // `browser_harness::CHROMEDRIVER_PROC` for the interrupted-run limit.
    browser_harness::shutdown_chromedriver();

    // Reproduce `filter_run_and_exit`'s fail-the-process behaviour: panic (which
    // fails the test binary) if any step / parse / hook error occurred.
    if writer.execution_has_failed() {
        panic!(
            "acceptance run failed: {} step(s) failed, {} parsing error(s), {} hook error(s)",
            writer.failed_steps(),
            writer.parsing_errors(),
            writer.hook_errors(),
        );
    }
}
