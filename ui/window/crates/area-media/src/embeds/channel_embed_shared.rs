// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/channel_embed/ChannelEmbedShared.ts and EmbedRenderUtils.ts

use crate::messaging::media_dimension_config::{round, EMBED_DIMENSIONS};
use crate::place::MediaPlace;
use base::constants::channel_constants::message_attachment_flags::{CONTAINS_EXPLICIT_MEDIA, IS_ANIMATED};
use base::constants::channel_constants::message_embed_types::GIFV;
use base::wire::{Attachment, Embed, EmbedMedia, Field};
use base::{Id, Str};
use state::messaging::media_proxy_utils::{
    build_animated_image_proxy_url, build_media_proxy_url, media_device_pixel_ratio, strip_media_proxy_params,
    MediaProxyOptions,
};
use std::rc::Rc;
use ui::theme::rem_from_px;
use ui::utils::dimension_utils::{contain_media, MediaDimensions};

pub const THUMBNAIL_SIZE: f64 = 80.0;
const MAX_GALLERY_MEDIA: usize = 10;
pub const EMBED_MEDIA_MAX_WIDTH: f64 = 432.0;
pub const EMBED_TEXT_OUTER_WIDTH: f64 = 516.0;

/// Previews that belong together, the one drawn, and the text whose spoilers cover it.
#[derive(Clone, PartialEq)]
pub struct EmbedList {
    pub embeds: Rc<[Embed]>,
    pub index: usize,
    pub content: Str,
}

/// A picture or video with its addresses and size (`isValidMedia`).
#[derive(Clone, PartialEq)]
pub struct ValidMedia {
    pub url: Str,
    pub proxy_url: Str,
    pub natural: MediaDimensions,
    pub media: EmbedMedia,
}

impl ValidMedia {
    pub fn of(media: &Field<EmbedMedia>) -> Option<Self> {
        let media = media.value()?;
        Some(Self {
            url: media.url.clone(),
            proxy_url: media.proxy_url.cloned()?,
            natural: MediaDimensions { width: f64::from(media.width.cloned()?), height: f64::from(media.height.cloned()?) },
            media: media.clone(),
        })
    }
    pub fn is_animated(&self) -> bool {
        self.media.flags & IS_ANIMATED != 0
    }
    pub fn is_gif(&self) -> bool {
        self.media.content_type.value().is_some_and(|kind| kind == "image/gif")
            || self.url.to_lowercase().ends_with(".gif")
    }
    pub fn is_mature(&self) -> bool {
        self.media.nsfw.or(false) || self.media.flags & CONTAINS_EXPLICIT_MEDIA != 0
    }
    /// How large it stands in the preview.
    pub fn size(&self) -> MediaDimensions {
        contain_media(self.natural, EMBED_DIMENSIONS.width, EMBED_DIMENSIONS.height, true).0
    }
    pub fn place(&self, place: &MediaPlace) -> MediaPlace {
        MediaPlace { content_hash: self.media.content_hash.cloned(), nsfw: self.is_mature(), ..place.clone() }
    }
    pub fn optimized_url(&self, size: MediaDimensions) -> Str {
        let ratio = media_device_pixel_ratio();
        let options = MediaProxyOptions {
            format: Some("webp"),
            width: Some(round(size.width * ratio)),
            height: Some(round(size.height * ratio)),
            ..MediaProxyOptions::default()
        };
        build_media_proxy_url(&self.proxy_url, options)
    }
    /// `resolveEmbedImageSource`: the address, and whether it moves.
    pub fn image_source(&self, size: MediaDimensions) -> (Str, bool) {
        let animated = self.is_animated() || self.media.content_type.value().is_some_and(|kind| kind == "image/gif");
        if !animated {
            return (self.optimized_url(size), false);
        }
        if self.proxy_url.is_empty() {
            return (self.proxy_url.clone(), true);
        }
        let ratio = media_device_pixel_ratio();
        let (width, height) = (round(size.width * ratio), round(size.height * ratio));
        (build_animated_image_proxy_url(&strip_media_proxy_params(&self.proxy_url), Some(width), Some(height)), true)
    }
}

