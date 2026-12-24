// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/media/EmbedVideo.tsx, without its small-screen half

use shared::messaging::use_near_viewport::use_near_viewport_of;
use super::hooks::{media_button_visibility, use_media_favorite};
use super::media_container::MediaContainer;
use super::media_menu::{open_media_menu, MediaMenu};
use super::overlays::{AltTextBadge, MatureMediaBlurOverlay};
use super::use_mature_media::use_mature_media;
use super::video_dimension_utils::{has_different_aspect_ratio, normalize, resolve_video_layout};
use crate::messaging::file_download_utils::download;
use crate::messaging::media_viewer_item_utils::MediaKind;
use crate::messaging::names::derive_default_name_from_message;
use crate::place::{MediaPlace, MESSAGE_MEDIA};
use crate::player::video_player::VideoPlayer;
use css::EmbedVideo as styles;
use state::messaging::media_proxy_utils::{build_media_proxy_url, media_device_pixel_ratio, MediaProxyOptions};
use ui::theme::rem_from_px;
use ui::utils::dimension_utils::MediaDimensions;
use ui::utils::image_cache_utils::{has_image, image_size, load_image};
use ui::utils::thumb_hash::decode_thumb_hash_data_url;
use view::prelude::*;

/// Something known about one address; with another address it no longer counts.
type Known<T> = Option<(Str, T)>;

fn known_for<T>(known: Known<T>, src: Option<&Str>) -> Option<T> {
    known.filter(|(of, _)| Some(of) == src).map(|(_, value)| value)
}

