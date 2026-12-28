//! What Discord's answer to a send means (ADR-EIP-008 d6): a closed table over
//! Discord's numeric error codes, and everything outside it is Discord not
//! answering, retried until the 24-hour give-up (proptest P-D3).

use crate::{ChannelOutcome, ReasonCode};
use std::time::Duration;

/// One answer Discord gave: its status, its `Retry-After` header and its body
/// (`None` when the body is not JSON at all).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiscordAnswer<'a> {
    pub status: u16,
    pub retry_after: Option<Duration>,
    pub body: Option<&'a serde_json::Value>,
}

const TOO_MANY_REQUESTS: u16 = 429;
const UNAUTHORIZED: u16 = 401;

/// Discord's documented error codes that say something about the destination
/// or the credential; every other code says nothing (d6's default).
const REFUSALS: [(u64, ChannelOutcome); 5] = [
    (40001, connection(ReasonCode::TokenRevoked)),
    (50014, connection(ReasonCode::TokenRevoked)),
    (10004, connection(ReasonCode::DiscordBotRemoved)),
    (10003, route(ReasonCode::ChannelNotFound)),
    (50001, route(ReasonCode::BotMissingPermission)),
];

/// 50013 (Missing Permissions) means the same as 50001 (Missing Access) for a
/// send: the bot may not post there.
const MISSING_PERMISSIONS: u64 = 50013;

const fn route(reason: ReasonCode) -> ChannelOutcome {
    ChannelOutcome::RouteRefused { reason }
}

const fn connection(reason: ReasonCode) -> ChannelOutcome {
    ChannelOutcome::ConnectionRefused { reason }
}

fn no_answer(retry_after: Option<Duration>) -> ChannelOutcome {
    ChannelOutcome::Transient {
        reason: ReasonCode::DiscordNoAnswer,
        retry_after,
    }
}

/// Discord asked Foundry to wait: an answer, so it reads as the slow-down
/// reason and never as silence (card t-1227, EXAMINE E21). The wait is
/// unchanged, and so is the retry it leads to: `Transient` carries it on.
fn slowed_down(retry_after: Option<Duration>) -> ChannelOutcome {
    ChannelOutcome::Transient {
        reason: ReasonCode::DiscordSlowDown,
        retry_after,
    }
}

/// The wait a 429 asks for: the body's `retry_after` (seconds, a float)
/// first, else the `Retry-After` header (R-D5: a body that is not JSON leaves
/// the header, and no answer at all leaves the backoff).
fn slow_down(answer: &DiscordAnswer<'_>) -> ChannelOutcome {
    let from_body = answer
        .body
        .and_then(|body| body.get("retry_after"))
        .and_then(serde_json::Value::as_f64)
        .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
        .map(Duration::from_secs_f64);
    slowed_down(from_body.or(answer.retry_after))
}

/// One answer to a Discord call, `None` when Discord gave none. Total over
/// every status and every code: an answer no row names is transient.
pub fn classify_discord(answer: Option<DiscordAnswer<'_>>) -> ChannelOutcome {
    let Some(answer) = answer else {
        return no_answer(None);
    };
    if (200..300).contains(&answer.status) {
        return ChannelOutcome::Delivered;
    }
    if answer.status == TOO_MANY_REQUESTS {
        return slow_down(&answer);
    }
    let code = answer
        .body
        .and_then(|body| body.get("code"))
        .and_then(serde_json::Value::as_u64);
    if code == Some(MISSING_PERMISSIONS) {
        return route(ReasonCode::BotMissingPermission);
    }
    if let Some(outcome) = code.and_then(|code| {
        REFUSALS
            .iter()
            .find(|(known, _)| *known == code)
            .map(|(_, outcome)| *outcome)
    }) {
        return outcome;
    }
    if answer.status == UNAUTHORIZED {
        return connection(ReasonCode::TokenRevoked);
    }
    no_answer(None)
}

