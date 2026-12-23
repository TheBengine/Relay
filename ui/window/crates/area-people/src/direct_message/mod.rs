// SPDX-License-Identifier: AGPL-3.0-or-later

mod action_button;
pub mod add_friend_view;
mod direct_message_layout;
mod direct_message_list;
mod dm_channel_view;
mod dm_friends_view;
mod dm_list_helpers;
mod dm_list_item;
mod dm_welcome_section;
mod empty_state_view;
mod friend_list_item;
mod friends_list;
mod friends_list_section;
mod group_dm_welcome_section;
mod personal_notes_welcome_section;

use direct_message_layout::DMLayout;
use state::slots;
use view::prelude::*;

pub fn register() {
    slots::DM_LAYOUT.fill(|inside| jsx! { <DMLayout>{inside}</DMLayout> });
    slots::DM_CHANNEL_VIEW.fill(|channel_id| jsx! { <dm_channel_view::DMChannelView channelId={channel_id} /> });
    slots::DM_WELCOME_SECTION.fill(|(user_id, channel)| jsx! { <dm_welcome_section::DMWelcomeSection userId={user_id} channel={channel} /> });
    slots::GROUP_DM_WELCOME_SECTION.fill(|channel| jsx! { <group_dm_welcome_section::GroupDMWelcomeSection channel={channel} /> });
    slots::PERSONAL_NOTES_WELCOME_SECTION.fill(|user_id| jsx! { <personal_notes_welcome_section::PersonalNotesWelcomeSection userId={user_id} /> });
}
