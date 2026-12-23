// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessagePlaintextCopyUtils.ts

use super::message_copy_text_utils::build_user_message_copy_text;
use state::{slots, user_settings, Message};
use std::rc::Rc;

pub fn build_message_plaintext_copy_text(message: &Rc<Message>) -> Option<String> {
    if message.is_system_message() {
        return slots::SYSTEM_MESSAGE_TEXT.call(message.clone()).map(|text| text.to_string());
    }
    if !message.is_user_message() {
        return None;
    }
    let include_embeds = user_settings().render_embeds() && !message.suppress_embeds();
    Some(build_user_message_copy_text(message, include_embeds))
}
