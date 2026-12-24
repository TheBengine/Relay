// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/attachments/AttachmentGridItem.tsx

use shared::messaging::use_near_viewport::use_near_viewport_of;
use super::attachment_utils::{mosaic_tile_box, natural_size};
use super::{is_explicit, is_spoiler, wrap_spoiler};
use crate::media::hooks::{
    is_activation, media_button_visibility, open_in_browser_on_middle_click, use_media_favorite, use_media_viewer_hover_warm,
};
use crate::media::media_container::MediaContainer;
use crate::media::media_menu::{open_media_menu, MediaMenu};
use crate::media::media_viewer::{media_viewer, MediaViewerSource};
use crate::media::overlays::{AltTextBadge, MatureMediaBlurOverlay};
use crate::media::use_mature_media::use_mature_media;
use crate::messaging::file_download_utils::download;
use crate::messaging::media_dimension_config::{resolve_proxy_request_size, ATTACHMENT_DIMENSIONS};
use crate::messaging::media_viewer_item_utils::{
    attachment_to_viewer_item, attachments_to_viewer_items, determine_media_type, find_viewer_item_index, proxy_url_of, url_of,
    MediaKind,
};
use crate::messaging::names::derive_default_name_from_attachment;
use crate::place::{MediaPlace, MESSAGE_MEDIA};
use base::tr;
use base::wire::Attachment;
use css::{AttachmentGridItem as styles, SpoilerOverlay as spoiler_styles};
use icons::{PlayIcon, SpeakerHighIcon, Weight};
use markdown::render::use_spoiler_state;
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::messaging::media_proxy_utils::{
    build_animated_image_proxy_url, build_media_proxy_url, build_static_gif_preview_url, snap_media_proxy_image_size,
    MediaProxyOptions,
};
use std::rc::Rc;
use ui::accessibility::accessibility;
use ui::hooks_shared::use_media_loading;
use ui::motion::{self, AnimatePresence, Transition};
use ui::theme::rem_from_px;
use ui::utils::dimension_utils::MediaDimensions;
use ui_base::target;
use view::prelude::*;

fn thumbnail_src(attachment: &Attachment, kind: MediaKind, tile: MediaDimensions, should_animate: bool) -> Str {
    let snapped = f64::from(snap_media_proxy_image_size(tile.width, true));
    let asked = match natural_size(attachment) {
        Some(natural) => {
            let cover = tile.width.max(tile.height * natural.width / natural.height);
            resolve_proxy_request_size(MediaDimensions { width: cover, height: tile.height }, natural)
        }
        None => Some(MediaDimensions { width: snapped, height: snapped }),
    };
    let (width, height) = (asked.map(|size| size.width), asked.map(|size| size.height));
    let proxy_url = proxy_url_of(attachment);
    match () {
        _ if proxy_url.is_empty() || proxy_url.starts_with("blob:") => proxy_url,
        _ if kind == MediaKind::Gif && should_animate => build_animated_image_proxy_url(&proxy_url, width, height),
        _ if kind == MediaKind::Gif => build_static_gif_preview_url(&proxy_url, width, height),
        _ => {
            let animated = kind == MediaKind::Gifv && should_animate;
            build_media_proxy_url(&proxy_url, MediaProxyOptions { format: Some("webp"), width, height, animated, quality: None })
        }
    }
}

