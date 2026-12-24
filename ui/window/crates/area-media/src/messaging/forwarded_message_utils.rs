// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ForwardedMessageUtils.ts

use base::constants::channel_constants::channel_types::{DM, DM_PERSONAL_NOTES, GROUP_DM};
use base::Permissions;
use base::Str;
use state::channel::channel_utils::get_dm_display_name;
use state::{channels, guilds, permission, users, Channel, Guild, Message, User};
use std::rc::Rc;

/// Where a forwarded message came from, as far as this person may know.
pub struct ForwardedFrom {
    pub channel: Rc<Channel>,
    pub guild: Option<Rc<Guild>>,
    pub user: Option<Rc<User>>,
    pub display_name: Str,
}

pub fn is_direct(channel: &Channel) -> bool {
    matches!(channel.kind, DM | GROUP_DM | DM_PERSONAL_NOTES)
}

/// `useForwardedMessageContext`, followed while drawing.
pub fn forwarded_from(message: &Message) -> Option<ForwardedFrom> {
    let reference = message.message_reference.as_ref()?;
    let channel = channels().get_channel(reference.channel_id)?;
    if channel.guild_id.is_some() && !permission().can(Permissions(0), &channel) {
        return None;
    }
    let guild = reference.guild_id.cloned().and_then(|guild| guilds().get_guild(guild));
    let recipient = channel.recipient_ids.first().copied().filter(|_| channel.kind == DM);
    let user = recipient.and_then(|user| users().get_user(user));
    let name = if is_direct(&channel) { get_dm_display_name(&channel) } else { channel.name.clone().unwrap_or_default() };
    (!name.is_empty()).then_some(ForwardedFrom { channel, guild, user, display_name: name })
}
