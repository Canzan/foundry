//! project-switcher — which OTHER boards a board page offers for leaving it.
//!
//! The cohesive owner of one decision: given the projects THIS viewer may open
//! and the board she is on, which boards does the page offer her, named by their
//! own words and addressed at their own stored slugs. It sits beside
//! [`crate::nav`], which owns the rail: ADR-003 resolves the rail's Board link
//! to the workspace's FIRST project only, so that module cannot express a
//! destination LIST without changing the rail law.
//!
//! Three items, in the order the page uses them:
//!   * [`project_switcher_options`] — the pure, total rule. No store, no state,
//!     no error outcome, so every law below is pinned without a live DB.
//!   * [`member_scoped_rows`] — the thin async read that feeds it, through
//!     the SAME member-scoped `Store::list_projects_for_workspace` the rail and
//!     the dashboard already read (its third consumer; no new query, no new
//!     ordering). A read that does not answer degrades to NO destination and
//!     logs at error, exactly as [`crate::nav::resolve_board_href`] does: the
//!     board page still answers 200 with its columns (failure B1).
//!   * [`ProjectSwitcherOption`] — one destination: a word and an address.
//!
//! The laws the tests below pin (the design's own ids):
//!   * L1 — every board the viewer can open OTHER than the one she is on is
//!     offered exactly once.
//!   * L2 — nothing is offered that the member-scoped read did not answer. That
//!     read, not this module, is what keeps a board the team-scoped gate would
//!     refuse off the page (the fix-hide-unreachable-boards incident), which is
//!     why the `member-scoped-read-owner` check-arch law (T1) forbids an
//!     instance-wide project read anywhere else under `crates/foundry-app/src`.
//!   * L3 — no destination addresses the board the viewer is already on. The
//!     heading already names where she is, and leaving it out keeps the document
//!     free of a second current-page mark.
//!   * L4 — every address is its own project's STORED `(team_slug,
//!     project_slug)` pair, never one derived from the display name: a project
//!     renamed after creation keeps the slug it was created with, so a
//!     `slugify(name)` address would answer not-found.
//!   * L5 — a read that does not answer offers no destination.
//!   * L6 — the destinations keep the relative order of the answered rows, which
//!     is the shipped `ORDER BY p.name` sequence. No order is invented here.

/// One destination the board page offers: the board's own word, and the address
/// that opens it.
///
/// Both fields are required, so no destination can be built without an address
/// (claim C1) — a wordless destination is unreadable and an address-less one is
/// a dead press on the single affordance for leaving the board. Rust refuses a
/// literal that omits either field; it does not refuse a WRONG address, which is
/// what the `member-scoped-read-owner` law and the acceptance oracle keep single.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSwitcherOption {
    /// The board's own display name, as the viewer reads it elsewhere.
    pub name: String,
    /// `/team/{team_slug}/project/{project_slug}` — the one board address
    /// ([`crate::nav::board_href`]) of the row's two STORED slugs (L4).
    pub href: String,
}

/// The pure, total rule (L1-L4, L6): the destinations a board page offers.
///
/// `rows` are the member-scoped project rows exactly as
/// `Store::list_projects_for_workspace` answers them — `(team_slug,
/// project_slug, name, key_prefix)`, in `ORDER BY p.name` — and `current` is the
/// `(team_slug, project_slug)` pair the board route resolved. Every row but the
/// current board becomes one destination, in the order the rows came back; the
/// key prefix is read by nothing here.
///
/// The address shape `/team/{team_slug}/project/{project_slug}` is the shipped
/// one and is NOT spelt here: every destination is built by its ONE owner,
/// [`crate::nav::board_href`], which the rail's ADR-003 rule
/// (`nav::board_href_for_first_project`) and every other board-offering surface
/// now call as well. ADR-004 accepted a second inline formatter here only while
/// the rail sat in another session's uncommitted work; that is resolved, and the
/// bytes are unchanged. What is still NOT reused is the rail's RULE, whose
/// no-project arm degrades to the dashboard `/`: a destination with no board is
/// not a thing this page can offer.
///
/// Total and infallible: no row shape refuses, so this layer has no error
/// outcome and an empty answer is an answer (no destination), never a failure.
pub(crate) fn project_switcher_options(
    rows: &[(String, String, String, String)],
    current: (&str, &str),
) -> Vec<ProjectSwitcherOption> {
    let (current_team, current_project) = current;
    rows.iter()
        .filter(|(team_slug, project_slug, _name, _key_prefix)| {
            // L3: the board she is already on is not a destination.
            !(team_slug.as_str() == current_team && project_slug.as_str() == current_project)
        })
        .map(
            |(team_slug, project_slug, name, _key_prefix)| ProjectSwitcherOption {
                name: name.clone(),
                href: crate::nav::board_href(team_slug, project_slug),
            },
        )
        .collect()
}

