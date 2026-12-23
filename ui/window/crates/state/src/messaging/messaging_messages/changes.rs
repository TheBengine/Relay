// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessagingMessages.ts (messages that come, change and go)

use super::{dimension, MessagingMessagesStore};
use crate::messaging::channel_messages::ChannelMessages;
use crate::{channels, users, Message};
use base::constants::channel_constants::message_states;
use base::wire::{self, Field, ReactionEmoji};
use base::{Id, Str};
use std::collections::BTreeMap;

fn with_state(message: &Message, state: &'static str) -> Message {
    message.with_updates(&wire::Message { state: Field::Is(Str::Static(state)), ..Default::default() })
}

impl MessagingMessagesStore {
    pub fn handle_incoming_message(&self, channel_id: Id, message: &wire::Message) -> bool {
        channels().handle_message_create(message);
        self.handle_local_message(channel_id, message);
        false
    }

    pub fn handle_local_message(&self, channel_id: Id, message: &wire::Message) -> bool {
        let Some(existing) = self.get_cached_messages(channel_id).filter(|existing| existing.ready) else { return false };
        let updated = existing.apply_incoming_message(message, dimension().channel_pinned_to_end(channel_id));
        self.commit_messages(updated);
        self.notify_change();
        true
    }

    /// Puts what `updater` makes of a message in its place, if the message is here.
    fn update_known(&self, channel_id: Id, message_id: Id, updater: impl FnOnce(&Message) -> Message) -> bool {
        let existing = self.get_cached_messages(channel_id).filter(|existing| existing.has(message_id, true));
        let Some(existing) = existing else { return false };
        self.commit_messages(existing.update(message_id, updater));
        self.notify_change();
        true
    }

    /// The same, but tells of a change also when the message is not here, as the source does.
    fn update_and_tell(&self, channel_id: Id, message_id: Id, updater: impl FnOnce(&Message) -> Message) -> bool {
        let Some(existing) = self.get_cached_messages(channel_id) else { return false };
        self.commit_messages(existing.update(message_id, updater));
        self.notify_change();
        true
    }

    pub fn handle_send_failed(&self, channel_id: Id, nonce: Id) -> bool {
        self.update_known(channel_id, nonce, |message| with_state(message, message_states::FAILED))
    }

    pub fn handle_send_retry(&self, channel_id: Id, message_id: Id) -> bool {
        self.update_known(channel_id, message_id, |message| with_state(message, message_states::SENDING))
    }

    pub fn handle_message_delete(&self, id: Id, channel_id: Id) -> bool {
        let Some(existing) = self.get_cached_messages(channel_id).filter(|existing| existing.has(id, true)) else { return false };
        let mut messages = existing;
        if messages.unblurred_message_id == Some(id) {
            let after = messages.next_after(id).map(|message| message.id);
            messages = messages.with_patch(|patch| patch.unblurred_message_id = after);
        }
        self.commit_messages(messages.remove(id));
        self.notify_change();
        true
    }

    /// The message that `message_id` answers is gone.
    pub fn clear_referenced_message(&self, channel_id: Id, message_id: Id) {
        let Some(existing) = self.get_cached_messages(channel_id) else { return };
        if existing.get(message_id).is_some_and(|message| message.referenced_message.is_some()) {
            self.commit_messages(existing.update(message_id, Message::without_referenced_message));
            self.notify_change();
        }
    }

    pub fn handle_message_delete_bulk(&self, ids: &[Id], channel_id: Id) -> bool {
        let Some(existing) = self.get_cached_messages(channel_id) else { return false };
        let mut messages = existing.remove_ids(ids);
        if std::rc::Rc::ptr_eq(&messages, &existing) {
            return false;
        }
        if let Some(unblurred) = messages.unblurred_message_id.filter(|id| ids.contains(id)) {
            let after = messages.next_after(unblurred).map(|message| message.id);
            messages = messages.with_patch(|patch| patch.unblurred_message_id = after);
        }
        self.commit_messages(messages);
        self.notify_change();
        true
    }

