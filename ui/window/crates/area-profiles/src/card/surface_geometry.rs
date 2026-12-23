// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/constants/UserProfileSurfaceGeometry.ts

use ui::constants::avatar_status_geometry::status_geometry;
use ui_base::theme::rem_from_px;
use view::prelude::*;

const POPOUT_AVATAR_SIZE: f64 = 80.0;
pub const MODAL_AVATAR_SIZE: f64 = 120.0;
const POPOUT_AVATAR_LEFT: f64 = 10.0;
const POPOUT_AVATAR_TOP: f64 = 55.0;
pub const MODAL_AVATAR_LEFT: f64 = 16.0;
const POPOUT_WIDTH: f64 = 300.0;
pub const POPOUT_BANNER_HEIGHT: f64 = 105.0;
pub const POPOUT_HEADER_HEIGHT: f64 = 140.0;

pub fn avatar_status_border(avatar_size: f64) -> f64 {
    status_geometry(avatar_size, false).border_width
}
fn outer_radius(avatar_size: f64) -> f64 {
    avatar_size / 2.0 + avatar_status_border(avatar_size)
}

/// The hole that the picture leaves in the banner.
#[derive(Clone, Copy, PartialEq)]
pub struct Cutout {
    pub width: f64,
    pub height: f64,
    cx: f64,
    pub cy: f64,
    pub r: f64,
}
impl Cutout {
    pub fn cx(&self) -> f64 {
        let is_rtl = view::dom::document().document_element().and_then(|root| root.get_attribute("dir")).as_deref() == Some("rtl");
        if is_rtl { self.width - self.cx } else { self.cx }
    }
    pub fn view_box(&self) -> String {
        format!("0 0 {} {}", self.width, self.height)
    }
}

pub fn popout_banner_avatar_cutout() -> Cutout {
    let r = outer_radius(POPOUT_AVATAR_SIZE);
    Cutout { width: POPOUT_WIDTH, height: POPOUT_BANNER_HEIGHT, cx: POPOUT_AVATAR_LEFT + r, cy: POPOUT_AVATAR_TOP + r, r }
}
pub fn modal_banner_avatar_cutout() -> Cutout {
    let r = outer_radius(MODAL_AVATAR_SIZE);
    Cutout { width: 600.0, height: 210.0, cx: MODAL_AVATAR_LEFT + r, cy: 210.0, r }
}

pub fn popout_geometry_style() -> Style {
    style! {
        "--profile-popout-content-width" => rem_from_px(POPOUT_WIDTH),
        "--profile-popout-content-height" => rem_from_px(520),
        "--profile-popout-border-width" => rem_from_px(2.5),
        "--profile-popout-avatar-size" => rem_from_px(POPOUT_AVATAR_SIZE),
        "--profile-popout-avatar-border" => rem_from_px(avatar_status_border(POPOUT_AVATAR_SIZE)),
        "--profile-popout-avatar-left" => rem_from_px(POPOUT_AVATAR_LEFT),
        "--profile-popout-avatar-top" => rem_from_px(POPOUT_AVATAR_TOP),
        "--profile-popout-banner-height" => rem_from_px(POPOUT_BANNER_HEIGHT),
        "--profile-popout-header-height" => rem_from_px(POPOUT_HEADER_HEIGHT),
    }
}
pub fn modal_geometry_style() -> Style {
    style! {
        "--profile-modal-avatar-size" => rem_from_px(MODAL_AVATAR_SIZE),
        "--profile-modal-avatar-border" => rem_from_px(avatar_status_border(MODAL_AVATAR_SIZE)),
        "--profile-modal-avatar-left" => rem_from_px(MODAL_AVATAR_LEFT),
        "--profile-modal-avatar-top" => rem_from_px(-outer_radius(MODAL_AVATAR_SIZE)),
    }
}
