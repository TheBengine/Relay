// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/media/EmbedGifv.tsx, the part for pictures. Relay's server says
// of no video that it is a GIF, so `EmbedGifv` itself is left out.

use shared::messaging::use_near_viewport::use_near_viewport_of;
use super::hooks::{
    is_activation, media_button_visibility, open_in_browser_on_middle_click, should_show_overlays, use_media_favorite,
    use_media_viewer_hover_warm,
};
use super::media_container::MediaContainer;
use super::media_menu::{open_media_menu, MediaMenu};
use super::media_viewer::{media_viewer, MediaViewerSource};
use super::overlays::{AltTextBadge, GifIndicator, MatureMediaBlurOverlay};
use super::use_mature_media::use_mature_media;
use crate::messaging::file_download_utils::download;
use crate::messaging::media_dimension_config::{resolve_proxy_request_size, EMBED_DIMENSIONS};
use crate::messaging::media_viewer_item_utils::{MediaKind, MediaViewerItem};
use crate::messaging::names::derive_default_name_from_message;
use crate::place::{MediaPlace, MESSAGE_MEDIA};
use base::tr;
use css::{ChannelEmbed, EmbedGifv as styles};
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::messaging::media_proxy_utils::{
    build_fitted_animated_image_proxy_url, build_fitted_static_gif_preview_url, strip_media_proxy_params,
};
use state::slots::FavoriteGifMedia;
use ui::accessibility::accessibility;
use ui::hooks_shared::{use_media_loading, use_viewport_playback};
use ui::theme::rem_from_px;
use ui::utils::dimension_utils::{contain_media, MediaDimensions};
use ui::utils::image_cache_utils::pin_image;
use view::prelude::*;

const FAST_FADE_WINDOW_MS: f64 = 200.0;

/// Whether the pointer or the focus is inside the element.
fn use_surface_interaction(container: Option<web::Element>) -> (bool, bool) {
    let hovered = use_state(|| false);
    let focused = use_state(|| false);
    use_effect(container.clone(), move || {
        let container = container?;
        let listeners = [
            Listener::new(&container, "mouseenter", move |_: web::MouseEvent| hovered.set(true)),
            Listener::new(&container, "mouseleave", move |_: web::MouseEvent| hovered.set(false)),
            Listener::new(&container, "focusin", move |_: web::FocusEvent| focused.set(true)),
            Listener::new(&container, "focusout", with!((container) move |event: web::FocusEvent| {
                let next = event.related_target().and_then(|next| next.dyn_into::<web::Node>().ok());
                if !next.is_some_and(|next| container.contains(Some(&next))) {
                    focused.set(false);
                }
            })),
        ];
        Some(Cleanup::new(move || drop(listeners)))
    });
    (hovered.get(), focused.get())
}

