// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageQueue.tsx

use super::{commands, MessageQueueStore};
use crate::messaging::dm_action_error::show_dm_action_error_modal;
use crate::messaging::draft_commands;
use crate::messaging::polls_rollout::{polls_rollout, polls_unavailable_descriptor};
use crate::messaging::retry_after_utils::resolve_retry_after_ms;
use crate::messaging::send_error::SendError;
use crate::messaging::system_message::create_system_message;
use crate::messaging::upload::cloud_upload;
use crate::slots::{self, MessageSendFailed};
use crate::slowmode::slowmode_commands;
use crate::{runtime_config, selected_channel};
use base::constants::api_error_codes::api_error_codes;
use base::{tr, Id, Str};
use host::session::session;

/// What the window says in the channel itself, instead of a dialog.
fn spoken_refusal(error: &SendError) -> Option<Str> {
    let answer = error.http()?;
    match answer.code.as_deref()? {
        api_error_codes::COMMUNITY_MEMBER_DMS_DISABLED => Some(tr!(
            "Your message could not be delivered. A community you share with this person has turned off direct messages between members who aren't friends."
        )),
        api_error_codes::CANNOT_SEND_MESSAGES_TO_USER => {
            let path = [tr!("User settings"), tr!("Privacy & safety"), tr!("Communication")].join(" > ");
            Some(tr!(
                "Your message could not be delivered. This is usually because you don't share a community with the recipient or the recipient is only accepting direct messages from friends. You may also need to adjust your own direct message privacy settings in {directMessagePrivacySettingsPath}.",
                directMessagePrivacySettingsPath = path
            ))
        }
        api_error_codes::UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES => {
            Some(tr!("Your message could not be delivered. You need to claim your account to send direct messages."))
        }
        api_error_codes::UNCLAIMED_ACCOUNT_CANNOT_SEND_MESSAGES => {
            Some(tr!("Your message could not be delivered. You need to claim your account to send messages."))
        }
        api_error_codes::NEW_CONVERSATIONS_LIMITED | api_error_codes::ACCOUNT_LIMITED => {
            answer.message.clone().filter(|message| !message.is_empty())
        }
        api_error_codes::POLLS_UNAVAILABLE => Some(polls_unavailable_descriptor()),
        api_error_codes::CONTENT_BLOCKED if rx::untracked(|| runtime_config().is_self_hosted()) => Some(tr!(
            "Your message could not be delivered because it was flagged by our safety systems. If you believe this is a mistake, please contact the administrators of this instance."
        )),
        api_error_codes::CONTENT_BLOCKED => Some(tr!(
            "Your message could not be delivered because it was flagged by our safety systems. If you believe this is a mistake, please contact support."
        )),
        _ => None,
    }
}

impl MessageQueueStore {
    pub(super) fn handle_send_error(&self, channel_id: Id, nonce: Id, error: &SendError, has_attachments: bool) {
        commands::send_error(channel_id, nonce);
        if has_attachments {
            self.restore_failed_message(channel_id, nonce);
        }
        if error.is_account_transition() {
            return;
        }
        let Some(text) = spoken_refusal(error) else {
            return show_error_modal(error, channel_id, has_attachments);
        };
        if error.has_code(api_error_codes::POLLS_UNAVAILABLE) {
            polls_rollout().handle_unavailable();
        }
        commands::create_optimistic(channel_id, &create_system_message(channel_id, text));
        let elsewhere = || rx::untracked(|| selected_channel().current_channel_id()) != Some(channel_id);
        if let Some(answer) = error.http().filter(|_| error.has_code(api_error_codes::NEW_CONVERSATIONS_LIMITED) && elsewhere()) {
            show_dm_action_error_modal(answer);
        }
    }

    /// Text, files and reply go back into the composer.
    pub(super) fn restore_failed_message(&self, channel_id: Id, nonce: Id) {
        if let Some(upload) = rx::untracked(|| cloud_upload().get_message_upload(nonce)) {
            let metadata = &upload.metadata;
            cloud_upload().restore_attachments_to_textarea(nonce);
            let content = metadata.content.as_deref().unwrap_or_default();
            draft_commands::create_draft(session().account_key().as_deref(), channel_id, content, None);
            if let Some(message_id) = metadata.message_reference.as_ref().and_then(|reference| reference.message_id.value().copied()) {
                let mentioning = metadata.allowed_mentions.as_ref().and_then(|allowed| allowed.replied_user.value().copied());
                commands::start_reply(channel_id, message_id, mentioning.unwrap_or(true));
            }
        }
        commands::delete_optimistic(channel_id, nonce);
    }
}

fn show_error_modal(error: &SendError, channel_id: Id, has_attachments: bool) {
    if *error == SendError::PresignedUploadFallbackUnavailable {
        slots::ATTACHMENT_UPLOAD_CONNECTIVITY.call(());
    } else if error.is_slowmode_error() {
        let retry_after_ms = slowmode_commands::clamp_slowmode_retry_after_ms(error.http().and_then(resolve_retry_after_ms));
        if retry_after_ms <= 0.0 {
            slots::MESSAGE_SEND_FAILED.call(MessageSendFailed { has_attachments, reason: None });
            return;
        }
        slowmode_commands::update_slowmode_remaining(channel_id, retry_after_ms);
        slots::SLOWMODE_RATE_LIMITED.call((retry_after_ms / 1000.0).ceil());
    } else if error.has_code(api_error_codes::FEATURE_TEMPORARILY_DISABLED) && error.http().is_some_and(|error| error.status == 403) {
        slots::FEATURE_TEMPORARILY_DISABLED.call(());
    } else if error.has_code(api_error_codes::EXPLICIT_CONTENT_CANNOT_BE_SENT) {
        slots::MATURE_CONTENT_REJECTED.call(Some(channel_id));
    } else if error.has_code(api_error_codes::FILE_SIZE_TOO_LARGE) {
        slots::FILE_SIZE_TOO_LARGE.call(());
    } else if !error.is_abort_error() {
        // "Try again" is no help when Relay says what is wrong.
        let answer = error.http().filter(|error| error.code.as_ref().is_some_and(|code| code.starts_with("RELAY_")));
        let reason = answer.and_then(|answer| answer.message.clone());
        slots::MESSAGE_SEND_FAILED.call(MessageSendFailed { has_attachments, reason });
    }
}
