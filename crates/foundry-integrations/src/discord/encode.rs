//! A Discord message, as ADR-EIP-008 d5 fixes it: `content` only, no embed.
//!
//! The headline in bold, then the detail and the excerpt, each on its own
//! line, then `Open in Foundry: <url>` (angle brackets stop Discord's link
//! preview). Every line of text is escaped before it is placed — [`MessageLines`]
//! does not separate a person's words from Foundry's, so the escape applies to
//! all of them, and `AUTH-12` is sent as `AUTH\-12`, which Discord shows as
//! `AUTH-12`. The `Open in Foundry` line is added after escaping, so its angle
//! brackets survive.
//!
//! Nothing a person writes can mention, mask a link or fake a format:
//! `allowed_mentions: {"parse": []}` suppresses every mention, every `@` is
//! joined apart with U+2060, and every markdown control character is escaped
//! (proptest P-D1).

use crate::{EncodedMessage, MessageLines, OPEN_IN_FOUNDRY};
use serde_json::json;

/// Discord holds this many characters of `content` (ADR-EIP-008 d5).
pub const DISCORD_CONTENT_LIMIT: usize = 2000;

/// SUPPRESS_EMBEDS: no link in the content becomes a card.
pub const SUPPRESS_EMBEDS: u64 = 4;

/// U+2060 WORD JOINER: written after every `@`, so no `@everyone`, `@here` or
/// user id a person typed can notify anyone.
const WORD_JOINER: char = '\u{2060}';

/// Discord's markdown control characters, each escaped with a backslash
/// (ADR-EIP-008 d5).
const MARKDOWN_CONTROLS: [char; 15] = [
    '\\', '*', '_', '~', '`', '|', '>', '#', '-', '[', ']', '(', ')', '<', ':',
];

/// One line of text as Discord may be given it: every markdown control
/// escaped, every `@` joined apart from what follows it.
fn defused(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if MARKDOWN_CONTROLS.contains(&ch) {
            out.push('\\');
        }
        out.push(ch);
        if ch == '@' {
            out.push(WORD_JOINER);
        }
    }
    out
}

/// `text` cut to `limit` characters, leaving neither a lone `@` nor a lone
/// escaping backslash at the end: a cut that dropped the word joiner would
/// leave a live mention, and one that dropped an escaped character would
/// leave a backslash escaping the newline after it.
fn cut_to(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(limit).collect();
    while cut.ends_with('@') || ends_with_escape(&cut) {
        cut.pop();
    }
    cut
}

/// Whether `text` ends with a backslash that escapes nothing (an odd run).
fn ends_with_escape(text: &str) -> bool {
    text.chars().rev().take_while(|c| *c == '\\').count() % 2 == 1
}

/// The `content` d5 fixes, within the limit: the excerpt is cut first, and
/// only if dropping it whole still leaves too much is the rest cut.
fn content(lines: &MessageLines) -> String {
    let mut kept = vec![format!("**{}**", defused(&lines.headline))];
    kept.extend(lines.detail.as_deref().map(defused));
    let link = lines
        .link
        .as_ref()
        .map(|url| format!("{OPEN_IN_FOUNDRY}: <{url}>"));
    let tail: Vec<String> = Vec::from_iter(link);
    let fixed = [kept.clone(), tail.clone()].concat().join("\n");
    let Some(excerpt) = lines.excerpt.as_deref().map(defused) else {
        return cut_to(&fixed, DISCORD_CONTENT_LIMIT);
    };
    // One newline joins the excerpt to what is kept before it.
    let room = DISCORD_CONTENT_LIMIT.saturating_sub(fixed.chars().count() + 1);
    let excerpt = cut_to(&excerpt, room);
    if excerpt.is_empty() {
        return cut_to(&fixed, DISCORD_CONTENT_LIMIT);
    }
    kept.push(excerpt);
    cut_to(&[kept, tail].concat().join("\n"), DISCORD_CONTENT_LIMIT)
}

/// The Create Message body without the channel (ADR-EIP-008 d5). The adapter
/// adds `nonce` and `enforce_nonce`.
pub fn encode_discord(lines: &MessageLines) -> EncodedMessage {
    EncodedMessage(json!({
        "content": content(lines),
        "flags": SUPPRESS_EMBEDS,
        "allowed_mentions": { "parse": [] },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(headline: &str, excerpt: Option<&str>) -> MessageLines {
        MessageLines {
            headline: headline.to_string(),
            detail: Some("New issue in Identity Platform by Sam Okafor · Backlog".to_string()),
            excerpt: excerpt.map(str::to_string),
            link: Some("https://foundry.example/team/t/project/p/issues/12".to_string()),
        }
    }

    fn content_of(lines: &MessageLines) -> String {
        encode_discord(lines).0["content"]
            .as_str()
            .expect("the content")
            .to_string()
    }

    /// A cut never ends on a backslash that escapes nothing, and never on a
    /// bare `@`; an escaped backslash (an even run) is kept whole.
    #[test]
    fn a_cut_leaves_no_lone_escape_and_no_bare_at() {
        assert_eq!(cut_to("a\\*b", 2), "a");
        assert_eq!(cut_to("a\\\\b", 3), "a\\\\");
        assert_eq!(cut_to("ab@c", 3), "ab");
        assert_eq!(cut_to("abc", 3), "abc");
        assert!(!ends_with_escape("a\\\\"));
        assert!(ends_with_escape("a\\"));
    }

    /// The excerpt gets exactly the room the rest leaves, so the whole
    /// message is 2000 characters and still ends with the whole link.
    #[test]
    fn a_long_excerpt_fills_the_room_and_keeps_the_link_whole() {
        let lines = lines(
            "AUTH-12 Rotate LLDAP bind password",
            Some(&"a".repeat(3000)),
        );
        let content = content_of(&lines);
        assert_eq!(content.chars().count(), DISCORD_CONTENT_LIMIT);
        assert!(content
            .ends_with("Open in Foundry: <https://foundry.example/team/t/project/p/issues/12>"));
    }

    #[test]
    fn the_message_is_content_only_in_the_shape_d5_fixes() {
        let body = encode_discord(&lines("AUTH-12 Rotate LLDAP bind password", None)).0;
        assert_eq!(body.get("embeds"), None);
        assert_eq!(body["flags"].as_u64(), Some(SUPPRESS_EMBEDS));
        assert_eq!(
            body["allowed_mentions"]["parse"].as_array().map(Vec::len),
            Some(0)
        );
        let content = body["content"].as_str().expect("the content");
        assert!(content.starts_with("**AUTH\\-12 Rotate LLDAP bind password**"));
        assert!(content
            .ends_with("Open in Foundry: <https://foundry.example/team/t/project/p/issues/12>"));
    }

    #[test]
    fn no_text_a_person_writes_can_mention_or_mask_a_link() {
        let content = content_of(&lines("@everyone [x](http://evil) **bold**", None));
        assert!(
            content.contains("@\u{2060}everyone \\[x\\]\\(http\\://evil\\) \\*\\*bold\\*\\*"),
            "{content}"
        );
    }

    #[test]
    fn the_excerpt_is_cut_before_anything_else() {
        let long = "x".repeat(3000);
        let content = content_of(&lines(
            "AUTH-7 Move Grafana sign-in to Keycloak",
            Some(&long),
        ));
        assert!(content.chars().count() <= DISCORD_CONTENT_LIMIT);
        assert!(content.contains("**AUTH\\-7 Move Grafana sign\\-in to Keycloak**"));
        assert!(!content.contains(&long));
        assert!(content.contains("Open in Foundry: <"));
    }
}
