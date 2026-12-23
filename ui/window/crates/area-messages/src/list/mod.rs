// SPDX-License-Identifier: AGPL-3.0-or-later

//! The column with the messages of a channel.

pub mod channel_message_focus_target;
pub mod channel_message_stream;
pub mod channel_messages;
pub mod channel_welcome_section;
pub mod message_stores;
pub mod message_previews;
pub mod new_message_announcer;
pub mod new_messages_bar;
pub mod placeholder_specs;
pub mod scroll_filler_skeleton;

pub use channel_message_stream::{render_channel_stream, ChannelStreamView};
pub use channel_messages::ChannelMessages;
pub use shared::messaging::use_message_list_keyboard_navigation::{use_message_list_keyboard_navigation, MessageListKeyboardNavigation};

use view::prelude::*;

pub fn register() {
    state::slots::MESSAGE_LIST.fill(|channel| jsx! { <ChannelMessages key={channel.id} channel={&channel} /> });
    message_previews::register();
}
