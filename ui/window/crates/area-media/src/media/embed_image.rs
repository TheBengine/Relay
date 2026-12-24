// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/media/EmbedImage.tsx

use shared::messaging::use_near_viewport::use_near_viewport_of;
use super::hooks::{
    is_activation, media_button_visibility, open_in_browser_on_middle_click, use_media_favorite, use_media_viewer_hover_warm,
};
use super::media_container::MediaContainer;
use super::media_menu::{open_media_menu, MediaMenu};
use super::media_viewer::{media_viewer, MediaViewerSource};
use super::overlays::{AltTextBadge, MatureMediaBlurOverlay};
use super::use_mature_media::use_mature_media;
use crate::messaging::file_download_utils::download;
use crate::messaging::media_dimension_config::{resolve_proxy_request_size, EMBED_DIMENSIONS};
use crate::messaging::media_viewer_item_utils::{
    attachments_to_viewer_items, find_viewer_item_index, MediaKind, MediaViewerItem,
};
use crate::messaging::names::derive_default_name_from_message;
use crate::place::{MediaPlace, MESSAGE_MEDIA};
use base::tr;
use base::wire::Attachment;
use css::EmbedImage as styles;
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::messaging::media_proxy_utils::{build_static_gif_preview_url, strip_media_proxy_params};
use state::slots::FavoriteGifMedia;
use std::rc::Rc;
use ui::accessibility::accessibility;
use ui::hooks_shared::use_media_loading;
use ui::motion::{self, AnimatePresence, Transition};
use ui::theme::rem_from_px;
use ui::utils::dimension_utils::{contain_media, preserve_media, MediaDimensions};
use ui::FocusRing;
use ui_base::target;
use view::prelude::*;

/// What a click on the picture does instead of opening it large.
pub type HandlePress = Callback<AnyEvent>;

#[component]
fn ImagePreviewHandler(
    item: MediaViewerItem,
    place: MediaPlace,
    media_attachments: Rc<[Attachment]>,
    handle_press: Option<HandlePress>,
    on_enter: Callback,
    on_leave: Callback,
    children: Node,
) -> Node {
    let around = use_context(&MESSAGE_MEDIA);
    let address = if item.original_src.is_empty() { item.src.clone() } else { item.original_src.clone() };
    let open = Callback::new(move |event: AnyEvent| {
        event.prevent_default();
        event.stop_propagation();
        if let Some(press) = &handle_press {
            return press.call(event);
        }
        let source = MediaViewerSource {
            message: place.message.clone(),
            source_channel: around.channel.clone(),
            source_post: None,
        };
        if media_attachments.is_empty() {
            media_viewer().open(vec![item.clone()], 0, source);
        } else {
            let items = attachments_to_viewer_items(&media_attachments);
            let index = find_viewer_item_index(&items, place.attachment_id);
            media_viewer().open(items, index, source);
        }
    });
    jsx! {
        <FocusRing offset={-2.0}>
            <button
                type="button"
                className={styles::imagePreviewHandler}
                aria-label={tr!("Open image in full view")}
                onClick={with!((open) move |e: MouseEvent| {
                    if e.button() == 0 {
                        open.call(e.cast());
                    }
                })}
                onAuxClick={open_in_browser_on_middle_click(address, true)}
                onKeyDown={move |e: KeyboardEvent| {
                    if is_activation(&e) {
                        open.call(e.cast());
                    }
                }}
                onMouseEnter={move || on_enter.run()}
                onMouseLeave={move || on_leave.run()}
                data-flx="channel.embeds.media.embed-image.image-preview-handler.image-preview-handler.open-image-preview.button"
            >
                {children}
            </button>
        </FocusRing>
    }
}

fn thumb_hash(url: &Str, flx: &'static str, style: Style) -> Node {
    jsx! {
        <img src={url} className={styles::thumbHashImage} alt="" aria-hidden={true} loading="eager" style={style} data-flx={flx} />
    }
}