/// The rows a member-scoped read leaves the switcher: the ones it answered, or
/// NONE at all when it did not answer (failure B1, law L5).
///
/// Kept pure and total — the degradation is a decision, not an I/O detail — so
/// the failed-read case is observable without a live store, which
/// [`resolve_project_switcher`] would need. The error is logged at error with
/// the read's name, exactly as [`crate::nav::resolve_board_href`] logs its own
/// degradation; no retry, no cache and no per-process state is introduced.
fn rows_or_no_destination<E: std::fmt::Display>(
    read: Result<Vec<(String, String, String, String)>, E>,
) -> Vec<(String, String, String, String)> {
    read.unwrap_or_else(|err| {
        tracing::error!(
            %err,
            "project_switcher: list_projects_for_workspace failed; the board offers no destination"
        );
        Vec::new()
    })
}

/// Resolve the destinations for ONE board render (law L5, the application-layer
/// seam).
///
/// Thin on purpose: one member-scoped read — the same cheap indexed query the
/// page already issues for the rail — then the pure rule. `workspace_id` and
/// `user_id` are the SESSION-resolved ids (ADR-002), never a path or query id,
/// and `current` is the board route's own resolved slug pair. Adds no route, no
/// form and no authorization of its own: who may open a board stays the
/// team-scoped gate's decision, and this read is member-scoped so it cannot
/// answer a board that gate would refuse.
///
/// Its outcomes are the resolved list or the empty list — never a refusal of the
/// page.
pub(crate) async fn member_scoped_rows(
    state: &crate::AppState,
    workspace_id: uuid::Uuid,
    user_id: uuid::Uuid,
) -> Vec<(String, String, String, String)> {
    rows_or_no_destination(
        state
            .store
            .list_projects_for_workspace(workspace_id, user_id)
            .await,
    )
}

#[cfg(test)]
mod project_switcher_tests {
    //! The pure rule's own cases: the finite L5 pair (a read that did not
    //! answer, and a read that answered only the current row), one readable
    //! example of the whole rule, and the generated properties binding L1-L4
    //! and L6.
    //!
    //! The 200-with-its-columns half of L5 is observed on the served page by the
    //! acceptance oracle; nothing here renders a page.

    use super::{project_switcher_options, rows_or_no_destination, ProjectSwitcherOption};
    use proptest::prelude::*;

    /// One member-scoped row as the store answers it.
    fn row(team_slug: &str, project_slug: &str, name: &str, key_prefix: &str) -> Row {
        (
            team_slug.to_string(),
            project_slug.to_string(),
            name.to_string(),
            key_prefix.to_string(),
        )
    }

    type Row = (String, String, String, String);

    /// The expected destinations, computed from the generated rows MINUS the
    /// current pair — never by calling the production rule.
    fn expected(rows: &[Row], current: (&str, &str)) -> Vec<(String, String)> {
        rows.iter()
            .filter(|(team_slug, project_slug, _, _)| {
                !(team_slug.as_str() == current.0 && project_slug.as_str() == current.1)
            })
            .map(|(team_slug, project_slug, name, _)| {
                (
                    name.clone(),
                    format!("/team/{team_slug}/project/{project_slug}"),
                )
            })
            .collect()
    }

    fn offered(options: &[ProjectSwitcherOption]) -> Vec<(String, String)> {
        options
            .iter()
            .map(|option| (option.name.clone(), option.href.clone()))
            .collect()
    }

    // ------------------------------------------------------------ L5, finite
    //
    // The domain at the read seam is closed: the read either answered its rows
    // or it did not, so two examples exhaust it.

    /// L5, case 1: the read does not answer → the switcher degrades to NO
    /// destination (the board page keeps its 200 and its columns, which the
    /// oracle observes on the served page).
    #[test]
    fn a_read_that_did_not_answer_offers_no_destination() {
        let degraded = rows_or_no_destination::<String>(Err("the read failed".to_string()));
        assert!(
            degraded.is_empty(),
            "a read that did not answer leaves no row behind, it degraded to {degraded:?}"
        );
        assert!(
            project_switcher_options(&degraded, ("general", "default-project")).is_empty(),
            "a failed read must offer no destination at all"
        );
    }

