// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/AvatarStatusLayout.ts

use crate::constants::avatar_status_geometry::status_geometry;
use crate::constants::typing_constants::{TYPING_BRIDGE_RIGHT_SHIFT_RATIO, TYPING_WIDTH_MULTIPLIER};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AvatarStatusLayout {
    pub supports_status: bool,
    pub inner_status_width: f64,
    pub inner_status_height: f64,
    pub inner_typing_width: f64,
    pub inner_typing_height: f64,
    pub inner_status_right: f64,
    pub inner_status_bottom: f64,
    pub inner_typing_right: f64,
    pub inner_typing_bottom: f64,
    pub cutout_cx: f64,
    pub cutout_cy: f64,
    pub cutout_radius: f64,
}

/// `Math.round`.
pub(crate) fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

pub fn avatar_status_layout(size: f64, is_mobile: bool) -> AvatarStatusLayout {
    let geometry = status_geometry(size, is_mobile);
    let status_size = geometry.size;
    let status_height = geometry.phone.map_or(status_size, |(_, height)| height);
    let typing_width = round(status_size * TYPING_WIDTH_MULTIPLIER);
    let typing_extension = (typing_width - status_size).max(0.0);
    let inner_status_right = size - geometry.cx - status_size / 2.0;
    AvatarStatusLayout {
        supports_status: size > 16.0,
        inner_status_width: status_size,
        inner_status_height: status_height,
        inner_typing_width: typing_width,
        inner_typing_height: status_size,
        inner_status_right,
        inner_status_bottom: size - geometry.cy - status_height / 2.0,
        inner_typing_right: inner_status_right - typing_extension * TYPING_BRIDGE_RIGHT_SHIFT_RATIO,
        inner_typing_bottom: size - geometry.cy - status_size / 2.0,
        cutout_cx: geometry.cx,
        cutout_cy: geometry.cy,
        cutout_radius: geometry.radius,
    }
}