#[component]
pub fn EmbedImage(
    src: Str,
    original_src: Str,
    natural: MediaDimensions,
    /// How large it stands there.
    size: MediaDimensions,
    placeholder: Option<Str>,
    /// Exactly in `size`, not only within the bounds of a link's picture.
    constrain: bool,
    is_inline: bool,
    class_name: Option<&'static str>,
    alt: Option<Str>,
    place: MediaPlace,
    #[default(Rc::from([]))] media_attachments: Rc<[Attachment]>,
    handle_press: Option<HandlePress>,
    animated: bool,
) -> Node {
    let around = use_context(&MESSAGE_MEDIA);
    let alt = alt.unwrap_or_default();
    let mature = use_mature_media(place.nsfw, place.channel_id());
    let should_animate = use_should_animate(ShouldAnimateKind::Gif, animated, false, false);
    let (dimensions, container_style) = if constrain {
        preserve_media(size)
    } else {
        contain_media(size, EMBED_DIMENSIONS.width, EMBED_DIMENSIONS.height, !is_inline)
    };
    let preview_size = resolve_proxy_request_size(dimensions, natural);
    let is_moving = animated && !src.starts_with("blob:");
    let static_src = if is_moving {
        build_static_gif_preview_url(&src, preview_size.map(|size| size.width), preview_size.map(|size| size.height))
    } else {
        src.clone()
    };
    let effective_src = if is_moving && !should_animate { static_src.clone() } else { src.clone() };

    let item = MediaViewerItem {
        src: src.clone(),
        original_src: original_src.clone(),
        natural_width: natural.width,
        natural_height: natural.height,
        kind: MediaKind::Image,
        content_hash: place.content_hash.clone(),
        attachment_id: place.attachment_id,
        embed_index: place.embed_index,
        animated,
        ..MediaViewerItem::default()
    };
    let warm_item = if media_attachments.is_empty() {
        Some(item.clone()).filter(|item| !item.src.is_empty())
    } else {
        let mut items = attachments_to_viewer_items(&media_attachments);
        Some(items.swap_remove(find_viewer_item_index(&items, place.attachment_id)))
    };
    let (enter, leave) = use_media_viewer_hover_warm(warm_item, should_animate, !mature.should_blur);
    let near = use_near_viewport_of(effective_src.clone());
    let should_load = near.is_near_viewport && !mature.should_blur;
    let picture = use_media_loading(static_src.clone(), placeholder.as_ref(), should_load);
    let moving_src = if is_moving && should_animate && should_load && effective_src == src { src.clone() } else { Str::default() };
    let moving = use_media_loading(moving_src.clone(), placeholder.as_ref(), !moving_src.is_empty());

    let default_name = if alt.is_empty() { derive_default_name_from_message(&place, &original_src) } else { alt.clone() };
    let gif = animated.then(|| FavoriteGifMedia {
        url: original_src.clone(),
        proxy_url: src.clone(),
        width: natural.width,
        height: natural.height,
    });
    let favorite = use_media_favorite(&place, default_name.clone(), Some(alt.clone()), gif);
    if mature.should_block {
        return Node::default();
    }

    let style = style! { "width" => rem_from_px(dimensions.width), "max-width" => "100%" }.merge(container_style);
    let row = cx![styles::rowContainer, (is_inline, styles::justifyEnd)];
    if mature.should_blur {
        return jsx! {
            <div ref={near.node} className={styles::blurContainer} data-flx="channel.embeds.media.embed-image.blur-container">
                <div className={row} data-flx="channel.embeds.media.embed-image.row-container">
                    <div className={styles::innerContainer} data-flx="channel.embeds.media.embed-image.inner-container">
                        <div className={styles::imageWrapper} style={style} data-flx="channel.embeds.media.embed-image.image-wrapper">
                            <div className={styles::imageContainer} data-flx="channel.embeds.media.embed-image.image-container">
                                {picture.thumb_hash_url.as_ref().map(|url| jsx! {
                                    <div className={styles::thumbHashContainer} data-flx="channel.embeds.media.embed-image.thumb-hash-container">
                                        {thumb_hash(url, "channel.embeds.media.embed-image.thumb-hash-image", style! { "filter" => "blur(40px)" })}
                                    </div>
                                })}
                            </div>
                            <MatureMediaBlurOverlay mature={mature} />
                        </div>
                    </div>
                </div>
            </div>
        };
    }

    let (shows_favorite, shows_download) = media_button_visibility(favorite.can_favorite, &place, MediaKind::Image);
    let download_src = if src == original_src { original_src.clone() } else { strip_media_proxy_params(&src) };
    let menu = MediaMenu {
        place: place.clone(),
        source_channel: around.channel,
        original_src,
        proxy_url: src,
        kind: MediaKind::Image,
        default_name,
        default_alt_text: Some(alt.clone()),
        natural_width: natural.width,
        natural_height: natural.height,
        hide_reply: false,
    };
    let fade = Transition::tween(if accessibility().use_reduced_motion() { 0.0 } else { 0.2 });
    let placeholder_url = picture.thumb_hash_url.as_ref().filter(|_| picture.error || !picture.loaded);
    jsx! {
        <div className={styles::container} data-flx="channel.embeds.media.embed-image.container">
            <div className={row} data-flx="channel.embeds.media.embed-image.row-container--2">
                <MediaContainer
                    ref={near.node}
                    className={cx![styles::mediaContainer, styles::cursorPointer]}
                    style={style}
                    favorite={shows_favorite.then_some(favorite)}
                    onDownloadClick={shows_download.then(|| {
                        Callback::new(move |_: MouseEvent| download(download_src.clone(), MediaKind::Image, None))
                    })}
                    onContextMenu={move |e: MouseEvent| open_media_menu(&e, &menu)}
                    rendered={Some(dimensions)}
                >
                    <ImagePreviewHandler
                        item={item}
                        place={place}
                        mediaAttachments={media_attachments}
                        handlePress={handle_press}
                        onEnter={enter}
                        onLeave={leave}
                    >
                        <div className={styles::imageInnerContainer} data-flx="channel.embeds.media.embed-image.image-inner-container">
                            <img
                                alt={if alt.is_empty() { tr!("Image") } else { alt.clone() }}
                                src={should_load.then_some(static_src)}
                                ref={picture.media}
                                width={natural.width}
                                height={natural.height}
                                className={cx![styles::imageElement, class_name]}
                                loading="eager"
                                tabIndex={-1}
                                onLoad={picture.on_load}
                                onError={picture.on_error}
                                data-flx="channel.embeds.media.embed-image.image-element"
                            />
                            <AnimatePresence>
                                {placeholder_url.map(|url| jsx! {
                                    <motion::Div
                                        key="thumb-hash"
                                        className={styles::thumbHashContainer}
                                        initial={target! { "opacity" => 1 }}
                                        exit={target! { "opacity" => 0 }}
                                        transition={fade.clone()}
                                        data-flx="channel.embeds.media.embed-image.thumb-hash-container--2"
                                    >
                                        {thumb_hash(url, "channel.embeds.media.embed-image.thumb-hash-image--2", Style::new())}
                                    </motion::Div>
                                })}
                            </AnimatePresence>
                            {(!moving_src.is_empty()).then(|| jsx! {
                                <motion::Img
                                    alt=""
                                    aria-hidden="true"
                                    src={moving_src}
                                    ref={moving.media}
                                    width={natural.width}
                                    height={natural.height}
                                    className={cx![styles::imageElement, styles::animatedImageElement]}
                                    loading="eager"
                                    tabIndex={-1}
                                    onLoad={moving.on_load}
                                    onError={moving.on_error}
                                    initial={target! { "opacity" => i32::from(moving.cached_on_mount) }}
                                    animate={target! { "opacity" => i32::from(moving.loaded && !moving.error) }}
                                    transition={fade.clone()}
                                    data-flx="channel.embeds.media.embed-image.animated-image-element"
                                />
                            })}
                        </div>
                    </ImagePreviewHandler>
                    <AltTextBadge altText={Some(alt)} />
                </MediaContainer>
            </div>
        </div>
    }
}
