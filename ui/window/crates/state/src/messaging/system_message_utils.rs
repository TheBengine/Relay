// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/SystemMessageUtils.tsx

use super::messaging_message::Message;
use super::poll_utils::read_poll_result;
use crate::user::nickname_utils::{get_display_name, get_nickname};
use crate::users;
use base::constants::channel_constants::{message_flags, message_types};
use base::{tr, Id, Str};

/// One of 17 greetings, always the same for one message.
pub fn get_guild_join_message(message_id: Id, username: Str) -> Str {
    match message_id.timestamp() as u64 % 17 {
        0 => tr!("Glad you're here, {username}!", username = username),
        1 => tr!("Welcome, {username}! Make yourself at home.", username = username),
        2 => tr!("Hello, {username}! Nice to have you here.", username = username),
        3 => tr!("Hello, {username}! Jump in whenever you're ready.", username = username),
        4 => tr!("Hey {username}, great to see you here!", username = username),
        5 => tr!("Hey there, {username}! Hope you enjoy your stay.", username = username),
        6 => tr!("Hey, {username}, welcome aboard!", username = username),
        7 => tr!("Glad you made it, {username}!", username = username),
        8 => tr!("Welcome in, {username}!", username = username),
        9 => tr!("Welcome, {username}!", username = username),
        10 => tr!("Welcome, {username}! We're glad you're here.", username = username),
        11 => tr!("Welcome, {username}! Hope you enjoy your time here.", username = username),
        12 => tr!("Welcome, {username}! Your next conversation starts here.", username = username),
        13 => tr!("Welcome, {username}. We're happy to have you here.", username = username),
        14 => tr!("Great to see you, {username}! Welcome in.", username = username),
        15 => tr!("You're here, {username}! Good to have you with us.", username = username),
        _ => tr!("You've arrived, {username}! Let's get started.", username = username),
    }
}

/// What the system says with this message, in plain words.
pub fn stringify(message: &Message) -> Option<Str> {
    let author = users().get_user(message.author.id)?;
    let username = get_nickname(&author, None, Some(message.channel_id));
    let has_content = !message.content.is_empty();
    let mentioned = || message.mentions.first().and_then(|user| users().get_user(user.id));
    Some(match message.kind {
        message_types::USER_JOIN => get_guild_join_message(message.id, username),
        message_types::CHANNEL_PINNED_MESSAGE => {
            tr!("{username} pinned a message to this channel.", username = username)
        }
        message_types::RECIPIENT_ADD => match mentioned() {
            Some(user) => tr!(
                "{username} added {userName} to the group.",
                username = username,
                userName = get_display_name(&user)
            ),
            None => tr!("{username} added someone to the group.", username = username),
        },
        message_types::RECIPIENT_REMOVE
            if message.mentions.first().is_some_and(|user| user.id == message.author.id) =>
        {
            tr!("{username} has left the group.", username = username)
        }
        message_types::RECIPIENT_REMOVE => match mentioned() {
            Some(user) => tr!(
                "{username} removed {userName} from the group.",
                username = username,
                userName = get_display_name(&user)
            ),
            None => tr!("{username} removed someone from the group.", username = username),
        },
        message_types::CHANNEL_NAME_CHANGE if has_content => {
            tr!(
                "{username} changed the channel name to {newName}.",
                username = username,
                newName = message.content.clone()
            )
        }
        message_types::CHANNEL_NAME_CHANGE => tr!("{username} changed the channel name.", username = username),
        message_types::CHANNEL_ICON_CHANGE => tr!("{username} changed the channel icon.", username = username),
        message_types::CALL => tr!("{username} started a call.", username = username),
        message_types::CHANNEL_FOLLOW_ADD => {
            tr!(
                "{username} followed {name} into this channel. Messages published there will appear here.",
                username = username,
                name = message.content.clone()
            )
        }
        message_types::THREAD_CREATED => {
            tr!("{username} started a thread: {threadName}", username = username, threadName = message.content.clone())
        }
        message_types::STAGE_START => match (message.mention_everyone, has_content) {
            (true, true) => tr!(
                "{username} started the stage {topic} and mentioned everyone.",
                username = username,
                topic = message.content.clone()
            ),
            (true, false) => tr!("{username} started the stage and mentioned everyone.", username = username),
            (false, true) => {
                tr!("{username} started the stage {topic}.", username = username, topic = message.content.clone())
            }
            (false, false) => tr!("{username} started the stage.", username = username),
        },
        message_types::STAGE_END => {
            match (message.flags & message_flags::STAGE_ENDED_AUTOMATICALLY != 0, has_content) {
                (true, true) => tr!("The stage {topic} ended.", topic = message.content.clone()),
                (true, false) => tr!("The stage ended."),
                (false, true) => {
                    tr!("{username} ended the stage {topic}.", username = username, topic = message.content.clone())
                }
                (false, false) => tr!("{username} ended the stage.", username = username),
            }
        }
        message_types::STAGE_SPEAKER => tr!("{username} is now on stage.", username = username),
        message_types::STAGE_RAISE_HAND => tr!("{username} raised a hand.", username = username),
        message_types::STAGE_TOPIC => {
            tr!("{username} changed the stage topic to {topic}.", username = username, topic = message.content.clone())
        }
        message_types::POLL_RESULT => {
            let question = read_poll_result(&message.embeds).map(|result| result.question).unwrap_or_default();
            tr!("{username}'s poll {question} has closed.", username = username, question = question)
        }
        _ => return None,
    })
}
