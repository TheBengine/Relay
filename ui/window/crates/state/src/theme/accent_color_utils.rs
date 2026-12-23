// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/utils/AccentColorUtils.ts; the branding of a public instance's own accounts is not there in Relay

use super::color_utils::int2hex;
use crate::user::avatar_utils::get_default_avatar_primary_color;
use crate::User;
use base::constants::app_constants::DEFAULT_ACCENT_COLOR;
use base::Str;

/// The colour chosen for the profile, else that of the picture.
pub fn get_user_accent_color(user: &User, profile_accent_color: Option<u32>) -> Str {
    if let Some(color) = profile_accent_color.or(user.avatar_color) {
        return int2hex(color);
    }
    if user.avatar.as_ref().is_none_or(|avatar| avatar.is_empty()) {
        return int2hex(get_default_avatar_primary_color(user.id));
    }
    Str::Static(DEFAULT_ACCENT_COLOR)
}
