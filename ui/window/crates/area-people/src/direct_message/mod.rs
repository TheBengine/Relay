// SPDX-License-Identifier: AGPL-3.0-or-later

mod action_button;
pub mod add_friend_view;
mod direct_message_layout;
mod direct_message_list;
mod dm_friends_view;
mod dm_list_helpers;
mod dm_list_item;
mod empty_state_view;
mod friend_list_item;
mod friends_list;
mod friends_list_section;

use direct_message_layout::DMLayout;
use state::slots;
use view::prelude::*;

pub fn register() {
    slots::DM_LAYOUT.fill(|inside| jsx! { <DMLayout>{inside}</DMLayout> });
}
