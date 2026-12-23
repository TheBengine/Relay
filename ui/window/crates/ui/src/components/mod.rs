// SPDX-License-Identifier: AGPL-3.0-or-later

//! `features/ui/components`.

pub mod avatar_status_box;
pub mod avatar_status_layout;
pub mod base_avatar;
pub mod copy_button;
pub mod dynamic_avatar_mask;
pub mod focus_ring_wrapper;
pub mod form;
pub mod inline_edit;
pub mod mention_badge;
pub mod pagination;
pub mod slider;
pub mod spinner;
pub mod status_indicator;
pub mod svg_masks;
pub mod switch_group;

pub use base_avatar::BaseAvatar;
pub use status_indicator::{StatusAppearance, StatusIndicator};
pub use svg_masks::SVGMasks;
