// SPDX-License-Identifier: AGPL-3.0-or-later

//! Controls that ask the stores themselves, and are used by every area: a person's picture with their
//! status, the number of mentions, and pictures that move only while the pointer is over them.

pub mod avatar;
pub mod mention_badge;
pub mod status_aware_avatar;
pub mod use_animated_image_url;
pub mod use_animated_media_playback;
pub mod use_hover;
pub mod use_save_data;
pub mod use_should_animate;

pub use avatar::Avatar;
pub use mention_badge::{MentionBadge, MentionBadgeAnimated};
pub use status_aware_avatar::{ListStatusAwareAvatar, StatusAwareAvatar};
pub use use_hover::use_hover;
