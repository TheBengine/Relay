// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/gif/FavoriteGifTypes.ts and GifMediaFormatKeys.ts

use crate::messaging::api_attachment_url::{is_api_attachment_url, without_attachment_token};
use crate::runtime_config;
use base::wire::GifFormat;
use base::Str;
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;
use ui_base::theme::attachment_cdn_url::{is_attachment_cdn_url, strip_attachment_signature};

/// The same GIF in several formats, by the format's name.
pub type GifMedia = BTreeMap<String, GifFormat>;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct FavoriteGifEntry {
    pub url: Str,
    pub proxy_url: Str,
    pub width: u32,
    pub height: u32,
    #[serde(deserialize_with = "null_is_nothing")]
    pub media: GifMedia,
    pub content_type: Str,
    pub placeholder: Option<Str>,
}

pub(super) fn null_is_nothing<'a, D: Deserializer<'a>, T: Default + Deserialize<'a>>(from: D) -> Result<T, D::Error> {
    Option::deserialize(from).map(Option::unwrap_or_default)
}

const PREVIEW_TILE_CSS_WIDTH: f64 = 200.0;
const STORED_PREVIEW_DEVICE_PIXEL_RATIO: f64 = 2.0;

pub const PREVIEW_FORMAT_PRIORITY: [&str; 17] = [
    "tinywebm",
    "tinymp4",
    "mediumwebm",
    "mediummp4",
    "webm",
    "mp4",
    "loopedmp4",
    "nanowebm",
    "nanomp4",
    "tinywebp",
    "tinygif",
    "mediumwebp",
    "webp",
    "mediumgif",
    "gif",
    "nanowebp",
    "nanogif",
];

