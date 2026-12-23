// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/memes/MemeGridItem.tsx

use super::delete_meme_confirmation::open_delete_meme_confirmation;
use super::media_format::get_file_extension;
use crate::channel::pickers::shared::gif_video_pool::use_gif_video_pool;
use crate::channel::pickers::shared::picker_thumbnail::PickerThumbnail;
use crate::channel::pickers::shared::tile_flow_solver::TileBox;
use crate::channel::pickers::shared::use_pooled_video::{use_pooled_video, PooledVideoOptions};
use base::{time, tr};
use css::{GifPicker as gif_styles, MemesPicker as styles};
use icons::{MusicNoteIcon, PencilSimpleIcon, TrashIcon, Weight};
use shared::messaging::attachment_urls::fresh_when_ready;
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::component_bus::{FavoriteMemeSelect, FAVORITE_MEME_SELECT};
use state::expressions::favorite_meme::FavoriteMeme;
use state::input::keyboard_utils::is_keyboard_activation_key;
use state::messaging::media_proxy_utils::{build_media_proxy_url, build_static_gif_preview_url, MediaProxyOptions};
use std::rc::Rc;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

const VIDEO_HOVER_PREVIEW_DELAY_MS: i32 = 140;

#[component]
pub fn MemeGridItem(meme: Rc<FavoriteMeme>, coords: TileBox, on_close: Option<Callback>, is_focused: bool) -> Node {
    let video_container = use_ref(|| None::<HtmlElement>);
    let hover_timer = use_ref(|| None::<Timer>);
    let is_previewing = use_state(|| false);
    let pool = use_gif_video_pool();
    let is_audio = meme.content_type.starts_with("audio/");
    let is_video = meme.content_type.starts_with("video/");
    let is_gif_image = !is_video && meme.content_type.to_lowercase().contains("gif");
    let is_animated = !is_audio && (is_video || is_gif_image);
    let should_animate = use_should_animate(ShouldAnimateKind::Gif, is_animated, is_previewing.get(), false);
    let shows_preview = is_video && is_previewing.get() && should_animate;
    let meme_url = fresh_when_ready(&meme.url, true).unwrap_or_default();
    let thumbnail_src = if is_gif_image && !should_animate {
        fresh_when_ready(&build_static_gif_preview_url(&meme.url, None, None), true).unwrap_or_default()
    } else {
        meme_url.clone()
    };
    let duration = meme.duration.value().copied().filter(|duration| *duration != 0.0);
    use_pooled_video(PooledVideoOptions {
        src: shows_preview.then(|| meme_url.clone()),
        container: video_container,
        pool,
        playback_start_time: Some(duration.filter(|duration| *duration > 0.0).map_or(0.0, |duration| duration / 2.0)),
    });
    let enter = move |event: PointerEvent| {
        if event.pointer_type() == "mouse" && is_video {
            hover_timer.set(Some(Timer::after(VIDEO_HOVER_PREVIEW_DELAY_MS, move || is_previewing.set(true))));
        }
    };
    let cancel = move || {
        hover_timer.set(None);
        is_previewing.set(false);
    };
    let leave = move |event: PointerEvent| {
        if event.pointer_type() == "mouse" {
            cancel();
        }
    };
    use_effect((), move || move || hover_timer.set(None));
    let choose = with!((meme) move |shift: bool| {
        FAVORITE_MEME_SELECT.dispatch(FavoriteMemeSelect { meme: meme.clone(), auto_send: !shift });
        if let Some(on_close) = on_close.as_ref().filter(|_| !shift) {
            on_close.run();
        }
    });
    let key_down = with!((choose) move |event: KeyboardEvent| {
        if is_keyboard_activation_key(&event.key()) {
            event.prevent_default();
            choose(event.shift_key());
        }
    });
    let edit = with!((meme) move |event: MouseEvent| {
        event.stop_propagation();
        crate::expressions::modals::meme_modals::open_edit_favorite_meme_modal(meme.clone());
    });
    let delete = with!((meme) move |event: MouseEvent| {
        event.stop_propagation();
        open_delete_meme_confirmation(meme.clone());
    });
    let placeholder = meme.placeholder.value().cloned();
    let media = if is_audio {
        jsx! {
            <div className={styles::audioCard} data-flx="channel.pickers.memes.meme-grid-item.audio-card">
                <MusicNoteIcon className={styles::audioIcon} data-flx="channel.pickers.memes.meme-grid-item.audio-icon" />
                <div className={styles::audioMeta} data-flx="channel.pickers.memes.meme-grid-item.audio-meta">
                    {duration.map(|duration| jsx! {
                        <div className={styles::audioDuration} data-flx="channel.pickers.memes.meme-grid-item.audio-duration">
                            {time::duration(duration)}
                        </div>
                    })}
                    <Tooltip text={meme.filename.clone()}>
                        <div className={styles::audioFilename} data-flx="channel.pickers.memes.meme-grid-item.audio-filename">
                            {meme.filename.clone()}
                        </div>
                    </Tooltip>
                    <div className={styles::audioBadge} data-flx="channel.pickers.memes.meme-grid-item.audio-badge">
                        {get_file_extension(&meme.filename, &meme.content_type)}
                    </div>
                </div>
            </div>
        }
    } else if is_video {
        let options = MediaProxyOptions { format: Some("webp".into()), ..Default::default() };
        let poster = if meme_url.is_empty() { meme_url } else { build_media_proxy_url(&meme_url, options) };
        jsx! {
            <div ref={video_container} className={gif_styles::gifVideoContainer}
                data-flx="channel.pickers.memes.meme-grid-item.div--2">
                <PickerThumbnail src={poster} alt="" className={gif_styles::gif} placeholder={placeholder} />
            </div>
        }
    } else {
        jsx! {
            <PickerThumbnail src={thumbnail_src} alt={meme.name.clone()} className={gif_styles::gif} placeholder={placeholder} />
        }
    };
    jsx! {
        <div role="button" tabIndex={0}
            className={cx![gif_styles::gridItem, gif_styles::gridItemGif, (is_focused, gif_styles::gridItemFocused)]}
            onClick={move |event: MouseEvent| choose(event.shift_key())} onKeyDown={key_down} onPointerEnter={enter}
            onPointerLeave={leave} onPointerCancel={move || cancel()} style={coords.style()} data-grid-item={meme.id.to_string()}
            aria-label={tr!("Send saved media {memeName}", memeName = meme.name.clone())}
            data-flx="channel.pickers.memes.meme-grid-item.button.click">
            {meme.is_gifv.then(|| jsx! {
                <div className={styles::gifBadge} aria-hidden="true"
                    data-flx="channel.pickers.memes.meme-grid-item.gif-indicator.gif-badge">"GIF"</div>
            })}
            <div className={gif_styles::gifMediaContainer} data-flx="channel.pickers.memes.meme-grid-item.div">{media}</div>
            <div className={gif_styles::gridItemBackdrop} data-flx="channel.pickers.memes.meme-grid-item.div--3" />
            <div className={gif_styles::hoverActionButtons} data-flx="channel.pickers.memes.meme-grid-item.div--4">
                <Tooltip text={tr!("Edit media")} position={TooltipPosition::Bottom}>
                    <FocusRing offset={Offset::all(-2.0)}>
                        <button type="button" onClick={edit} className={gif_styles::favoriteButton} aria-label={tr!("Edit saved media")}
                            data-flx="channel.pickers.memes.meme-grid-item.button.edit">
                            <PencilSimpleIcon className={gif_styles::favoriteButtonIcon} weight={Weight::Fill}
                                data-flx="channel.pickers.memes.meme-grid-item.pencil-simple-icon" />
                        </button>
                    </FocusRing>
                </Tooltip>
                <Tooltip text={tr!("Delete media")} position={TooltipPosition::Bottom}>
                    <FocusRing offset={Offset::all(-2.0)}>
                        <button type="button" onClick={delete}
                            className={cx![gif_styles::favoriteButton, gif_styles::favoriteButtonDanger]}
                            aria-label={tr!("Delete saved media")} data-flx="channel.pickers.memes.meme-grid-item.button.delete">
                            <TrashIcon className={gif_styles::favoriteButtonIcon} weight={Weight::Fill}
                                data-flx="channel.pickers.memes.meme-grid-item.trash-icon" />
                        </button>
                    </FocusRing>
                </Tooltip>
            </div>
        </div>
    }
}
