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

use shared::tts;
use state::slots::{self, Speech};

pub(crate) fn register() {
    slots::FORWARD_MESSAGE.fill(forward::open_forward_modal);
    slots::MESSAGE_ACTION_BAR.fill(message_action_bar::message_action_bar);
    slots::SPEECH.fill(|()| Speech { is_ready: tts::has_voices(), is_speaking: tts::is_speaking() });
    slots::MESSAGE_MENU.fill(message_context_menu::message_menu);
}
