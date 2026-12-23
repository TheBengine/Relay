// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/BaseAvatar.tsx: `getAvatarStatusBox`, `getCustomAvatarStatusBox`

use super::avatar_status_layout::AvatarStatusLayout;
use super::dynamic_avatar_mask::AvatarStatusBox;

pub(super) fn regular_avatar_status_box(
    layout: &AvatarStatusLayout,
    is_typing: bool,
    is_mobile_online: bool,
) -> AvatarStatusBox {
    let base = layout.inner_status_width.min(layout.inner_status_height);
    let cutout_padding = (layout.cutout_radius - base / 2.0).max(0.0);
    if is_typing {
        return AvatarStatusBox {
            width: layout.inner_typing_width,
            height: layout.inner_typing_height,
            right: layout.inner_typing_right,
            bottom: layout.inner_typing_bottom,
            radius: layout.inner_typing_height / 2.0,
            cutout_padding,
        };
    }
    AvatarStatusBox {
        width: layout.inner_status_width,
        height: layout.inner_status_height,
        right: layout.inner_status_right,
        bottom: layout.inner_status_bottom,
        radius: if is_mobile_online { 0.0 } else { layout.inner_status_height / 2.0 },
        cutout_padding,
    }
}

/// How large a badge in place of the status is, compared with the status.
pub(super) struct CustomBadgeSize {
    pub scale: f64,
    /// Of the avatar.
    pub max_size_ratio: Option<f64>,
    pub cutout_padding_scale: f64,
}

pub(super) fn custom_avatar_status_box(
    layout: &AvatarStatusLayout,
    size: f64,
    badge: CustomBadgeSize,
) -> AvatarStatusBox {
    let (width, height) = (layout.inner_status_width, layout.inner_status_height);
    let scale = if badge.scale.is_finite() { badge.scale.max(1.0) } else { 1.25 };
    let padding_scale =
        if badge.cutout_padding_scale.is_finite() { badge.cutout_padding_scale.max(1.0) } else { 1.2 };
    let largest = badge.max_size_ratio.filter(|ratio| ratio.is_finite() && *ratio > 0.0);
    let base = width.min(height);
    let badge_size = (base * scale).min(largest.map_or(f64::INFINITY, |ratio| size * ratio)).max(base);
    let center_x = size - layout.inner_status_right - width / 2.0;
    let center_y = size - layout.inner_status_bottom - height / 2.0;
    let base_padding = (layout.cutout_radius - base / 2.0).max(0.0);
    AvatarStatusBox {
        width: badge_size,
        height: badge_size,
        right: size - center_x - badge_size / 2.0,
        bottom: size - center_y - badge_size / 2.0,
        radius: badge_size / 2.0,
        cutout_padding: (base_padding * padding_scale).max(badge_size * 0.18),
    }
}
