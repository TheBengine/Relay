// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/media_player/components/MediaPlayButton.tsx, MediaPlaybackRate.tsx, MediaTimeDisplay.tsx,
// MediaPipButton.tsx and MediaFullscreenButton.tsx, in the sizes that are used

use super::seek_utils::PLAYBACK_RATES;
use base::time::duration as format_duration;
use base::tr;
use css::{MediaPlayButton as play_styles, MediaPlaybackRate as rate_styles, MediaTimeDisplay as time_styles};
use icons::{CornersInIcon, CornersOutIcon, PauseIcon, PictureInPictureIcon, PlayIcon, Weight};
use ui::theme::rem_from_px;
use ui::{FocusRing, Tooltip, TooltipPosition};
use view::prelude::*;

/// A click that nothing below hears of.
fn click(run: impl Fn() + 'static) -> Callback<MouseEvent> {
    Callback::new(move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        run();
    })
}

#[component]
pub fn MediaPlayButton(is_playing: bool, on_toggle: Callback) -> Node {
    let label = if is_playing { tr!("Pause") } else { tr!("Play") };
    let icon = if is_playing {
        jsx! { <PauseIcon size={rem_from_px(16.0)} weight={Weight::Fill} data-flx="voice.media-player.media-play-button.icon" /> }
    } else {
        jsx! { <PlayIcon size={rem_from_px(16.0)} weight={Weight::Fill} data-flx="voice.media-player.media-play-button.icon" /> }
    };
    jsx! {
        <Tooltip text={label.clone()} position={TooltipPosition::Top} openOnMountHover={false}>
            <FocusRing offset={-2.0}>
                <button
                    type="button"
                    onClick={click(move || on_toggle.run())}
                    className={cx![play_styles::button, play_styles::small]}
                    aria-label={label}
                    disabled={false}
                    data-flx="voice.media-player.media-play-button.button.click"
                >
                    {icon}
                </button>
            </FocusRing>
        </Tooltip>
    }
}

/// The speed; a click takes the next one.
#[component]
pub fn MediaPlaybackRate(rate: f64, on_rate_change: Callback<f64>, small: bool, class_name: Option<Str>) -> Node {
    let formatted: Str = format!("{rate}x").into();
    let next = move || {
        let index = PLAYBACK_RATES.iter().position(|known| *known == rate).map_or(0, |index| index + 1);
        on_rate_change.call(PLAYBACK_RATES[index % PLAYBACK_RATES.len()]);
    };
    let size = if small { rate_styles::small } else { rate_styles::medium };
    jsx! {
        <Tooltip text={tr!("Playback speed")} position={TooltipPosition::Top} openOnMountHover={false}>
            <FocusRing offset={-2.0}>
                <button
                    type="button"
                    onClick={click(next)}
                    className={cx![rate_styles::button, size, (rate != 1.0, rate_styles::active), class_name]}
                    aria-label={tr!("Playback speed: {formattedRate}", formattedRate = formatted.clone())}
                    data-rate-length={formatted.len()}
                    data-flx="voice.media-player.media-playback-rate.button.click"
                >
                    <span className={rate_styles::label} data-flx="voice.media-player.media-playback-rate.label">{formatted}</span>
                </button>
            </FocusRing>
        </Tooltip>
    }
}

/// Whole seconds; between them it is not drawn again.
#[component]
pub fn MediaTimeDisplay(current_time: u64, duration: u64) -> Node {
    let current: Str = format_duration(current_time as f64).into();
    let whole: Str = format_duration(duration as f64).into();
    let label = tr!(
        "Time: {currentFormatted} of {durationFormatted}",
        currentFormatted = current.clone(),
        durationFormatted = whole.clone()
    );
    jsx! {
        <div
            className={cx![time_styles::container, time_styles::small]}
            aria-label={label}
            role="group"
            data-flx="voice.media-player.media-time-display.container"
        >
            <span className={time_styles::time} data-flx="voice.media-player.media-time-display.time">{current}</span>
            <span className={time_styles::separator} data-flx="voice.media-player.media-time-display.separator">"/"</span>
            <span className={cx![time_styles::time, time_styles::duration]} data-flx="voice.media-player.media-time-display.time--2">
                {whole}
            </span>
        </div>
    }
}

#[component]
pub fn MediaPipButton(is_pip: bool, on_toggle: Callback) -> Node {
    let label = if is_pip { tr!("Exit picture-in-picture") } else { tr!("Enter picture-in-picture") };
    jsx! {
        <Tooltip text={label.clone()} position={TooltipPosition::Top} openOnMountHover={false}>
            <FocusRing offset={-2.0}>
                <button
                    type="button"
                    onClick={click(move || on_toggle.run())}
                    className={cx![play_styles::button, play_styles::small]}
                    aria-label={label}
                    data-flx="voice.media-player.media-pip-button.button.click"
                >
                    <PictureInPictureIcon
                        size={18}
                        weight={if is_pip { Weight::Fill } else { Weight::Bold }}
                        data-flx="voice.media-player.media-pip-button.picture-in-picture-icon"
                    />
                </button>
            </FocusRing>
        </Tooltip>
    }
}

#[component]
pub fn MediaFullscreenButton(is_fullscreen: bool, on_toggle: Callback) -> Node {
    let label = if is_fullscreen { tr!("Exit fullscreen") } else { tr!("Enter fullscreen") };
    let icon = if is_fullscreen {
        jsx! { <CornersInIcon size={rem_from_px(18.0)} weight={Weight::Bold} data-flx="voice.media-player.media-fullscreen-button.icon" /> }
    } else {
        jsx! { <CornersOutIcon size={rem_from_px(18.0)} weight={Weight::Bold} data-flx="voice.media-player.media-fullscreen-button.icon" /> }
    };
    jsx! {
        <Tooltip text={label.clone()} position={TooltipPosition::Top} openOnMountHover={false}>
            <FocusRing offset={-2.0}>
                <button
                    type="button"
                    onClick={click(move || on_toggle.run())}
                    className={cx![play_styles::button, play_styles::small]}
                    aria-label={label}
                    data-flx="voice.media-player.media-fullscreen-button.button.click"
                >
                    {icon}
                </button>
            </FocusRing>
        </Tooltip>
    }
}
