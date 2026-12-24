// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageGroupingUtils.ts

use base::constants::channel_constants::{message_flags, message_types};
use base::time::is_same_day;
use base::{Id, Str};
use state::user::date_formatting::get_formatted_full_date;
use state::{relationships, users, Message, User};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChannelStreamType {
    Message,
    MessageGroupBlocked,
    MessageGroupSpammer,
    Divider,
}

impl ChannelStreamType {
    pub fn is_collapsed_group(self) -> bool {
        matches!(self, Self::MessageGroupBlocked | Self::MessageGroupSpammer)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum StreamContent {
    Message(Rc<Message>),
    Items(Vec<ChannelStreamItem>),
    Text(Str),
}

#[derive(Clone, PartialEq, Debug)]
pub struct ChannelStreamItem {
    pub kind: ChannelStreamType,
    pub content: StreamContent,
    pub group_id: Option<Id>,
    pub key: Option<Id>,
    /// The ticket of the jump that lights this message up.
    pub flash_key: Option<u32>,
    pub jump_target: bool,
    pub has_unread: bool,
    pub unread_id: Option<Id>,
    pub content_key: Option<Str>,
    pub show_unread_divider_before: bool,
}

impl ChannelStreamItem {
    pub(crate) fn new(kind: ChannelStreamType, content: StreamContent) -> Self {
        Self {
            kind,
            content,
            group_id: None,
            key: None,
            flash_key: None,
            jump_target: false,
            has_unread: false,
            unread_id: None,
            content_key: None,
            show_unread_divider_before: false,
        }
    }

    /// A message of the group that begins with `group_id`.
    pub fn of_message(message: Rc<Message>, group_id: Id) -> Self {
        Self { group_id: Some(group_id), ..Self::new(ChannelStreamType::Message, StreamContent::Message(message)) }
    }
    pub fn message(&self) -> Option<&Rc<Message>> {
        match &self.content {
            StreamContent::Message(message) => Some(message),
            _ => None,
        }
    }
    /// What is inside a collapsed group.
    pub fn items(&self) -> &[ChannelStreamItem] {
        match &self.content {
            StreamContent::Items(items) => items,
            _ => &[],
        }
    }
    /// What a divider says; nothing for one that only marks the unread.
    pub fn text(&self) -> Str {
        match &self.content {
            StreamContent::Text(text) => text.clone(),
            _ => Str::EMPTY,
        }
    }
}

const MESSAGE_GROUP_TIMEOUT: f64 = (7 * 60 * 1000) as f64;

fn is_display_system(message: &Message) -> bool {
    message.kind != message_types::DEFAULT && message.kind != message_types::REPLY
}

pub fn is_new_message_group(previous: Option<&Message>, current: &Message) -> bool {
    let Some(previous) = previous else { return true };
    if current.kind == message_types::REPLY || current.is_crosspost_copy() {
        return true;
    }
    let current_is_system = is_display_system(current);
    let previous_is_system = is_display_system(previous);
    if current_is_system != previous_is_system {
        return true;
    }
    let both_from_users = current.is_user_message() && previous.is_user_message();
    let both_system = current_is_system && previous_is_system;
    if !both_system && current.kind != previous.kind && !both_from_users {
        return true;
    }
    // By number, not by name: join, call and pin messages have higher ones than `REPLY`.
    if previous.kind <= message_types::REPLY && previous.author.id != current.author.id {
        return true;
    }
    if current.webhook_id.is_some() && previous.author.username != current.author.username {
        return true;
    }
    if !is_same_day(previous.timestamp, current.timestamp) {
        return true;
    }
    if current.timestamp - previous.timestamp > MESSAGE_GROUP_TIMEOUT {
        return true;
    }
    let previous_silent = previous.has_flag(message_flags::SUPPRESS_NOTIFICATIONS);
    let current_silent = current.has_flag(message_flags::SUPPRESS_NOTIFICATIONS);
    let mentions = || !current.mentions.is_empty() || !current.mention_roles.is_empty() || current.mention_everyone;
    match (previous_silent, current_silent) {
        (false, true) => true,
        (true, false) => mentions(),
        _ => false,
    }
}

/// `LocalUserSpamOverride.isUserMarkedAsSpammer`. Own marks are a tool for Fluxer's developers, which Relay does not have.
pub fn is_user_marked_as_spammer(user: &User) -> bool {
    use base::constants::user_constants::public_user_flags::SPAMMER;
    user.flags as u64 & SPAMMER as u64 != 0
}

/// Changes when messages may fold or unfold for another reason than themselves.
pub fn get_collapsed_group_version() -> String {
    let blocked: Vec<String> = relationships().blocked_user_ids().iter().map(Id::to_string).collect();
    blocked.join(",")
}

pub fn get_collapsed_group_type(message: &Message, treat_spam: bool) -> Option<ChannelStreamType> {
    if message.is_blocked() && message.is_user_message() {
        return Some(ChannelStreamType::MessageGroupBlocked);
    }
    let is_spam = treat_spam
        && Some(message.author.id) != users().current_user_id()
        && is_user_marked_as_spammer(&message.author);
    is_spam.then_some(ChannelStreamType::MessageGroupSpammer)
}

/// The first message of the folded group that a message is in.
pub fn get_collapsed_message_group_key<'a>(
    messages: impl IntoIterator<Item = &'a Rc<Message>>,
    message_id: Id,
    treat_spam: bool,
) -> Option<Id> {
    let mut group: Option<(ChannelStreamType, Id)> = None;
    for message in messages {
        let Some(kind) = get_collapsed_group_type(message, treat_spam) else {
            group = None;
            continue;
        };
        let key = match group {
            Some((current, key)) if current == kind => key,
            _ => message.id,
        };
        group = Some((kind, key));
        if message.id == message_id {
            return Some(key);
        }
    }
    None
}

/// What `createChannelStream` reads of `ChannelMessages`.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct StreamJump {
    pub destination_id: Option<Id>,
    pub highlight: bool,
    pub ticket: Option<u32>,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct StreamOptions {
    pub jump: StreamJump,
    pub oldest_unread_message_id: Option<Id>,
    pub treat_spam: bool,
    pub hide_blocked: bool,
}

/// `createChannelStream`: the messages of a channel, oldest first, with days, folded groups and the place of the unread.
pub fn create_channel_stream<'a>(
    messages: impl IntoIterator<Item = &'a Rc<Message>>,
    options: StreamOptions,
) -> Vec<ChannelStreamItem> {
    let StreamOptions { jump, oldest_unread_message_id, treat_spam, hide_blocked } = options;
    let mut stream: Vec<ChannelStreamItem> = Vec::new();
    let mut last_date_divider: Option<f64> = None;
    let mut group_id: Option<Id> = None;
    let mut last_in_group: Option<Rc<Message>> = None;
    let mut unread_timestamp = oldest_unread_message_id.map(Id::timestamp);
    for message in messages {
        let is_destination = jump.destination_id == Some(message.id);
        if hide_blocked && message.is_blocked() && message.is_user_message() && !is_destination {
            continue;
        }
        if !last_date_divider.is_some_and(|last| is_same_day(last, message.timestamp)) {
            let date = get_formatted_full_date(message.timestamp);
            let mut divider = ChannelStreamItem::new(ChannelStreamType::Divider, StreamContent::Text(date.clone()));
            divider.content_key = Some(date);
            stream.push(divider);
            last_date_divider = Some(message.timestamp);
        }
        // Taken before a folded group is added, as in the source.
        let last_kind = stream.last().map(|item| item.kind);
        let last_message = stream.last().and_then(|item| item.message().cloned());
        let last_at = stream.len().saturating_sub(1);
        let collapsed = get_collapsed_group_type(message, treat_spam);
        let mut last_collapsed: Option<Rc<Message>> = None;
        if let Some(kind) = collapsed {
            if last_kind == Some(kind) {
                last_collapsed = stream.last().and_then(|group| group.items().last()?.message().cloned());
            } else {
                let mut group = ChannelStreamItem::new(kind, StreamContent::Items(Vec::new()));
                group.key = Some(message.id);
                stream.push(group);
            }
        }
        let is_first_unread = match unread_timestamp {
            Some(unread) => oldest_unread_message_id == Some(message.id) || message.id.timestamp() > unread,
            None => false,
        };
        let mut divider_before = false;
        let mut divider_in_group = false;
        if is_first_unread {
            unread_timestamp = None;
            // Only the message itself joins the line of the day; a later one does not.
            if oldest_unread_message_id == Some(message.id) && last_kind == Some(ChannelStreamType::Divider) {
                if let Some(divider) = stream.get_mut(last_at) {
                    divider.unread_id = Some(message.id);
                }
            } else if collapsed.is_some() {
                divider_in_group = true;
            } else {
                divider_before = true;
            }
        }
        let previous = if last_collapsed.is_some() {
            last_collapsed
        } else if last_kind.is_some_and(ChannelStreamType::is_collapsed_group) && collapsed.is_none() {
            None
        } else {
            last_in_group.clone().or(last_message)
        };
        if is_new_message_group(previous.as_deref(), message) {
            group_id = Some(message.id);
        }
        let mut item = ChannelStreamItem::new(ChannelStreamType::Message, StreamContent::Message(message.clone()));
        item.group_id = group_id;
        item.show_unread_divider_before = divider_before;
        if group_id == Some(message.id) {
            last_in_group = Some(message.clone());
        }
        if is_destination {
            item.flash_key = jump.ticket.filter(|_| jump.highlight);
            item.jump_target = true;
        }
        if collapsed.is_none() {
            stream.push(item);
            continue;
        }
        if let Some(group) = stream.last_mut() {
            group.has_unread |= divider_in_group;
            if let StreamContent::Items(items) = &mut group.content {
                if divider_in_group {
                    let mut divider = ChannelStreamItem::new(ChannelStreamType::Divider, StreamContent::Text(Str::EMPTY));
                    divider.unread_id = Some(message.id);
                    items.push(divider);
                }
                items.push(item);
            }
        }
    }
    stream
}
