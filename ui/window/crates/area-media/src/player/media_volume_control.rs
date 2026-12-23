// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/media_player/components/MediaVolumeControl.tsx, without the touch of a finger

use base::tr;
use css::MediaVolumeControl as styles;
use icons::{Icon, IconRef, SpeakerHighIcon, SpeakerLowIcon, SpeakerNoneIcon, SpeakerXIcon, Weight};
use state::user::locale_utils::get_formatting_locale;
use ui::accessibility::accessibility;
use ui::theme::rem_from_px;
use ui::utils::percentage_formatting::format_rounded_percentage;
use ui::{FocusRing, Tooltip, TooltipPosition};
use ui_base::motion::{self, Ease, Transition};
use ui_base::state::keyboard_mode;
use ui_base::target;
use view::prelude::*;

const STEP: f64 = 0.1;

pub fn volume_icon(volume: f64, is_muted: bool) -> IconRef {
    match () {
        _ if is_muted || volume == 0.0 => SpeakerXIcon::ICON,
        _ if volume < 0.33 => SpeakerNoneIcon::ICON,
        _ if volume < 0.67 => SpeakerLowIcon::ICON,
        _ => SpeakerHighIcon::ICON,
    }
}

/// What a key on the speaker asks for: another volume, or `None` for silence.
pub fn volume_after_key(key: &str, volume: f64) -> Option<Option<f64>> {
    Some(match key {
        "ArrowLeft" | "ArrowDown" => Some((volume - STEP).max(0.0)),
        "ArrowRight" | "ArrowUp" => Some((volume + STEP).min(1.0)),
        "m" | "M" => None,
        _ => return None,
    })
}

/// The speaker; with `expandable` the slider comes out beside it.
#[component]
pub fn MediaVolumeControl(
    volume: f64,
    is_muted: bool,
    on_volume_change: Callback<f64>,
    on_toggle_mute: Callback,
    expandable: bool,
    compact: bool,
    class_name: Option<Str>,
) -> Node {
    let slider = use_ref(|| None::<HtmlElement>);
    let dragging = use_state(|| false);
    let hovered = use_state(|| false);
    let focused = use_state(|| false);
    let frame = use_ref(|| None::<Frame>);
    let is_dragging = dragging.get();
    let shown = if is_muted { 0.0 } else { volume };
    let volume_at = move |x: f64| {
        let rect = slider.get().map(|slider| slider.get_bounding_client_rect());
        rect.map_or(0.0, |rect| ((x - rect.left()) / rect.width()).clamp(0.0, 1.0))
    };
    let change = use_latest(with!((on_volume_change) move |volume: f64| on_volume_change.call(volume)));
    use_effect(is_dragging, with!((change) move || {
        is_dragging.then(|| {
            let moving = Listener::new(&dom::document(), "mousemove", move |event: web::MouseEvent| {
                let x = dom::client_x(&event);
                frame.set(Some(Frame::next(with!((change) move |_| change.call(volume_at(x))))));
            });
            let up = Listener::new(&dom::document(), "mouseup", move |_: web::MouseEvent| dragging.set(false));
            Cleanup::new(move || {
                drop((moving, up));
                frame.take();
            })
        })
    }));
    let is_expanded =
        !expandable || hovered.get() || is_dragging || (focused.get() && keyboard_mode().enabled());
    let label = if is_muted { tr!("Unmute") } else { tr!("Mute") };
    let mark = if is_expanded { "" } else { "--2" };
    let button = jsx! {
        <FocusRing offset={-2.0}>
            <button
                type="button"
                onClick={with!((on_toggle_mute) move |e: MouseEvent| {
                    e.prevent_default();
                    e.stop_propagation();
                    on_toggle_mute.run();
                })}
                onKeyDown={with!((on_volume_change) move |e: KeyboardEvent| {
                    let Some(asked) = volume_after_key(&e.key(), volume) else { return };
                    e.prevent_default();
                    e.stop_propagation();
                    match asked {
                        Some(volume) => on_volume_change.call(volume),
                        None => on_toggle_mute.run(),
                    }
                })}
                onFocus={move || focused.set(true)}
                onBlur={move || focused.set(false)}
                className={styles::muteButton}
                aria-label={label.clone()}
                data-flx={format!("voice.media-player.media-volume-control.mute-button.mute-click{mark}")}
            >
                <Icon
                    icon={volume_icon(volume, is_muted)}
                    size={rem_from_px(18.0)}
                    weight={Weight::Fill}
                    data-flx={format!("voice.media-player.media-volume-control.icon{mark}")}
                />
            </button>
        </FocusRing>
    };
    let element = jsx! {
        <div
            ref={slider}
            className={cx![styles::slider, (is_dragging, styles::isDragging)]}
            onMouseDown={with!((on_volume_change) move |e: MouseEvent| {
                if e.button() == 0 {
                    e.prevent_default();
                    e.stop_propagation();
                    dragging.set(true);
                    on_volume_change.call(volume_at(dom::client_x(&e)));
                }
            })}
            onKeyDown={move |e: KeyboardEvent| {
                let volume = match e.key().as_str() {
                    "Home" => 0.0,
                    "End" => 1.0,
                    "m" | "M" => return,
                    key => match volume_after_key(key, volume) {
                        Some(Some(volume)) => volume,
                        _ => return,
                    },
                };
                e.prevent_default();
                on_volume_change.call(volume);
            }}
            role="slider"
            aria-label={tr!("Volume")}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={(shown * 100.0).round()}
            aria-valuetext={format_rounded_percentage(&get_formatting_locale(), shown * 100.0)}
            aria-orientation="horizontal"
            tabIndex={0}
            data-flx="voice.media-player.media-volume-control.slider"
        >
            <div className={styles::sliderTrack} data-flx="voice.media-player.media-volume-control.slider-track">
                <div
                    className={styles::sliderFill}
                    style={style! { "width" => format!("{}%", shown * 100.0) }}
                    data-flx="voice.media-player.media-volume-control.slider-fill"
                />
            </div>
            <div
                className={styles::sliderThumb}
                style={style! { "left" => format!("calc({} + {}% - {})", rem_from_px(6.0), shown * 100.0, rem_from_px(shown * 12.0)) }}
                data-flx="voice.media-player.media-volume-control.slider-thumb"
            />
        </div>
    };
    let width = match (is_expanded, compact) {
        (false, _) => 0.0,
        (_, true) => 62.0,
        _ => 72.0,
    };
    let seconds = if accessibility().use_reduced_motion() { 0.0 } else { 0.2 };
    jsx! {
        <div
            className={cx![styles::container, (compact, styles::compact), class_name]}
            onMouseEnter={move || hovered.set(true)}
            onMouseLeave={move || if !dragging.get() { hovered.set(false) }}
            role="group"
            aria-label={tr!("Volume control")}
            data-flx="voice.media-player.media-volume-control.container"
        >
            {if is_expanded {
                button
            } else {
                jsx! { <Tooltip text={label} position={TooltipPosition::Top} openOnMountHover={false}>{button}</Tooltip> }
            }}
            {if expandable {
                jsx! {
                    <motion::Div
                        className={styles::sliderWrapper}
                        initial={false}
                        animate={target! { "width" => rem_from_px(width), "opacity" => if is_expanded { 1.0 } else { 0.0 } }}
                        transition={Transition::tween(seconds).ease(Ease::Bezier(0.4, 0.0, 0.2, 1.0))}
                        data-flx="voice.media-player.media-volume-control.slider-wrapper"
                    >
                        {element}
                    </motion::Div>
                }
            } else {
                element
            }}
        </div>
    }
}
