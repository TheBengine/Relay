// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the composer and the sending queue have to say in a window of its own.

pub mod create_poll_modal;
pub mod poll_form;
pub mod sending_alerts;
pub mod use_poll_draft;
pub mod upload_alerts;

/// Fills the slots through which the stores show these.
pub(crate) fn register() {
    use state::slots;
    slots::MESSAGE_SEND_TOO_QUICK.fill(sending_alerts::show_message_send_too_quick);
    slots::MESSAGE_SEND_FAILED.fill(sending_alerts::show_message_send_failed);
    slots::MESSAGE_EDIT_TOO_QUICK.fill(sending_alerts::show_message_edit_too_quick);
    slots::PUBLISHED_MESSAGE_EDIT_LIMIT.fill(sending_alerts::show_published_message_edit_limit);
    slots::MESSAGE_CROSSPOST_LIMIT.fill(sending_alerts::show_message_crosspost_limit);
    slots::SLOWMODE_RATE_LIMITED.fill(sending_alerts::show_slowmode_rate_limited);
    slots::MATURE_CONTENT_REJECTED.fill(sending_alerts::show_mature_content_rejected);
    slots::ATTACHMENT_UPLOAD_CONNECTIVITY.fill(|()| upload_alerts::show_attachment_upload_connectivity());
    slots::FILE_SIZE_TOO_LARGE.fill(|()| upload_alerts::show_file_size_too_large(None));
    slots::TOO_MANY_ATTACHMENTS.fill(|()| upload_alerts::show_too_many_attachments());
    slots::ATTACHMENT_PERMISSION_DENIED.fill(|_| upload_alerts::show_attachment_permission_denied(false, true));
}
