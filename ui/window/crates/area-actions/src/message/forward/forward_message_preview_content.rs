// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/ForwardMessagePreviewContent.ts

use super::ForwardMediaSelection;
use base::constants::channel_constants::{embed_media_flags, message_attachment_flags};
use base::wire::{Attachment, ChannelMention, Embed};
use base::Str;
use shared::messaging::attachment_urls::fresh;
use state::messaging::media_proxy_utils::{build_media_proxy_url, snap_media_proxy_image_size, strip_media_proxy_params, MediaProxyOptions};
use state::Message;
use std::rc::Rc;

const FORWARD_MESSAGE_PREVIEW_THUMBNAIL_SIZE: f64 = 56.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForwardMessagePreviewAttachmentSummary {
    ImagesAndVideos { images: usize, videos: usize },
    Videos(usize),
    Images(usize),
    Files(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ForwardMessagePreviewThumbnail {
    pub proxy_url: Str,
    pub is_video: bool,
    pub shows_play_icon: bool,
    pub shows_file_placeholder: bool,
    pub is_sensitive: bool,
    /// How much wider than high it is, at least 1.
    cover_width_scale: f64,
}

pub struct ForwardMessagePreviewContent {
    pub text: Option<Str>,
    pub is_edited: bool,
    pub mention_channels: Rc<Vec<ChannelMention>>,
    pub attachment_summary: Option<ForwardMessagePreviewAttachmentSummary>,
    pub thumbnail: Option<ForwardMessagePreviewThumbnail>,
    pub overflow_count: usize,
}

/// What of a message goes along; of a message that is itself forwarded, what it brought.
pub struct ForwardedParts<'a> {
    pub content: &'a str,
    pub attachments: &'a [Attachment],
    pub embeds: &'a [Embed],
    pub mention_channels: &'a [ChannelMention],
}
impl<'a> ForwardedParts<'a> {
    pub fn of(message: &'a Message) -> Self {
        match message.message_snapshots.as_deref().and_then(<[_]>::first) {
            Some(snapshot) => Self {
                content: &snapshot.content,
                attachments: snapshot.attachments.value().map_or(&[], Vec::as_slice),
                embeds: snapshot.embeds.value().map_or(&[], Vec::as_slice),
                mention_channels: snapshot.mention_channels.value().map_or(&[], Vec::as_slice),
            },
            None => Self {
                content: &message.content,
                attachments: &message.attachments,
                embeds: &message.embeds,
                mention_channels: &message.mention_channels,
            },
        }
    }
    pub fn selected_attachments(&self, selection: &ForwardMediaSelection) -> Vec<&'a Attachment> {
        match (&selection.attachment_ids, &selection.embed_indices) {
            (Some(ids), _) => self.attachments.iter().filter(|attachment| ids.contains(&attachment.id)).collect(),
            (None, Some(_)) => Vec::new(),
            (None, None) => self.attachments.iter().collect(),
        }
    }
    pub fn selected_embeds(&self, selection: &ForwardMediaSelection) -> Vec<&'a Embed> {
        match (&selection.attachment_ids, &selection.embed_indices) {
            (_, Some(indices)) => self.embeds.iter().enumerate().filter(|(index, _)| indices.contains(index)).map(|(_, embed)| embed).collect(),
            (Some(_), None) => Vec::new(),
            (None, None) => self.embeds.iter().collect(),
        }
    }
}

fn message_has_forwardable_content(message: &Message) -> bool {
    let brings = |snapshot: &base::wire::MessageSnapshot| {
        !snapshot.content.is_empty() || snapshot.attachments.value().is_some_and(|attachments| !attachments.is_empty())
    };
    !message.content.is_empty() || message.message_snapshots.as_deref().is_some_and(|snapshots| snapshots.iter().any(brings))
}

