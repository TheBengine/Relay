// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/media_player/components/VideoPlayer.tsx, hooks/useHiddenPlaybackGuard.ts
// and VideoPlayerRenderStateMachine.ts. `useVideoDecodability` only wrote to a log.

use super::buttons::{MediaFullscreenButton, MediaPipButton, MediaPlayButton, MediaPlaybackRate, MediaTimeDisplay};
use super::media_progress_bar::MediaProgressBar;
use super::media_vertical_volume_control::MediaVerticalVolumeControl;
use super::seek_utils::{clamp_media_time, go_to, use_media_source_release, SEEK_STEP};
use super::use_controls_visibility::use_controls_visibility;
use super::use_media_fullscreen::{use_media_fullscreen, use_media_pip};
use super::use_media_keyboard::{use_media_keyboard, MediaKey};
use super::use_media_player::{use_media_player, Hold, MediaPlayerOptions};
use super::use_media_progress::use_media_progress;
use super::use_media_volume::media_gain_from_volume_setting;
use super::video_volume::video_volume;
use base::tr;
use css::VideoPlayer as styles;
use icons::{PauseIcon, PlayIcon, Weight};
use ui::accessibility::accessibility;
use ui::theme::rem_from_px;
use ui::utils::dimension_utils::MediaDimensions;
use ui::utils::image_cache_utils::{has_image, load_image};
use ui::utils::thumb_hash::decode_thumb_hash_data_url;
use ui::FocusRing;
use ui_base::motion::{self, AnimatePresence, Ease, Transition};
use ui_base::overlay::PORTAL_HOST;
use ui_base::target;
use ui_base::utils::shared_observers::observe_resize;
use view::prelude::*;
use view::web::{HtmlMediaElement, HtmlVideoElement};

const KEYSHORTCUTS: &str = "Space K J L ArrowLeft ArrowRight ArrowUp ArrowDown M F Home End 0 1 2 3 4 5 6 7 8 9";
const SMALL: f64 = 240.0;
const MEDIUM: f64 = 320.0;
const LARGE: f64 = 400.0;
const VOLUME_STEP: f64 = 0.1;
const AUTOHIDE_MS: i32 = 3000;
const AUTOHIDE_FULLSCREEN_MS: i32 = 1000;
const INDICATOR_MS: i32 = 500;
const SEEK_PREVIEW_EPSILON_SECONDS: f64 = 0.05;

fn focus(element: Option<HtmlElement>) {
    let how = web::FocusOptions::new();
    how.set_prevent_scroll(true);
    if let Some(element) = element {
        let _ = element.focus_with_options(&how);
    }
}

/// The small picture above the bar: the video itself, moved to the time under the pointer.
#[component]
fn VideoSeekPreviewThumbnail(src: Str, poster: Option<Str>, time: f64) -> Node {
    let video = use_ref(|| None::<HtmlMediaElement>);
    use_media_source_release(video);
    let seek = move |time: f64| {
        let Some(video) = video.get().filter(|video| video.ready_state() >= HtmlMediaElement::HAVE_METADATA) else { return };
        let time = clamp_media_time(time, video.duration());
        if (video.current_time() - time).abs() > SEEK_PREVIEW_EPSILON_SECONDS {
            video.set_current_time(time);
        }
    };
    use_effect(time, move || seek(time));
    jsx! {
        <video
            ref={video}
            className={styles::seekPreviewVideo}
            src={src}
            poster={poster}
            preload="metadata"
            muted={true}
            playsInline={true}
            disablePictureInPicture={true}
            onLoadedMetadata={move || seek(time)}
            data-flx="voice.media-player.video-player.seek-preview-video"
        >
            <track kind="captions" data-flx="voice.media-player.video-player.seek-preview-track" />
        </video>
    }
}

/// Whether the picture that stands before the video is loaded.
fn use_poster_loaded(poster: Option<Str>) -> bool {
    let loaded = use_state(with!((poster) move || poster.filter(|poster| has_image(poster))));
    let is_loaded = poster.is_some() && loaded.get() == poster;
    use_effect((is_loaded, poster.clone()), move || {
        let poster = poster.filter(|_| !is_loaded)?;
        if has_image(&poster) {
            loaded.set(Some(poster));
            return None;
        }
        let cancel = load_image(&poster.clone(), move || loaded.set(Some(poster.clone())), || {});
        Some(Cleanup::new(move || cancel()))
    });
    is_loaded
}

