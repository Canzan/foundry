//! discord-follow-ups (card t-1227, EXAMINE E21) — what an answer from Discord
//! reads as in Foundry's words, and how long Foundry then waits.
//!
//! A rate limit is an answer: Discord said "slow down". It must read as that,
//! and not as silence. Every answer reads in words written for Discord, and
//! the wait a rate limit asks for is unchanged, so the delivery timing after
//! one is unchanged too.
//!
//! The table below is the words every answer reads as (card t-1228 gave a bot
//! taken out of the server Discord's own words; the other rows are unchanged):
//! the answers that mean the credential or the bot is gone, the two that mean
//! the channel cannot be posted to, and the default — an answer no rule names,
//! which is Discord not answering the question. The rate limit itself is read
//! by the property, over every wait it can name. Delivery (2xx) and the two
//! codes that read as a revoked token or a missing permission by another route
//! (50014, 50013) are not read again here: `classify_discord`'s own table test
//! `the_table_reads_every_answer_discord_documents` already covers them.
//!
//! Pure: no I/O, no clock — `now` is passed in. Unit tier.

use foundry_integrations::{
    classify_discord, ChannelKind, ChannelOutcome, ConnectionState, DeliveryRecord, DiscordAnswer,
    ReasonCode, RouteFacts, RouteStatus,
};
use serde_json::json;
use std::time::Duration;
use time::{Date, Month, OffsetDateTime};

/// The route the words are read for.
const DEST: &str = "#dev-log";

/// 21 Oct 2026 at `h:m` UTC.
fn at(h: u8, m: u8) -> OffsetDateTime {
    Date::from_calendar_date(2026, Month::October, 21)
        .expect("a date")
        .with_hms(h, m, 0)
        .expect("a time")
        .assume_utc()
}

/// What a person reads about `answer`, and how long Foundry waits before it
/// tries again (`None`: Discord named no wait, so Foundry's own backoff holds).
fn read_as(answer: Option<DiscordAnswer<'_>>) -> (String, Option<Duration>) {
    match classify_discord(answer) {
        ChannelOutcome::Delivered => ("delivered".to_string(), None),
        ChannelOutcome::Transient {
            reason,
            retry_after,
        } => (reason.words(DEST), retry_after),
        ChannelOutcome::RouteRefused { reason } | ChannelOutcome::ConnectionRefused { reason } => {
            (reason.words(DEST), None)
        }
    }
}

const SLOW_DOWN: &str = "Discord asked Foundry to slow down";
const NO_ANSWER: &str = "Discord did not answer";

