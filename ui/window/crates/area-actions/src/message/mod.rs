// SPDX-License-Identifier: AGPL-3.0-or-later

//! What can be done with a message: the bar over it, its menu, and forwarding it.

mod forward;
mod message_action_bar;
mod message_action_bar_shift_key;
mod message_action_menu;
mod message_action_utils;
mod message_context_menu;
mod quick_reaction_store;
mod quick_reactions_row;
mod use_kept_selection;

use message_action_utils::{get_message_permissions, go_to_adjacent_message, request_message_reply, run_message_command};
use state::slots::{self, MessageAbilities, MessagePermissions};
use view::prelude::untracked;

pub fn register() {
    slots::FORWARD_MESSAGE.fill(forward::open_forward_modal);
    slots::MESSAGE_ABILITIES.fill(|(message, channel)| {
        let may = get_message_permissions(&message, channel.as_ref());
        // Forwarding is among what Relay does not offer; only its shortcut is left.
        MessageAbilities { can_reply: may.is_some_and(|may| may.can_send_messages), can_forward: false }
    });
    slots::MESSAGE_PERMISSIONS.fill(|(message, channel)| {
        let may = get_message_permissions(&message, Some(&channel))?;
        Some(MessagePermissions { can_send_messages: may.can_send_messages, can_edit_message: may.can_edit_message })
    });
    slots::REPLY_TO_MESSAGE.fill(|(message, channel)| untracked(|| request_message_reply(&message, channel.as_ref(), None)));
    slots::MESSAGE_ACTION_BAR.fill(message_action_bar::message_action_bar);
    slots::MESSAGE_MENU.fill(message_context_menu::message_menu);
    slots::MESSAGE_COMMAND.fill(run_message_command);
    slots::ADJACENT_MESSAGE.fill(go_to_adjacent_message);
    slots::CONFIRM_ABOUT_MESSAGE.fill(shared::confirm_modal::open_about_message);
}
