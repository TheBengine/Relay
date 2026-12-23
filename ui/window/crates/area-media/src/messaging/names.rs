// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/EmbedUtils.ts and expressions/utils/FavoriteMemeUtils.ts

use crate::place::MediaPlace;
use base::wire::{Attachment, Embed};
use base::{tr, Str};

fn some(text: String) -> Option<Str> {
    (!text.is_empty()).then(|| text.into())
}

/// Without the ending, with spaces for `-` and `_`.
fn cleaned(filename: &str) -> Option<Str> {
    let stem = match filename.rsplit_once('.') {
        Some((stem, ending)) if !ending.is_empty() => stem,
        _ => filename,
    };
    some(stem.replace(['-', '_'], " ").trim().to_owned())
}

fn extract_filename_from_url(url: &str) -> Option<Str> {
    let path = web_sys::Url::new(url).ok()?.pathname();
    cleaned(path.rsplit('/').next()?)
}

/// `klipy.com/clips/<name>-gif-<number>`
fn extract_klipy_name(url: &str) -> Option<Str> {
    let lower = url.to_ascii_lowercase();
    let at = lower.find("klipy.com/clips/")? + "klipy.com/clips/".len();
    let part = url.get(at..)?.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).next()?;
    let words: Vec<&str> = part.split('-').collect();
    let end = (1..words.len().saturating_sub(1)).rev().find(|at| {
        let kind = words.get(*at).map(|word| word.to_ascii_lowercase()).unwrap_or_default();
        matches!(kind.as_str(), "gif" | "gifv")
            && words.get(at + 1).is_some_and(|number| number.starts_with(|c: char| c.is_ascii_digit()))
    })?;
    some(words.get(..end)?.join(" "))
}

fn kind_name(content_type: Option<&Str>) -> Option<Str> {
    let kind = content_type?;
    match () {
        _ if kind.starts_with("image/gif") => Some(tr!("GIF")),
        _ if kind.starts_with("image/") => Some(tr!("Image")),
        _ if kind.starts_with("video/") => Some(tr!("Video")),
        _ if kind.starts_with("audio/") => Some(tr!("Audio")),
        _ => None,
    }
}

fn trimmed(text: Option<&Str>) -> Option<Str> {
    some(text?.trim().to_owned())
}

pub fn derive_default_name_from_attachment(attachment: &Attachment) -> Str {
    trimmed(attachment.title.value())
        .or_else(|| cleaned(&attachment.filename))
        .or_else(|| extract_filename_from_url(attachment.url.value()?))
        .or_else(|| kind_name(attachment.content_type.value()))
        .unwrap_or_else(|| tr!("Media"))
}

fn derive_default_name_from_embed_media(url: &str, embed: Option<&Embed>) -> Str {
    trimmed(embed.and_then(|embed| embed.title.value()))
        .or_else(|| extract_klipy_name(url))
        .or_else(|| extract_filename_from_url(url))
        .unwrap_or_else(|| tr!("Media"))
}

/// What a picture is called when it is kept or saved.
pub fn derive_default_name_from_message(place: &MediaPlace, url: &str) -> Str {
    let message = place.message.as_deref();
    let attachment = message.zip(place.attachment_id).and_then(|(message, id)| message.attachments.iter().find(|one| one.id == id));
    if let Some(attachment) = attachment {
        return derive_default_name_from_attachment(attachment);
    }
    derive_default_name_from_embed_media(url, message.zip(place.embed_index).and_then(|(message, at)| message.embeds.get(at)))
}

/// The name and its ending with the dot.
pub fn split_filename(filename: &str) -> (Str, Str) {
    let (name, extension) = filename.split_at(filename.rfind('.').unwrap_or(filename.len()));
    (name.to_owned().into(), extension.to_owned().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_come_from_addresses_and_files() {
        assert_eq!(extract_klipy_name("https://klipy.com/clips/happy-cat-gif-1234").as_deref(), Some("happy cat"));
        assert_eq!(extract_klipy_name("https://klipy.com/clips/happy-cat"), None);
        assert_eq!(cleaned("my-first_picture.old.png").as_deref(), Some("my first picture.old"));
        assert_eq!(split_filename("a.tar.gz"), ("a.tar".into(), ".gz".into()));
    }
}
