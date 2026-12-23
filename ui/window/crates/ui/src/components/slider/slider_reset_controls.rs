// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/slider/SliderResetControls.tsx

use super::SliderResetIconButton;
use crate::{Button, ButtonVariant};
use css::Slider as styles;
use icons::ArrowCounterClockwiseIcon;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ResetButtonPlacement {
    #[default]
    Inline,
    Below,
}

#[component]
pub(super) fn SliderResetControls(
    placement: ResetButtonPlacement,
    can_reset: bool,
    on_reset: Callback,
    inline_label: Str,
    label: Node,
    accessory: Node,
    children: Node,
) -> Node {
    if placement == ResetButtonPlacement::Below {
        return jsx! { <>
            {children}
            {(can_reset || !accessory.is_empty()).then(|| jsx! {
                <div className={styles::resetRow} data-flx="ui.slider.slider-reset-controls.reset-row">
                    {can_reset.then(|| jsx! {
                        <Button
                            variant={ButtonVariant::Secondary}
                            small
                            fitContent
                            onClick={on_reset}
                            leftIcon={jsx! {
                                <ArrowCounterClockwiseIcon size={14} weight="bold" data-flx="ui.slider.slider-reset-controls.arrow-counter-clockwise-icon" />
                            }}
                            data-flx="ui.slider.slider-reset-controls.button.reset"
                        >
                            {label}
                        </Button>
                    })}
                    {(!accessory.is_empty()).then(|| jsx! {
                        <span className={styles::resetAccessory} data-flx="ui.slider.slider-reset-controls.reset-accessory">{accessory}</span>
                    })}
                </div>
            })}
        </> };
    }
    jsx! {
        <div className={styles::sliderRow} data-flx="ui.slider.slider-reset-controls.slider-row">
            <div className={styles::sliderResetSlot} data-flx="ui.slider.slider-reset-controls.reset-slot">
                <SliderResetIconButton
                    canReset={can_reset}
                    onReset={on_reset}
                    ariaLabel={inline_label}
                    alwaysVisible={true}
                    dataFlx="ui.slider.slider-reset-controls.reset-button"
                />
            </div>
            <div className={styles::sliderRowMain} data-flx="ui.slider.slider-reset-controls.slider-row-main">{children}</div>
        </div>
    }
}
