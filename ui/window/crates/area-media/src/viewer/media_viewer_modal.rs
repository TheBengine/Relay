// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/MediaViewerModal.tsx and MediaViewerPortal.ts

use super::media_controls::MediaActions;
use super::media_modal::MediaModal;
use super::render_ready_image::RenderReadyImage;
use super::thumbnails::MediaThumbnail;
use crate::media::hooks::{open_external_url_with_warning, use_media_favorite};
use crate::media::media_clipboard::{copy_media_link_to_clipboard, copy_media_to_clipboard};
use crate::media::media_menu::{open_media_menu, MediaMenu};
use crate::media::media_viewer::{media_viewer, OpenedMedia};
use crate::messaging::file_download_utils::{download, is_media_download_hidden, is_relay_media_url};
use crate::messaging::media_dimension_config::format_file_size;
use crate::messaging::media_viewer_item_utils::*;
use crate::messaging::names::derive_default_name_from_message;
use crate::place::MediaPlace;
use crate::player::audio_player::AudioPlayer;
use crate::player::video_player::VideoPlayer;
use base::tr;
use css::MediaViewerModal as styles;
use state::messaging::media_proxy_utils::{build_static_gif_preview_url, snap_media_proxy_image_size};
use state::messaging::message_commands;
use state::slots::{self, FavoriteGifMedia, MessageForward, OpenChannel};
use state::Message;
use std::rc::Rc;
use ui::state::{layer_manager, LayerType};
use ui::utils::dimension_utils::MediaDimensions;
use ui::utils::image_cache_utils::pin_image;
use ui_base::overlay::PORTAL_HOST;
use view::portal;
use view::prelude::*;
use web::HtmlElement;

const MEDIA_VIEWER_PORTAL_ROOT_ID: &str = "media-viewer-portal-root";
const MEDIA_VIEWER_THUMBNAIL_SIZE: f64 = 44.0;
const LAYER: Str = Str::Static("media-viewer");

fn portal_root() -> Option<HtmlElement> {
    let document = dom::document();
    let root = document.get_element_by_id(MEDIA_VIEWER_PORTAL_ROOT_ID).and_then(|root| root.dyn_into().ok());
    root.or_else(|| document.body())
}

/// The pictures before and after, so that they are there when they are asked for.
fn adjacent_urls(items: &[MediaViewerItem], current: usize) -> Vec<Str> {
    let count = items.len();
    let beside = match count {
        0 | 1 => vec![],
        2 => vec![(current + 1) % count],
        _ => vec![(current + count - 1) % count, (current + 1) % count],
    };
    let items = beside.into_iter().filter_map(|at| items.get(at));
    items.filter(|item| is_viewer_image_item(item) && !item.src.starts_with("blob:")).map(build_viewer_media_url).collect()
}

fn name_in_address(item: &MediaViewerItem) -> Option<Str> {
    let last = item.original_src.rsplit('/').next()?.split('?').next()?;
    (!last.is_empty()).then(|| last.to_owned().into())
}

fn thumbnails_of(items: &[MediaViewerItem]) -> Rc<[MediaThumbnail]> {
    let size = Some(f64::from(snap_media_proxy_image_size(MEDIA_VIEWER_THUMBNAIL_SIZE, false)));
    let one = |(index, item): (usize, &MediaViewerItem)| {
        let name = item.filename.clone().filter(|name| !name.is_empty()).or_else(|| name_in_address(item));
        let is_image = matches!(item.kind, MediaKind::Image | MediaKind::Gif) || item.animated;
        MediaThumbnail {
            src: if is_image && !item.src.starts_with("blob:") {
                build_static_gif_preview_url(&item.src, size, size)
            } else {
                item.src.clone()
            },
            alt: name.unwrap_or_else(|| tr!("Attachment {index1}", index1 = index + 1)),
            kind: item.kind,
        }
    };
    items.iter().enumerate().map(one).collect()
}

fn title_of(item: &MediaViewerItem) -> Str {
    match item.kind {
        MediaKind::Image if item.animated => tr!("Animated image preview"),
        MediaKind::Image => tr!("Image preview"),
        MediaKind::Gif | MediaKind::Gifv => tr!("GIF preview"),
        MediaKind::Video => tr!("Video preview"),
        MediaKind::Audio => tr!("Audio preview"),
        MediaKind::File => tr!("Media preview"),
    }
}