#[component]
pub fn EmbedVideo(
    src: Str,
    embed_url: Str,
    natural: Option<MediaDimensions>,
    bounds: Option<MediaDimensions>,
    placeholder: Option<Str>,
    title: Option<Str>,
    alt: Option<Str>,
    duration: Option<f64>,
    place: MediaPlace,
    fill_container: bool,
) -> Node {
    let around = use_context(&MESSAGE_MEDIA);
    let is_blob = src.starts_with("blob:");
    let source = build_media_proxy_url(&src, MediaProxyOptions::default());
    let declared = resolve_video_layout(natural, bounds);
    let poster_width = (declared.width * media_device_pixel_ratio()).round().max(1.0);
    let poster = (!is_blob).then(|| {
        build_media_proxy_url(&src, MediaProxyOptions { format: Some("webp"), width: Some(poster_width), ..Default::default() })
    });
    let near = use_near_viewport_of(poster.clone().unwrap_or_else(|| source.clone()));
    // `useApiAttachmentSrc` gives the poster its address only when it is near.
    let poster = poster.filter(|_| near.is_near_viewport);
    let mature = use_mature_media(place.nsfw, place.channel_id());
    let has_played = use_state(|| false);
    let probe_armed = use_state(|| false);
    let decoded = use_state(|| None::<(Str, MediaDimensions)>);
    let poster_size = use_state(|| None::<(Str, MediaDimensions)>);
    let loaded_poster = use_state(with!((poster) move || poster.filter(|poster| has_image(poster))));
    let poster_loaded = poster.is_some() && loaded_poster.get() == poster;
    let loads = near.is_near_viewport && !mature.should_blur;
    use_effect((loads, poster_loaded, poster.clone()), with!((poster) move || {
        let poster = poster.filter(|_| loads && !poster_loaded)?;
        let cancel = load_image(&poster.clone(), move || {
            loaded_poster.set(Some(poster.clone()));
            if let Some((width, height)) = image_size(&poster) {
                poster_size.set(Some((poster.clone(), MediaDimensions { width: width.into(), height: height.into() })));
            }
        }, || {});
        Some(Cleanup::new(move || cancel()))
    }));

    let name = title.filter(|title| !title.is_empty());
    let name = name.unwrap_or_else(|| derive_default_name_from_message(&place, &embed_url));
    let favorite = use_media_favorite(&place, name.clone(), None, None);
    let decoded_size = known_for(decoded.get(), Some(&source));
    let dimensions = resolve_video_layout(decoded_size.or(natural), bounds);
    let poster_matches = decoded_size
        .zip(known_for(poster_size.get(), poster.as_ref()))
        .is_none_or(|(video, poster)| !has_different_aspect_ratio(video, poster, 0.05));
    let shown_poster = poster.filter(|_| poster_matches && (loads || poster_loaded));
    let learn_size = use_callback(source.clone(), with!((source) move |size: MediaDimensions| {
        if let Some(size) = normalize(Some(size)) {
            decoded.set(Some((source.clone(), size)));
        }
    }));
    if mature.should_block {
        return Node::default();
    }

    let frame = if fill_container {
        style! { "width" => "100%", "height" => "100%" }
    } else {
        style! {
            "aspect-ratio" => format!("{} / {}", dimensions.width, dimensions.height),
            "width" => rem_from_px(dimensions.width),
            "max-width" => "100%",
        }
    };
    if mature.should_blur {
        let thumb_hash = placeholder.as_ref().and_then(|hash| decode_thumb_hash_data_url(hash));
        return jsx! {
            <div ref={near.node} className={styles::blurContainer} data-flx="channel.embeds.media.embed-video.blur-container">
                <div className={styles::blurContent} style={frame} data-flx="channel.embeds.media.embed-video.blur-content">
                    <div className={styles::blurInner} data-flx="channel.embeds.media.embed-video.blur-inner">
                        {thumb_hash.map(|url| jsx! {
                            <img
                                src={url}
                                alt=""
                                aria-hidden={true}
                                className={styles::blurThumbnail}
                                style={style! { "filter" => "blur(40px)" }}
                                data-flx="channel.embeds.media.embed-video.blur-thumbnail"
                            />
                        })}
                    </div>
                    <MatureMediaBlurOverlay mature={mature} />
                </div>
            </div>
        };
    }

    // The source does not say here that it is a video, so a forum's rule about downloads counts as for pictures.
    let (shows_favorite, shows_download) = media_button_visibility(favorite.can_favorite, &place, MediaKind::Image);
    let menu = MediaMenu {
        place,
        source_channel: around.channel,
        original_src: src.clone(),
        proxy_url: src.clone(),
        kind: MediaKind::Video,
        default_name: name,
        default_alt_text: alt.clone(),
        natural_width: 0.0,
        natural_height: 0.0,
        hide_reply: false,
    };
    let probes = probe_armed.get() && loads && !fill_container && !is_blob && !has_played.get();
    jsx! {
        <MediaContainer
            ref={near.node}
            className={styles::mediaContainer}
            style={frame}
            favorite={shows_favorite.then_some(favorite)}
            onDownloadClick={shows_download.then(|| {
                Callback::new(move |_: MouseEvent| download(src.clone(), MediaKind::Video, None))
            })}
            onContextMenu={move |e: MouseEvent| open_media_menu(&e, &menu)}
            onMouseEnter={move || probe_armed.set(true)}
            rendered={Some(dimensions)}
        >
            {probes.then(|| jsx! {
                <video
                    aria-hidden="true"
                    className={styles::metadataProbe}
                    data-embed-media="true"
                    muted={true}
                    playsInline={true}
                    preload="metadata"
                    src={source.clone()}
                    tabIndex={-1}
                    onLoadedMetadata={with!((learn_size) move |e: AnyEvent| {
                        let video = e.current::<web::HtmlVideoElement>();
                        learn_size.call(MediaDimensions { width: video.video_width().into(), height: video.video_height().into() });
                    })}
                    data-flx="channel.embeds.media.embed-video.metadata-probe"
                >
                    <track kind="captions" data-flx="channel.embeds.media.embed-video.track" />
                </video>
            })}
            <div className={styles::videoPlayerWrapper} data-flx="channel.embeds.media.embed-video.video-player-wrapper">
                <VideoPlayer
                    src={source}
                    poster={shown_poster}
                    placeholder={placeholder}
                    duration={duration}
                    size={Some(dimensions)}
                    fillContainer={fill_container}
                    className={if fill_container { styles::videoPlayerFill } else { styles::videoPlayerBlock }}
                    onInitialPlay={move || has_played.set(true)}
                    onLoadedMetadata={learn_size}
                />
                {(!has_played.get()).then(|| jsx! { <AltTextBadge altText={alt} /> })}
            </div>
        </MediaContainer>
    }
}