/// The volume while it is being pulled; only when the slider is let go the others hear of it.
#[derive(Clone, Copy)]
struct DraftVolume(State<Option<f64>>);
impl DraftVolume {
    fn change(self, volume: f64) {
        self.0.set(Some(volume.clamp(0.0, 1.0)));
    }
    fn commit(self) {
        if let Some(volume) = rx::untracked(|| self.0.get()) {
            self.0.set(None);
            video_volume().set_volume(volume);
            video_volume().set_muted(volume == 0.0);
        }
    }
    fn toggle_mute(self) {
        self.0.set(None);
        video_volume().toggle_mute();
    }
}

#[component]
pub fn VideoPlayer(
    src: Str,
    poster: Option<Str>,
    placeholder: Option<Str>,
    duration: Option<f64>,
    initial_time: Option<f64>,
    size: Option<MediaDimensions>,
    auto_play: bool,
    looped: bool,
    fill_container: bool,
    on_initial_play: Option<Callback>,
    /// The size that the video itself has.
    on_loaded_metadata: Option<Callback<MediaDimensions>>,
    on_ended: Option<Callback>,
    class_name: Option<Str>,
    #[default(Style::new())] style: Style,
) -> Node {
    let container = use_ref(|| None::<HtmlElement>);
    let played = use_state(|| auto_play);
    let has_played = played.get();
    let width = use_state(|| size.map_or(LARGE + 1.0, |size| size.width));
    let interacting = use_state(|| false);
    let indicator = use_state(|| None::<bool>);
    let seek_hold = use_state(|| false);
    let wants_metadata = use_state(|| false);
    let has_applied_initial_time = use_ref(|| false);
    let paused_before_double_click = use_ref(|| None::<bool>);
    let shows_thumbnails = accessibility().show_video_seek_preview_thumbnails();
    let reduced_motion = accessibility().use_reduced_motion();
    let seconds = if reduced_motion { 0.0 } else { 0.2 };
    let poster_loaded = use_poster_loaded(poster.clone());
    let thumb_hash = use_memo(placeholder.clone(), || placeholder.as_ref().and_then(|hash| decode_thumb_hash_data_url(hash)));

    let player = use_media_player(MediaPlayerOptions {
        kind: "video",
        auto_play,
        looped,
        on_play: Some(Callback::new(move |()| seek_hold.set(false))),
        on_ended,
        on_loaded_metadata: Some(Callback::new(move |media: HtmlMediaElement| {
            if let Some(time) = initial_time.filter(|_| !has_applied_initial_time.replace(true)) {
                go_to(&media, clamp_media_time(time, media.duration()));
            }
            let Some(video) = media.dyn_ref::<HtmlVideoElement>() else { return };
            let size = MediaDimensions { width: video.video_width().into(), height: video.video_height().into() };
            if let Some(told) = on_loaded_metadata.as_ref().filter(|_| size.width > 0.0 && size.height > 0.0) {
                told.call(size);
            }
        })),
    });
    let media = player.media;
    let state = player.state();
    let shows_playing = state.is_playing || seek_hold.get();

    // `useHiddenPlaybackGuard`: what is started while the window is hidden waits until it is seen.
    use_effect((), move || {
        let video = media.get()?;
        let hold = with!((video) move || {
            let small_window = js_sys::Reflect::get(&dom::document(), &"pictureInPictureElement".into());
            if dom::document().hidden() && !small_window.is_ok_and(|shown| shown == *video.unchecked_ref::<JsValue>()) {
                player.pause(Hold::HiddenDocument);
            }
        });
        let listeners = (
            Listener::new(&video, "play", with!((hold) move |_: web::Event| hold())),
            Listener::new(&dom::document(), "visibilitychange", move |_: web::Event| {
                if !dom::document().hidden() {
                    player.resume_hold(Hold::HiddenDocument);
                }
            }),
        );
        if !video.paused() {
            hold();
        }
        Some(Cleanup::new(move || drop(listeners)))
    });

    let progress = use_media_progress(media, duration);
    let duration = progress.duration();
    let preview_active = use_state(|| false);
    let preview_at = use_state(|| None::<f64>);
    let draft = DraftVolume(use_state(|| None));
    let drafted = draft.0.get();
    let volume = drafted.unwrap_or_else(|| video_volume().volume());
    let is_muted = drafted.map_or_else(|| video_volume().is_muted(), |volume| volume == 0.0);
    use_effect((volume, is_muted), move || {
        if let Some(media) = media.get() {
            media.set_volume(media_gain_from_volume_setting(volume));
            media.set_muted(is_muted);
        }
    });
    use_effect(drafted.is_some(), move || {
        drafted.is_some().then(|| {
            let listeners = ["pointerup", "pointercancel", "keyup", "blur"]
                .map(|kind| Listener::new(&dom::window(), kind, move |_: web::Event| draft.commit()));
            Cleanup::new(move || drop(listeners))
        })
    });
    use_effect((), move || move || draft.commit());

    let (is_fullscreen, supports_fullscreen, toggle_fullscreen) = use_media_fullscreen(container);
    let (is_pip, supports_pip, toggle_pip) = use_media_pip(media);
    let autohide = if is_fullscreen { AUTOHIDE_FULLSCREEN_MS } else { AUTOHIDE_MS };
    let controls = use_controls_visibility(autohide, state.is_playing, interacting.get());
    let source = (has_played || wants_metadata.get()).then(|| src.clone());
    let preload = match (has_played, wants_metadata.get()) {
        (true, _) => None,
        (_, true) => Some("metadata"),
        _ => Some("none"),
    };

    let was_playing = use_ref(|| None::<bool>);
    use_effect((shows_playing, has_played), move || {
        let changed = was_playing.replace(Some(shows_playing)).is_some_and(|was| was != shows_playing);
        (changed && has_played && !dom::document().hidden()).then(|| {
            indicator.set(Some(shows_playing));
            Timer::after(INDICATOR_MS, move || indicator.set(None))
        })
    });
    use_media_keyboard(container, is_fullscreen, with!((toggle_fullscreen) move |key| match key {
        MediaKey::TogglePlay => player.toggle(),
        MediaKey::SeekBackward => player.seek_relative(-SEEK_STEP),
        MediaKey::SeekForward => player.seek_relative(SEEK_STEP),
        MediaKey::VolumeUp | MediaKey::VolumeDown => {
            draft.change(volume + if key == MediaKey::VolumeUp { VOLUME_STEP } else { -VOLUME_STEP });
            draft.commit();
        }
        MediaKey::ToggleMute => draft.toggle_mute(),
        MediaKey::ToggleFullscreen => toggle_fullscreen.run(),
        MediaKey::SeekPercentage(at) => progress.seek_to_percentage(at),
    }));

    let inherited_host = use_context(&PORTAL_HOST);
    let fullscreen_root = use_state(|| None::<HtmlElement>);
    use_layout_effect(is_fullscreen, move || fullscreen_root.set(container.get().filter(|_| is_fullscreen)));
    use_effect(is_fullscreen, move || {
        is_fullscreen.then(|| {
            let before = dom::document().active_element().and_then(|before| before.dyn_into::<HtmlElement>().ok());
            let timer = Timer::after(0, move || focus(container.get()));
            Cleanup::new(move || {
                drop(timer);
                focus(before.filter(|before| dom::document().contains(Some(before))));
            })
        })
    });
    use_effect((), move || {
        let container = container.get()?;
        width.set(f64::from(container.offset_width()));
        let observed = observe_resize(&container, move |entry| width.set(entry.content_rect().width()));
        Some(Cleanup::new(move || drop(observed)))
    });
    let has_auto_played = use_ref(|| auto_play);
    use_effect(has_played, move || {
        (has_played && !has_auto_played.replace(true)).then(|| Timer::after(0, move || player.play()))
    });

    let on_seek_preview = move |at: f64| {
        preview_at.set(shows_thumbnails.then_some(at));
        progress.seek_to_percentage(at);
    };
    let on_seek_start = move || {
        if media.get().is_some_and(|media| !media.paused() && !media.ended()) {
            seek_hold.set(true);
            player.pause(Hold::Seek);
        }
        interacting.set(true);
        preview_active.set(shows_thumbnails);
        progress.start_seeking();
    };
    let on_seek_end = move || {
        interacting.set(false);
        preview_active.set(false);
        preview_at.set(None);
        progress.end_seeking();
        let is_at_end = media.get().is_some_and(|media| {
            let duration = media.duration();
            duration.is_finite() && duration > 0.0 && media.current_time() >= duration
        });
        if is_at_end {
            player.release_hold(Hold::Seek);
            seek_hold.set(false);
        } else if !player.resume_hold(Hold::Seek) {
            seek_hold.set(false);
        }
    };
    let on_video_click = move |e: MouseEvent| {
        focus(container.get());
        if e.detail() > 1 {
            e.prevent_default();
            e.stop_propagation();
            return;
        }
        paused_before_double_click.set(Some(media.get().map_or(state.is_paused, |media| media.paused())));
        player.toggle();
    };
    let on_video_double_click = with!((toggle_fullscreen) move |e: MouseEvent| {
        if !supports_fullscreen {
            return;
        }
        e.prevent_default();
        e.stop_propagation();
        if let Some((was_paused, media)) = paused_before_double_click.take().zip(media.get()) {
            if was_paused && !media.paused() {
                let _ = media.pause();
            } else if !was_paused && media.paused() {
                player.play();
            }
        }
        focus(container.get());
        toggle_fullscreen.run();
    });

    let is_small = width.get() < SMALL;
    let ratio = match size.filter(|size| size.width > 0.0 && size.height > 0.0) {
        Some(size) => format!("{} / {}", size.width, size.height),
        None => "16 / 9".to_owned(),
    };
    let frame = style.merge(style! { "aspect-ratio" => (!fill_container).then_some(ratio) });
    let is_shown = |scale: f64| {
        let (opacity, scale) = if reduced_motion { (1.0, 1.0) } else { (0.0, scale) };
        target! { "opacity" => opacity, "scale" => scale, "x" => "-50%", "y" => "-50%" }
    };
    let below = if reduced_motion { "0%" } else { "100%" };
    let content = jsx! {
        <FocusRing offset={-2.0}>
            <div
                ref={container}
                className={cx![
                    styles::container,
                    (fill_container, styles::fillContainer),
                    (is_fullscreen, styles::fullscreen),
                    class_name
                ]}
                style={frame}
                role="group"
                aria-label={tr!("Video")}
                aria-keyshortcuts={KEYSHORTCUTS}
                tabIndex={-1}
                data-media-fullscreen-root="true"
                onFocusCapture={with!((controls) move || {
                    wants_metadata.set(true);
                    controls.show.run();
                })}
                onPointerEnter={move || wants_metadata.set(true)}
                data-flx="voice.media-player.video-player.container"
                onMouseMove={controls.on_mouse_move}
                onMouseEnter={controls.on_mouse_enter}
                onMouseLeave={controls.on_mouse_leave}
            >
                <video
                    ref={media}
                    className={cx![styles::video, (!has_played, styles::videoHidden)]}
                    src={source}
                    preload={preload}
                    crossOrigin="anonymous"
                    playsInline={true}
                    data-embed-media="true"
                    onClick={on_video_click}
                    onDoubleClick={on_video_double_click}
                    data-flx="voice.media-player.video-player.video"
                >
                    <track kind="captions" data-flx="voice.media-player.video-player.track" />
                </video>
                {(!has_played).then(|| jsx! {
                    <FocusRing offset={-2.0}>
                        <button
                            type="button"
                            className={styles::posterOverlay}
                            onClick={move || {
                                focus(container.get());
                                played.set(true);
                                if let Some(told) = &on_initial_play {
                                    told.run();
                                }
                            }}
                            aria-label={tr!("Play video")}
                            data-flx="voice.media-player.video-player.poster-overlay.poster-click.button"
                        >
                            <AnimatePresence>
                                {thumb_hash.filter(|_| !poster_loaded).map(|url| jsx! {
                                    <motion::Img
                                        key="thumbhash"
                                        initial={target! { "opacity" => 1 }}
                                        exit={target! { "opacity" => if reduced_motion { 1.0 } else { 0.0 } }}
                                        transition={Transition::tween(seconds)}
                                        src={url}
                                        alt=""
                                        aria-hidden={true}
                                        className={styles::thumbHashPlaceholder}
                                        data-flx="voice.media-player.video-player.thumb-hash-placeholder"
                                    />
                                })}
                            </AnimatePresence>
                            {poster.clone().filter(|_| poster_loaded).map(|poster| jsx! {
                                <img
                                    src={poster}
                                    alt=""
                                    className={styles::posterImage}
                                    data-flx="voice.media-player.video-player.poster-image"
                                />
                            })}
                            <span
                                className={styles::playOverlayButton}
                                aria-hidden="true"
                                data-flx="voice.media-player.video-player.play-overlay-button"
                            >
                                <PlayIcon
                                    size={rem_from_px(24.0)}
                                    weight={Weight::Fill}
                                    data-flx="voice.media-player.video-player.play-icon"
                                />
                            </span>
                        </button>
                    </FocusRing>
                })}
                <AnimatePresence>
                    {indicator.get().map(|plays| jsx! {
                        <motion::Div
                            className={styles::playPauseIndicator}
                            initial={is_shown(0.5)}
                            animate={target! { "opacity" => 1, "scale" => 1, "x" => "-50%", "y" => "-50%" }}
                            exit={is_shown(1.2)}
                            transition={Transition::tween(seconds)}
                            data-flx="voice.media-player.video-player.play-pause-indicator"
                        >
                            {if plays {
                                jsx! {
                                    <PlayIcon
                                        size={rem_from_px(24.0)}
                                        weight={Weight::Fill}
                                        data-flx="voice.media-player.video-player.play-icon--2"
                                    />
                                }
                            } else {
                                jsx! {
                                    <PauseIcon
                                        size={rem_from_px(24.0)}
                                        weight={Weight::Fill}
                                        data-flx="voice.media-player.video-player.pause-icon"
                                    />
                                }
                            }}
                        </motion::Div>
                    })}
                </AnimatePresence>
                <AnimatePresence>
                    {has_played.then(|| jsx! {
                        <motion::Div
                            className={styles::controlsOverlay}
                            initial={target! { "y" => below }}
                            animate={target! { "y" => if controls.visible { "0%" } else { "100%" } }}
                            exit={target! { "y" => below }}
                            transition={Transition::tween(seconds).ease(Ease::EaseOut)}
                            data-flx="voice.media-player.video-player.controls-overlay"
                        >
                            <MediaProgressBar
                                progress={progress.progress()}
                                buffered={progress.buffered()}
                                currentTime={progress.current_time()}
                                duration={duration}
                                media={media}
                                isPlaying={state.is_playing}
                                onSeek={move |at: f64| progress.seek_to_percentage(at)}
                                onSeekPreview={on_seek_preview}
                                onSeekStart={on_seek_start}
                                onSeekEnd={on_seek_end}
                                onSeekHover={move |at: f64| if shows_thumbnails { preview_at.set(Some(at)) }}
                                onSeekHoverEnd={move || if !preview_active.get() { preview_at.set(None) }}
                                previewThumbnail={preview_at.get().filter(|_| shows_thumbnails && duration > 0.0).map(|at| jsx! {
                                    <VideoSeekPreviewThumbnail src={src} poster={poster} time={at / 100.0 * duration} />
                                }).into_node()}
                                previewThumbnailWidth={Some((width.get() * 0.48).clamp(88.0, 144.0).round())}
                                previewPortalRoot={fullscreen_root.get()}
                                className={styles::progressBar}
                                compact={true}
                            />
                            <div className={styles::controlsRow} data-flx="voice.media-player.video-player.controls-row">
                                <div className={styles::controlsLeft} data-flx="voice.media-player.video-player.controls-left">
                                    <MediaPlayButton isPlaying={shows_playing} onToggle={move || player.toggle()} />
                                    <MediaVerticalVolumeControl
                                        volume={volume}
                                        isMuted={is_muted}
                                        onVolumeChange={move |to: f64| draft.change(to)}
                                        onToggleMute={move || draft.toggle_mute()}
                                    />
                                    {(!is_small).then(|| jsx! {
                                        <MediaTimeDisplay currentTime={progress.current_time() as u64} duration={duration.ceil() as u64} />
                                    })}
                                </div>
                                <div className={styles::controlsCenter} data-flx="voice.media-player.video-player.controls-center" />
                                <div className={styles::controlsRight} data-flx="voice.media-player.video-player.controls-right">
                                    {(!is_small).then(|| jsx! {
                                        <MediaPlaybackRate
                                            rate={state.playback_rate}
                                            onRateChange={move |rate: f64| player.set_playback_rate(rate)}
                                            small={true}
                                        />
                                    })}
                                    {(width.get() >= MEDIUM && supports_pip).then(|| jsx! {
                                        <MediaPipButton isPip={is_pip} onToggle={toggle_pip} />
                                    })}
                                    {supports_fullscreen.then(|| jsx! {
                                        <MediaFullscreenButton isFullscreen={is_fullscreen} onToggle={toggle_fullscreen} />
                                    })}
                                </div>
                            </div>
                        </motion::Div>
                    })}
                </AnimatePresence>
            </div>
        </FocusRing>
    };
    let host = fullscreen_root.get().map(Some).or(inherited_host);
    PORTAL_HOST.provide(host, content)
}
