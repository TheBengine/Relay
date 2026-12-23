// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/alerts/ChannelDeleteFailedModal.tsx

use super::{show_generic_error_modal, GENERIC_ERROR_BODY, RATE_LIMITED_ERROR_BODY, RATE_LIMITED_ERROR_TITLE};
use base::constants::api_error_codes::api_error_codes as codes;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeleteSubject {
    Channel,
    Category,
}

/// `code` of the refusal: `error.code.as_deref()`.
pub fn show_channel_delete_failed_modal(code: Option<&str>, subject: DeleteSubject) {
    let of = |channel, category| if subject == DeleteSubject::Category { category } else { channel };
    let (title, message) = match code {
        Some(codes::MISSING_PERMISSIONS) => (
            "You can't delete this",
            of("You don't have permission to delete this channel.", "You don't have permission to delete this category."),
        ),
        Some(codes::UNKNOWN_CHANNEL) => (
            "Already deleted",
            of(
                "This channel no longer exists. It may have already been deleted.",
                "This category no longer exists. It may have already been deleted.",
            ),
        ),
        Some(codes::RATE_LIMITED) => (RATE_LIMITED_ERROR_TITLE, RATE_LIMITED_ERROR_BODY),
        _ => (of("Couldn't delete this channel", "Couldn't delete this category"), GENERIC_ERROR_BODY),
    };
    show_generic_error_modal(Some(title.into()), message);
}
