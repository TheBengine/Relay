// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/events/{MessageReaction*,MessagePollVote}.ts

use crate::*;
use base::wire::{Member, ReactionEmoji};
use base::Id;
use host::gateway::event;

pub(super) fn apply_votes(add: bool, data: &event::PollVotes) {
    let _ = add;
    let (channel_id, message_id) = (data.channel_id, data.message_id);
    //LATER for vote in &data.votes {
    //LATER     let user_id = vote.user_id.cloned();
    //LATER     if add {
    //LATER         message_poll_votes().handle_add(message_id, user_id, vote.answer_id);
    //LATER     } else {
    //LATER         message_poll_votes().handle_remove(message_id, user_id, vote.answer_id);
    //LATER     }
    //LATER }
    //LATER saved_messages().handle_message_reaction_change(message_id);
    channel_pins().handle_message_reaction_add(channel_id, message_id);
    //LATER mention_feed().handle_message_reaction_change(message_id);
    //LATER messaging_messages().handle_poll_vote(channel_id, message_id);
}

pub(super) fn handle_message_poll_own_votes_update(data: &event::PollOwnVotes) {
    let _ = data;
    //LATER message_poll_votes().handle_own_votes_update(data.message_id, &data.answer_ids);
    //LATER messaging_messages().handle_poll_vote(data.channel_id, data.message_id);
}

struct Place {
    guild_id: Option<Id>,
    channel_id: Id,
    message_id: Id,
}

fn react(at: &Place, user_id: Id, emoji: &ReactionEmoji, member: Option<&Member>, add: bool) {
    let &Place { guild_id, channel_id, message_id } = at;
    if let (Some(guild_id), Some(member)) = (guild_id, member) {
        guild_members().hydrate_if_missing(guild_id, member);
    }
    let me = users().current_user_id() == Some(user_id);
    //LATER saved_messages().handle_message_reaction_change(message_id);
    if add {
        //LATER message_reactions().handle_reaction_add(message_id, user_id, emoji, me);
        channel_pins().handle_message_reaction_add(channel_id, message_id);
    } else {
        //LATER message_reactions().handle_reaction_remove(message_id, user_id, emoji, me);
        channel_pins().handle_message_reaction_remove(channel_id, message_id);
    }
    forum_posts().handle_reaction(channel_id, message_id, emoji, add, me);
    //LATER mention_feed().handle_message_reaction_change(message_id);
    //LATER messaging_messages().handle_reaction(add, channel_id, message_id, user_id, emoji);
}

pub(super) fn handle_message_reaction(data: &event::MessageReaction, add: bool) {
    let at = Place { guild_id: data.guild_id.cloned(), channel_id: data.channel_id, message_id: data.message_id };
    react(&at, data.user_id, &data.emoji, data.member.value(), add);
}

pub(super) fn handle_message_reaction_add_many(data: &event::MessageReactions) {
    let at = Place { guild_id: data.guild_id.cloned(), channel_id: data.channel_id, message_id: data.message_id };
    for reaction in &data.reactions {
        react(&at, reaction.user_id, &reaction.emoji, reaction.member.value(), true);
    }
}

pub(super) fn handle_message_reaction_remove_all(data: &event::MessagePlace) {
    let (channel_id, message_id) = (data.channel_id, data.message_id);
    //LATER saved_messages().handle_message_reaction_change(message_id);
    //LATER message_reactions().handle_reaction_remove_all(message_id);
    channel_pins().handle_message_reaction_remove_all(channel_id, message_id);
    forum_posts().handle_reaction_clear(channel_id, message_id, None);
    //LATER mention_feed().handle_message_reaction_change(message_id);
    //LATER messaging_messages().handle_remove_all_reactions(channel_id, message_id);
}

pub(super) fn handle_message_reaction_remove_emoji(data: &event::MessageReactionEmoji) {
    let (channel_id, message_id) = (data.channel_id, data.message_id);
    //LATER saved_messages().handle_message_reaction_change(message_id);
    //LATER message_reactions().handle_reaction_remove_emoji(message_id, &data.emoji);
    channel_pins().handle_message_reaction_remove_emoji(channel_id, message_id);
    forum_posts().handle_reaction_clear(channel_id, message_id, Some(&data.emoji));
    //LATER mention_feed().handle_message_reaction_change(message_id);
    //LATER messaging_messages().handle_remove_reaction_emoji(channel_id, message_id, &data.emoji);
}