pub fn infer_format_content_type(format_key: &str) -> &'static str {
    match format_key {
        "gif" | "mediumgif" | "nanogif" | "tinygif" => "image/gif",
        "loopedmp4" | "mediummp4" | "mp4" | "nanomp4" | "tinymp4" => "video/mp4",
        "mediumwebm" | "nanowebm" | "tinywebm" | "webm" => "video/webm",
        "mediumwebp" | "nanowebp" | "tinywebp" | "webp" => "image/webp",
        _ => "",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum FormatClass {
    Playable,
    Still,
    Unknown,
}

fn is_usable_preview_format(format: &GifFormat) -> bool {
    !format.src.is_empty() && !format.proxy_src.is_empty() && format.width > 0 && format.height > 0
}

fn preview_format_class(format_key: &str) -> FormatClass {
    match infer_format_content_type(format_key).split('/').next() {
        Some("video") => FormatClass::Playable,
        Some("image") => FormatClass::Still,
        _ => FormatClass::Unknown,
    }
}

fn preview_format_priority(format_key: &str) -> usize {
    let place = PREVIEW_FORMAT_PRIORITY.iter().position(|key| *key == format_key);
    place.unwrap_or(PREVIEW_FORMAT_PRIORITY.len())
}

fn current_device_pixel_ratio() -> f64 {
    let ratio = view::dom::window().device_pixel_ratio();
    if ratio.is_finite() && ratio > 0.0 {
        ratio
    } else {
        1.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PreviewTileBox {
    pub css_width: Option<f64>,
    pub device_pixel_ratio: Option<f64>,
}

/// The format that fills the tile with the fewest pixels, one that plays before a picture. `only_images`: `kind: 'image'`.
pub fn pick_best_preview_format(
    media: &GifMedia,
    only_images: bool,
    tile: PreviewTileBox,
) -> Option<(&str, &GifFormat)> {
    let ratio = tile.device_pixel_ratio.unwrap_or_else(current_device_pixel_ratio);
    let device_width = tile.css_width.unwrap_or(PREVIEW_TILE_CSS_WIDTH) * ratio;
    let usable = media.iter().filter(|(key, format)| {
        is_usable_preview_format(format) && (!only_images || preview_format_class(key) == FormatClass::Still)
    });
    let candidates: Vec<(&String, &GifFormat)> = usable.collect();
    let is_filling = |format: &GifFormat| f64::from(format.width) >= device_width;
    let any_fills = candidates.iter().any(|(_, format)| is_filling(format));
    let pool = candidates.into_iter().filter(|(_, format)| !any_fills || is_filling(format));
    let best = pool.min_by_key(|(key, format)| {
        let width = i64::from(format.width) * if any_fills { 1 } else { -1 };
        (preview_format_class(key), width, preview_format_priority(key), *key)
    });
    best.map(|(key, format)| (key.as_str(), format))
}

pub fn pick_canonical_preview_format(media: &GifMedia) -> Option<(&str, &GifFormat)> {
    let known = PREVIEW_FORMAT_PRIORITY.iter().filter_map(|key| media.get_key_value(*key));
    let mut all = known.chain(media.iter());
    all.find(|(_, format)| is_usable_preview_format(format)).map(|(key, format)| (key.as_str(), format))
}

pub fn strip_own_attachment_signature(url: &str) -> Str {
    if is_api_attachment_url(url) {
        return without_attachment_token(url);
    }
    match runtime_config().get_snapshot_or_null() {
        Some(snapshot) if !is_attachment_cdn_url(url, &snapshot.media_endpoint) => url.to_string().into(),
        _ => strip_attachment_signature(url).into(),
    }
}

pub fn strip_favorite_gif_entry_signatures(entry: &FavoriteGifEntry) -> FavoriteGifEntry {
    let strip = |(key, format): (&String, &GifFormat)| {
        let (src, proxy_src) =
            (strip_own_attachment_signature(&format.src), strip_own_attachment_signature(&format.proxy_src));
        (key.clone(), GifFormat { src, proxy_src, ..format.clone() })
    };
    FavoriteGifEntry {
        url: strip_own_attachment_signature(&entry.url),
        proxy_url: strip_own_attachment_signature(&entry.proxy_url),
        media: entry.media.iter().map(strip).collect(),
        ..entry.clone()
    }
}

/// What is kept for the account: one format, the one that a tile shows.
pub fn slim_favorite_gif_entry(entry: &FavoriteGifEntry) -> FavoriteGifEntry {
    let stripped = strip_favorite_gif_entry_signatures(entry);
    let tile = PreviewTileBox {
        css_width: Some(PREVIEW_TILE_CSS_WIDTH),
        device_pixel_ratio: Some(STORED_PREVIEW_DEVICE_PIXEL_RATIO),
    };
    let Some((key, format)) = pick_best_preview_format(&stripped.media, false, tile) else {
        return FavoriteGifEntry { media: GifMedia::new(), ..stripped };
    };
    FavoriteGifEntry {
        proxy_url: format.proxy_src.clone(),
        width: format.width,
        height: format.height,
        content_type: Str::Static(infer_format_content_type(key)),
        media: GifMedia::new(),
        ..stripped.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn best_format() {
        let format = |width| GifFormat { src: "s".into(), proxy_src: "p".into(), width, height: 10 };
        let of = |all: &[(&str, u32)]| -> GifMedia {
            all.iter().map(|(key, width)| (key.to_string(), format(*width))).collect()
        };
        let best = |media: &GifMedia, only_images| {
            let tile = PreviewTileBox { css_width: None, device_pixel_ratio: Some(2.0) };
            pick_best_preview_format(media, only_images, tile).map(|(key, _)| key.to_string()).unwrap_or_default()
        };
        let media = of(&[("gif", 400), ("mp4", 640), ("webm", 480), ("tinymp4", 220), ("odd", 400)]);
        assert_eq!(best(&media, false), "webm");
        assert_eq!(best(&media, true), "gif");
        assert_eq!(
            best(&of(&[("tinygif", 220), ("tinymp4", 200), ("tinywebm", 220), ("nanomp4", 90)]), false),
            "tinywebm"
        );
        assert_eq!(best(&of(&[("mp4", 0)]), false), "");
        assert_eq!(pick_canonical_preview_format(&media).map(|(key, _)| key), Some("tinymp4"));
        assert_eq!(pick_canonical_preview_format(&of(&[("odd", 1)])).map(|(key, _)| key), Some("odd"));
    }
}