    /// L5, case 2: the read answers only the current board's row → no
    /// destination (the empty state the board page renders in words).
    #[test]
    fn a_read_answering_only_the_current_board_offers_no_destination() {
        let rows = vec![row("closed", "closed", "Closed", "CLO")];
        assert!(
            project_switcher_options(&rows, ("closed", "closed")).is_empty(),
            "the only board the viewer can open is the one she is on, so nothing is offered"
        );
    }

    /// The whole rule on one readable list: every other board she can open, in
    /// the answered name order, each at its OWN stored address — including
    /// "Website", renamed after it was created, whose address keeps
    /// `alpha-site`.
    #[test]
    fn every_other_board_is_offered_by_its_own_word_at_its_own_address() {
        let rows = vec![
            row("general", "default-project", "Default Project", "DEF"),
            row("platform", "platform", "Platform", "PLA"),
            row("general", "alpha-site", "Website", "WEB"),
        ];
        assert_eq!(
            offered(&project_switcher_options(&rows, ("platform", "platform"))),
            vec![
                (
                    "Default Project".to_string(),
                    "/team/general/project/default-project".to_string()
                ),
                (
                    "Website".to_string(),
                    "/team/general/project/alpha-site".to_string()
                ),
            ]
        );
    }

    // -------------------------------------------------------- the generators
    //
    // Lists of 0 to 8 member-scoped rows over a small slug and name alphabet,
    // with the current pair drawn from the generated list. The alphabet is the
    // design's own "must include" set: rows on DIFFERENT teams, two rows
    // carrying the SAME name, and — always present, inserted at a generated
    // position — the renamed row whose name-derived slug ("website") differs
    // from its stored slug ("alpha-site"). Dedup by the two slugs keeps the
    // generated list inside the store's own domain: one row per project.

    /// The renamed board: its stored slug is NOT its name's slug, so an address
    /// built from the display name would answer not-found.
    const RENAMED: (&str, &str, &str, &str) = ("general", "alpha-site", "Website", "WEB");

    fn any_row() -> impl Strategy<Value = Row> {
        (
            prop::sample::select(vec!["general", "platform", "closed"]),
            prop::sample::select(vec!["default-project", "alpha-site", "platform", "closed"]),
            prop::sample::select(vec!["Default Project", "Website", "Platform", "Closed"]),
            prop::sample::select(vec!["DEF", "WEB", "PLA", "CLO"]),
        )
            .prop_map(|(team, project, name, prefix)| row(team, project, name, prefix))
    }