/// Every answer that is not a rate limit, in Foundry's own words, and the wait
/// it leaves behind: the shipped words, read here so that the new rate-limit
/// reason cannot be bought by changing them.
///
/// (A removed bot reads "the Foundry bot was removed from the Discord server":
/// a bot taken out of a Discord server is Discord's own answer, so it has its
/// own reason and no Discord connection reads Slack's words for it. Slack's
/// own words for a removed Slack app are unchanged — card t-1228.)
#[test]
fn every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait() {
    let unknown = json!({ "code": 123456, "message": "discord said so" });
    let cases: [(&str, Option<DiscordAnswer<'_>>, &str, Option<Duration>); 8] = [
        ("no answer at all", None, NO_ANSWER, None),
        (
            "a server fault",
            Some(DiscordAnswer {
                status: 500,
                retry_after: None,
                body: None,
            }),
            NO_ANSWER,
            None,
        ),
        (
            "an answer no rule names",
            Some(DiscordAnswer {
                status: 418,
                retry_after: None,
                body: Some(&unknown),
            }),
            NO_ANSWER,
            None,
        ),
        (
            "a refusal that says nothing Foundry knows",
            Some(DiscordAnswer {
                status: 403,
                retry_after: None,
                body: Some(&unknown),
            }),
            NO_ANSWER,
            None,
        ),
        (
            "a revoked token",
            Some(DiscordAnswer {
                status: 401,
                retry_after: None,
                body: Some(&json!({ "code": 40001 })),
            }),
            "Foundry's access was revoked",
            None,
        ),
        (
            "a bot taken out of the server",
            Some(DiscordAnswer {
                status: 404,
                retry_after: None,
                body: Some(&json!({ "code": 10004 })),
            }),
            "the Foundry bot was removed from the Discord server",
            None,
        ),
        (
            "a channel that is gone",
            Some(DiscordAnswer {
                status: 404,
                retry_after: None,
                body: Some(&json!({ "code": 10003 })),
            }),
            "#dev-log was not found",
            None,
        ),
        (
            "a channel the bot may not post in",
            Some(DiscordAnswer {
                status: 403,
                retry_after: None,
                body: Some(&json!({ "code": 50001 })),
            }),
            "The Foundry bot cannot post in this channel. Give it View Channel and Send Messages",
            None,
        ),
    ];

    for (what, answer, expected_words, expected_wait) in cases {
        let (words, wait) = read_as(answer);
        assert_eq!(
            words, expected_words,
            "WHAT: {what} reads as {words:?}, not {expected_words:?}. \
             WHY: every answer Discord gives reads in words written for Discord, and an admin \
             must not read new words for an answer that did not change (card t-1227, EXAMINE \
             E21; card t-1228 for a bot taken out of the server). \
             HOW: give that answer its own reason and leave the other rows alone"
        );
        assert_eq!(
            wait, expected_wait,
            "WHAT: {what} leaves a wait of {wait:?}, not {expected_wait:?}. \
             WHY: the delivery timing of every answer is unchanged by this card: only the words \
             of the rate limit change. \
             HOW: keep the wait the answer carries when you change its words"
        );
    }
}

proptest::proptest! {
    /// LAW1 — whatever wait Discord names, a rate limit reads as Discord
    /// asking Foundry to wait, and Foundry waits what Discord asked for: the
    /// body's seconds when it has them, else the header's.
    #[test]
    fn a_rate_limit_always_reads_as_the_wait_discord_asked_for(
        seconds in 0.0f64..3600.0,
        header in proptest::option::of(0u64..3600),
        body_is_readable in proptest::bool::ANY,
    ) {
        let body = json!({ "retry_after": seconds, "global": false });
        let (words, wait) = read_as(Some(DiscordAnswer {
            status: 429,
            retry_after: header.map(Duration::from_secs),
            body: body_is_readable.then_some(&body),
        }));
        let asked_for = if body_is_readable {
            Some(Duration::from_secs_f64(seconds))
        } else {
            header.map(Duration::from_secs)
        };
        proptest::prop_assert_eq!(
            words.as_str(),
            SLOW_DOWN,
            "WHAT: a rate limit that named {:?} reads as {:?}. \
             WHY: Discord answered — it asked Foundry to wait — so no rate limit may read as \
             silence (card t-1227, EXAMINE E21). \
             HOW: classify 429 as Foundry's own slow-down reason",
            asked_for,
            words
        );
        proptest::prop_assert_eq!(
            wait,
            asked_for,
            "WHAT: the wait left behind is {:?}, not the {:?} Discord asked for. \
             WHY: the delivery timing after a rate limit is unchanged by this card. \
             HOW: keep the body-then-header rule while changing the words",
            wait,
            asked_for
        );
    }
}

/// The stored answer, read where the delivery is still waiting: the line says
/// what Foundry is waiting for and when it tries again. (The line of a delivery
/// that already succeeded after waiting is observed through the public port by
/// the scenario `@di-fu-slow-down-words`, so it is not read again here.)
#[test]
fn a_delivery_still_waiting_on_discord_says_what_it_waits_for() {
    let body = json!({ "retry_after": 30.0, "global": false });
    let ChannelOutcome::Transient { reason, .. } = classify_discord(Some(DiscordAnswer {
        status: 429,
        retry_after: None,
        body: Some(&body),
    })) else {
        panic!(
            "WHAT: a rate limit is not a transient answer. \
             WHY: the delivery must wait and be tried again (ADR-EIP-008 d6). \
             HOW: keep the rate limit transient while changing its words"
        );
    };
    let waiting = DeliveryRecord {
        channel: ChannelKind::Discord,
        occurred_at: at(14, 2),
        event_kind: "issue.created",
        issue_key: Some("AUTH-12"),
        status: "pending",
        attempts: 1,
        first_attempt_at: Some(at(14, 2)),
        finished_at: None,
        give_up_at: at(14, 2) + time::Duration::hours(24),
        lease_until: None,
        next_attempt_at: Some(at(14, 33)),
        last_vendor_reason: Some(reason.wire_name()),
        final_reason: None,
        slowed_down: false,
    };
    assert_eq!(
        waiting.line(DEST, at(14, 5)),
        "14:02 · New issue · AUTH-12 · Retrying (Discord asked Foundry to slow down) · next attempt 14:33",
        "WHAT: a delivery waiting on a Discord rate limit does not say what it waits for. \
         WHY: the admin reading the route's history must see that Discord asked Foundry to \
         wait, not that Discord was silent (card t-1227, EXAMINE E21). \
         HOW: store the rate limit's own reason and give it words that say so"
    );
}

/// The history of a Discord route whose bot was taken out of the server, read
/// from the name an earlier release stored for it ("app_removed"): the line
/// names Discord, because nothing stored is migrated (card t-1228).
#[test]
fn the_history_of_a_discord_route_whose_bot_was_removed_names_discord() {
    let refused = DeliveryRecord {
        channel: ChannelKind::Discord,
        occurred_at: at(14, 2),
        event_kind: "issue.created",
        issue_key: Some("AUTH-12"),
        status: "pending",
        attempts: 1,
        first_attempt_at: Some(at(14, 2)),
        finished_at: None,
        give_up_at: at(14, 2) + time::Duration::hours(24),
        lease_until: None,
        next_attempt_at: None,
        last_vendor_reason: Some("app_removed"),
        final_reason: None,
        slowed_down: false,
    };
    assert_eq!(
        refused.line(DEST, at(14, 5)),
        "14:02 · New issue · AUTH-12 · Retrying (the Foundry bot was removed from the Discord server)",
        "WHAT: the history line of a Discord route reads another vendor's words for a bot taken \
         out of the Discord server. \
         WHY: the admin reading the history is told which product to fix; Slack's words name a \
         product this route never touched, and the rows an earlier release stored carry the \
         name it wrote, so they must read Discord's words too (card t-1228). \
         HOW: read a stored reason as the kind of channel the delivery belongs to"
    );
}

/// The status a Discord route's page reads when its bot was taken out of the
/// server, read from the name an earlier release stored for it
/// ("app_removed"): the route's stored problem and the head delivery that
/// keeps failing both name Discord, and a Slack route's words are unchanged,
/// because nothing stored is migrated (card t-1228).
#[test]
fn the_status_of_a_discord_route_whose_bot_was_removed_names_discord() {
    const REMOVED: &str = "the Foundry bot was removed from the Discord server";
    let stored = ReasonCode::from_wire_name("app_removed").expect(
        "WHAT: \"app_removed\" is no longer a reason Foundry can read. \
         WHY: it is the name an earlier release stored for a removed app or bot, and nothing \
         stored is migrated (card t-1228). \
         HOW: keep the stored name in the reason table",
    );
    let facts = |kind, problem, head_failed| RouteFacts {
        kind,
        paused: false,
        connection_state: Some(ConnectionState::Connected),
        problem,
        missing_lane: None,
        newest_finished: None,
        head_failed,
        last_delivered_at: None,
    };
    let reads = |facts: RouteFacts| RouteStatus::derive(&facts).words(DEST);

    assert_eq!(
        reads(facts(ChannelKind::Discord, Some(stored), None)),
        format!("Needs attention: {REMOVED}"),
        "WHAT: the problem of a Discord route reads another vendor's words for a bot taken out \
         of the Discord server. \
         WHY: the admin opening the route is told which product to fix, and Slack's words name a \
         product this route never touched (card t-1228). \
         HOW: read a stored reason as the kind of channel the route delivers to"
    );
    assert_eq!(
        reads(facts(ChannelKind::Discord, None, Some(Some(stored)))),
        format!("Retrying: {REMOVED}"),
        "WHAT: a Discord route that keeps retrying does not say in Discord's words why. \
         WHY: the retrying status carries the vendor's latest reason, so it must name the vendor \
         that gave it (card t-1228). \
         HOW: read the head delivery's reason as the kind of channel the route delivers to"
    );
    assert_eq!(
        reads(facts(ChannelKind::Slack, Some(stored), None)),
        "Needs attention: the Foundry app was removed from Slack",
        "WHAT: a Slack route whose app was removed no longer reads Slack's own words. \
         WHY: the words of a removed Slack app ship as they are and this card changes none of \
         them (card t-1228). \
         HOW: read the stored reason as its own channel kind, leaving every other kind alone"
    );
}
