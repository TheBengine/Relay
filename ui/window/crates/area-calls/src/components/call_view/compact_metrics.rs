// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/compact_voice_call_view/{CompactVoiceCallLayoutMetrics.ts,
// CompactVoiceCallHeightBounds.ts}

use crate::state::compact_voice_call_height::{COMPACT_VOICE_CALL_HEIGHT_MAX, COMPACT_VOICE_CALL_HEIGHT_MIN};
use base::Str;

const DEFAULT_COMPACT_CALL_HEIGHT: f64 = 320.0;
const CONTROL_BUTTON_SIZE: f64 = 56.0;
const CONTROL_PADDING_BOTTOM: f64 = 12.0;
const CHAT_AREA_RESERVATION: f64 = 220.0;
pub const MESSAGES_SLIVER: f64 = 56.0;

/// Room around the big avatars, so that they keep clear of the bar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AvatarLayout {
    pub top: f64,
    pub bottom: f64,
    pub gradient_extension: f64,
}

/// `control_bar`: `None` without a bar, zero while it is not measured.
pub fn avatar_layout(call_height: f64, control_bar: Option<f64>) -> AvatarLayout {
    let height = if call_height.is_finite() && call_height > 0.0 { call_height } else { DEFAULT_COMPACT_CALL_HEIGHT };
    let Some(measured) = control_bar else {
        let padding = (height * 0.12).clamp(48.0, 68.0);
        return AvatarLayout { top: padding, bottom: padding, gradient_extension: (height * 0.045).clamp(12.0, 20.0) };
    };
    let control_height = if measured > 0.0 {
        measured
    } else {
        CONTROL_BUTTON_SIZE + (height * 0.04).clamp(16.0, 24.0) + CONTROL_PADDING_BOTTOM
    };
    let gradient_extension = (height * 0.052).clamp(14.0, 22.0);
    let bottom = control_height + gradient_extension + (height * 0.035).clamp(10.0, 18.0);
    let top = (height * 0.065).clamp(18.0, 28.0).min(bottom * 0.34).max((height * 0.045).clamp(12.0, 24.0));
    AvatarLayout { top, bottom, gradient_extension }
}

pub fn rounded_px(value: f64) -> Str {
    format!("{}px", value.round()).into()
}

fn limited(max: f64) -> f64 {
    max.round().min(COMPACT_VOICE_CALL_HEIGHT_MAX).max(COMPACT_VOICE_CALL_HEIGHT_MIN)
}
pub fn max_height_in_window(window_height: f64) -> f64 {
    limited(window_height - CHAT_AREA_RESERVATION)
}
pub fn max_height_in_layout(available_span: f64, chat_reservation: f64) -> f64 {
    limited(available_span - chat_reservation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatars_keep_clear_of_the_bar() {
        let layout = avatar_layout(400.0, Some(0.0));
        assert_eq!(rounded_px(layout.bottom), "119px");
        assert_eq!(rounded_px(layout.top), "26px");
        assert_eq!(avatar_layout(0.0, None).top, 48.0);
        assert_eq!(max_height_in_window(300.0), 320.0);
        assert_eq!(max_height_in_layout(2000.0, 100.0), 1049.0);
    }
}
