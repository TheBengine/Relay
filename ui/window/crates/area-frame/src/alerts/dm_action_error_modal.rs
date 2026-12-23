// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/alerts/DmActionErrorModal.tsx

// Without `promptForAccountTier`: Relay reports every account as verified.

use super::common_error_modal_descriptors::{GENERIC_ERROR_BODY, RATE_LIMITED_ERROR_BODY, RATE_LIMITED_ERROR_TITLE};
use super::generic_error_modal_commands::GenericError;
use base::constants::api_error_codes::api_error_codes as codes;
use base::{tr, Str};
use host::http::{Error, Kind};

fn resolve_dm_action_error_content(code: Option<&str>, api_message: Option<&Str>) -> (Str, Str) {
    let said_or = |text: Str| api_message.filter(|message| !message.is_empty()).cloned().unwrap_or(text);
    let generic_title = || tr!("Couldn't start this conversation");
    let cannot_message_title = || tr!("You can't message this user");
    let cannot_message = || tr!("They might not be accepting messages from you, or you no longer share a community.");
    match code.unwrap_or_default() {
        codes::NEW_CONVERSATIONS_LIMITED => (generic_title(), said_or(tr!(GENERIC_ERROR_BODY))),
        codes::ACCOUNT_LIMITED => (
            tr!("Messaging is paused"),
            said_or(tr!("Messaging is paused on your account. Check your email for a quick step to continue.")),
        ),
        codes::CANNOT_SEND_MESSAGES_TO_USER => (cannot_message_title(), cannot_message()),
        codes::COMMUNITY_MEMBER_DMS_DISABLED => (cannot_message_title(), said_or(cannot_message())),
        codes::UNKNOWN_USER => (tr!("User not found"), tr!("This user no longer exists. Refresh and try again.")),
        codes::RATE_LIMITED => (tr!(RATE_LIMITED_ERROR_TITLE), tr!(RATE_LIMITED_ERROR_BODY)),
        codes::UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES => (
            tr!("Claim your account"),
            tr!("You need to claim your account before you can start a direct message."),
        ),
        codes::DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED => (
            tr!("Confirm your email"),
            tr!("You need to confirm your email address before you can start a direct message."),
        ),
        codes::MAX_GROUP_DM_RECIPIENTS => (
            tr!("This group has too many people"),
            tr!("You've added more people than a group DM allows. Remove a few and try again."),
        ),
        codes::MAX_GROUP_DMS => (
            tr!("You're at the group DM limit"),
            tr!("You or someone you're adding already has the maximum number of group DMs open. Leave one and try again."),
        ),
        _ => (generic_title(), tr!(GENERIC_ERROR_BODY)),
    }
}

pub fn show_dm_action_error_modal(error: &Error) {
    // Only what the server said, not "no connection" and the like.
    let refused = matches!(error.kind, Kind::Refused);
    let code = error.code.clone().filter(|_| refused);
    let api_message = error.message.clone().filter(|_| refused);
    GenericError::new(move || resolve_dm_action_error_content(code.as_deref(), api_message.as_ref()))
        .data_flx("app.dm-action-error-modal.generic-error-modal")
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_the_server_said_where_it_helps() {
        let (said, nothing) = (Str::Static("Not today."), Str::Static(""));
        let text = |code, said| resolve_dm_action_error_content(code, said).1;
        assert_eq!(text(Some(codes::COMMUNITY_MEMBER_DMS_DISABLED), Some(&said)), "Not today.");
        assert_eq!(text(Some(codes::NEW_CONVERSATIONS_LIMITED), Some(&nothing)), GENERIC_ERROR_BODY);
        assert_eq!(text(Some(codes::UNKNOWN_USER), Some(&said)), "This user no longer exists. Refresh and try again.");
        assert_eq!(
            resolve_dm_action_error_content(None, Some(&said)),
            ("Couldn't start this conversation".into(), GENERIC_ERROR_BODY.into())
        );
    }
}