fn resolve_preview_text(source: &ForwardedParts, embeds: &[&Embed], selection: &ForwardMediaSelection) -> Str {
    let mut text = source.content.to_owned();
    if selection.embed_indices.is_some() || (text.is_empty() && !embeds.is_empty()) {
        text = embeds.iter().map(|embed| embed.url.value().map_or("", |url| url.as_str())).collect::<Vec<_>>().join("\n");
    }
    if text.is_empty() {
        return source.embeds.first().and_then(|embed| embed.description.cloned()).unwrap_or_default();
    }
    text.into()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PreviewAttachmentKind {
    Image,
    Video,
    File,
}

fn classify_preview_attachment(attachment: &Attachment) -> PreviewAttachmentKind {
    let is_type = |start: &str| attachment.content_type.value().is_some_and(|kind| kind.starts_with(start));
    if attachment.width.or(0) == 0 || attachment.height.or(0) == 0 {
        PreviewAttachmentKind::File
    } else if is_type("video/") {
        PreviewAttachmentKind::Video
    } else if is_type("image/") {
        PreviewAttachmentKind::Image
    } else {
        PreviewAttachmentKind::File
    }
}

fn summarize_preview_attachments(all: usize, images: usize, videos: usize) -> Option<ForwardMessagePreviewAttachmentSummary> {
    use ForwardMessagePreviewAttachmentSummary::*;
    match (all, images, videos) {
        (0, ..) => None,
        (_, 0, 0) => Some(Files(all)),
        (_, 0, _) => Some(Videos(videos)),
        (_, _, 0) => Some(Images(images)),
        _ => Some(ImagesAndVideos { images, videos }),
    }
}

fn cover_width_scale(width: Option<u32>, height: Option<u32>) -> f64 {
    match (width, height) {
        (Some(width @ 1..), Some(height @ 1..)) => (f64::from(width) / f64::from(height)).max(1.0),
        _ => 1.0,
    }
}

fn resolve_attachment_thumbnail(attachment: &Attachment, shows_play_icon: bool) -> Option<ForwardMessagePreviewThumbnail> {
    let kind = classify_preview_attachment(attachment);
    let url = attachment.proxy_url.value().or(attachment.url.value())?;
    let sensitive = message_attachment_flags::IS_SPOILER | message_attachment_flags::CONTAINS_EXPLICIT_MEDIA;
    Some(ForwardMessagePreviewThumbnail {
        proxy_url: fresh(url, false),
        is_video: kind == PreviewAttachmentKind::Video,
        shows_play_icon,
        shows_file_placeholder: kind == PreviewAttachmentKind::File,
        is_sensitive: attachment.nsfw.or(false) || attachment.flags & sensitive != 0,
        cover_width_scale: cover_width_scale(attachment.width.cloned(), attachment.height.cloned()),
    })
}

fn resolve_embed_thumbnail(embed: &Embed) -> Option<ForwardMessagePreviewThumbnail> {
    let thumbnail = embed.thumbnail.value()?;
    let is_explicit = thumbnail.flags & embed_media_flags::CONTAINS_EXPLICIT_MEDIA != 0;
    Some(ForwardMessagePreviewThumbnail {
        proxy_url: fresh(thumbnail.proxy_url.value()?, false),
        is_video: false,
        shows_play_icon: false,
        shows_file_placeholder: false,
        is_sensitive: embed.nsfw.or(false) || thumbnail.nsfw.or(false) || is_explicit,
        cover_width_scale: cover_width_scale(thumbnail.width.cloned(), thumbnail.height.cloned()),
    })
}

pub fn resolve_forward_message_preview_content(
    message: &Message,
    selection: &ForwardMediaSelection,
    can_embed_links: bool,
) -> ForwardMessagePreviewContent {
    let source = ForwardedParts::of(message);
    let attachments = source.selected_attachments(selection);
    let shows_embeds = can_embed_links || !message_has_forwardable_content(message);
    let embeds = if shows_embeds { source.selected_embeds(selection) } else { Vec::new() };
    let text = resolve_preview_text(&source, &embeds, selection);
    let count = |kind| attachments.iter().filter(|attachment| classify_preview_attachment(attachment) == kind).count();
    let (images, videos) = (count(PreviewAttachmentKind::Image), count(PreviewAttachmentKind::Video));
    let thumbnail = match attachments.first() {
        Some(first) => resolve_attachment_thumbnail(first, videos == attachments.len()),
        None => embeds.first().and_then(|embed| resolve_embed_thumbnail(embed)),
    };
    ForwardMessagePreviewContent {
        text: Some(text).filter(|text| !text.is_empty() && selection.attachment_ids.is_none()),
        is_edited: !message.content.is_empty() && message.edited_timestamp.is_some(),
        mention_channels: Rc::new(source.mention_channels.to_vec()),
        attachment_summary: summarize_preview_attachments(attachments.len(), images, videos),
        overflow_count: if thumbnail.is_some() { attachments.len().saturating_sub(1) } else { 0 },
        thumbnail,
    }
}

pub fn build_forward_message_preview_thumbnail_url(thumbnail: &ForwardMessagePreviewThumbnail) -> Str {
    let source_url = strip_media_proxy_params(&thumbnail.proxy_url);
    let scale = if thumbnail.is_video { thumbnail.cover_width_scale } else { 1.0 };
    let size = f64::from(snap_media_proxy_image_size(FORWARD_MESSAGE_PREVIEW_THUMBNAIL_SIZE * scale, false));
    let height = (!thumbnail.is_video).then_some(size);
    build_media_proxy_url(&source_url, MediaProxyOptions { format: Some("webp"), width: Some(size), height, ..Default::default() })
}
