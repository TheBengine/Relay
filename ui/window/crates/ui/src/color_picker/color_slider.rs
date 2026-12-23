// SPDX-License-Identifier: AGPL-3.0-or-later
// After ColorSlider, SliderTrack and ColorThumb of react-aria-components, for hue and alpha.
// The picker follows the pointer itself, so only the keys are here.

use super::color::{degrees, percent, snap, Hsb};
use super::color_area::{input_style, is_held, thumb_style};
use super::interactions::{use_focus_ring, use_hover};
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SliderChannel {
    Hue,
    Alpha,
}

/// What is given beside goes on the track.
#[component]
pub(super) fn ColorSlider(
    channel: SliderChannel,
    color: Hsb,
    on_change: Callback<Hsb>,
    class_name: Str,
    flx: Str,
    track_class_name: Str,
    thumb_class_name: Str,
    thumb_flx: Str,
    #[rest] rest: Attrs,
) -> Node {
    let is_hue = channel == SliderChannel::Hue;
    let (max, step, page_step) = if is_hue { (360.0, 1.0, 15.0) } else { (1.0, 0.01, 0.1) };
    let value = snap(if is_hue { color.hue } else { color.alpha }, 0.0, max, step);
    let (thumb_focus, focus_attributes) = use_focus_ring();
    let (track_hover, thumb_hover) = (use_hover(false), use_hover(false));
    let (track_id, input_id) = (use_id(), use_id());

    let set = move |new: f64| {
        let new = snap(new, 0.0, max, step);
        if new != value {
            on_change.call(if is_hue { Hsb { hue: new, ..color } } else { Hsb { alpha: new, ..color } });
        }
    };
    let on_key_down = with!((set) move |event: KeyboardEvent| {
        let by = if event.shift_key() { page_step } else { step };
        let new = match event.key().as_str() {
            "PageUp" if !is_held(&event) => value + page_step,
            "PageDown" if !is_held(&event) => value - page_step,
            "Home" if !is_held(&event) => 0.0,
            "End" if !is_held(&event) => max,
            "ArrowLeft" | "ArrowDown" => value - by,
            "ArrowRight" | "ArrowUp" => value + by,
            _ => return,
        };
        event.prevent_default();
        event.stop_propagation();
        set(new);
    });

    let (label, text, shown, stops) = if is_hue {
        let hues = [0.0, 60.0, 120.0, 180.0, 240.0, 300.0, 360.0].map(|hue| Hsb { hue, ..color }.pure_hue().css());
        ("Hue", format!("{}, {}", degrees(color.hue), color.hue_name()), color.pure_hue().css(), hues.join(", "))
    } else {
        let stops = [0.0, 1.0].map(|alpha| Hsb { alpha, ..color }.css());
        ("Alpha", percent(color.alpha), color.css(), stops.join(", "))
    };
    let track = style! {
        "position" => "relative", "touch-action" => "none", "forced-color-adjust" => "none",
        "background" => format!("linear-gradient(to right, {stops})"),
    };
    jsx! {
        <div className={class_name} data-rac="" data-orientation="horizontal" data-flx={flx}>
            <div {..rest} {..track_hover} className={track_class_name} id={&track_id} role="group" aria-label={label} data-rac=""
                data-orientation="horizontal" style={track}
            >
                <div {..thumb_focus} {..thumb_hover} className={thumb_class_name} data-rac="" data-flx={thumb_flx}
                    style={thumb_style(value / max * 100.0, shown)} onKeyDown={on_key_down}
                >
                    <input {..focus_attributes} id={input_id} type="range" min="0" max={base::numbers::plain(max)}
                        step={base::numbers::plain(step)} value={base::numbers::plain(value)} style={input_style()} tabIndex={0}
                        aria-labelledby={&track_id} aria-orientation="horizontal" aria-valuetext={text} aria-describedby="" aria-details=""
                        onChange={move |event: InputEvent| {
                            if let Ok(value) = event.value().parse() {
                                set(value);
                            }
                        }}
                    />
                </div>
            </div>
        </div>
    }
}
