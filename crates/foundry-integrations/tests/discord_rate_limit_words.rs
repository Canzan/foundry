//! discord-follow-ups (card t-1227, EXAMINE E21) — what an answer from Discord
//! reads as in Foundry's words, and how long Foundry then waits.
//!
//! A rate limit is an answer: Discord said "slow down". It must read as that,
//! and not as silence. Every other answer keeps the words it already had, and
//! the wait a rate limit asks for is unchanged, so the delivery timing after
//! one is unchanged too.
//!
//! The closed domain below is every answer the Discord table can reach: the
//! rate limit, the three answers that mean the credential or the bot is gone,
//! the two that mean the channel cannot be posted to, and the default — an
//! answer no rule names, which is Discord not answering the question.
//!
//! Pure: no I/O, no clock — `now` is passed in. Unit tier.

use foundry_integrations::{
    classify_discord, ChannelKind, ChannelOutcome, DeliveryRecord, DiscordAnswer,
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

/// Every answer Discord can give, in Foundry's own words, and the wait it
/// leaves behind. The rate-limit rows are this card's promise; the others are
/// the shipped words, read here so that the new row cannot be bought by
/// changing them.
///
/// (A removed bot still reads "the Foundry app was removed from Slack" — the
/// shipped text of that reason, written for Slack. That wording is not this
/// card's to change; it is pinned here as it ships.)
#[test]
fn every_answer_discord_gives_reads_as_foundrys_own_words_and_keeps_its_wait() {
    let slow_down_body = json!({ "retry_after": 30.0, "global": false });
    let unknown = json!({ "code": 123456, "message": "discord said so" });
    let cases: [(&str, Option<DiscordAnswer<'_>>, &str, Option<Duration>); 11] = [
        (
            "a rate limit whose body names 30 seconds",
            Some(DiscordAnswer {
                status: 429,
                retry_after: None,
                body: Some(&slow_down_body),
            }),
            SLOW_DOWN,
            Some(Duration::from_secs(30)),
        ),
        (
            "a rate limit whose body is unreadable, with 9 seconds in its header",
            Some(DiscordAnswer {
                status: 429,
                retry_after: Some(Duration::from_secs(9)),
                body: None,
            }),
            SLOW_DOWN,
            Some(Duration::from_secs(9)),
        ),
        (
            "a rate limit that names no wait at all",
            Some(DiscordAnswer {
                status: 429,
                retry_after: None,
                body: None,
            }),
            SLOW_DOWN,
            None,
        ),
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
            "the Foundry app was removed from Slack",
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
             WHY: a rate limit is an answer — Discord asked Foundry to wait — and reading it as \
             silence tells the admin the wrong thing, while every other answer keeps the words it \
             already had (card t-1227, EXAMINE E21). \
             HOW: give the rate limit its own reason and leave the other rows alone"
        );
        assert_eq!(
            wait, expected_wait,
            "WHAT: {what} leaves a wait of {wait:?}, not {expected_wait:?}. \
             WHY: the delivery timing after a rate limit is unchanged by this card: the wait is \
             the one Discord asked for. \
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

/// A delivery Discord asked Foundry to wait for, in the route's history: the
/// stored answer is read back in the same words a person was promised.
#[test]
fn the_history_of_a_delivery_discord_asked_to_wait_for_says_so() {
    let body = json!({ "retry_after": 30.0, "global": false });
    let ChannelOutcome::Transient { reason, .. } = classify_discord(Some(DiscordAnswer {
        status: 429,
        retry_after: None,
        body: Some(&body),
    })) else {
        panic!(
            "WHAT: a rate limit is not a transient answer. \
             WHY: the delivery must wait and be tried again, never be refused (ADR-EIP-008 d6). \
             HOW: keep the rate limit transient while changing its words"
        );
    };
    let delivered_after_waiting = DeliveryRecord {
        channel: ChannelKind::Discord,
        occurred_at: at(14, 2),
        event_kind: "issue.created",
        issue_key: Some("AUTH-12"),
        status: "delivered",
        attempts: 2,
        first_attempt_at: Some(at(14, 2)),
        finished_at: Some(at(14, 33)),
        give_up_at: at(14, 2) + time::Duration::hours(24),
        lease_until: None,
        next_attempt_at: None,
        last_vendor_reason: Some(reason.wire_name()),
        final_reason: None,
        slowed_down: false,
    };
    assert_eq!(
        delivered_after_waiting.line(DEST, at(14, 35)),
        "14:33 · New issue · AUTH-12 · Delivered after 2 attempts (Discord asked Foundry to slow down)",
        "WHAT: the history line of a delivery Discord rate-limited does not say that Discord \
         asked Foundry to wait. \
         WHY: the history is read by the admin who wants to know why a message took two \
         attempts; \"Discord did not answer\" says Discord was silent, which it was not \
         (card t-1227, EXAMINE E21). \
         HOW: store the rate limit's own reason and give it words that say Discord asked \
         Foundry to slow down"
    );
}

/// The same answer, read where the delivery is still waiting: the line says
/// what Foundry is waiting for and when it tries again.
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
