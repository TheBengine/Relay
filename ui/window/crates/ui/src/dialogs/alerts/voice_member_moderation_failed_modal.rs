// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/alerts/VoiceMemberModerationFailedModal.tsx

use super::{show_generic_error_modal, GENERIC_ERROR_BODY};
use base::constants::api_error_codes::api_error_codes as codes;

/// `code` of the refusal: `error.code.as_deref()`.
pub fn show_voice_member_moderation_failed_modal(code: Option<&str>, fallback_title: &'static str) {
    let (title, message) = match code {
        Some(codes::MISSING_PERMISSIONS) => ("You can't do that", "You don't have permission to do this to this member."),
        Some(codes::USER_NOT_IN_VOICE) => ("They left the call", "This member isn't connected to voice any more."),
        Some(codes::UNKNOWN_MEMBER) => {
            ("Member not found", "This member is no longer in the community. Refresh and try again.")
        }
        _ => (fallback_title, GENERIC_ERROR_BODY),
    };
    show_generic_error_modal(Some(title.into()), message);
}
