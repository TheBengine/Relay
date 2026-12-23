// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/alerts/VoiceMemberModerationFailedModal.tsx

use super::common_error_modal_descriptors::GENERIC_ERROR_BODY;
use super::generic_error_modal_commands::GenericError;
use base::constants::api_error_codes::api_error_codes as codes;
use base::{tr, Str};
use host::http::{Error, Kind};

fn resolve_content(code: Option<&str>, fallback_title: impl FnOnce() -> Str) -> (Str, Str) {
    match code.unwrap_or_default() {
        codes::MISSING_PERMISSIONS => {
            (tr!("You can't do that"), tr!("You don't have permission to do this to this member."))
        }
        codes::USER_NOT_IN_VOICE => (tr!("They left the call"), tr!("This member isn't connected to voice anymore.")),
        codes::UNKNOWN_MEMBER => {
            (tr!("Member not found"), tr!("This member is no longer in the community. Refresh and try again."))
        }
        _ => (fallback_title(), tr!(GENERIC_ERROR_BODY)),
    }
}

/// `fallback_title` is for what the server gives no known reason for.
pub fn show_voice_member_moderation_failed_modal(error: &Error, fallback_title: impl Fn() -> Str + 'static) {
    let code = error.code.clone().filter(|_| matches!(error.kind, Kind::Refused));
    GenericError::new(move || resolve_content(code.as_deref(), &fallback_title))
        .data_flx("app.voice-member-moderation-failed-modal.generic-error-modal")
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contents() {
        let title = |code| resolve_content(code, || "Couldn't mute".into()).0;
        assert_eq!(title(Some(codes::USER_NOT_IN_VOICE)), "They left the call");
        assert_eq!((title(Some("SOMETHING")), title(None)), ("Couldn't mute".into(), "Couldn't mute".into()));
    }
}