    /// `(rows, current)`: 1 to 8 distinct rows, one of which is always the
    /// renamed board, and a current pair drawn from those rows by index.
    fn rows_and_current() -> impl Strategy<Value = (Vec<Row>, usize)> {
        (
            prop::collection::vec(any_row(), 0..=7),
            0usize..8,
            0usize..8,
        )
            .prop_map(|(generated, at, current)| {
                // One row per project, as the store answers: the first
                // occurrence of a slug pair wins, and the renamed board owns
                // its own pair so it is present in EVERY case.
                let mut seen: Vec<(String, String)> =
                    vec![(RENAMED.0.to_string(), RENAMED.1.to_string())];
                let mut rows: Vec<Row> = Vec::new();
                for candidate in generated {
                    let pair = (candidate.0.clone(), candidate.1.clone());
                    if !seen.contains(&pair) {
                        seen.push(pair);
                        rows.push(candidate);
                    }
                }
                let at = at.min(rows.len());
                rows.insert(at, row(RENAMED.0, RENAMED.1, RENAMED.2, RENAMED.3));
                let current = current % rows.len();
                (rows, current)
            })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        /// L1 — everyOtherOpenableBoardIsOnePressAway: every board she can open
        /// other than the one she is on is offered EXACTLY once. A rule that
        /// offers only the first row — the shipped ADR-003 rail resolution —
        /// leaves every other visible board unoffered and fails here.
        #[test]
        fn every_other_openable_board_is_one_press_away((rows, at) in rows_and_current()) {
            let current = (rows[at].0.clone(), rows[at].1.clone());
            let options = project_switcher_options(&rows, (&current.0, &current.1));
            let offered = offered(&options);
            let wanted = expected(&rows, (&current.0, &current.1));
            prop_assert_eq!(&offered, &wanted);
            for want in &wanted {
                prop_assert_eq!(
                    offered.iter().filter(|got| *got == want).count(),
                    wanted.iter().filter(|other| *other == want).count(),
                    "{:?} must be offered exactly as often as the read answered it",
                    want
                );
            }
        }

        /// L2 — everyOfferedBoardIsOneTheViewerCanOpen: every offered address
        /// matches back, by its two address segments, to a row the
        /// member-scoped read answered. Destinations built from the
        /// workspace-wide `list_projects_for_instance` rows would offer a board
        /// the team-scoped gate answers not-found (fix-hide-unreachable-boards).
        #[test]
        fn every_offered_board_is_one_the_viewer_can_open((rows, at) in rows_and_current()) {
            let current = (rows[at].0.clone(), rows[at].1.clone());
            let options = project_switcher_options(&rows, (&current.0, &current.1));
            for option in &options {
                let segments: Vec<&str> = option.href.trim_matches('/').split('/').collect();
                prop_assert!(
                    segments.len() == 4 && segments[0] == "team" && segments[2] == "project",
                    "{:?} is not a board address",
                    option.href
                );
                prop_assert!(
                    rows.iter().any(|(team_slug, project_slug, name, _)| {
                        team_slug == segments[1]
                            && project_slug == segments[3]
                            && name == &option.name
                    }),
                    "{:?} is offered but the read answered no such row",
                    option
                );
            }
        }

        /// L3 — noOfferLeadsBackToTheCurrentBoard: the current pair is compared
        /// against each offered address by its two segments. A rule that forgets
        /// the exclusion offers the board the viewer is reading, so a press
        /// spends itself on the page she is already on.
        #[test]
        fn no_offer_leads_back_to_the_current_board((rows, at) in rows_and_current()) {
            let current = (rows[at].0.clone(), rows[at].1.clone());
            let options = project_switcher_options(&rows, (&current.0, &current.1));
            let here = format!("/team/{}/project/{}", current.0, current.1);
            for option in &options {
                prop_assert_ne!(
                    &option.href,
                    &here,
                    "the board she is on must not be offered back to her"
                );
            }
        }

        /// L4 — everyAddressIsItsOwnStoredBoard: each address is rebuilt in the
        /// test from its own row's two SLUG fields, with the renamed row (whose
        /// name-derived slug differs from its slug) always present. An address
        /// built with `slugify(name)` answers not-found for a project renamed
        /// after creation.
        #[test]
        fn every_address_is_its_own_stored_board((rows, at) in rows_and_current()) {
            let current = (rows[at].0.clone(), rows[at].1.clone());
            let options = project_switcher_options(&rows, (&current.0, &current.1));
            let addresses: Vec<String> = rows
                .iter()
                .filter(|(team_slug, project_slug, _, _)| {
                    !(team_slug == &current.0 && project_slug == &current.1)
                })
                .map(|(team_slug, project_slug, _, _)| {
                    format!("/team/{team_slug}/project/{project_slug}")
                })
                .collect();
            prop_assert_eq!(
                options.iter().map(|o| o.href.clone()).collect::<Vec<_>>(),
                addresses
            );
            // The renamed board, whenever it is not the board she is on: its
            // address is the one it was CREATED with, and never the one its
            // display name slugifies to.
            let renamed_is_current = current.0 == RENAMED.0 && current.1 == RENAMED.1;
            let stored = format!("/team/{}/project/{}", RENAMED.0, RENAMED.1);
            let from_the_name = format!(
                "/team/{}/project/{}",
                RENAMED.0,
                foundry_core::slugify(RENAMED.2)
            );
            prop_assert_ne!(&stored, &from_the_name, "the fixture row must be a RENAMED board");
            prop_assert_eq!(
                options.iter().any(|option| option.href == stored
                    && option.name == RENAMED.2),
                !renamed_is_current,
                "the renamed board is offered at its stored address exactly when it is not the \
                 current board; offered {:?}",
                options
            );
            prop_assert!(
                options.iter().all(|option| option.href != from_the_name),
                "an address derived from the display name is offered; offered {:?}",
                options
            );
        }

        /// L6 — the offered WORDS are the answered row names with the current
        /// row removed, as a SEQUENCE. A rule that collects the destinations
        /// into a set, or sorts them by slug, puts a later name before an
        /// earlier one and fails here; the shipped `ORDER BY p.name` sequence is
        /// never re-ordered.
        #[test]
        fn the_offered_order_is_the_answered_order((rows, at) in rows_and_current()) {
            let current = (rows[at].0.clone(), rows[at].1.clone());
            let options = project_switcher_options(&rows, (&current.0, &current.1));
            let words: Vec<String> = rows
                .iter()
                .filter(|(team_slug, project_slug, _, _)| {
                    !(team_slug == &current.0 && project_slug == &current.1)
                })
                .map(|(_, _, name, _)| name.clone())
                .collect();
            prop_assert_eq!(
                options.iter().map(|o| o.name.clone()).collect::<Vec<_>>(),
                words
            );
        }
    }
}
