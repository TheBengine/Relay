// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/media_player/components/InlineAudioPlayer.tsx

use super::buttons::MediaPlaybackRate;
use super::media_progress_bar::MediaProgressBar;
use super::media_volume_control::MediaVolumeControl;
use super::use_media_player::{use_metadata_preload, use_media_player, MediaPlayer, MediaPlayerOptions};
use super::use_media_progress::use_media_progress;
use super::use_media_volume::use_media_volume;
use crate::media::hooks::Favorite;
use base::time::duration as format_duration;
use base::tr;
use css::InlineAudioPlayer as styles;
use icons::{DownloadSimpleIcon, PauseIcon, PlayIcon, StarIcon, Weight};
use ui::theme::rem_from_px;
use ui::{FocusRing, Tooltip, TooltipPosition};
use view::prelude::*;

fn split_filename(filename: &Str) -> (Str, Str) {
    match filename.rfind('.') {
        None | Some(0) => (filename.clone(), Str::default()),
        Some(dot) => {
            let (name, extension) = filename.split_at(dot);
            (name.to_owned().into(), extension.to_owned().into())
        }
    }
}

/// Starts it as soon as the element has its address: a press on play came before that.
pub fn use_pending_play(player: MediaPlayer, has_started: bool, source: Option<Str>) -> Ref<bool> {
    let pending = use_ref(|| false);
    use_effect((has_started, source.clone()), move || {
        (has_started && source.is_some() && pending.get()).then(|| {
            Timer::after(0, move || {
                if pending.replace(false) {
                    player.play();
                }
            })
        })
    });
    pending
}

