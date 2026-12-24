// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/SystemMessageUtils.tsx

use base::constants::channel_constants::{message_flags, message_types};
use base::{tr, Id, Str};
use state::user::nickname_utils::{get_display_name, get_nickname};
use state::{users, Message, User};
use std::rc::Rc;
use view::prelude::*;

fn guild_join_text(message_id: Id, username: &str) -> Str {
    match message_id.timestamp() as u64 % 17 {
        0 => tr!("Glad you're here, {username}!", username),
        1 => tr!("Welcome, {username}! Make yourself at home.", username),
        2 => tr!("Hello, {username}! Nice to have you here.", username),
        3 => tr!("Hello, {username}! Jump in whenever you're ready.", username),
        4 => tr!("Hey {username}, great to see you here!", username),
        5 => tr!("Hey there, {username}! Hope you enjoy your stay.", username),
        6 => tr!("Hey, {username}, welcome aboard!", username),
        7 => tr!("Glad you made it, {username}!", username),
        8 => tr!("Welcome in, {username}!", username),
        9 => tr!("Welcome, {username}!", username),
        10 => tr!("Welcome, {username}! We're glad you're here.", username),
        11 => tr!("Welcome, {username}! Hope you enjoy your time here.", username),
        12 => tr!("Welcome, {username}! Your next conversation starts here.", username),
        13 => tr!("Welcome, {username}. We're happy to have you here.", username),
        14 => tr!("Great to see you, {username}! Welcome in.", username),
        15 => tr!("You're here, {username}! Good to have you with us.", username),
        _ => tr!("You've arrived, {username}! Let's get started.", username),
    }
}

/// One of 17 welcomes, always the same for the same message.
pub fn get_guild_join_message(message_id: Id, username: Node) -> Node {
    const PLACE: &str = "__USERNAME__";
    let text = guild_join_text(message_id, PLACE);
    let (before, after) = text.split_once(PLACE).unwrap_or((&text, ""));
    jsx! { <>{Str::from(before.to_owned())}{username}{Str::from(after.to_owned())}</> }
}

fn poll_question(message: &Message) -> Str {
    let embed = message.embeds.iter().find(|embed| embed.r#type == "poll_result");
    let fields = embed.and_then(|embed| embed.fields.value()).map_or(&[][..], |fields| &fields[..]);
    // The last one of a name counts, as in a `Map`.
    let question = fields.iter().rev().find(|field| field.name == "poll_question_text");
    question.map(|field| field.value.clone()).unwrap_or_default()
}

/// The first person mentioned: who was added or removed.
pub fn first_mentioned(message: &Message) -> (Option<Id>, Option<Rc<User>>) {
    let id = message.mentions.first().map(|user| user.id);
    (id, id.and_then(|id| users().get_user(id)))
}

/// What a system message says, without its links; `None`: it is none, or its author is not known.
pub fn stringify(message: &Message) -> Option<Str> {
    let author = users().get_user(message.author.id)?;
    let username = get_nickname(&author, None, Some(message.channel_id));
    let content = &message.content;
    let topic = Some(content).filter(|topic| !topic.is_empty());
    Some(match message.kind {
        message_types::USER_JOIN => guild_join_text(message.id, &username),
        message_types::CHANNEL_PINNED_MESSAGE => tr!("{username} pinned a message to this channel.", username),
        message_types::RECIPIENT_ADD => match first_mentioned(message).1 {
            Some(user) => {
                tr!("{username} added {userName} to the group.", username = username, userName = get_display_name(&user))
            }
            None => tr!("{username} added someone to the group.", username),
        },
        message_types::RECIPIENT_REMOVE => match first_mentioned(message) {
            (Some(id), _) if id == message.author.id => tr!("{username} has left the group.", username),
            (_, Some(user)) => {
                tr!("{username} removed {userName} from the group.", username = username, userName = get_display_name(&user))
            }
            _ => tr!("{username} removed someone from the group.", username),
        },
        message_types::CHANNEL_NAME_CHANGE => match topic {
            Some(name) => tr!("{username} changed the channel name to {newName}.", username = username, newName = name),
            None => tr!("{username} changed the channel name.", username),
        },
        message_types::CHANNEL_ICON_CHANGE => tr!("{username} changed the channel icon.", username),
        message_types::CALL => tr!("{username} started a call.", username),
        message_types::CHANNEL_FOLLOW_ADD => tr!(
            "{username} followed {name} into this channel. Messages published there will appear here.",
            username = username,
            name = content
        ),
        message_types::THREAD_CREATED => {
            tr!("{username} started a thread: {threadName}", username = username, threadName = content)
        }
        message_types::STAGE_START => match (message.mention_everyone, topic) {
            (true, Some(topic)) => tr!("{username} started the stage {topic} and mentioned everyone.", username, topic),
            (true, None) => tr!("{username} started the stage and mentioned everyone.", username),
            (false, Some(topic)) => tr!("{username} started the stage {topic}.", username, topic),
            (false, None) => tr!("{username} started the stage.", username),
        },
        message_types::STAGE_END => match (message.has_flag(message_flags::STAGE_ENDED_AUTOMATICALLY), topic) {
            (true, Some(topic)) => tr!("The stage {topic} ended.", topic),
            (true, None) => tr!("The stage ended."),
            (false, Some(topic)) => tr!("{username} ended the stage {topic}.", username, topic),
            (false, None) => tr!("{username} ended the stage.", username),
        },
        message_types::STAGE_SPEAKER => tr!("{username} is now on stage.", username),
        message_types::STAGE_RAISE_HAND => tr!("{username} raised a hand.", username),
        message_types::STAGE_TOPIC => {
            tr!("{username} changed the stage topic to {topic}.", username = username, topic = content)
        }
        message_types::POLL_RESULT => {
            tr!("{username}'s poll {question} has closed.", username = username, question = poll_question(message))
        }
        _ => return None,
    })
}
