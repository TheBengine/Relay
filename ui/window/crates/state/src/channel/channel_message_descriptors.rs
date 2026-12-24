// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/utils/ChannelMessageDescriptors.ts

use base::Str;

macro_rules! descriptors {
    ($($name:ident = $text:literal;)*) => {$(
        pub fn $name() -> Str {
            base::tr!($text)
        }
    )*};
}

descriptors! {
    unknown_channel_descriptor = "Unknown channel";
    close_dm_descriptor = "Close DM";
    pin_dm_descriptor = "Pin DM";
    unpin_dm_descriptor = "Unpin DM";
    pin_group_dm_descriptor = "Pin group DM";
    unpin_group_dm_descriptor = "Unpin group DM";
    delete_channel_descriptor = "Delete channel";
    delete_category_descriptor = "Delete category";
    category_deleted_descriptor = "Category deleted";
    mute_channel_descriptor = "Mute channel";
    unmute_channel_descriptor = "Unmute channel";
    mute_conversation_descriptor = "Mute conversation";
    unmute_conversation_descriptor = "Unmute conversation";
    leave_group_descriptor = "Leave group";
    delete_my_messages_descriptor = "Delete my messages";
    invite_to_community_descriptor = "Invite to community";
}
