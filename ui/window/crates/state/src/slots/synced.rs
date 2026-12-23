// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::user::user_settings::AnimatedMediaKind;
use base::Str;

/// Something did not work, shown over a window that is itself inside `portal_host`.
#[derive(Clone, Debug, PartialEq)]
pub struct ErrorDialogIn {
    pub title: Str,
    pub message: Str,
    pub portal_host: web_sys::HtmlElement,
}

crate::slots! {
    pub ERROR_DIALOG_IN(ErrorDialogIn);
    /// `AccountTheme.updateServerTheme`: the theme that the account has on the server.
    pub SERVER_THEME(Str);
    /// `Accessibility.keep...UnderReducedMotion`: whether these move although motion is reduced.
    pub KEEP_UNDER_REDUCED_MOTION(AnimatedMediaKind) -> bool;
}
