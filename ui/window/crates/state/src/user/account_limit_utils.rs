// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/utils/AccountLimitUtils.ts

use crate::slots::{self, ErrorDialog};
use crate::users;
use base::constants::api_error_codes::api_error_codes;
use base::{tr, Str};
use host::http::Error;

pub fn account_limited_notice() -> Str {
    tr!("Messaging is paused on your account. Check your email for a quick step to continue.")
}
pub fn account_limited_title() -> Str {
    tr!("Messaging is paused")
}

pub fn show_account_limited_modal(server_message: Option<Str>) {
    let message = server_message.filter(|message| !message.is_empty()).unwrap_or_else(account_limited_notice);
    slots::ERROR_DIALOG.call(ErrorDialog { title: account_limited_title(), message });
}

/// Whether that was it; then the person has been told.
pub fn handle_account_limited_error(error: &Error) -> bool {
    let limited = error.has_code(api_error_codes::ACCOUNT_LIMITED);
    if limited {
        show_account_limited_modal(error.message.clone());
    }
    limited
}

pub fn block_if_account_limited() -> bool {
    let limited = rx::untracked(|| users().current_user()).is_some_and(|user| user.is_account_limited());
    if limited {
        show_account_limited_modal(None);
    }
    limited
}