#[component]
pub fn InlineAudioPlayer(
    src: Str,
    title: Str,
    duration: Option<f64>,
    favorite: Option<Favorite>,
    on_download_click: Option<Callback<MouseEvent>>,
    on_context_menu: Callback<MouseEvent>,
) -> Node {
    let started = use_state(|| false);
    let has_started = started.get();
    let player = use_media_player(MediaPlayerOptions {
        kind: "audio",
        auto_play: false,
        looped: false,
        on_play: None,
        on_ended: None,
        on_loaded_metadata: None,
    });
    let state = player.state();
    let progress = use_media_progress(player.media, duration);
    let volume = use_media_volume(player.media);
    let (escalate, source, preload) = use_metadata_preload(src, has_started);
    let known = progress.duration();
    let shown_duration = if known > 0.0 { known } else { duration.unwrap_or(0.0) };
    let duration_label = format_duration(shown_duration.ceil());
    let is_loading = has_started && state.is_buffering;
    let (name, extension) = split_filename(&title);
    let pending = use_pending_play(player, has_started, source.clone());
    let toggle = move |e: MouseEvent| {
        e.prevent_default();
        e.stop_propagation();
        pending.set(!has_started);
        if has_started {
            player.toggle();
        } else {
            started.set(true);
        }
    };
    let favorite = favorite.filter(|favorite| favorite.can_favorite);
    let label = if state.is_playing { tr!("Pause") } else { tr!("Play") };
    jsx! {
        <div
            className={styles::container}
            onContextMenu={on_context_menu}
            role="group"
            aria-label={tr!("Audio player")}
            onPointerEnter={escalate}
            data-flx="voice.media-player.inline-audio-player.container.context-menu"
        >
            <audio ref={player.media} src={source} preload={preload} data-flx="voice.media-player.inline-audio-player.audio--2">
                <track kind="captions" data-flx="voice.media-player.inline-audio-player.track--2" />
            </audio>
            <div className={styles::header} data-flx="voice.media-player.inline-audio-player.header">
                <FocusRing offset={-2.0}>
                    <button
                        type="button"
                        onClick={toggle}
                        className={styles::playButton}
                        aria-label={label}
                        data-flx="voice.media-player.inline-audio-player.play-button.play-toggle"
                    >
                        {is_loading.then(|| jsx! {
                            <span
                                className={styles::loadingSpinnerDesktop}
                                data-flx="voice.media-player.inline-audio-player.loading-spinner-desktop"
                            />
                        })}
                        {if state.is_playing {
                            jsx! {
                                <PauseIcon
                                    size={rem_from_px(20.0)}
                                    weight={Weight::Fill}
                                    data-flx="voice.media-player.inline-audio-player.pause-icon--2"
                                />
                            }
                        } else {
                            jsx! {
                                <PlayIcon
                                    size={rem_from_px(20.0)}
                                    weight={Weight::Fill}
                                    data-flx="voice.media-player.inline-audio-player.play-icon--2"
                                />
                            }
                        }}
                    </button>
                </FocusRing>
                <div className={styles::fileInfo} data-flx="voice.media-player.inline-audio-player.file-info">
                    <p className={styles::fileName} data-flx="voice.media-player.inline-audio-player.file-name">
                        <span className={styles::fileNameTruncate} data-flx="voice.media-player.inline-audio-player.file-name-truncate">
                            {name}
                        </span>
                        <span className={styles::fileExtension} data-flx="voice.media-player.inline-audio-player.file-extension">
                            {extension}
                        </span>
                    </p>
                    <p className={styles::fileMeta} data-flx="voice.media-player.inline-audio-player.file-meta">
                        {if shown_duration > 0.0 { duration_label.clone() } else { String::new() }}
                    </p>
                </div>
            </div>
            <div className={styles::progressSection} data-flx="voice.media-player.inline-audio-player.progress-section">
                <MediaProgressBar
                    progress={progress.progress()}
                    buffered={progress.buffered()}
                    currentTime={progress.current_time()}
                    duration={shown_duration}
                    media={player.media}
                    isPlaying={state.is_playing}
                    onSeek={move |at: f64| progress.seek_to_percentage(at)}
                    onSeekPreview={move |at: f64| progress.preview_seek_to_percentage(at)}
                    onSeekStart={move || progress.start_seeking()}
                    onSeekEnd={move || progress.end_seeking()}
                    compact={true}
                    className={styles::progressBar}
                />
                <span className={styles::time} data-flx="voice.media-player.inline-audio-player.time">
                    {format_duration(progress.current_time())} " / " {duration_label}
                </span>
            </div>
            <div className={styles::controls} data-flx="voice.media-player.inline-audio-player.controls">
                <div className={styles::controlsLeft} data-flx="voice.media-player.inline-audio-player.controls-left">
                    <MediaVolumeControl
                        volume={volume.volume()}
                        isMuted={volume.is_muted()}
                        onVolumeChange={move |to: f64| volume.set_volume(to)}
                        onToggleMute={move || volume.toggle_mute()}
                        expandable={true}
                        compact={true}
                        className={styles::volumeControl}
                    />
                </div>
                <div className={styles::controlsRight} data-flx="voice.media-player.inline-audio-player.controls-right">
                    <MediaPlaybackRate rate={state.playback_rate} onRateChange={move |rate: f64| player.set_playback_rate(rate)} small={true} />
                    {favorite.map(|Favorite { is_favorited, toggle, .. }| {
                        let label = if is_favorited { tr!("Remove from favourites") } else { tr!("Add to favourites") };
                        jsx! {
                            <Tooltip text={label.clone()} position={TooltipPosition::Top} openOnMountHover={false}>
                                <FocusRing offset={-2.0}>
                                    <button
                                        type="button"
                                        onClick={toggle}
                                        className={styles::actionButton}
                                        aria-label={label}
                                        data-flx="voice.media-player.inline-audio-player.action-button.favorite-click"
                                    >
                                        <StarIcon
                                            size={rem_from_px(18.0)}
                                            weight={if is_favorited { Weight::Fill } else { Weight::Regular }}
                                            data-flx="voice.media-player.inline-audio-player.star-icon"
                                        />
                                    </button>
                                </FocusRing>
                            </Tooltip>
                        }
                    })}
                    {on_download_click.map(|download| jsx! {
                        <Tooltip text={tr!("Download")} position={TooltipPosition::Top} openOnMountHover={false}>
                            <FocusRing offset={-2.0}>
                                <button
                                    type="button"
                                    onClick={download}
                                    className={styles::actionButton}
                                    aria-label={tr!("Download")}
                                    data-flx="voice.media-player.inline-audio-player.action-button.download-click"
                                >
                                    <DownloadSimpleIcon
                                        size={rem_from_px(18.0)}
                                        weight={Weight::Bold}
                                        data-flx="voice.media-player.inline-audio-player.download-simple-icon"
                                    />
                                </button>
                            </FocusRing>
                        </Tooltip>
                    })}
                </div>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ending_stands_alone() {
        assert_eq!(split_filename(&"a.b.ogg".into()), ("a.b".into(), ".ogg".into()));
        assert_eq!(split_filename(&".hidden".into()), (".hidden".into(), "".into()));
    }
}
