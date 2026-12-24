// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/alerts/DmActionErrorModal.tsx

use crate::slots::{self, ErrorDialog};
use crate::user::account_limit_utils::{account_limited_notice, account_limited_title};
use base::constants::api_error_codes::api_error_codes;
use base::{tr, Str};
use host::http::Error;

fn generic_error_body() -> Str {
    tr!("Something went wrong. Please try again in a moment.")
}

fn resolve_dm_action_error_content(code: Option<&str>, api_message: Option<Str>) -> (Str, Str) {
    let said = |otherwise: Str| api_message.filter(|message| !message.is_empty()).unwrap_or(otherwise);
    let generic_title = || tr!("Couldn't start this conversation");
    let cannot_message = || {
        (tr!("You can't message this user"), tr!("They might not be accepting messages from you, or you no longer share a community."))
    };
    match code.unwrap_or_default() {
        api_error_codes::NEW_CONVERSATIONS_LIMITED => (generic_title(), said(generic_error_body())),
        api_error_codes::ACCOUNT_LIMITED => (account_limited_title(), said(account_limited_notice())),
        api_error_codes::CANNOT_SEND_MESSAGES_TO_USER => cannot_message(),
        api_error_codes::COMMUNITY_MEMBER_DMS_DISABLED => {
            let (title, message) = cannot_message();
            (title, said(message))
        }
        api_error_codes::UNKNOWN_USER => (tr!("User not found"), tr!("This user no longer exists. Refresh and try again.")),
        api_error_codes::RATE_LIMITED => (tr!("You're going too fast"), tr!("Please wait a moment and try again.")),
        api_error_codes::UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES => {
            (tr!("Claim your account"), tr!("You need to claim your account before you can start a direct message."))
        }
        api_error_codes::DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED => {
            (tr!("Confirm your email"), tr!("You need to confirm your email address before you can start a direct message."))
        }
        api_error_codes::MAX_GROUP_DM_RECIPIENTS => (
            tr!("This group has too many people"),
            tr!("You've added more people than a group DM allows. Remove a few and try again."),
        ),
        api_error_codes::MAX_GROUP_DMS => (
            tr!("You're at the group DM limit"),
            tr!("You or someone you're adding already has the maximum number of group DMs open. Leave one and try again."),
        ),
        _ => (generic_title(), generic_error_body()),
    }
}

pub fn show_dm_action_error_modal(error: &Error) {
    let (title, message) = resolve_dm_action_error_content(error.code.as_deref(), error.message.clone());
    slots::ERROR_DIALOG.call(ErrorDialog { title, message });
}
