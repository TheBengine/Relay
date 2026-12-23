// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/alerts/DmActionErrorModal.tsx

use super::{show_generic_error_modal, GENERIC_ERROR_BODY, RATE_LIMITED_ERROR_BODY, RATE_LIMITED_ERROR_TITLE};
use base::constants::api_error_codes::api_error_codes as codes;
use base::Str;

/// `code` and `message` of the refusal. The cases of unclaimed accounts and unconfirmed addresses are left out: only Fluxer has them.
// TODO: promptForAccountTier (features/auth/utils/AccountTierPrompt) comes first in the source.
pub fn show_dm_action_error_modal(code: Option<&str>, api_message: Option<Str>) {
    let generic = "Couldn't start this conversation";
    let cannot = "They might not be accepting messages from you, or you no longer share a community.";
    let said = |otherwise: &'static str| api_message.clone().filter(|text| !text.is_empty()).unwrap_or(otherwise.into());
    let (title, message): (&'static str, Str) = match code {
        Some(codes::NEW_CONVERSATIONS_LIMITED) => (generic, said(GENERIC_ERROR_BODY)),
        Some(codes::ACCOUNT_LIMITED) => (
            "Messaging is paused",
            said("Messaging is paused on your account. Check your email for a quick step to continue."),
        ),
        Some(codes::CANNOT_SEND_MESSAGES_TO_USER) => ("You can't message this user", cannot.into()),
        Some(codes::COMMUNITY_MEMBER_DMS_DISABLED) => ("You can't message this user", said(cannot)),
        Some(codes::UNKNOWN_USER) => ("User not found", "This user no longer exists. Refresh and try again.".into()),
        Some(codes::RATE_LIMITED) => (RATE_LIMITED_ERROR_TITLE, RATE_LIMITED_ERROR_BODY.into()),
        Some(codes::MAX_GROUP_DM_RECIPIENTS) => (
            "This group has too many people",
            "You've added more people than a group DM allows. Remove a few and try again.".into(),
        ),
        Some(codes::MAX_GROUP_DMS) => (
            "You're at the group DM limit",
            "You or someone you're adding already has the maximum number of group DMs open. Leave one and try again.".into(),
        ),
        _ => (generic, GENERIC_ERROR_BODY.into()),
    };
    show_generic_error_modal(Some(title.into()), message);
}
