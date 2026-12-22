//! A community's own emoji and stickers in message text and reactions.
//!
//! Fluxer writes `<:name:snowflake>` and sends stickers beside the text.
//! Relay keeps both in the text, as `<emoji:name:asset id>` and
//! `<sticker:name:asset id>`: snowflakes exist only on this PC, so a message
//! that carried one would show nothing for everybody else. Text inside code
//! spans and links is never touched, like mentions.
//!
//! A reaction is at most 32 bytes on Relay's server, too short for an asset
//! id, so a community emoji is stored there as `:name:`. Names are unique
//! within a community.
use super::mentions::pieces;
use crate::ids::Kind;
use crate::Ids;
use relay_protocol::MediaAsset;
use serde_json::{json, Value};

/// The longest reaction Relay's server stores (`relay-server`, `reaction`).
const MAX_REACTION_BYTES: usize = 32;

/// `<emoji:name:id>` or `<sticker:name:id>` at the start of `text`:
/// the kind, the name, the asset id and the token's length.
fn relay_token(text: &str) -> Option<(&str, &str, &str, usize)> {
    let rest = text.strip_prefix('<')?;
    let inner = &rest[..rest.find('>')?];
    let mut fields = inner.split(':');
    let (kind, name, id) = (fields.next()?, fields.next()?, fields.next()?);
    let named = |text: &str, extra: char| {
        !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || c == extra)
    };
    (matches!(kind, "emoji" | "sticker")
        && fields.next().is_none()
        && named(name, '_')
        && named(id, '-'))
    .then_some((kind, name, id, inner.len() + 2))
}

/// `<:name:snowflake>` or `<a:name:snowflake>` at the start of `text`.
fn fluxer_token(text: &str) -> Option<(&str, &str, usize)> {
    let rest = text.strip_prefix('<')?;
    let inner = &rest[..rest.find('>')?];
    let (name, id) = inner
        .strip_prefix("a:")
        .or_else(|| inner.strip_prefix(':'))?
        .split_once(':')?;
    (!name.is_empty()
        && !id.is_empty()
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && id.bytes().all(|b| b.is_ascii_digit()))
    .then_some((name, id, inner.len() + 2))
}

/// The community's asset behind an emoji or sticker snowflake.
fn asset<'a>(
    ids: &dyn Ids,
    server_id: &str,
    assets: &'a [MediaAsset],
    kind: Kind,
    snowflake: &str,
) -> Option<&'a MediaAsset> {
    let key = ids.relay_id(kind, snowflake)?;
    let (owner, id) = key.split_once('/')?;
    let wanted = if kind == Kind::Sticker {
        "sticker"
    } else {
        "emoji"
    };
    (owner == server_id).then_some(())?;
    assets.iter().find(|a| a.kind == wanted && a.id == id)
}

/// Fluxer's emoji tokens to Relay's. An emoji this community does not have
/// becomes its plain `:name:`, which everybody can read.
pub fn to_relay(text: &str, ids: &dyn Ids, server_id: &str, assets: &[MediaAsset]) -> String {
    let mut out = String::with_capacity(text.len());
    for (piece, open) in pieces(text) {
        let mut rest = piece;
        while let Some(at) = rest.find('<').filter(|_| open) {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            match fluxer_token(rest) {
                Some((name, id, length)) => {
                    match asset(ids, server_id, assets, Kind::Emoji, id) {
                        Some(a) => out.push_str(&format!("<emoji:{}:{}>", a.name, a.id)),
                        None => out.push_str(&format!(":{name}:")),
                    }
                    rest = &rest[length..];
                }
                None => {
                    out.push('<');
                    rest = &rest[1..];
                }
            }
        }
        out.push_str(rest);
    }
    out
}

/// The text with the chosen stickers added. `None` when one of them is not
/// a sticker of this community.
pub fn with_stickers(
    text: &str,
    stickers: &[&str],
    ids: &dyn Ids,
    server_id: &str,
    assets: &[MediaAsset],
) -> Option<String> {
    let mut out = text.trim_end().to_owned();
    for snowflake in stickers {
        let sticker = asset(ids, server_id, assets, Kind::Sticker, snowflake)?;
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&format!("<sticker:{}:{}>", sticker.name, sticker.id));
    }
    Some(out)
}

/// The sticker tokens of a Relay text. Fluxer edits only the words of a
/// message, so an edit has to put them back.
pub fn sticker_tokens(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (piece, open) in pieces(text) {
        if !open {
            continue;
        }
        for (at, _) in piece.match_indices('<') {
            if let Some(("sticker", _, _, length)) = relay_token(&piece[at..]) {
                found.push(piece[at..at + length].to_owned());
            }
        }
    }
    found
}

/// Relay's text to Fluxer's, and the stickers that were in it as
/// `MessageStickerResponse`s. Tokens of removed assets show as `:name:`.
/// `known` gives the asset with this kind and id its snowflake.
pub fn to_fluxer(
    text: &str,
    mut known: impl FnMut(&str, &str) -> Option<String>,
) -> (String, Vec<Value>) {
    let mut out = String::with_capacity(text.len());
    let mut stickers = Vec::new();
    for (piece, open) in pieces(text) {
        let mut rest = piece;
        while let Some(at) = rest.find('<').filter(|_| open) {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            let Some((kind, name, id, length)) = relay_token(rest) else {
                out.push('<');
                rest = &rest[1..];
                continue;
            };
            match (kind, known(kind, id)) {
                ("sticker", Some(flake)) => {
                    stickers.push(json!({"id": flake, "name": name, "animated": false}));
                }
                (_, Some(flake)) => out.push_str(&format!("<:{name}:{flake}>")),
                (_, None) => out.push_str(&format!(":{name}:")),
            }
            rest = &rest[length..];
        }
        out.push_str(rest);
    }
    if !stickers.is_empty() {
        out = out.trim().to_owned();
    }
    (out, stickers)
}

/// `name:snowflake` from a reaction address to what Relay stores.
pub fn reaction_to_relay(
    emoji: &str,
    ids: &dyn Ids,
    server_id: &str,
    assets: &[MediaAsset],
) -> Option<String> {
    let (_, snowflake) = emoji.split_once(':')?;
    let name = &asset(ids, server_id, assets, Kind::Emoji, snowflake)?.name;
    let stored = format!(":{name}:");
    (stored.len() <= MAX_REACTION_BYTES).then_some(stored)
}

/// The emoji name in a stored `:name:` reaction.
pub fn reaction_name(stored: &str) -> Option<&str> {
    let name = stored.strip_prefix(':')?.strip_suffix(':')?;
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .then_some(name)
}

#[cfg(test)]
#[path = "expressions_tests.rs"]
mod tests;
