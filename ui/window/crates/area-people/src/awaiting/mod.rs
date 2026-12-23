// SPDX-License-Identifier: AGPL-3.0-or-later

//! What several areas need and no crate of all has yet; goes to `shared` unchanged.

mod avatar;
mod hover;
mod user_tag;

pub use avatar::{Avatar, ListStatusAwareAvatar, StatusAwareAvatar};
pub use hover::use_hover;
pub use user_tag::{UserTag, UserTagVariant};
