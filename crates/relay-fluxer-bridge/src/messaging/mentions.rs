//! Mentions between Fluxer's tokens and Relay's plain text.
//!
//! Fluxer writes `<@user>` and `<#channel>` with snowflakes. Relay writes
//! `@username` and `#channel-name` in the text and sends the mentioned user
//! ids beside it (`SendRich.mentions`); the egui client highlights the names
//! (`composer_ui::reference_ranges`). Text inside code spans and links is
//! never touched, as in the egui client.

/// Characters a Relay username can contain (`composer_ui::username_character`).
pub fn username_character(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.')
}

fn channel_character(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '-')
}

/// Splits text into pieces that may hold mentions (`true`) and code or
/// links (`false`). Backslash escapes stay with the piece they are in.
pub(super) fn pieces(text: &str) -> Vec<(&str, bool)> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut cursor = 0;
    while cursor < text.len() {
        let tail = &text[cursor..];
        if tail.starts_with('\\') {
            cursor += 1;
            if let Some(ch) = text[cursor..].chars().next() {
                cursor += ch.len_utf8();
            }
            continue;
        }
        let code = tail.starts_with('`');
        let link = tail.starts_with("https://") || tail.starts_with("http://");
        if !code && !link {
            cursor += tail.chars().next().map_or(1, char::len_utf8);
            continue;
        }
        let end = if code {
            let fence = tail.bytes().take_while(|b| *b == b'`').count();
            let marker = &tail[..fence];
            tail[fence..]
                .find(marker)
                .map_or(text.len(), |at| cursor + fence + at + fence)
        } else {
            cursor + tail.find(char::is_whitespace).unwrap_or(tail.len())
        };
        if start < cursor {
            out.push((&text[start..cursor], true));
        }
        out.push((&text[cursor..end], false));
        cursor = end;
        start = end;
    }
    if start < text.len() {
        out.push((&text[start..], true));
    }
    out
}

/// Can a mention start after this character (`composer_ui::mention_start`)?
fn boundary_before(previous: Option<char>) -> bool {
    previous.is_none_or(|ch| ch.is_whitespace() || ",.!?():;[]{}*~|>".contains(ch))
}

/// Fluxer's text to Relay's: `<@id>`/`<@!id>` become `@username` and
/// `<#id>` becomes `#name`. Returns the text and the mentioned Relay user ids
/// in order, without repeats. Unknown ids are left as they were.
pub fn to_relay(
    text: &str,
    user: impl Fn(&str) -> Option<(String, String)>,
    channel: impl Fn(&str) -> Option<String>,
) -> (String, Vec<String>) {
    let mut out = String::with_capacity(text.len());
    let mut mentioned: Vec<String> = Vec::new();
    for (piece, open) in pieces(text) {
        if !open {
            out.push_str(piece);
            continue;
        }
        let mut rest = piece;
        while let Some(at) = rest.find('<') {
            out.push_str(&rest[..at]);
            let tail = &rest[at..];
            let token = tail.find('>').map(|end| &tail[..=end]);
            let replaced = token.and_then(|token| {
                let inner = &token[1..token.len() - 1];
                if let Some(id) = inner.strip_prefix("@!").or_else(|| inner.strip_prefix('@')) {
                    let (relay_id, username) = user(id).filter(|_| digits(id))?;
                    if !mentioned.contains(&relay_id) {
                        mentioned.push(relay_id);
                    }
                    Some((token.len(), format!("@{username}")))
                } else if let Some(id) = inner.strip_prefix('#') {
                    let name = channel(id).filter(|_| digits(id))?;
                    Some((token.len(), format!("#{name}")))
                } else {
                    None
                }
            });
            match replaced {
                Some((length, value)) => {
                    out.push_str(&value);
                    rest = &tail[length..];
                }
                None => {
                    out.push('<');
                    rest = &tail[1..];
                }
            }
        }
        out.push_str(rest);
    }
    (out, mentioned)
}

/// Relay's text to Fluxer's: `@username` of a mentioned user becomes
/// `<@snowflake>`, and `#name` of a known channel becomes `<#snowflake>`.
/// `user` answers only for usernames in the message's mention list, so a
/// name that merely looks like a member does not turn into a mention.
pub fn to_fluxer(
    text: &str,
    user: impl Fn(&str) -> Option<String>,
    channel: impl Fn(&str) -> Option<String>,
) -> String {
    let mut out = String::with_capacity(text.len());
    for (piece, open) in pieces(text) {
        if !open {
            out.push_str(piece);
            continue;
        }
        let mut previous: Option<char> = out.chars().next_back();
        let mut chars = piece.char_indices().peekable();
        while let Some((at, ch)) = chars.next() {
            let sigil = matches!(ch, '@' | '#') && boundary_before(previous);
            if sigil {
                let tail = &piece[at + 1..];
                let allowed: fn(char) -> bool = if ch == '@' {
                    username_character
                } else {
                    channel_character
                };
                let length = tail.find(|c: char| !allowed(c)).unwrap_or(tail.len());
                let mut name = &tail[..length];
                // "@bob." at the end of a sentence: the dot is punctuation
                // unless the full name is a member.
                let mut found = if ch == '@' { user(name) } else { channel(name) };
                while found.is_none() && ch == '@' && name.ends_with('.') {
                    name = &name[..name.len() - 1];
                    found = user(name);
                }
                if let (Some(id), false) = (found, name.is_empty()) {
                    out.push_str(if ch == '@' { "<@" } else { "<#" });
                    out.push_str(&id);
                    out.push('>');
                    let end = at + 1 + name.len();
                    while chars.peek().is_some_and(|(i, _)| *i < end) {
                        chars.next();
                    }
                    previous = name.chars().next_back();
                    continue;
                }
            }
            out.push(ch);
            previous = Some(ch);
        }
    }
    out
}

fn digits(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
#[path = "mentions_tests.rs"]
mod tests;
