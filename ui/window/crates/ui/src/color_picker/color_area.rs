// SPDX-License-Identifier: AGPL-3.0-or-later
// After ColorArea and ColorThumb of react-aria-components, for saturation (x) and brightness (y).
// The picker follows the pointer itself, so only the keys are here.

use super::color::{degrees, percent, snap, Hsb};
use super::interactions::{focus_without_scrolling, use_focus_ring, use_hover};
use view::prelude::*;
use view::web::Element;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Channel {
    X,
    Y,
}
const PAGE_STEP: f64 = 10.0;

/// An input over the whole thumb that is only there for keys and screen readers.
pub(super) fn input_style() -> Style {
    super::popover::visually_hidden()
        .with("opacity", "0.0001")
        .with("width", "100%")
        .with("height", "100%")
        .with("pointer-events", "none")
}

pub(super) fn thumb_style(left: f64, background: String) -> Style {
    style! {
        "position" => "absolute", "left" => format!("{left}%"), "transform" => "translate(-50%, -50%)",
        "touch-action" => "none", "forced-color-adjust" => "none", "background-color" => background,
    }
}

pub(super) fn is_held(event: &KeyboardEvent) -> bool {
    event.ctrl_key() || event.alt_key() || event.shift_key() || event.meta_key()
}

#[component]
pub(super) fn ColorArea(
    color: Hsb,
    on_change: Callback<Hsb>,
    class_name: Str,
    thumb_class_name: Str,
    thumb_flx: Str,
    #[rest] rest: Attrs,
) -> Node {
    let (x_input, y_input) = (use_ref(|| None::<Element>), use_ref(|| None::<Element>));
    let focused_input = use_state(|| None::<Channel>);
    let changed_by_key = use_state(|| false);
    let changed_by_input = use_state(|| false);
    let (thumb_focus, focus_attributes) = use_focus_ring();
    let hover = use_hover(false);

    let set = with!((on_change) move |channel: Channel, value: f64| match channel {
        Channel::X if value != color.saturation => on_change.call(Hsb { saturation: value, ..color }),
        Channel::Y if value != color.brightness => on_change.call(Hsb { brightness: value, ..color }),
        _ => {}
    });
    let set_by_input = set.clone();
    let on_key_down = move |event: KeyboardEvent| {
        let step = if event.shift_key() { PAGE_STEP } else { 1.0 };
        let (channel, by) = match event.key().as_str() {
            "PageUp" if !is_held(&event) => (Channel::Y, PAGE_STEP),
            "PageDown" if !is_held(&event) => (Channel::Y, -PAGE_STEP),
            "Home" if !is_held(&event) => (Channel::X, -PAGE_STEP),
            "End" if !is_held(&event) => (Channel::X, PAGE_STEP),
            "ArrowLeft" => (Channel::X, -step),
            "ArrowRight" => (Channel::X, step),
            "ArrowUp" => (Channel::Y, step),
            "ArrowDown" => (Channel::Y, -step),
            _ => return,
        };
        event.prevent_default();
        event.stop_propagation();
        changed_by_key.set(true);
        let (value, input) = match channel {
            Channel::X => (color.saturation, x_input),
            Channel::Y => (color.brightness, y_input),
        };
        set(channel, snap(value + by, 0.0, 100.0, 1.0));
        if let Some(input) = input.get() {
            focus_without_scrolling(&input);
        }
        focused_input.set(Some(channel));
    };
    let on_left = move |event: FocusEvent| {
        let to = event.native().related_target().and_then(|to| to.dyn_into::<web::Node>().ok());
        if !event.current_target().contains(to.as_ref()) {
            changed_by_key.set(false);
            changed_by_input.set(false);
        }
    };

    let color_name = color.name();
    let saturation = format!("Saturation: {}", percent(color.saturation / 100.0));
    let brightness = format!("Brightness: {}", percent(color.brightness / 100.0));
    let value_text = |own: &str, other: &str| {
        if changed_by_key.get() || changed_by_input.get() {
            format!("{own}, {color_name}")
        } else {
            format!("{own}, {other}, Hue: {}, {color_name}", degrees(color.hue))
        }
    };
    let focused = focused_input.get();
    let input = |channel: Channel| {
        let is_x = channel == Channel::X;
        // Of the two only the one in use is there for screen readers, until keys have changed something.
        let is_shown = focused == Some(channel) || is_x && focused.is_none();
        let own = set_by_input.clone();
        let (own_ref, value) = if is_x { (x_input, color.saturation) } else { (y_input, color.brightness) };
        let text = if is_x { value_text(&saturation, &brightness) } else { value_text(&brightness, &saturation) };
        let id = use_id();
        jsx! {
            <input ref={own_ref} id={id} type="range" min="0" max="100" step="1" value={base::numbers::plain(value)}
                style={input_style()} aria-label="Colour picker" aria-roledescription="2D slider" aria-valuetext={text}
                aria-orientation={if is_x { "horizontal" } else { "vertical" }}
                aria-hidden={(!is_shown && !changed_by_key.get()).then_some("true")}
                tabIndex={(!is_shown).then_some(-1)}
                {..focus_attributes.clone().chain(Attrs::new().on("focusin", move |_: FocusEvent| focused_input.set(Some(channel))))}
                onChange={move |event: InputEvent| {
                    changed_by_input.set(true);
                    if let Ok(value) = event.value().parse() {
                        own(channel, value);
                    }
                }}
            />
        }
    };
    let area_id = use_id();
    let (x, y) = (input(Channel::X), input(Channel::Y));
    let hue = color.pure_hue().css();
    let no_saturation = Hsb { saturation: 0.0, brightness: 100.0, alpha: 1.0, ..color }.css();
    let background = format!(
        "linear-gradient(to top, black, transparent), linear-gradient(to right, {no_saturation}, transparent), {hue}"
    );
    let style = style! {
        "position" => "relative", "touch-action" => "none", "forced-color-adjust" => "none", "background" => background,
    };
    let thumb = thumb_style(color.saturation, Hsb { alpha: 1.0, ..color }.css())
        .with("top", format!("{}%", (1.0 - color.brightness / 100.0) * 100.0));
    jsx! {
        <div {..rest} className={class_name} id={area_id} role="group" data-rac="" style={style}>
            <div {..thumb_focus} {..hover} className={thumb_class_name} role="presentation" data-rac="" data-flx={thumb_flx} style={thumb}
                onKeyDown={on_key_down} onBlur={on_left}
            >
                {x}
                {y}
            </div>
        </div>
    }
}
