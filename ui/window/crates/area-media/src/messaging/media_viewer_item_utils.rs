// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MediaViewerItemUtils.ts and the item of ui/state/MediaViewer.ts

use base::constants::channel_constants::message_attachment_flags::IS_ANIMATED;
use base::wire::Attachment;
use base::{Id, Str};
use state::messaging::media_proxy_utils::{build_media_proxy_url, strip_media_proxy_params, MediaProxyOptions};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MediaKind {
    #[default]
    Image,
    Gif,
    Gifv,
    Video,
    Audio,
    File,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaViewerItem {
    pub src: Str,
    pub original_src: Str,
    pub natural_width: f64,
    pub natural_height: f64,
    pub kind: MediaKind,
    pub content_hash: Option<Str>,
    pub attachment_id: Option<Id>,
    pub embed_index: Option<usize>,
    pub filename: Option<Str>,
    pub file_size: Option<f64>,
    pub content_type: Option<Str>,
    pub duration: Option<f64>,
    pub animated: bool,
    pub provider_name: Option<Str>,
    pub initial_time: Option<f64>,
}

fn is_of(attachment: &Attachment, kind: &str) -> bool {
    attachment.content_type.value().is_some_and(|known| known.starts_with(kind))
}

pub fn determine_media_type(attachment: &Attachment) -> MediaKind {
    let animated = attachment.flags & IS_ANIMATED != 0;
    match () {
        _ if is_of(attachment, "audio/") => MediaKind::Audio,
        _ if is_of(attachment, "video/") && animated => MediaKind::Gifv,
        _ if animated || attachment.content_type.value().is_some_and(|kind| **kind == *"image/gif") => MediaKind::Gif,
        _ if is_of(attachment, "video/") => MediaKind::Video,
        _ => MediaKind::Image,
    }
}

/// `attachment.url ?? ''`
pub fn url_of(attachment: &Attachment) -> Str {
    attachment.url.cloned().unwrap_or_default()
}

/// `attachment.proxy_url ?? attachment.url ?? ''`
pub fn proxy_url_of(attachment: &Attachment) -> Str {
    attachment.proxy_url.cloned().or_else(|| attachment.url.cloned()).unwrap_or_default()
}

pub fn attachment_to_viewer_item(attachment: &Attachment) -> MediaViewerItem {
    let kind = determine_media_type(attachment);
    MediaViewerItem {
        src: proxy_url_of(attachment),
        original_src: url_of(attachment),
        natural_width: f64::from(attachment.width.or(0)),
        natural_height: f64::from(attachment.height.or(0)),
        kind,
        content_hash: attachment.content_hash.cloned(),
        attachment_id: Some(attachment.id),
        embed_index: None,
        filename: Some(attachment.filename.clone()),
        file_size: Some(attachment.size),
        content_type: attachment.content_type.cloned(),
        duration: attachment.duration.cloned(),
        animated: matches!(kind, MediaKind::Gif | MediaKind::Gifv),
        provider_name: None,
        initial_time: None,
    }
}

pub fn attachments_to_viewer_items(attachments: &[Attachment]) -> Vec<MediaViewerItem> {
    attachments.iter().map(attachment_to_viewer_item).collect()
}

/// Only the videos; the one with `at.0` goes on from `at.1` seconds.
pub fn videos_to_viewer_items(attachments: &[Attachment], at: Option<(Id, f64)>) -> Vec<MediaViewerItem> {
    let videos = attachments.iter().filter(|attachment| is_of(attachment, "video/"));
    let item = |attachment: &Attachment| {
        let initial_time = at.filter(|(id, _)| *id == attachment.id).map(|(_, time)| time);
        MediaViewerItem { initial_time, ..attachment_to_viewer_item(attachment) }
    };
    videos.map(item).collect()
}

pub fn find_viewer_item_index(items: &[MediaViewerItem], attachment_id: Option<Id>) -> usize {
    items.iter().position(|item| item.attachment_id == attachment_id).unwrap_or(0)
}

pub fn get_base_proxy_url(src: &str) -> Str {
    if src.starts_with("blob:") {
        return src.to_owned().into();
    }
    strip_media_proxy_params(src)
}

fn infer_image_content_type_from_url(src: &str) -> Option<&'static str> {
    let path = web_sys::Url::new(src).ok()?.pathname().to_lowercase();
    Some(match path.rsplit_once('.')?.1 {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        "jxl" => "image/jxl",
        _ => return None,
    })
}

fn build_viewer_static_image_url(item: &MediaViewerItem) -> Str {
    let base = get_base_proxy_url(&item.src);
    let said = item.content_type.as_ref().and_then(|kind| kind.split(';').next()).map(|kind| kind.trim().to_lowercase());
    let kind = said.filter(|kind| !kind.is_empty()).or_else(|| infer_image_content_type_from_url(&base).map(str::to_owned));
    let as_it_is = ["image/png", "image/jpeg", "image/webp", "image/gif", "image/svg+xml"];
    let format = (!kind.is_some_and(|kind| as_it_is.contains(&kind.as_str()))).then_some("webp");
    build_media_proxy_url(&base, MediaProxyOptions { format, ..Default::default() })
}

pub fn is_gifv_rendered_as_image(item: &MediaViewerItem) -> bool {
    item.kind == MediaKind::Gifv && (item.src.ends_with(".gif") || item.original_src.ends_with(".gif"))
}

pub fn is_viewer_image_item(item: &MediaViewerItem) -> bool {
    matches!(item.kind, MediaKind::Image | MediaKind::Gif) || is_gifv_rendered_as_image(item)
}

pub fn build_viewer_media_url(item: &MediaViewerItem) -> Str {
    if item.src.starts_with("blob:") {
        return item.src.clone();
    }
    match item.kind {
        _ if item.animated || item.kind == MediaKind::Gif => {
            let options = MediaProxyOptions { format: Some("webp"), animated: true, ..Default::default() };
            build_media_proxy_url(&get_base_proxy_url(&item.src), options)
        }
        MediaKind::Gifv | MediaKind::Video | MediaKind::Audio => get_base_proxy_url(&item.src),
        _ => build_viewer_static_image_url(item),
    }
}
