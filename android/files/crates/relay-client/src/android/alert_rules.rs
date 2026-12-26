//! Whether a message is worth a notification, by the person's own settings:
//! the rules of Fluxer's `Notification.ts`, which decide while the window is
//! in front. And what the notification says.
use serde_json::Value;

const ALL: i64 = 0;
const MENTIONS: i64 = 1;
const NONE: i64 = 2;

pub(super) struct Place<'a> {
    pub channel: &'a str,
    /// Its category, or the channel a thread is in.
    pub parent: Option<&'a str>,
    /// Between friends: a direct message or a group.
    pub private: bool,
}

fn muted(settings: &Value, now_ms: u64) -> bool {
    settings["muted"].as_bool() == Some(true)
        && settings["mute_config"]["end_time"]
            .as_str()
            .and_then(relay_fluxer_bridge::people::parse_iso)
            .is_none_or(|end| end > now_ms)
}

/// `settings` are Fluxer's for the community, or for all private messages.
pub(super) fn wanted(settings: &Value, place: &Place, mentioned: bool, now_ms: u64) -> bool {
    let own = |id: &str| &settings["channel_overrides"][id];
    let level = |settings: &Value| settings["message_notifications"].as_i64().filter(|level| (ALL..=NONE).contains(level));
    let quiet = muted(settings, now_ms) || muted(own(place.channel), now_ms);
    let level = level(own(place.channel))
        .or_else(|| level(own(place.parent?)))
        .or_else(|| level(settings))
        .unwrap_or(if place.private { ALL } else { MENTIONS });
    match level {
        NONE => false,
        ALL if !quiet => true,
        _ => mentioned || place.private && !quiet,
    }
}

/// The name of whoever wrote it, as this community shows it.
pub(super) fn author(message: &Value) -> String {
    [&message["member"]["nick"], &message["author"]["global_name"], &message["author"]["username"]]
        .into_iter()
        .filter_map(Value::as_str)
        .find(|name| !name.trim().is_empty())
        .unwrap_or("Someone")
        .to_owned()
}

/// The message as plain words.
pub(super) fn text(message: &Value) -> String {
    let words = message["content"].as_str().map(|content| plain(content, message)).unwrap_or_default();
    if !words.trim().is_empty() {
        return words;
    }
    let first = |list: &str, name: &str| message[list][0][name].as_str().map(str::to_owned);
    if let Some(question) = message["poll"]["question"]["text"].as_str() {
        return format!("Poll: {question}");
    }
    if message["stickers"][0].is_object() || message["sticker_items"][0].is_object() {
        return first("stickers", "name").or_else(|| first("sticker_items", "name")).map_or("Sticker".into(), |name| format!("Sticker: {name}"));
    }
    if let Some(name) = first("attachments", "filename") {
        return format!("Attachment: {name}");
    }
    if message["message_snapshots"][0].is_object() {
        return "Forwarded a message".into();
    }
    first("embeds", "title").or_else(|| first("embeds", "description")).unwrap_or_else(|| "New message".into())
}

/// Mentions by name, and without the signs that make words bold. Hidden words
/// stay hidden.
fn plain(content: &str, message: &Value) -> String {
    let mut out = String::with_capacity(content.len());
    let mut rest = content;
    while let Some(sign) = rest.chars().next() {
        if sign == '<' {
            if let Some((inside, after)) = rest[1..].split_once('>') {
                if let Some(name) = named(inside, message) {
                    out.push_str(&name);
                    rest = after;
                    continue;
                }
            }
        }
        if let Some(hidden) = rest.strip_prefix("||") {
            if let Some((_, after)) = hidden.split_once("||") {
                out.push_str("▇▇▇");
                rest = after;
                continue;
            }
        }
        if let Some(after) = ["**", "__", "~~", "```"].iter().find_map(|sign| rest.strip_prefix(sign)) {
            rest = after;
            continue;
        }
        out.push(sign);
        rest = &rest[sign.len_utf8()..];
    }
    out
}

/// `@123`, `#123` or `:smile:123` between `<` and `>`.
fn named(inside: &str, message: &Value) -> Option<String> {
    let id = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    if let Some(user) = inside.strip_prefix('@').map(|user| user.trim_start_matches('!')).filter(|user| id(user)) {
        let known = message["mentions"].as_array()?.iter().find(|known| known["id"] == user);
        let name = known.and_then(|known| known["global_name"].as_str().or(known["username"].as_str()));
        return Some(format!("@{}", name.unwrap_or("someone")));
    }
    if inside.strip_prefix('#').is_some_and(id) {
        let known = message["mention_channels"].as_array().and_then(|list| list.iter().find(|known| known["id"] == inside[1..]));
        return Some(format!("#{}", known.and_then(|known| known["name"].as_str()).unwrap_or("channel")));
    }
    let mut emoji = inside.strip_prefix('a').unwrap_or(inside).strip_prefix(':')?.split(':');
    match (emoji.next(), emoji.next(), emoji.next()) {
        (Some(name), Some(number), None) if id(number) => Some(format!(":{name}:")),
        _ => None,
    }
}
