// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageActionUtils.tsx, the rest is in `message_command`

//! What only the bar and the menu of a message do with it.

pub use crate::message_command::{
    get_effective_content, request_copy_message_text, request_delete_message, request_mark_message_unread,
    request_message_forward, request_message_pin, request_message_reply, request_speak_message, start_message_edit, trigger_add_reaction,
};
pub use crate::message_permissions::{get_message_permissions, MessagePermissions};
pub use crate::reactions::message_reactions::toggle_reaction;
use state::messaging::message_retry_utils::retry_failed_message;
use state::messaging::{message_commands, saved_message_commands};
use state::slots::{self, Speech};
use state::{Channel, Message};
use std::rc::Rc;
use view::prelude::*;

pub fn retry_message(message: &Message) {
    retry_failed_message(message);
}

pub fn delete_failed_message(message: &Message) {
    message_commands::delete_local(message.channel_id, message.id);
}

/// Of the button and the menu, where Shift means: do not mention.
pub fn reply_from_event(message: &Message, source_channel: Option<&Rc<Channel>>, event: &MouseEvent) {
    let in_community = source_channel.is_some_and(|channel| channel.guild_id.is_some());
    let mention = !event.shift_key() && !message.is_current_user_author() && in_community;
    request_message_reply(message, source_channel.cloned(), Some(mention));
}

/// A failure is only logged, as in the source.
pub fn set_message_bookmark(message: &Message, saved: bool) {
    if message.is_client_system_message() {
        return;
    }
    let (channel_id, message_id) = (message.channel_id, message.id);
    view::spawn(async move {
        let _ = if saved {
            saved_message_commands::create(channel_id, message_id).await
        } else {
            saved_message_commands::remove(message_id).await
        };
    });
}

pub fn speech() -> Speech {
    slots::SPEECH.call(())
}
