// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_header/useChannelHeaderData.ts

use base::{texts, tr};
use state::channel::channel_utils::get_dm_display_name;
use state::user::nickname_utils::get_nickname;
use state::{users, Channel, User};
use std::rc::Rc;
use view::prelude::*;

#[derive(Clone, PartialEq, Default)]
pub struct ChannelHeaderData {
    pub is_dm: bool,
    pub is_group_dm: bool,
    pub is_personal_notes: bool,
    pub is_guild_channel: bool,
    pub recipient: Option<Rc<User>>,
    pub direct_message_name: Str,
    pub group_dm_name: Str,
    pub channel_name: Str,
}

pub fn channel_header_data(channel: Option<&Channel>) -> ChannelHeaderData {
    let Some(channel) = channel else { return ChannelHeaderData::default() };
    let (is_dm, is_group_dm, is_personal_notes) = (channel.is_dm(), channel.is_group_dm(), channel.is_personal_notes());
    let recipient = channel.recipient_ids.first().filter(|_| is_dm).and_then(|id| users().get_user(*id));
    let direct_message_name = recipient.as_ref().map(|user| get_nickname(user, None, Some(channel.id))).unwrap_or_default();
    let group_dm_name = if is_group_dm { get_dm_display_name(channel) } else { Str::default() };
    let channel_name = if recipient.is_some() {
        direct_message_name.clone()
    } else if is_group_dm {
        group_dm_name.clone()
    } else if is_personal_notes {
        tr!(texts::PERSONAL_NOTES)
    } else {
        channel.name.clone().unwrap_or_default()
    };
    ChannelHeaderData {
        is_dm,
        is_group_dm,
        is_personal_notes,
        is_guild_channel: channel.guild_id.is_some(),
        recipient,
        direct_message_name,
        group_dm_name,
        channel_name,
    }
}