#[component]
pub fn EmbedGif(
    embed_url: Str,
    proxy_url: Str,
    natural: MediaDimensions,
    placeholder: Option<Str>,
    alt: Option<Str>,
    place: MediaPlace,
    /// Within what it stands; else the bounds of a link's picture.
    bounds: Option<MediaDimensions>,
) -> Node {
    let around = use_context(&MESSAGE_MEDIA);
    let container = use_state(|| None::<web::Element>);
    let (is_hovering, is_focused) = use_surface_interaction(container.get());
    let mature = use_mature_media(place.nsfw, place.channel_id());
    let near = use_near_viewport_of(proxy_url.clone());
    let is_in_viewport = use_viewport_playback(container.get());
    let should_load = near.is_near_viewport && !mature.should_blur;
    let set_container = use_callback(near.node.clone(), with!((near) move |node: Option<web::Element>| {
        container.set(node.clone());
        near.node.call(node);
    }));
    let bounds = bounds.unwrap_or(EMBED_DIMENSIONS);
    let (dimensions, _) = contain_media(natural, bounds.width, bounds.height, true);
    let auto_play = use_should_animate(ShouldAnimateKind::Gif, true, false, false);
    let may_animate = use_should_animate(ShouldAnimateKind::Gif, true, is_hovering, is_focused);
    let base = strip_media_proxy_params(&proxy_url);
    let asked = resolve_proxy_request_size(dimensions, natural);
    let (width, height) = (asked.map(|size| size.width), asked.map(|size| size.height));
    let animated_url = build_fitted_animated_image_proxy_url(&base, width, height);
    let shows_animated = should_load && is_in_viewport && may_animate;
    let source =
        if shows_animated { animated_url.clone() } else { build_fitted_static_gif_preview_url(&base, width, height) };
    let picture = use_media_loading(source.clone(), placeholder.as_ref(), should_load);
    let mounted_at = use_state(base::time::now).get();
    let has_placeholder = use_state(|| !picture.cached_on_mount).get();
    let placeholder_hidden = use_state(|| picture.loaded);
    let fast_fade = use_state(|| false);
    let loaded = picture.loaded;
    use_effect(loaded, move || {
        if loaded {
            fast_fade.set(base::time::now() - mounted_at < FAST_FADE_WINDOW_MS);
            placeholder_hidden.set(true);
        }
    });
    let keeps = should_load && may_animate && source != animated_url;
    use_effect((keeps, animated_url.clone()), with!((animated_url) move || {
        keeps.then(|| {
            let let_go = pin_image(&animated_url);
            Cleanup::new(move || let_go())
        })
    }));

    let alt_name = alt.as_ref().map(|alt| Str::from(alt.trim().to_owned())).filter(|alt| !alt.is_empty());
    let default_name = alt_name.unwrap_or_else(|| derive_default_name_from_message(&place, &embed_url));
    let gif = FavoriteGifMedia {
        url: embed_url.clone(),
        proxy_url: proxy_url.clone(),
        width: natural.width,
        height: natural.height,
    };
    let favorite = use_media_favorite(&place, default_name.clone(), None, Some(gif));
    let item = MediaViewerItem {
        src: animated_url,
        original_src: embed_url.clone(),
        natural_width: natural.width,
        natural_height: natural.height,
        kind: MediaKind::Gif,
        content_hash: place.content_hash.clone(),
        attachment_id: place.attachment_id,
        embed_index: place.embed_index,
        animated: true,
        ..MediaViewerItem::default()
    };
    let (enter, leave) = use_media_viewer_hover_warm(Some(item.clone()), auto_play, !mature.should_blur);
    if mature.should_block {
        return Node::default();
    }

    let has_size = dimensions.width > 0.0 && dimensions.height > 0.0;
    let ratio = has_size.then(|| format!("{} / {}", dimensions.width, dimensions.height));
    let ratio = style! { "aspect-ratio" => ratio };
    let frame = style! { "max-width" => "100%", "width" => rem_from_px(dimensions.width) }.merge(ratio.clone());
    if mature.should_blur {
        return jsx! {
            <div ref={near.node} className={styles::blurContainer} data-flx="channel.embeds.media.embed-gifv.embed-gif.blur-container">
                <div className={styles::blurContent} style={frame} data-flx="channel.embeds.media.embed-gifv.embed-gif.blur-content">
                    <div className={styles::blurInnerContainer} data-flx="channel.embeds.media.embed-gifv.embed-gif.blur-inner-container">
                        {picture.thumb_hash_url.map(|url| jsx! {
                            <img
                                src={url}
                                className={styles::thumbHashPlaceholder}
                                alt=""
                                aria-hidden={true}
                                style={style! { "filter" => "blur(40px)" }}
                                data-flx="channel.embeds.media.embed-gifv.embed-gif.thumb-hash-placeholder"
                            />
                        })}
                    </div>
                    <MatureMediaBlurOverlay mature={mature} />
                </div>
            </div>
        };
    }

    // The source asks for the button of a picture here, so a forum's rule about downloads counts the same.
    let (shows_favorite, shows_download) = media_button_visibility(favorite.can_favorite, &place, MediaKind::Image);
    let shows_indicator = accessibility().show_gif_indicator() && should_show_overlays(Some(dimensions));
    let menu = MediaMenu {
        place: place.clone(),
        source_channel: around.channel.clone(),
        original_src: embed_url.clone(),
        proxy_url,
        kind: MediaKind::Gif,
        default_name,
        default_alt_text: alt.clone(),
        natural_width: natural.width,
        natural_height: natural.height,
        hide_reply: false,
    };
    let address = if embed_url.is_empty() { item.src.clone() } else { embed_url };
    let open = Callback::new(move |event: AnyEvent| {
        event.prevent_default();
        event.stop_propagation();
        let source = MediaViewerSource {
            message: place.message.clone(),
            source_channel: around.channel.clone(),
            source_post: None,
        };
        media_viewer().open(vec![item.clone()], 0, source);
    });
    jsx! {
        <MediaContainer
            ref={set_container}
            className={cx![ChannelEmbed::embedGifvContainer, styles::mediaContainer]}
            style={frame}
            favorite={shows_favorite.then_some(favorite)}
            onDownloadClick={shows_download.then(|| {
                Callback::new(move |_: MouseEvent| download(base.clone(), MediaKind::Gif, None))
            })}
            onContextMenu={move |e: MouseEvent| open_media_menu(&e, &menu)}
            rendered={Some(dimensions)}
            forceShowFavoriteButton={true}
        >
            {shows_indicator.then(|| jsx! { <GifIndicator /> })}
            <button
                type="button"
                className={styles::imagePreviewHandler}
                aria-label={tr!("Open animated GIF in full view")}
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
                onMouseEnter={move || enter.run()}
                onMouseLeave={move || leave.run()}
                data-flx="channel.embeds.media.embed-gifv.image-preview-handler.image-preview-handler.open-image-preview.button"
            >
                <div className={styles::videoWrapper} style={ratio} data-flx="channel.embeds.media.embed-gifv.embed-gif.video-wrapper">
                    <img
                        ref={picture.media}
                        alt={tr!("Animated GIF")}
                        src={should_load.then_some(source)}
                        className={styles::videoElement}
                        data-embed-media="gif"
                        loading="eager"
                        tabIndex={-1}
                        width={dimensions.width}
                        height={dimensions.height}
                        onLoad={picture.on_load}
                        onError={picture.on_error}
                        data-flx="channel.embeds.media.embed-gifv.embed-gif.video-element"
                    />
                    {picture.thumb_hash_url.filter(|_| has_placeholder).map(|url| {
                        let shown = if placeholder_hidden.get() { styles::placeholderHidden } else { styles::placeholderVisible };
                        jsx! {
                            <img
                                src={url}
                                className={cx![styles::placeholder, shown, (fast_fade.get(), styles::placeholderFastFade)]}
                                alt=""
                                aria-hidden="true"
                                data-flx="channel.embeds.media.embed-gifv.embed-gif.image-placeholder"
                            />
                        }
                    })}
                </div>
            </button>
            <AltTextBadge altText={alt} />
        </MediaContainer>
    }
}