pub fn has_rich_embed_content(embed: &Embed) -> bool {
    embed.title.value().is_some()
        || embed.description.value().is_some_and(|text| !text.is_empty())
        || embed.author.value().is_some()
        || embed.footer.value().is_some()
        || embed.fields.value().is_some_and(|fields| !fields.is_empty())
        || (embed.provider.value().is_some() && embed.r#type != GIFV)
}

fn normalize_url(embed: &Embed) -> Option<String> {
    let href = web_sys::Url::new(embed.url.value()?).ok()?.href();
    Some(href.strip_suffix('/').map(str::to_owned).unwrap_or(href))
}

/// Whether an earlier preview has the same address.
pub fn is_duplicate_embed(list: &EmbedList) -> bool {
    if list.index == 0 {
        return false;
    }
    let Some(url) = list.embeds.get(list.index).and_then(normalize_url) else { return false };
    list.embeds.iter().take(list.index).any(|embed| normalize_url(embed).is_some_and(|other| other == url))
}

/// The pictures of every preview with the address of this one, when it is the first of them.
pub fn collect_gallery_images(list: &EmbedList) -> Vec<ValidMedia> {
    let Some(url) = list.embeds.get(list.index).and_then(normalize_url) else { return Vec::new() };
    if is_duplicate_embed(list) {
        return Vec::new();
    }
    let mut seen: Vec<Str> = Vec::new();
    let mut images = Vec::new();
    for embed in list.embeds.iter().skip(list.index) {
        if images.len() >= MAX_GALLERY_MEDIA || normalize_url(embed).is_none_or(|other| other != url) {
            continue;
        }
        let Some(media) = ValidMedia::of(&embed.image).or_else(|| ValidMedia::of(&embed.thumbnail)) else { continue };
        let key = media.media.content_hash.cloned().filter(|hash| !hash.is_empty()).unwrap_or(media.url.clone());
        if !seen.contains(&key) {
            seen.push(key);
            images.push(media);
        }
    }
    images
}

fn filename_of(url: &str) -> Str {
    let path = web_sys::Url::new(url).map(|url| url.pathname()).unwrap_or_default();
    let name = path.rsplit('/').next().unwrap_or_default().trim();
    if name.is_empty() { "embed-media".into() } else { name.to_owned().into() }
}

/// The pictures as if they were attachments. Their ids only tell them apart; the source's are words.
pub fn build_gallery_attachments(images: Vec<ValidMedia>, embed: &Embed) -> Rc<[Attachment]> {
    let attachment = |(index, image): (usize, ValidMedia)| Attachment {
        id: Id(index as u64 + 1),
        filename: filename_of(&image.url),
        title: embed.title.clone(),
        description: image.media.description.clone(),
        content_type: image.media.content_type.clone(),
        url: Field::Is(image.url),
        proxy_url: Field::Is(image.proxy_url),
        width: image.media.width.clone(),
        height: image.media.height.clone(),
        placeholder: image.media.placeholder.clone(),
        flags: image.media.flags,
        duration: image.media.duration.clone(),
        content_hash: image.media.content_hash.clone(),
        nsfw: image.media.nsfw.clone(),
        ..Attachment::default()
    };
    images.into_iter().enumerate().map(attachment).collect()
}

pub fn border_color(color: Option<u32>) -> Str {
    match color {
        None | Some(0) => "var(--brand-primary-foreground)".into(),
        Some(color) => state::theme::color_utils::int2rgb(color),
    }
}

/// `formatResponsiveEmbedWidth`
pub fn responsive_width(width: f64) -> Str {
    format!("min(100%, {})", rem_from_px(width)).into()
}
