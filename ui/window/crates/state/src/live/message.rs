// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/events/*.ts, except reactions and polls

#[allow(unused_imports)] // a store's own method goes first
use crate::channel::awaited::*;
use crate::live::news::{tell, News};
use crate::*;
use base::wire::{self, Field, Member, User};
use base::Id;
use host::gateway::event;
use std::rc::Rc;

fn hydrate_member(guild_id: Id, member: &Member, user: &User) {
    let member = Member { user: Field::Is(user.clone()), ..member.clone() };
    guild_members().hydrate_if_missing(guild_id, &member);
}

/// The author, whoever is mentioned, and the thread come along with a message.
fn take_what_comes_along(data: &wire::Message) {
    if let Some(guild_id) = data.guild_id.cloned() {
        if let (Some(member), Some(author)) = (data.member.value(), data.author.value()) {
            hydrate_member(guild_id, member, author);
        }
        for mention in data.mentions.value().into_iter().flatten() {
            if let Some(member) = mention.member.value() {
                hydrate_member(guild_id, member, mention);
            }
        }
    }
    if data.thread.is_present() {
        channel_threads().ingest_message_threads([data]);
    }
}

fn tell_call(data: &wire::Message) {
    if let Some(call) = data.call.value() {
        tell(News::CallParticipants { channel_id: data.channel_id, participants: call.participants.clone() });
    }
}

pub(super) fn handle_message_create(data: &Rc<wire::Message>) {
    let channel_id = data.channel_id;
    take_what_comes_along(data);
    if let Some(author) = data.author.value() {
        tell(News::TypingStopped { channel_id, user_id: author.id });
    }
    //LATER messaging_messages().handle_incoming_message(channel_id, data);
    //LATER message_references().handle_message_create(data, false);
    tell(News::MessageCreated(data.clone()));
    //LATER read_states().handle_incoming_message(channel_id, data);
    guild_read_state().handle_generic_update(channel_id);
    //LATER mention_feed().handle_message_create(data);
    tell_call(data);
}

pub(super) fn handle_message_update(data: &wire::Message) {
    take_what_comes_along(data);
    //LATER saved_messages().handle_message_update(data);
    forum_posts().handle_message_update(data);
    channel_pins().handle_message_update(data);
    //LATER messaging_messages().handle_message_update(data);
    //LATER message_references().handle_message_update(data);
    //LATER mention_feed().handle_message_update(data);
    tell_call(data);
}

pub(super) fn handle_message_delete(data: &event::MessageDelete) {
    let (channel_id, id) = (data.channel_id, data.id);
    //LATER saved_messages().handle_message_delete(id);
    channel_pins().handle_message_delete(channel_id, id);
    //LATER messaging_messages().handle_message_delete(id, channel_id);
    channels().handle_thread_message_delete(channel_id, id);
    forum_posts().handle_message_delete(channel_id, id);
    //LATER message_references().handle_message_delete(channel_id, id);
    //LATER message_reactions().handle_message_delete(id);
    //LATER message_poll_votes().handle_message_delete(id);
    //LATER message_reply().handle_message_delete(channel_id, id);
    //LATER read_states().handle_message_delete(channel_id);
    //LATER mention_feed().handle_message_delete(id);
    tell(News::MessagesDeleted { channel_id, ids: vec![id] });
}

pub(super) fn handle_message_delete_bulk(data: &event::MessageDeleteBulk) {
    let (channel_id, ids) = (data.channel_id, &data.ids[..]);
    //LATER messaging_messages().handle_message_delete_bulk(ids, channel_id);
    channels().handle_thread_message_delete_bulk(channel_id, ids);
    for id in ids {
        forum_posts().handle_message_delete(channel_id, *id);
    }
    //LATER message_references().handle_message_delete_bulk(channel_id, ids);
    //LATER for id in ids {
    //LATER     message_reactions().handle_message_delete(*id);
    //LATER     message_poll_votes().handle_message_delete(*id);
    //LATER }
    //LATER message_reply().handle_message_delete_bulk(channel_id, ids);
    //LATER read_states().handle_message_delete(channel_id);
    tell(News::MessagesDeleted { channel_id, ids: data.ids.clone() });
}

pub(super) fn handle_message_ack(data: &event::MessageAck) {
    //LATER read_states().handle_message_ack(data);
    tell(News::MessagesRead(data.channel_id));
}

pub(super) fn handle_recent_mention_delete(data: &event::MessageId) {
    let _ = data;
    //LATER mention_feed().handle_message_delete(data.message_id);
}

pub(super) fn handle_saved_message_create(data: &wire::Message) {
    let _ = data;
    //LATER message_references().handle_messages_fetch_success(std::slice::from_ref(data));
    //LATER saved_messages().handle_message_create(data);
}

pub(super) fn handle_saved_message_delete(data: &event::MessageId) {
    let _ = data;
    //LATER saved_messages().handle_message_delete(data.message_id);
}

pub(super) fn handle_typing_start(data: &event::TypingStart) {
    if let (Some(guild_id), Some(member)) = (data.guild_id.cloned(), data.member.value()) {
        guild_members().hydrate_if_missing(guild_id, member);
    }
    tell(News::TypingStarted { channel_id: data.channel_id, user_id: data.user_id });
}
