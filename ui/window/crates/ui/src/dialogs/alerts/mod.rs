// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/alerts

//! Windows that say that something did not work: `show_generic_error_modal(None, tr!("Failed to save"))`.

mod channel_delete_failed_modal;
mod dm_action_error_modal;
mod expression_clone_failed_modal;
mod feature_temporarily_disabled_modal;
mod generic_error_modal;
mod generic_error_modal_commands;
mod rate_limited_confirm_modal;
mod voice_member_moderation_failed_modal;

pub use channel_delete_failed_modal::{show_channel_delete_failed_modal, DeleteSubject};
pub use dm_action_error_modal::show_dm_action_error_modal;
pub use expression_clone_failed_modal::{show_expression_clone_failed_modal, ExpressionKind};
pub use feature_temporarily_disabled_modal::FeatureTemporarilyDisabledModal;
pub use generic_error_modal::GenericErrorModal;
pub use generic_error_modal_commands::*;
pub use rate_limited_confirm_modal::RateLimitedConfirmModal;
pub use voice_member_moderation_failed_modal::show_voice_member_moderation_failed_modal;

/// `CommonErrorModalDescriptors.ts`
pub const GENERIC_ERROR_BODY: &str = "Something went wrong. Please try again in a moment.";
pub const RATE_LIMITED_ERROR_TITLE: &str = "You're going too fast";
pub const RATE_LIMITED_ERROR_BODY: &str = "Please wait a moment and try again.";