/// What a refused *read* of Discord means, in the same words d6 gives a send:
/// the outcome's own reason. A read has no "delivered" outcome to report — a
/// 2xx that carries no usable body is Discord not answering the question — so
/// the catalogue and the sender share one table and one owner (ADR-EIP-008
/// d6; the caller passes `None` when Discord gave no answer at all).
pub fn discord_read_reason(answer: Option<DiscordAnswer<'_>>) -> ReasonCode {
    match classify_discord(answer) {
        ChannelOutcome::Delivered => ReasonCode::DiscordNoAnswer,
        ChannelOutcome::Transient { reason, .. }
        | ChannelOutcome::RouteRefused { reason }
        | ChannelOutcome::ConnectionRefused { reason } => reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answered(status: u16, code: u64) -> ChannelOutcome {
        let body = json!({ "code": code, "message": "discord said so" });
        classify_discord(Some(DiscordAnswer {
            status,
            retry_after: None,
            body: Some(&body),
        }))
    }

    /// A wait in the body that is not a usable number of seconds (here
    /// negative) is ignored, and the `Retry-After` header is used (d6, R-D5).
    #[test]
    fn a_negative_body_wait_falls_back_to_the_header() {
        let body = json!({ "retry_after": -1.0, "global": false });
        assert_eq!(
            classify_discord(Some(DiscordAnswer {
                status: 429,
                retry_after: Some(Duration::from_secs(9)),
                body: Some(&body),
            })),
            slowed_down(Some(Duration::from_secs(9)))
        );
    }

    /// ADR-EIP-008 d6, row by row.
    #[test]
    fn the_table_reads_every_answer_discord_documents() {
        assert_eq!(answered(200, 0), ChannelOutcome::Delivered);
        assert_eq!(
            answered(401, 40001),
            ChannelOutcome::ConnectionRefused {
                reason: ReasonCode::TokenRevoked
            }
        );
        assert_eq!(
            answered(401, 50014),
            ChannelOutcome::ConnectionRefused {
                reason: ReasonCode::TokenRevoked
            }
        );
        assert_eq!(
            answered(404, 10004),
            ChannelOutcome::ConnectionRefused {
                reason: ReasonCode::DiscordBotRemoved
            }
        );
        assert_eq!(
            answered(404, 10003),
            ChannelOutcome::RouteRefused {
                reason: ReasonCode::ChannelNotFound
            }
        );
        for code in [50001, 50013] {
            assert_eq!(
                answered(403, code),
                ChannelOutcome::RouteRefused {
                    reason: ReasonCode::BotMissingPermission
                }
            );
        }
        // 401 with no code Foundry knows is still the credential's refusal.
        assert_eq!(
            answered(401, 0),
            ChannelOutcome::ConnectionRefused {
                reason: ReasonCode::TokenRevoked
            }
        );
        assert_eq!(answered(500, 0), no_answer(None));
        assert_eq!(classify_discord(None), no_answer(None));
    }

    /// A read of the catalogue reads d6's table too: every row the adapter
    /// used to re-state, plus an answer with nothing usable in it.
    #[test]
    fn a_read_reads_the_same_table_as_a_send() {
        let read = |status: u16, code: u64| {
            let body = json!({ "code": code, "message": "discord said so" });
            discord_read_reason(Some(DiscordAnswer {
                status,
                retry_after: None,
                body: Some(&body),
            }))
        };
        assert_eq!(read(401, 40001), ReasonCode::TokenRevoked);
        assert_eq!(read(401, 50014), ReasonCode::TokenRevoked);
        // A 401 with a code Foundry does not know is still the credential's.
        assert_eq!(read(401, 0), ReasonCode::TokenRevoked);
        assert_eq!(read(404, 10004), ReasonCode::DiscordBotRemoved);
        assert_eq!(read(404, 10003), ReasonCode::ChannelNotFound);
        assert_eq!(read(403, 50001), ReasonCode::BotMissingPermission);
        assert_eq!(read(403, 50013), ReasonCode::BotMissingPermission);
        assert_eq!(read(500, 0), ReasonCode::DiscordNoAnswer);
        assert_eq!(read(403, 0), ReasonCode::DiscordNoAnswer);
        assert_eq!(discord_read_reason(None), ReasonCode::DiscordNoAnswer);
        // A 2xx the reader could make nothing of: no answer to its question.
        assert_eq!(
            discord_read_reason(Some(DiscordAnswer {
                status: 204,
                retry_after: None,
                body: None,
            })),
            ReasonCode::DiscordNoAnswer
        );
    }

    /// A 429's wait: the body's seconds first, then the header.
    #[test]
    fn a_slow_down_waits_what_discord_asked_for() {
        let body = json!({ "retry_after": 1.5, "global": false });
        assert_eq!(
            classify_discord(Some(DiscordAnswer {
                status: 429,
                retry_after: Some(Duration::from_secs(9)),
                body: Some(&body),
            })),
            slowed_down(Some(Duration::from_millis(1500)))
        );
        assert_eq!(
            classify_discord(Some(DiscordAnswer {
                status: 429,
                retry_after: Some(Duration::from_secs(9)),
                body: None,
            })),
            slowed_down(Some(Duration::from_secs(9)))
        );
    }
}
