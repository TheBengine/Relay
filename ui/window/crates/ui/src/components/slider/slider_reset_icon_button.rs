// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/slider/SliderResetIconButton.tsx

use crate::theme::rem_from_px;
use css::Slider as styles;
use icons::ArrowCounterClockwiseIcon;
use view::prelude::*;

pub fn can_reset_slider_value(value: f64, factory_default_value: f64, disabled: bool) -> bool {
    !disabled && value != factory_default_value
}

#[component]
pub fn SliderResetIconButton(
    can_reset: bool,
    on_reset: Callback,
    aria_label: Str,
    class_name: Option<Str>,
    #[default(14.0)] icon_size: f64,
    #[default("ui.slider.slider-reset-icon-button.button")] data_flx: Str,
    always_visible: bool,
) -> Node {
    if !can_reset && !always_visible {
        return Node::Empty;
    }
    jsx! {
        <button
            type="button"
            className={cx![styles::resetButton, class_name]}
            onClick={on_reset}
            disabled={!can_reset}
            aria-label={aria_label}
            data-flx={data_flx}
        >
            <ArrowCounterClockwiseIcon
                size={rem_from_px(icon_size)}
                weight="bold"
                data-flx="ui.slider.slider-reset-icon-button.arrow-counter-clockwise-icon"
            />
        </button>
    }
}
