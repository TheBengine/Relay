// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/utils/FavoriteMemeUtils.ts

use crate::expressions::favorite_meme::FavoriteMeme;
use base::text::utf16_len;
use base::wire::{Attachment, Embed, EmbedMedia, Field};
use base::{tr, Str};
use std::rc::Rc;
use ui_base::theme::attachment_cdn_url::parse_url;

/// `/klipy\.com\/clips\/([a-z0-9-]+)-(?:gif|gifv?)-\d+/i`
fn extract_klipy_name(url: &str) -> Option<Str> {
    const CLIPS: &str = "klipy.com/clips/";
    let lower = url.to_ascii_lowercase();
    lower.match_indices(CLIPS).find_map(|(at, _)| {
        let start = at + CLIPS.len();
        let rest = lower.get(start..)?;
        let end = rest.find(|letter: char| !letter.is_ascii_alphanumeric() && letter != '-').unwrap_or(rest.len());
        let run = rest.get(..end)?;
        let is_end = |at: &usize| {
            let after = run.get(*at..).unwrap_or_default();
            let number = after.strip_prefix("-gif-").or_else(|| after.strip_prefix("-gifv-"));
            number.is_some_and(|number| number.starts_with(|letter: char| letter.is_ascii_digit()))
        };
        let length = (1..run.len()).rev().find(is_end)?;
        Some(url.get(start..start + length)?.replace('-', " ").into())
    })
}

/// Without its ending, and with spaces for `-` and `_`.
fn clean_filename(filename: &str) -> Option<Str> {
    let name = match filename.rsplit_once('.') {
        Some((name, ending)) if !ending.is_empty() => name,
        _ => filename,
    };
    let cleaned = name.replace(['-', '_'], " ").trim().to_string();
    (utf16_len(&cleaned) > 0).then(|| cleaned.into())
}

fn extract_filename_from_url(url: &str) -> Option<Str> {
    let path = parse_url(url)?.pathname();
    clean_filename(path.rsplit('/').next()?)
}

fn trimmed(text: &Field<Str>) -> Option<Str> {
    text.value().map(|text| text.trim()).filter(|text| !text.is_empty()).map(|text| text.to_string().into())
}

fn kind_name(content_type: Option<&Str>) -> Str {
    match content_type.map(|kind| &**kind).unwrap_or_default() {
        kind if kind.starts_with("image/gif") => tr!("GIF"),
        kind if kind.starts_with("image/") => tr!("Image"),
        kind if kind.starts_with("video/") => tr!("Video"),
        kind if kind.starts_with("audio/") => tr!("Audio"),
        _ => tr!("Media"),
    }
}

pub fn derive_default_name_from_attachment(attachment: &Attachment) -> Str {
    trimmed(&attachment.title)
        .or_else(|| clean_filename(&attachment.filename))
        .or_else(|| extract_filename_from_url(attachment.url.value()?))
        .unwrap_or_else(|| kind_name(attachment.content_type.value()))
}

pub fn derive_default_name_from_embed_media(media: &EmbedMedia, embed: Option<&Embed>) -> Str {
    embed
        .and_then(|embed| trimmed(&embed.title))
        .or_else(|| trimmed(&media.description))
        .or_else(|| extract_klipy_name(&media.url))
        .or_else(|| extract_filename_from_url(&media.url))
        .unwrap_or_else(|| kind_name(media.content_type.value()))
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FavoritedBy<'a> {
    pub content_hash: Option<&'a str>,
    pub gif_provider: Option<&'a str>,
    pub gif_slug: Option<&'a str>,
}

pub fn is_favorited(memes: &[Rc<FavoriteMeme>], by: FavoritedBy) -> bool {
    find_favorited_meme(memes, by).is_some()
}

pub fn find_favorited_meme(memes: &[Rc<FavoriteMeme>], by: FavoritedBy) -> Option<Rc<FavoriteMeme>> {
    let said = |text: Option<&'_ str>| text.filter(|text| !text.is_empty()).map(str::to_string);
    let is = |field: &Field<Str>, wanted: &str| field.value().is_some_and(|value| *value == *wanted);
    let found = if let (Some(slug), Some(provider)) = (said(by.gif_slug), said(by.gif_provider)) {
        memes.iter().find(|meme| is(&meme.gif_provider, &provider) && is(&meme.gif_slug, &slug))
    } else {
        let hash = said(by.content_hash)?;
        memes.iter().find(|meme| is(&meme.content_hash, &hash))
    };
    found.cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(extract_klipy_name("https://klipy.com/clips/Good-Cat-gif-12").as_deref(), Some("Good Cat"));
        assert_eq!(extract_klipy_name("https://klipy.com/clips/a-gif-1-gifv-2x").as_deref(), Some("a gif 1"));
        assert!(extract_klipy_name("https://klipy.com/clips/cat-gif-x").is_none());
        assert_eq!(clean_filename("my_cat-1.tar.gz").as_deref(), Some("my cat 1.tar"));
        assert_eq!(clean_filename("cat.").as_deref(), Some("cat."));
        assert!(clean_filename(".png").is_none() && clean_filename("__").is_none());
    }
}
