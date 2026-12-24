// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/floating/ColorPickerPopover.tsx

use super::color::{parse_color, Hsb};
use super::color_area::ColorArea;
use super::color_picker_math::{
    get_color_with_alpha, get_color_with_hue, get_color_with_saturation_brightness, get_unit_point_from_client_position,
    get_unit_value_from_client_x, should_sync_picker_color_from_prop,
};
use super::color_slider::{ColorSlider, SliderChannel};
use super::interactions::focus_without_scrolling;
use crate::i18n::Trans;
use base::tr;
use css::ColorPickerPopover as styles;
use ui_base::focus_ring::FocusRing;
use view::prelude::*;
use view::web::Element;

const USUAL_COLOR: &str = "#4641D9";

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragTarget {
    ColorArea,
    HueSlider,
    AlphaSlider,
}

/// The colours come and go as `#RRGGBB`, or as `#RRGGBBAA` with `show_alpha`.
#[component]
pub fn ColorPickerPopover(
    color: Str,
    on_change: Callback<Str>,
    on_reset: Callback<()>,
    show_alpha: bool,
    children: Node,
) -> Node {
    let has_custom_color = color != USUAL_COLOR;
    let parsed_color = parse_color(&color).or_else(|| parse_color(USUAL_COLOR));
    let parsed_color = parsed_color.unwrap_or(Hsb { hue: 0.0, saturation: 0.0, brightness: 0.0, alpha: 1.0 });
    let active_drag = use_ref(|| None::<(i32, DragTarget)>);
    let color_ref = use_ref(|| parsed_color);
    let picker_color = use_state(|| parsed_color);
    let handle_color_change = Callback::new(move |new_color: Hsb| {
        color_ref.set(new_color);
        picker_color.set(new_color);
        on_change.call(if show_alpha { new_color.hexa() } else { new_color.hex() }.into());
    });
    use_effect(color, move || {
        if should_sync_picker_color_from_prop(parsed_color, color_ref.get()) {
            color_ref.set(parsed_color);
            picker_color.set(parsed_color);
        }
    });
    let update_from_pointer = with!((handle_color_change) move |event: &PointerEvent, element: &Element, target: DragTarget| {
        let rect = element.get_bounding_client_rect();
        let (x, y) = (dom::client_x(event), dom::client_y(event));
        let before = color_ref.get();
        let new_color = match target {
            DragTarget::ColorArea => {
                get_unit_point_from_client_position(x, y, &rect).map(|point| get_color_with_saturation_brightness(before, point))
            }
            DragTarget::HueSlider => get_unit_value_from_client_x(x, &rect).map(|value| get_color_with_hue(before, value)),
            DragTarget::AlphaSlider => get_unit_value_from_client_x(x, &rect).map(|value| get_color_with_alpha(before, value)),
        };
        if let Some(new_color) = new_color {
            handle_color_change.call(new_color);
        }
    });
    let drags = |target: DragTarget| {
        let capture = with!((update_from_pointer) move |event: PointerEvent| {
            let held = event.alt_key() || event.ctrl_key() || event.meta_key();
            if event.pointer_type() == "mouse" && (event.button() != 0 || held) {
                return;
            }
            event.prevent_default();
            event.stop_propagation();
            let element = event.current_target();
            active_drag.set(Some((event.pointer_id(), target)));
            let _ = element.set_pointer_capture(event.pointer_id());
            if let Ok(Some(input)) = element.query_selector("input") {
                focus_without_scrolling(&input);
            }
            update_from_pointer(&event, &element, target);
        });
        let follows = move |event: &PointerEvent| active_drag.get() == Some((event.pointer_id(), target));
        let update = with!((update_from_pointer) move |event: PointerEvent| {
            if follows(&event) {
                event.prevent_default();
                event.stop_propagation();
                update_from_pointer(&event, &event.current_target(), target);
            }
        });
        let release = with!((update_from_pointer) move |event: PointerEvent| {
            if !follows(&event) {
                return;
            }
            event.prevent_default();
            event.stop_propagation();
            let element = event.current_target();
            update_from_pointer(&event, &element, target);
            active_drag.set(None);
            if element.has_pointer_capture(event.pointer_id()) {
                let _ = element.release_pointer_capture(event.pointer_id());
            }
        });
        Attrs::new()
            .on_capture("pointerdown", capture)
            .on_capture("pointermove", update)
            .on_capture("pointerup", release.clone())
            .on_capture("pointercancel", release.clone())
            .on_capture("lostpointercapture", release)
    };
    let shown = picker_color.get();
    let picker_class = if has_custom_color { styles::pickerContainerWithMargin } else { styles::pickerContainer };
    jsx! {
        <div className={styles::container} data-flx="app.floating.color-picker-popover.container">
            <div className={picker_class} data-flx="app.floating.color-picker-popover.picker-container">
                <div className={styles::pickerWrapper} data-flx="app.floating.color-picker-popover.picker-wrapper">
                    <ColorArea color={shown} onChange={&handle_color_change} className={styles::colorArea} thumbClassName={styles::colorThumb}
                        thumbFlx="app.floating.color-picker-popover.color-thumb" {..drags(DragTarget::ColorArea)}
                        data-flx="app.floating.color-picker-popover.color-area"
                    />
                    <ColorSlider channel={SliderChannel::Hue} color={shown} onChange={&handle_color_change} className={styles::colorSlider}
                        flx="app.floating.color-picker-popover.color-slider" trackClassName={styles::sliderTrack}
                        thumbClassName={styles::colorThumb} thumbFlx="app.floating.color-picker-popover.color-thumb--2"
                        {..drags(DragTarget::HueSlider)} data-flx="app.floating.color-picker-popover.slider-track"
                    />
                    {show_alpha.then(|| jsx!(
                        <ColorSlider channel={SliderChannel::Alpha} color={shown} onChange={&handle_color_change} className={styles::colorSlider}
                            flx="app.floating.color-picker-popover.alpha-slider" trackClassName={styles::sliderTrack}
                            thumbClassName={styles::colorThumb} thumbFlx="app.floating.color-picker-popover.alpha-color-thumb"
                            {..drags(DragTarget::AlphaSlider)} data-flx="app.floating.color-picker-popover.alpha-slider-track"
                        />
                    ))}
                </div>
            </div>
            {children}
            <FocusRing offset={-2.0} data-flx="app.floating.color-picker-popover.focus-ring">
                <button type="button" className={styles::resetButton} onClick={move || on_reset.call(())} disabled={!has_custom_color}
                    data-flx="app.floating.color-picker-popover.reset-button"
                >
                    <span className={styles::resetButtonText} data-flx="app.floating.color-picker-popover.reset-button-text"><Trans>{tr!("Reset")}</Trans></span>
                </button>
            </FocusRing>
        </div>
    }
}
