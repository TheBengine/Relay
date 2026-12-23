// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/ForwardMessagePreviewContent.ts

use super::MediaSelection;
use base::constants::channel_constants::{embed_media_flags, message_attachment_flags};
use base::wire::{Attachment, ChannelMention, Embed};
use base::Str;
use shared::messaging::attachment_urls;
use state::messaging::media_proxy_utils::{
    build_media_proxy_url, snap_media_proxy_image_size, strip_media_proxy_params, MediaProxyOptions,
};
use state::Message;

const THUMBNAIL_SIZE: f64 = 56.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachmentSummary {
    ImagesAndVideos { images: usize, videos: usize },
    Videos(usize),
    Images(usize),
    Files(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Thumbnail {
    pub proxy_url: Str,
    pub is_video: bool,
    pub shows_play_icon: bool,
    pub shows_file_placeholder: bool,
    pub is_sensitive: bool,
    /// Width and height.
    pub size: Option<(u32, u32)>,
}

pub struct ForwardMessagePreviewContent {
    pub text: Option<Str>,
    pub is_edited: bool,
    pub mention_channels: Vec<ChannelMention>,
    pub attachment_summary: Option<AttachmentSummary>,
    pub thumbnail: Option<Thumbnail>,
    pub overflow_count: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Image,
    Video,
    File,
}

pub fn forwarded_attachments(message: &Message, selection: &MediaSelection) -> Vec<Attachment> {
    let snapshot = message.message_snapshots.as_ref().and_then(|snapshots| snapshots.first());
    let attachments = match snapshot {
        Some(snapshot) => snapshot.attachments.value().cloned().unwrap_or_default(),
        None => message.attachments.to_vec(),
    };
    match selection {
        MediaSelection { attachment_ids: Some(ids), .. } => {
            attachments.into_iter().filter(|attachment| ids.contains(&attachment.id)).collect()
        }
        MediaSelection { embed_indices: Some(_), .. } => Vec::new(),
        _ => attachments,
    }
}

fn source_embeds(message: &Message) -> Vec<Embed> {
    match message.message_snapshots.as_ref().and_then(|snapshots| snapshots.first()) {
        Some(snapshot) => snapshot.embeds.value().cloned().unwrap_or_default(),
        None => message.embeds.to_vec(),
    }
}

pub fn forwarded_embeds(message: &Message, selection: &MediaSelection) -> Vec<Embed> {
    let embeds = source_embeds(message);
    match selection {
        MediaSelection { embed_indices: Some(indices), .. } => {
            let chosen = embeds.into_iter().enumerate().filter(|(index, _)| indices.contains(index));
            chosen.map(|(_, embed)| embed).collect()
        }
        MediaSelection { attachment_ids: Some(_), .. } => Vec::new(),
        _ => embeds,
    }
}

fn has_forwardable_content(message: &Message) -> bool {
    let mut snapshots = message.message_snapshots.iter().flat_map(|snapshots| snapshots.iter());
    !message.content.is_empty()
        || snapshots.any(|snapshot| {
            !snapshot.content.is_empty() || snapshot.attachments.value().is_some_and(|attachments| !attachments.is_empty())
        })
}

fn preview_text(content: Str, all_embeds: &[Embed], embeds: &[Embed], selection: &MediaSelection) -> Str {
    let addresses = || {
        let addresses: Vec<&str> = embeds.iter().map(|embed| embed.url.value().map_or("", |url| url)).collect();
        Str::from(addresses.join("\n"))
    };
    let is_addresses = selection.embed_indices.is_some() || (content.is_empty() && !embeds.is_empty());
    let text = if is_addresses { addresses() } else { content };
    if !text.is_empty() {
        return text;
    }
    all_embeds.first().and_then(|embed| embed.description.value().cloned()).unwrap_or(text)
}

fn classify(attachment: &Attachment) -> Kind {
    let is_type = |kind: &str| attachment.content_type.value().is_some_and(|known| known.starts_with(kind));
    let has_size = attachment.width.or(0) > 0 && attachment.height.or(0) > 0;
    match (has_size, is_type("video/"), is_type("image/")) {
        (true, true, _) => Kind::Video,
        (true, _, true) => Kind::Image,
        _ => Kind::File,
    }
}

fn size_of(width: Option<u32>, height: Option<u32>) -> Option<(u32, u32)> {
    width.zip(height).filter(|(width, height)| *width > 0 && *height > 0)
}

fn attachment_thumbnail(attachment: &Attachment, shows_play_icon: bool) -> Option<Thumbnail> {
    let kind = classify(attachment);
    let url = attachment.proxy_url.value().or(attachment.url.value())?;
    let sensitive = message_attachment_flags::IS_SPOILER | message_attachment_flags::CONTAINS_EXPLICIT_MEDIA;
    Some(Thumbnail {
        proxy_url: attachment_urls::fresh(url, true),
        is_video: kind == Kind::Video,
        shows_play_icon,
        shows_file_placeholder: kind == Kind::File,
        is_sensitive: attachment.nsfw.or(false) || attachment.flags & sensitive != 0,
        size: size_of(attachment.width.value().copied(), attachment.height.value().copied()),
    })
}

fn embed_thumbnail(embed: &Embed) -> Option<Thumbnail> {
    let thumbnail = embed.thumbnail.value()?;
    let is_explicit = thumbnail.flags & embed_media_flags::CONTAINS_EXPLICIT_MEDIA != 0;
    Some(Thumbnail {
        proxy_url: attachment_urls::fresh(thumbnail.proxy_url.value()?, true),
        is_video: false,
        shows_play_icon: false,
        shows_file_placeholder: false,
        is_sensitive: embed.nsfw.or(false) || thumbnail.nsfw.or(false) || is_explicit,
        size: size_of(thumbnail.width.value().copied(), thumbnail.height.value().copied()),
    })
}

pub fn resolve_forward_message_preview_content(
    message: &Message,
    selection: &MediaSelection,
    can_embed_links: bool,
) -> ForwardMessagePreviewContent {
    let snapshot = message.message_snapshots.as_ref().and_then(|snapshots| snapshots.first());
    let attachments = forwarded_attachments(message, selection);
    let shows_embeds = can_embed_links || !has_forwardable_content(message);
    let embeds = if shows_embeds { forwarded_embeds(message, selection) } else { Vec::new() };
    let content = snapshot.map_or_else(|| message.content.clone(), |snapshot| snapshot.content.clone());
    let text = preview_text(content, &source_embeds(message), &embeds, selection);
    let count = |kind: Kind| attachments.iter().filter(|attachment| classify(attachment) == kind).count();
    let (images, videos) = (count(Kind::Image), count(Kind::Video));
    let attachment_summary = match (attachments.len(), images, videos) {
        (0, ..) => None,
        (_, 1.., 1..) => Some(AttachmentSummary::ImagesAndVideos { images, videos }),
        (_, _, 1..) => Some(AttachmentSummary::Videos(videos)),
        (_, 1.., _) => Some(AttachmentSummary::Images(images)),
        (files, ..) => Some(AttachmentSummary::Files(files)),
    };
    let thumbnail = match attachments.first() {
        Some(first) => attachment_thumbnail(first, videos == attachments.len()),
        None => embeds.first().and_then(embed_thumbnail),
    };
    ForwardMessagePreviewContent {
        text: Some(text).filter(|text| !text.is_empty() && selection.attachment_ids.is_none()),
        is_edited: !message.content.is_empty() && message.edited_timestamp.is_some(),
        mention_channels: match snapshot {
            Some(snapshot) => snapshot.mention_channels.value().cloned().unwrap_or_default(),
            None => message.mention_channels.to_vec(),
        },
        attachment_summary,
        overflow_count: if thumbnail.is_some() { attachments.len().saturating_sub(1) } else { 0 },
        thumbnail,
    }
}

pub fn build_thumbnail_url(thumbnail: &Thumbnail) -> Str {
    let source = strip_media_proxy_params(&thumbnail.proxy_url);
    let snapped = |size: f64| Some(f64::from(snap_media_proxy_image_size(size, false)));
    let options = if thumbnail.is_video {
        let scale = thumbnail.size.map_or(1.0, |(width, height)| (f64::from(width) / f64::from(height)).max(1.0));
        MediaProxyOptions { format: Some("webp"), width: snapped(THUMBNAIL_SIZE * scale), ..Default::default() }
    } else {
        let size = snapped(THUMBNAIL_SIZE);
        MediaProxyOptions { format: Some("webp"), width: size, height: size, ..Default::default() }
    };
    build_media_proxy_url(&source, options)
}