fn media_of(item: &MediaViewerItem, file_name: &Str) -> Node {
    let (width, height) = (item.natural_width, item.natural_height);
    let is_known = width > 0.0 && height > 0.0;
    match item.kind {
        MediaKind::Gifv if is_gifv_rendered_as_image(item) => jsx! {
            <RenderReadyImage src={build_viewer_media_url(item)} alt={tr!("Animated GIF")} className={styles::gifvImage}
                style={style! { "object-fit" => "contain" }} draggable={false}
                data-flx="messaging.media-viewer-modal.render-media.gifv-image" />
        },
        MediaKind::Gifv => jsx! {
            <video key={item.src.clone()} src={item.src.clone()} className={styles::gifvVideo}
                style={style! { "object-fit" => "contain" }} autoPlay loop muted playsInline controls={false}
                aria-label={tr!("Animated video")} data-flx="messaging.media-viewer-modal.render-media.gifv-video">
                <track kind="captions" data-flx="messaging.media-viewer-modal.render-media.track" />
            </video>
        },
        MediaKind::Video => {
            let size = is_known.then_some(MediaDimensions { width, height });
            let ratio = if is_known { (width, height) } else { (16.0, 9.0) };
            let box_style = style! {
                "--video-natural-width" => if is_known { px(width) } else { px(960.0) },
                "--video-aspect-ratio" => ratio.0 / ratio.1,
                "aspect-ratio" => format!("{} / {}", ratio.0, ratio.1),
            };
            jsx! {
                <div className={styles::videoPlayerContainer} style={box_style}
                    data-flx="messaging.media-viewer-modal.render-media.video-player-container">
                    <VideoPlayer src={item.src.clone()} size={size} duration={item.duration} initialTime={item.initial_time}
                        autoPlay fillContainer className={styles::videoPlayer} />
                </div>
            }
        }
        MediaKind::Audio => jsx! {
            <div className={styles::mediaContainer} data-flx="messaging.media-viewer-modal.render-media.media-container">
                <div className={styles::audioPlayerContainer} data-flx="messaging.media-viewer-modal.render-media.audio-player-container">
                    <AudioPlayer src={item.src.clone()} title={Some(file_name.clone())} duration={item.duration} autoPlay
                        className={styles::audioPlayer} />
                </div>
            </div>
        },
        _ => {
            let alt = match item.kind {
                MediaKind::Gif => tr!("Animated GIF"),
                _ if item.animated => tr!("Animated image"),
                _ => tr!("Image"),
            };
            let fitted = style! {
                "width" => "auto",
                "height" => "auto",
                "max-width" => format!("min(var(--media-fit-max-width, 100%), {width}px)"),
                "max-height" => format!("min(var(--media-fit-max-height, 100%), {height}px)"),
                "aspect-ratio" => format!("{width}/{height}"),
                "object-fit" => "contain",
            };
            jsx! {
                <RenderReadyImage src={build_viewer_media_url(item)} alt={alt} width={width} height={height}
                    className={styles::image} style={fitted} draggable={false}
                    data-flx="messaging.media-viewer-modal.render-media.image" />
            }
        }
    }
}

fn delete_message(message: &Rc<Message>, bypass_confirm: bool) {
    if bypass_confirm {
        message_commands::remove(message.channel_id, message.id);
    } else {
        message_commands::show_delete_confirmation(message, None, true);
    }
}

#[component]
pub fn MediaViewerModal() -> Node {
    let (opened, at) = (media_viewer().opened(), media_viewer().current_index());
    let Some(opened) = opened.filter(|opened| at < opened.items.len()) else { return Node::Empty };
    jsx! { <Opened opened={opened} at={at} /> }
}

