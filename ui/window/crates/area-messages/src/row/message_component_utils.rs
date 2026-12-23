// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageComponentUtils.tsx

use super::system_messages::{
    CallMessage, ChannelIconChangeMessage, ChannelNameChangeMessage, GuildJoinMessage, PinSystemMessage, RecipientAddMessage,
    RecipientRemoveMessage,
};
use super::unknown_message::UnknownMessage;
use super::user_message::UserMessage;
use base::constants::channel_constants::message_types;
use state::forum::forum_channel_utils::get_post_forum;
use state::slots;
use state::{thread_guilds, users, Channel, Message};
use std::rc::Rc;
use view::prelude::*;

fn with_threads(message: &Message, channel: &Channel) -> bool {
    message.guild_id.or(channel.guild_id).is_some_and(|guild| thread_guilds().is_active(guild))
}

/// Is the message drawn as the first one of a thread?
pub fn is_thread_starter(message: &Message, channel: &Channel, force_unknown_message_type: bool) -> bool {
    message.kind == message_types::THREAD_STARTER_MESSAGE
        && !is_forced_unknown(message, force_unknown_message_type)
        && with_threads(message, channel)
}

fn is_forced_unknown(message: &Message, forced: bool) -> bool {
    forced && users().get_current_user().is_some_and(|user| user.id == message.author.id)
}

/// What draws a message, by its kind.
pub fn get_message_component(message: &Rc<Message>, channel: &Rc<Channel>, force_unknown_message_type: bool) -> Node {
    if is_forced_unknown(message, force_unknown_message_type) {
        return jsx!(<UnknownMessage />);
    }
    match message.kind {
        message_types::USER_JOIN => jsx!(<GuildJoinMessage message={message} />),
        message_types::CHANNEL_PINNED_MESSAGE => jsx!(<PinSystemMessage message={message} />),
        message_types::RECIPIENT_ADD => jsx!(<RecipientAddMessage message={message} />),
        message_types::RECIPIENT_REMOVE => jsx!(<RecipientRemoveMessage message={message} />),
        message_types::CALL => jsx!(<CallMessage message={message} />),
        message_types::CHANNEL_NAME_CHANGE => jsx!(<ChannelNameChangeMessage message={message} />),
        message_types::CHANNEL_ICON_CHANGE => jsx!(<ChannelIconChangeMessage message={message} />),
        message_types::POLL_RESULT => slots::POLL_RESULT_MESSAGE.call(message.clone()),
        message_types::THREAD_CREATED | message_types::THREAD_STARTER_MESSAGE if with_threads(message, channel) => {
            slots::THREAD_SYSTEM_MESSAGE.call(message.clone())
        }
        message_types::STAGE_START
        | message_types::STAGE_END
        | message_types::STAGE_SPEAKER
        | message_types::STAGE_RAISE_HAND
        | message_types::STAGE_TOPIC => slots::STAGE_SYSTEM_MESSAGE.call(message.clone()),
        message_types::DEFAULT | message_types::REPLY | message_types::CLIENT_SYSTEM => {
            if message.id == channel.id && get_post_forum(channel).is_some() {
                return jsx!(<><UserMessage />{slots::FORUM_POST_ACTIONS.call(channel.clone())}</>);
            }
            jsx!(<UserMessage />)
        }
        // Also `ChannelFollowAddMessage`: no channel follows another in Relay.
        _ => jsx!(<UnknownMessage />),
    }
}
