// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageEditContentUtils.ts

use state::messaging::message_request_utils::ApiMessageEditAttachmentMetadata;
use state::{advanced_settings, Message};

pub fn is_attachment_only_message(message: &Message) -> bool {
    message.content.is_empty() && !message.attachments.is_empty()
}

pub fn can_submit_empty_message_edit(message: &Message) -> bool {
    advanced_settings().keep_attachments_on_empty_message_edit() && !message.attachments.is_empty()
}

pub fn build_existing_attachment_edit_references(message: &Message) -> Vec<ApiMessageEditAttachmentMetadata> {
    let reference = |id: base::Id| ApiMessageEditAttachmentMetadata { id: id.to_string().into(), ..Default::default() };
    message.attachments.iter().map(|attachment| reference(attachment.id)).collect()
}
