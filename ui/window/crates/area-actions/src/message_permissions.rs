// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageActionUtils.tsx

//! What may be done with a message. Relay has no publishing, hidden previews or deleting of one file,
//! so the menus never offer them (`relayOffers`).

use base::constants::channel_constants::{message_flags, message_states, message_types};
use base::constants::guild_constants::guild_operations;
use base::constants::thread_constants::TEXT_THREAD_PARENT_CHANNEL_TYPES;
use base::rules::guild::is_deletable;
use base::Permissions;
use state::channel::channel_utils::is_system_dm_channel;
use state::permissions::permission::On;
use state::threads::thread_action_rules::{can_create_thread_in, can_write_in_thread, ThreadCreateKind, ThreadWriteAction};
use state::{
    channel_threads, channels, guild_members, guild_verification, guilds, permission, relationships, thread_guilds, users,
    Channel, Message,
};
use std::rc::Rc;

#[derive(Clone, PartialEq)]
pub struct MessagePermissions {
    pub channel: Rc<Channel>,
    pub is_dm: bool,
    pub can_send_messages: bool,
    pub can_add_reactions: bool,
    pub can_edit_message: bool,
    pub can_delete_message: bool,
    pub can_pin_message: bool,
    pub can_forward_message: bool,
    pub can_create_thread: bool,
    pub is_previewing: bool,
}

pub fn is_embeds_suppressed(message: &Message) -> bool {
    message.flags & message_flags::SUPPRESS_EMBEDS != 0
}

fn can_create_thread_from_message(message: &Message, channel: &Channel) -> bool {
    if !thread_guilds().is_active(channel.guild_id) || !TEXT_THREAD_PARENT_CHANNEL_TYPES.contains(&channel.kind) {
        return false;
    }
    if message.state != message_states::SENT || !message.is_user_message() || message.is_client_system_message() {
        return false;
    }
    !channel_threads().has_thread(message.id) && can_create_thread_in(channel, ThreadCreateKind::FromMessage)
}

/// `source_channel`: when it is not the one the store knows. None: the channel is not known.
pub fn get_message_permissions(message: &Message, source_channel: Option<Rc<Channel>>) -> Option<MessagePermissions> {
    let channel = source_channel.or_else(|| channels().get_channel(message.channel_id))?;
    let is_dm = channel.guild_id.is_none();
    let interactions_blocked = is_system_dm_channel(&channel);
    let is_client_system = message.is_client_system_message();
    let guild = channel.guild_id.and_then(|id| guilds().get_guild(id));
    let passes_verification = channel.guild_id.is_none_or(|id| guild_verification().can_access_guild(id));
    let disabled = guild.as_ref().map_or(0, |guild| guild.disabled_operations);
    let send_message_disabled = disabled & guild_operations::SEND_MESSAGE != 0;
    let is_timed_out = guild.as_ref().is_some_and(|guild| {
        guild_members().is_user_timed_out(Some(guild.id), users().current_user_id())
    });
    let is_own = message.is_current_user_author();
    let may = |needed: Permissions| permission().can(needed, On::Channel(message.channel_id));
    let may_change = !interactions_blocked && !send_message_disabled;
    let in_thread = |action: ThreadWriteAction| !channel.is_thread() || can_write_in_thread(&channel, action);

    let can_send_messages = !is_client_system
        && !interactions_blocked
        && (is_dm || (!send_message_disabled && may(Permissions::SEND_MESSAGES) && passes_verification));
    let can_add_reactions = !is_client_system
        && message.kind != message_types::THREAD_STARTER_MESSAGE
        && !interactions_blocked
        && !relationships().is_blocked(message.author.id)
        && (is_dm
            || (disabled & guild_operations::REACTIONS == 0
                && may(Permissions::ADD_REACTIONS)
                && passes_verification
                && !is_timed_out));
    let can_delete_message =
        may_change && is_deletable(message.kind) && (is_own || (!is_dm && may(Permissions::MANAGE_MESSAGES)));
    Some(MessagePermissions {
        is_dm,
        can_send_messages,
        can_add_reactions: can_add_reactions && in_thread(ThreadWriteAction::React),
        can_edit_message: may_change && is_own && message.poll.is_none() && in_thread(ThreadWriteAction::Edit),
        can_delete_message,
        can_pin_message: may_change && (is_dm || may(Permissions::PIN_MESSAGES)) && in_thread(ThreadWriteAction::Pin),
        can_forward_message: may_change
            && !guild.as_ref().is_some_and(|guild| guild.visiting)
            && !is_client_system
            && message.poll.is_none()
            && (is_dm || permission().can(Permissions::VIEW_CHANNEL, &channel)),
        can_create_thread: can_create_thread_from_message(message, &channel),
        is_previewing: guild.is_some_and(|guild| guild.visiting),
        channel,
    })
}
