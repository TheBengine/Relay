// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/accessibility/state/MessageGroupSpacing.ts and MessagePresentationDefaults.ts

use super::accessibility_settings::AccessibilityPatch;

pub const COMFY_MESSAGE_GROUP_SPACING_DEFAULT: f64 = 16.0;
pub const COMPACT_MESSAGE_GROUP_SPACING_DEFAULT: f64 = 0.0;
pub const DEFAULT_MESSAGE_GUTTER_PX: f64 = 16.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MessageGroupSpacing {
    pub comfy: f64,
    pub compact: f64,
}

pub fn default_message_group_spacing(message_display_compact: bool) -> f64 {
    if message_display_compact { COMPACT_MESSAGE_GROUP_SPACING_DEFAULT } else { COMFY_MESSAGE_GROUP_SPACING_DEFAULT }
}

pub fn message_group_spacing_patch(message_display_compact: bool, spacing: f64) -> AccessibilityPatch {
    if message_display_compact {
        AccessibilityPatch { compact_message_group_spacing: Some(spacing), ..Default::default() }
    } else {
        AccessibilityPatch { message_group_spacing: Some(spacing), ..Default::default() }
    }
}

/// Settings from when there was one spacing for both ways of showing messages.
pub fn migrate_legacy_message_group_spacing(legacy: f64, message_display_compact: bool) -> MessageGroupSpacing {
    if legacy == default_message_group_spacing(message_display_compact) {
        MessageGroupSpacing { comfy: COMFY_MESSAGE_GROUP_SPACING_DEFAULT, compact: COMPACT_MESSAGE_GROUP_SPACING_DEFAULT }
    } else {
        MessageGroupSpacing { comfy: legacy, compact: legacy }
    }
}