/// One of several pictures that stand together.
#[component]
pub fn AttachmentGridItem(index: usize, media_attachments: Rc<[Attachment]>, place: MediaPlace) -> Node {
    let Some(attachment) = media_attachments.get(index).cloned() else { return Node::default() };
    let around = use_context(&MESSAGE_MEDIA);
    let kind = determine_media_type(&attachment);
    let (is_audio, is_video) = (kind == MediaKind::Audio, kind == MediaKind::Video);
    let is_animated = matches!(kind, MediaKind::Gif | MediaKind::Gifv);
    let place = MediaPlace {
        attachment_id: Some(attachment.id),
        content_hash: attachment.content_hash.cloned(),
        nsfw: is_explicit(&attachment),
        on_delete: around.handle_delete.clone().filter(|_| !place.is_preview),
        ..place
    };
    let should_animate = use_should_animate(ShouldAnimateKind::Gif, is_animated, false, false);
    let spoiler = use_spoiler_state(is_spoiler(&attachment), place.channel_id(), Rc::default());
    let mature = use_mature_media(place.nsfw, place.channel_id());
    let (tile, ratio) = mosaic_tile_box(media_attachments.len(), index, ATTACHMENT_DIMENSIONS.width);
    let src = thumbnail_src(&attachment, kind, tile, should_animate);
    let near = use_near_viewport_of(src.clone());
    let should_load = near.is_near_viewport && !mature.should_blur && !spoiler.hidden;
    let picture = use_media_loading(src.clone(), attachment.placeholder.value(), should_load && !is_audio);
    let default_name = derive_default_name_from_attachment(&attachment);
    let favorite = use_media_favorite(&place, default_name.clone(), Some(attachment.filename.clone()), None);
    let (enter, leave) =
        use_media_viewer_hover_warm(Some(attachment_to_viewer_item(&attachment)), should_animate, !mature.should_blur);

    let should_blur = mature.should_blur;
    let open = Callback::new(with!((place, media_attachments, around) move |event: AnyEvent| {
        if should_blur {
            event.prevent_default();
            event.stop_propagation();
            return;
        }
        let items = attachments_to_viewer_items(&media_attachments);
        let at = find_viewer_item_index(&items, place.attachment_id);
        let source = MediaViewerSource {
            message: place.message.clone(),
            source_channel: around.channel.clone(),
            source_post: None,
        };
        media_viewer().open(items, at, source);
    }));
    let aria_label = match kind {
        MediaKind::Audio => tr!("Open audio in full view"),
        MediaKind::Video => tr!("Open video in full view"),
        MediaKind::Gifv => tr!("Open animated GIF video in full view"),
        MediaKind::Gif => tr!("Open animated GIF in full view"),
        _ => tr!("Open image in full view"),
    };
    let (shows_favorite, shows_download) = media_button_visibility(place.message.is_some(), &place, kind);
    let proxy_url = proxy_url_of(&attachment);
    let original_src = url_of(&attachment);
    let middle_click = open_in_browser_on_middle_click(
        attachment.url.cloned().or_else(|| attachment.proxy_url.cloned()).unwrap_or_default(),
        !should_blur,
    );
    let menu = MediaMenu {
        place,
        source_channel: around.channel,
        original_src,
        proxy_url: proxy_url.clone(),
        kind,
        default_name,
        default_alt_text: Some(attachment.filename.clone()),
        natural_width: attachment.width.or(0).into(),
        natural_height: attachment.height.or(0).into(),
        hide_reply: false,
    };
    let fade = Transition::tween(if accessibility().use_reduced_motion() { 0.0 } else { 0.3 });
    let placeholder_url = picture.thumb_hash_url.as_ref().filter(|_| picture.error || !picture.loaded);
    let content = if is_audio {
        jsx! {
            <div className={styles::audioPlaceholder} data-flx="channel.embeds.attachments.attachment-grid-item.audio-placeholder">
                <SpeakerHighIcon weight={Weight::Fill} data-flx="channel.embeds.attachments.attachment-grid-item.speaker-high-icon" />
            </div>
        }
    } else {
        jsx! {
            <div className={styles::mediaContainer} data-flx="channel.embeds.attachments.attachment-grid-item.media-container">
                <div className={styles::mediaFrame} data-flx="channel.embeds.attachments.attachment-grid-item.media-frame">
                    {is_animated.then(|| jsx! {
                        <div className={styles::gifIndicator} data-flx="channel.embeds.attachments.attachment-grid-item.gif-indicator">"GIF"</div>
                    })}
                    <img
                        src={should_load.then_some(src).filter(|src| !src.is_empty())}
                        ref={picture.media}
                        alt={attachment.filename.clone()}
                        loading="eager"
                        draggable={false}
                        className={cx![styles::mediaImage, (should_blur, styles::mediaBlurred)]}
                        aria-hidden={should_blur.to_string()}
                        onLoad={picture.on_load}
                        onError={picture.on_error}
                        data-flx="channel.embeds.attachments.attachment-grid-item.media-image"
                    />
                    <AnimatePresence>
                        {placeholder_url.map(|url| jsx! {
                            <motion::Img
                                key="placeholder"
                                initial={target! { "opacity" => 1 }}
                                exit={target! { "opacity" => 0 }}
                                transition={fade}
                                src={url}
                                alt=""
                                aria-hidden={true}
                                className={styles::placeholderImage}
                                data-flx="channel.embeds.attachments.attachment-grid-item.placeholder-image"
                            />
                        })}
                    </AnimatePresence>
                    <AltTextBadge altText={attachment.description.cloned()} />
                </div>
                {should_blur.then(|| jsx! {
                    <div className={styles::matureOverlay} data-flx="channel.embeds.attachments.attachment-grid-item.mature-overlay">
                        <MatureMediaBlurOverlay mature={mature} />
                    </div>
                })}
            </div>
        }
    };
    let item = jsx! {
        <MediaContainer
            ref={near.node}
            className={Str::from(styles::gridItem)}
            style={style! { "aspect-ratio" => ratio }}
            favorite={shows_favorite.then_some(favorite)}
            onDownloadClick={shows_download.then(|| {
                let kind = if kind == MediaKind::Gifv { MediaKind::Video } else { kind };
                Callback::new(move |_: MouseEvent| download(proxy_url.clone(), kind, None))
            })}
            onContextMenu={move |e: MouseEvent| open_media_menu(&e, &menu)}
        >
            <div
                role="button"
                tabIndex={0}
                className={styles::clickableButton}
                onClick={with!((open) move |e: MouseEvent| open.call(e.cast()))}
                onMouseEnter={move || enter.run()}
                onMouseLeave={move || leave.run()}
                onAuxClick={middle_click}
                onKeyDown={move |e: KeyboardEvent| {
                    if should_blur || is_activation(&e) {
                        e.prevent_default();
                        open.call(e.cast());
                    }
                }}
                aria-label={aria_label}
                data-flx="channel.embeds.attachments.attachment-grid-item.clickable-button"
            >
                {content}
                {(is_video || is_audio).then(|| jsx! {
                    <div className={styles::playButtonOverlay} data-flx="channel.embeds.attachments.attachment-grid-item.play-button-overlay">
                        <div className={styles::playButton} data-flx="channel.embeds.attachments.attachment-grid-item.play-button">
                            <PlayIcon
                                size={rem_from_px(28.0)}
                                weight={Weight::Fill}
                                aria-hidden="true"
                                data-flx="channel.embeds.attachments.attachment-grid-item.play-icon"
                            />
                        </div>
                    </div>
                })}
            </div>
        </MediaContainer>
    };
    wrap_spoiler(is_spoiler(&attachment), &spoiler, Some(spoiler_styles::gridMedia), item)
}