    /// `message` may hold only what changed.
    pub fn handle_message_update(&self, message: &wire::Message) -> bool {
        self.update_known(message.channel_id, message.id, |known| {
            if known.is_editing() && message.state.is_absent() {
                known.with_updates(&wire::Message { state: Field::Is(Str::Static(message_states::SENT)), ..message.clone() })
            } else {
                known.with_updates(message)
            }
        })
    }

    /// `patchAuthorMessages`: the source keeps an index of who wrote what; looking through the windows finds the same.
    fn patch_author(&self, user_id: Id, guild_id: Option<Id>) -> bool {
        let Some(author) = users().get_user(user_id) else { return false };
        let updates = wire::Message { author: Field::Is(author.to_wire()), ..Default::default() };
        let mut has_changes = false;
        for messages in ChannelMessages::all() {
            let written = messages.messages().iter().filter(|message| message.author.id == user_id).map(|message| message.id);
            let written: Vec<Id> = written.collect();
            if written.is_empty() {
                continue;
            }
            let is_there = |guild_id| {
                channels().get_channel(messages.channel_id).is_some_and(|channel| channel.guild_id == Some(guild_id))
            };
            if !guild_id.is_none_or(is_there) {
                continue;
            }
            let patched = written.into_iter().fold(messages.clone(), |messages, id| {
                messages.update(id, |message| message.with_updates(&updates))
            });
            self.commit_messages(patched);
            has_changes = true;
        }
        if has_changes {
            self.notify_change();
        }
        has_changes
    }

    /// After [`users`] knows of it.
    pub fn handle_user_update(&self, user: &wire::User) -> bool {
        self.patch_author(user.id, None)
    }

    pub fn handle_guild_member_update(&self, guild_id: Id, member: &wire::Member) -> bool {
        member.user.value().is_some_and(|user| self.patch_author(user.id, Some(guild_id)))
    }

    pub fn handle_message_reveal(&self, channel_id: Id, message_id: Option<Id>) -> bool {
        let messages = ChannelMessages::get_or_create(channel_id);
        self.commit_messages(messages.with_patch(|patch| patch.unblurred_message_id = message_id));
        self.notify_change();
        true
    }

    /// Added or taken away; [`crate::message_reactions`] knows of it already.
    pub fn handle_reaction(
        &self,
        channel_id: Id,
        message_id: Id,
        user_id: Id,
        _emoji: &ReactionEmoji,
        optimistic: bool,
    ) -> bool {
        if optimistic && users().get_current_user().map(|user| user.id) != Some(user_id) {
            return false;
        }
        self.update_and_tell(channel_id, message_id, |message| message.with_updates(&wire::Message::default()))
    }

    pub fn handle_poll_vote(&self, channel_id: Id, message_id: Id) -> bool {
        self.update_and_tell(channel_id, message_id, |message| message.with_updates(&wire::Message::default()))
    }

    pub fn handle_remove_all_reactions(&self, channel_id: Id, message_id: Id) -> bool {
        let none = wire::Message { reactions: Field::Is(Vec::new()), ..Default::default() };
        self.update_and_tell(channel_id, message_id, |message| message.with_updates(&none))
    }

    pub fn handle_remove_reaction_emoji(&self, channel_id: Id, message_id: Id, emoji: &ReactionEmoji) -> bool {
        self.update_and_tell(channel_id, message_id, |message| message.without_reaction_emoji(emoji))
    }

    /// The newest message of each conversation, by channel.
    pub fn handle_message_preload(&self, messages: &BTreeMap<Id, wire::Message>) -> bool {
        let mut has_changes = false;
        for (channel_id, message) in messages {
            if message.id == Id::default() || message.author.value().is_none() {
                continue;
            }
            channels().handle_message_create(message);
            let existing = ChannelMessages::get_or_create(*channel_id);
            if !existing.has(message.id, true) {
                self.commit_messages(existing.apply_incoming_message(message, false));
                has_changes = true;
            }
        }
        if has_changes {
            self.notify_change();
        }
        has_changes
    }
}
