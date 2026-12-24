// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/alerts/ExpressionCloneFailedModal.tsx

use super::{show_generic_error_modal, GENERIC_ERROR_BODY};
use base::constants::api_error_codes::api_error_codes as codes;
use base::{tr, Str};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExpressionKind {
    Emoji,
    Sticker,
}

/// `code` of the refusal: `error.code.as_deref()`.
pub fn show_expression_clone_failed_modal(code: Option<&str>, kind: ExpressionKind, target_name: &str) {
    let of = |emoji, sticker| if kind == ExpressionKind::Emoji { emoji } else { sticker };
    let (title, message): (&str, Str) = match code {
        Some(codes::MISSING_PERMISSIONS) => (
            "You can't add expressions there",
            tr!("You don't have permission to add expressions in {targetName}.", targetName = target_name),
        ),
        Some(codes::MISSING_ACCESS) => (
            "Cloning is turned off",
            tr!("The community this came from has turned off cloning, so it cannot be copied."),
        ),
        Some(codes::MAX_EMOJIS | codes::MAX_STICKERS) => (
            of("Emoji slots are full", "Sticker slots are full"),
            tr!("Remove one from {targetName} to make room, then try again.", targetName = target_name),
        ),
        Some(codes::UNKNOWN_EMOJI | codes::UNKNOWN_STICKER) => {
            ("This expression is gone", tr!("It may have been deleted before it could be cloned."))
        }
        _ => (of("Couldn't clone this emoji", "Couldn't clone this sticker"), GENERIC_ERROR_BODY.into()),
    };
    show_generic_error_modal(Some(title.to_owned().into()), message);
}
