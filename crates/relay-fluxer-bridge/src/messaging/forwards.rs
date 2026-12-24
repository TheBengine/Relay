//! Forwarded messages.
//!
//! Relay has no field for them, so a forwarded message is an ordinary one
//! whose text starts with a marked line. It is sent, encrypted and stored
//! like any other, and a Relay without this module still shows a readable
//! "Forwarded" above the text. Where the message came from is not sent:
//! whoever gets it may not know that conversation, or even its server.
use super::expressions;
use super::polls;

/// The invisible U+2063 keeps a typed "↪ Forwarded" an ordinary text.
const MARKER: &str = "\u{2063}↪ Forwarded";

/// The text of a message that passes `text` on. A message that was itself
/// forwarded is passed on once, not in layers.
pub fn wrap(text: &str) -> String {
    let text = parse(text).unwrap_or(text);
    if text.trim().is_empty() {
        return MARKER.into();
    }
    format!("{MARKER}\n{text}")
}

/// The original text when this is a forwarded message; empty when only
/// files were passed on.
pub fn parse(content: &str) -> Option<&str> {
    let rest = content.strip_prefix(MARKER)?;
    if rest.is_empty() {
        return Some("");
    }
    rest.strip_prefix('\n')
}

/// What a forward carries of the original's text. `None` for a poll: its
/// votes stay behind, so a copy would show an empty poll as the original.
pub fn text_of(content: &str, same_server: bool) -> Option<String> {
    let text = parse(content).unwrap_or(content);
    if text.starts_with(polls::PREFIX) {
        return None;
    }
    // Another server does not have this one's emoji and stickers.
    Some(if same_server {
        text.to_owned()
    } else {
        expressions::to_fluxer(text, |_, _| None).0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_forward_is_marked_once_and_read_back() {
        let sent = wrap("hello\nthere");
        assert!(sent.contains("↪ Forwarded\nhello"));
        assert_eq!(parse(&sent), Some("hello\nthere"));
        assert_eq!(wrap(&sent), sent);
        assert_eq!(parse(&wrap("  ")), Some(""));
        assert_eq!(parse("↪ Forwarded\nhello"), None);
        assert_eq!(parse(&format!("{MARKER} by hand")), None);
    }

    #[test]
    fn a_poll_stays_and_another_servers_emoji_become_names() {
        let id = "4be44aef-8c98-4db6-a9d5-81c2eb311330";
        let text = format!("hi <emoji:cat:{id}>");
        assert_eq!(text_of(&text, true).as_deref(), Some(text.as_str()));
        assert_eq!(text_of(&wrap(&text), false).as_deref(), Some("hi :cat:"));
        assert_eq!(text_of("relay-poll:v1:{}", true), None);
    }
}
