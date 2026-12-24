// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::user::user_settings::AnimatedMediaKind;
use base::Str;

crate::slots! {
    /// `AccountTheme.updateServerTheme`: the theme that the account has on the server.
    pub SERVER_THEME(Str);
    /// `Accessibility.keep...UnderReducedMotion`: whether these move although motion is reduced.
    pub KEEP_UNDER_REDUCED_MOTION(AnimatedMediaKind) -> bool;
}
