// SPDX-License-Identifier: AGPL-3.0-or-later

//! `ui/components/Slider.tsx` and `ui/components/slider`.

mod base_slider;
pub(crate) use base_slider::position;
#[allow(clippy::module_inception)]
mod slider;
pub mod slider_math;
mod slider_reset_controls;
mod slider_reset_icon_button;
mod slider_tooltip_portal;

pub use slider::{MarkerPosition, Slider};
pub use slider_reset_controls::ResetButtonPlacement;
pub use slider_tooltip_portal::SliderTooltipPortal;
pub use slider_reset_icon_button::{can_reset_slider_value, SliderResetIconButton};