#[component]
fn Opened(opened: OpenedMedia, at: usize) -> Node {
    let OpenedMedia { items, source, .. } = opened;
    let item = items[at].clone();
    let message = source.message.clone();
    use_effect((), || {
        layer_manager().add_layer(LayerType::Modal, LAYER, Some(Callback::new(|()| media_viewer().close())), None);
        || layer_manager().remove_layer(LayerType::Modal, &LAYER)
    });
    let adjacent = adjacent_urls(&items, at);
    use_effect(adjacent.clone(), move || {
        let pinned: Vec<_> = adjacent.iter().map(|url| pin_image(url)).collect();
        move || pinned.into_iter().for_each(|unpin| unpin())
    });
    let thumbnails = use_memo(items.clone(), || thumbnails_of(&items));
    let place = MediaPlace {
        message: message.clone(),
        attachment_id: item.attachment_id,
        embed_index: item.embed_index,
        content_hash: item.content_hash.clone(),
        on_delete: message.clone().map(|message| Callback::new(move |bypass: bool| delete_message(&message, bypass))),
        ..MediaPlace::default()
    };
    let name = rx::untracked(|| derive_default_name_from_message(&place, &item.original_src));
    let gif = matches!(item.kind, MediaKind::Gif | MediaKind::Gifv).then(|| FavoriteGifMedia {
        url: item.original_src.clone(),
        proxy_url: item.src.clone(),
        width: item.natural_width,
        height: item.natural_height,
    });
    let favorite = use_media_favorite(&place, name.clone(), None, gif);
    let Some(root) = portal_root() else { return Node::Empty };

    let close = || media_viewer().close();
    let hides_download = is_media_download_hidden(place.channel_id(), item.kind);
    // A file in Relay is only readable in this window, so it has no link.
    let relay_media = is_relay_media_url(&item.original_src);
    let source_channel = source.source_channel.clone();
    let abilities = message.as_ref().filter(|_| slots::MESSAGE_ABILITIES.is_filled());
    let abilities = abilities.map(|message| rx::untracked(|| slots::MESSAGE_ABILITIES.call((message.clone(), source_channel.clone()))));
    let abilities = abilities.unwrap_or_default();
    let has_selection = item.attachment_id.is_some() || item.embed_index.is_some();
    let about = message.clone().map(|message| (message, source_channel.clone()));
    let actions = MediaActions {
        is_favorited: favorite.is_favorited,
        on_favorite: (message.is_some() && !matches!(item.kind, MediaKind::Audio | MediaKind::File))
            .then(|| favorite.flip.clone()),
        on_download: (!hides_download).then(|| with!((item) Callback::new(move |()| {
            let is_proxied = item.src != item.original_src;
            let src = if is_proxied { get_base_proxy_url(&item.src) } else { item.original_src.clone() };
            download(src, item.kind, None);
        }))),
        on_open_in_browser: (!hides_download && !relay_media)
            .then(|| with!((item) Callback::new(move |()| open_external_url_with_warning(&item.original_src)))),
        on_copy_link: (!hides_download && !relay_media)
            .then(|| with!((item) Callback::new(move |()| view::spawn(copy_media_link_to_clipboard(item.original_src.clone()))))),
        on_copy_media: (!hides_download && (!relay_media || item.kind == MediaKind::Image)).then(|| with!((item) Callback::new(move |()| {
            view::spawn(copy_media_to_clipboard(item.original_src.clone(), item.src.clone(), item.kind));
        }))),
        on_reply: about.clone().filter(|_| source.source_post.is_none() && abilities.can_reply).map(|about| Callback::new(move |()| {
            close();
            slots::REPLY_TO_MESSAGE.call(about.clone());
        })),
        on_forward: about.filter(|_| abilities.can_forward && has_selection).map(|(message, source_channel)| {
            let selection = item.attachment_id.map_or((Vec::new(), item.embed_index.into_iter().collect()), |id| (vec![id], Vec::new()));
            Callback::new(move |()| slots::FORWARD_MESSAGE.call(MessageForward {
                message: message.clone(),
                source_channel: source_channel.clone(),
                attachment_ids: selection.0.clone(),
                embed_indices: selection.1.clone(),
                on_success: Some(Callback::new(|goes_there: bool| if goes_there {
                    media_viewer().close();
                })),
            }))
        }),
        on_view_post: source.source_post.clone().map(|post| Callback::new(move |()| {
            close();
            slots::OPEN_CHANNEL.call(OpenChannel { channel: post.id, message: None, back: (None, None), mention: false, shift: false });
        })),
    };
    let menu = MediaMenu {
        place,
        source_channel,
        original_src: item.original_src.clone(),
        proxy_url: item.src.clone(),
        kind: item.kind,
        default_name: name,
        default_alt_text: None,
        natural_width: item.natural_width,
        natural_height: item.natural_height,
        hide_reply: source.source_post.is_some(),
    };
    let file_name = item.filename.clone().filter(|name| !name.is_empty()).or_else(|| name_in_address(&item));
    let file_name = file_name.unwrap_or_else(|| "media".into());
    let dimensions = (item.natural_width > 0.0 && item.natural_height > 0.0)
        .then(|| Str::from(format!("{}×{}", item.natural_width, item.natural_height)));
    let size = item.file_size.map(|size| Str::from(format_file_size(size)));
    let info: Vec<Str> = [Some(file_name.clone()), dimensions, size].into_iter().flatten().collect();
    let title = title_of(&item);
    let modal = jsx! {
        <MediaModal
            title={title.clone()}
            info={info}
            actions={actions}
            enablePanZoom={matches!(item.kind, MediaKind::Image | MediaKind::Gif | MediaKind::Gifv)}
            currentIndex={at}
            thumbnails={thumbnails}
        >
            <div
                className={styles::mediaContextMenuWrapper}
                onContextMenu={move |e: MouseEvent| open_media_menu(&e, &menu)}
                role="region"
                aria-label={title}
                data-flx="messaging.media-viewer-modal.media-viewer-modal-component.media-context-menu-wrapper"
            >
                {media_of(&item, &file_name)}
            </div>
        </MediaModal>
    };
    portal(PORTAL_HOST.provide(Some(Some(root.clone())), modal), &root)
}
