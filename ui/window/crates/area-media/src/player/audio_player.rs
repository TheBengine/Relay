// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/media_player/components/AudioPlayer.tsx: the one of the media viewer

use super::buttons::MediaPlaybackRate;
use super::inline_audio_player::use_pending_play;
use super::media_progress_bar::MediaProgressBar;
use super::media_volume_control::MediaVolumeControl;
use super::seek_utils::SEEK_STEP;
use super::use_media_player::{use_metadata_preload, use_media_player, MediaPlayerOptions};
use super::use_media_progress::use_media_progress;
use super::use_media_volume::use_media_volume;
use base::time::duration as format_duration;
use base::tr;
use css::AudioPlayer as styles;
use icons::{ClockClockwiseIcon, ClockCounterClockwiseIcon, PauseIcon, PlayIcon, Weight};
use ui::{FocusRing, Tooltip, TooltipPosition};
use view::prelude::*;

#[component]
pub fn AudioPlayer(src: Str, title: Option<Str>, duration: Option<f64>, auto_play: bool, class_name: Option<Str>) -> Node {
    let started = use_state(|| auto_play);
    let has_started = started.get();
    let time_before = use_state(|| 0.0);
    let pending_seek = use_ref(|| None::<f64>);
    let player = use_media_player(MediaPlayerOptions {
        kind: "audio",
        auto_play,
        looped: false,
        on_play: None,
        on_ended: None,
        on_loaded_metadata: None,
    });
    let state = player.state();
    let progress = use_media_progress(player.media, duration);
    let volume = use_media_volume(player.media);
    let (escalate, source, preload) = use_metadata_preload(src, has_started);
    let pending = use_pending_play(player, has_started, source.clone());
    use_effect(has_started, move || {
        let media = player.media.get().filter(|_| has_started && pending_seek.get().is_some())?;
        let heard = media.clone();
        let apply = move || {
            let length = heard.duration();
            if let Some(percentage) = pending_seek.get().filter(|_| length.is_finite() && length > 0.0) {
                let time = percentage / 100.0 * length;
                heard.set_current_time(time);
                time_before.set(time);
                pending_seek.set(None);
            }
        };
        apply();
        let listeners = ["loadedmetadata", "durationchange"].map(|kind| {
            Listener::new(&media, kind, with!((apply) move |_: web::Event| apply()))
        });
        Some(Cleanup::new(move || drop(listeners)))
    });
    let known = progress.duration();
    let is_ready = has_started && known > 0.0;
    let told = duration.filter(|duration| *duration > 0.0);
    // Before it has started only the time is remembered.
    let before = move |time: f64| {
        if let Some(told) = told {
            time_before.set(time);
            pending_seek.set(Some(time / told * 100.0));
        }
    };
    let step = move |by: f64| move |e: MouseEvent| {
        e.prevent_default();
        e.stop_propagation();
        if is_ready {
            player.seek_relative(by);
        } else {
            before((time_before.get() + by).clamp(0.0, told.unwrap_or(0.0)));
        }
    };
    let play = move |e: MouseEvent| {
        e.prevent_default();
        e.stop_propagation();
        pending.set(!has_started);
        if has_started {
            player.toggle();
        } else {
            started.set(true);
        }
    };
    let shown_duration = if known > 0.0 { known } else { duration.unwrap_or(0.0) };
    let (shown_time, shown_progress) = match told.filter(|_| !has_started) {
        Some(told) => (time_before.get(), time_before.get() / told * 100.0),
        None => (progress.current_time(), progress.progress()),
    };
    let seek_button = |label: Str, by: f64| {
        let icon = if by < 0.0 {
            jsx! {
                <ClockCounterClockwiseIcon
                    size={20}
                    weight={Weight::Bold}
                    data-flx="voice.media-player.audio-player.clock-counter-clockwise-icon"
                />
            }
        } else {
            jsx! { <ClockClockwiseIcon size={20} weight={Weight::Bold} data-flx="voice.media-player.audio-player.clock-clockwise-icon" /> }
        };
        let way = if by < 0.0 { "backward" } else { "forward" };
        jsx! {
            <Tooltip text={label.clone()} position={TooltipPosition::Top} openOnMountHover={false}>
                <FocusRing offset={-2.0}>
                    <button
                        type="button"
                        onClick={step(by)}
                        className={styles::seekButton}
                        aria-label={label}
                        data-flx={format!("voice.media-player.audio-player.seek-button.seek-{way}")}
                    >
                        {icon}
                    </button>
                </FocusRing>
            </Tooltip>
        }
    };
    jsx! {
        <div
            className={cx![styles::container, class_name]}
            onPointerEnter={escalate}
            data-flx="voice.media-player.audio-player.container"
        >
            <audio ref={player.media} src={source} preload={preload} data-flx="voice.media-player.audio-player.audio" />
            {title.filter(|title| !title.is_empty()).map(|title| jsx! {
                <h3 className={styles::fileName} data-flx="voice.media-player.audio-player.file-name">{title}</h3>
            })}
            <div className={styles::progressSection} data-flx="voice.media-player.audio-player.progress-section">
                <MediaProgressBar
                    progress={shown_progress}
                    buffered={progress.buffered()}
                    currentTime={shown_time}
                    duration={shown_duration}
                    media={player.media}
                    isPlaying={state.is_playing}
                    onSeek={move |at: f64| if is_ready {
                        progress.seek_to_percentage(at)
                    } else {
                        before(at.clamp(0.0, 100.0) / 100.0 * told.unwrap_or(0.0))
                    }}
                    onSeekPreview={move |at: f64| if is_ready {
                        progress.preview_seek_to_percentage(at)
                    } else if let Some(told) = told {
                        time_before.set(at.clamp(0.0, 100.0) / 100.0 * told)
                    }}
                    onSeekStart={move || progress.start_seeking()}
                    onSeekEnd={move || progress.end_seeking()}
                    className={styles::progressBar}
                />
                <span className={styles::timeDisplay} data-flx="voice.media-player.audio-player.time-display">
                    {format_duration(shown_time)} " / " {format_duration(shown_duration.ceil())}
                </span>
            </div>
            <div className={styles::controls} data-flx="voice.media-player.audio-player.controls">
                <div className={styles::mainControls} data-flx="voice.media-player.audio-player.main-controls">
                    {seek_button(tr!("Rewind {defaultSeekAmount} seconds", defaultSeekAmount = 10), -SEEK_STEP)}
                    <FocusRing offset={-2.0}>
                        <button
                            type="button"
                            onClick={play}
                            className={styles::playButton}
                            aria-label={if state.is_playing { tr!("Pause") } else { tr!("Play") }}
                            data-flx="voice.media-player.audio-player.play-button.play-click"
                        >
                            {if state.is_playing {
                                jsx! { <PauseIcon size={24} weight={Weight::Fill} data-flx="voice.media-player.audio-player.pause-icon" /> }
                            } else {
                                jsx! { <PlayIcon size={24} weight={Weight::Fill} data-flx="voice.media-player.audio-player.play-icon" /> }
                            }}
                        </button>
                    </FocusRing>
                    {seek_button(tr!("Forward {defaultSeekAmount} seconds", defaultSeekAmount = 10), SEEK_STEP)}
                </div>
            </div>
            <div className={styles::secondaryControls} data-flx="voice.media-player.audio-player.secondary-controls">
                <MediaVolumeControl
                    volume={volume.volume()}
                    isMuted={volume.is_muted()}
                    onVolumeChange={move |to: f64| volume.set_volume(to)}
                    onToggleMute={move || volume.toggle_mute()}
                    className={styles::volumeControl}
                />
                <MediaPlaybackRate
                    rate={state.playback_rate}
                    onRateChange={move |rate: f64| player.set_playback_rate(rate)}
                    className={styles::playbackRate}
                />
            </div>
        </div>
    }
}
