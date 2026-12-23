// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/read_state/state/read_states/ReadStateEntry.ts

use crate::read_state::quiet_stage_message::is_quiet_stage_message;
use crate::read_state::read_state_entry_status_machine::{
    resolve_read_state_entry_status, ReadStateEntryStatusInput, ReadStateEntryStatusModel,
};
use crate::read_state::read_state_mention_machine::{resolve_read_state_mention, ReadStateMentionInput};
use crate::read_state::read_states_shared::{
    compare_message_ids, get_messages, get_messages_including_deferred, snowflake_timestamp, LoadedMessages,
};
use crate::{channels, guild_members, guilds, relationships, thread_memberships, user_guild_settings, users, Message};
use base::constants::channel_constants::channel_types;
use base::{wire, Id, Str};
use std::cell::{Cell, RefCell};

/// What was read in one channel. Nothing here tells when it changes: `read_states().version()` does.
#[derive(Debug)]
pub struct ReadStateEntry {
    pub channel_id: Id,
    pub stored_guild_id: Cell<Option<Id>>,
    pub messages_loaded: Cell<bool>,
    stored_last_message_id: Cell<Option<Id>>,
    stored_ack_message_id: Cell<Option<Id>>,
    pub acknowledged_pin_timestamp: Cell<f64>,
    pub last_pin_timestamp: Cell<f64>,
    pub acked_manually: Cell<bool>,
    stored_oldest_unread_message_id: Cell<Option<Id>>,
    pub oldest_unread_needs_recompute: Cell<bool>,
    stored_sticky_unread_message_id: Cell<Option<Id>>,
    pub estimated: Cell<bool>,
    stored_unread_count: Cell<u32>,
    stored_mention_count: Cell<u32>,
    pub in_flight_ack_message_id: Cell<Option<Id>>,
    pub server_version: RefCell<Option<Str>>,
}

impl ReadStateEntry {
    pub fn new(channel_id: Id) -> Self {
        Self {
            channel_id,
            stored_guild_id: Cell::default(),
            messages_loaded: Cell::default(),
            stored_last_message_id: Cell::default(),
            stored_ack_message_id: Cell::default(),
            acknowledged_pin_timestamp: Cell::default(),
            last_pin_timestamp: Cell::default(),
            acked_manually: Cell::default(),
            stored_oldest_unread_message_id: Cell::default(),
            oldest_unread_needs_recompute: Cell::default(),
            stored_sticky_unread_message_id: Cell::default(),
            estimated: Cell::default(),
            stored_unread_count: Cell::default(),
            stored_mention_count: Cell::default(),
            in_flight_ack_message_id: Cell::default(),
            server_version: RefCell::default(),
        }
    }

    pub fn guild_id(&self) -> Option<Id> {
        channels().get_channel(self.channel_id).and_then(|channel| channel.guild_id).or(self.stored_guild_id.get())
    }

    pub fn last_message_id(&self) -> Option<Id> {
        self.stored_last_message_id.get()
    }
    pub fn set_last_message_id(&self, message_id: Option<Id>) {
        self.stored_last_message_id.set(message_id);
    }

    pub fn ack_message_id(&self) -> Option<Id> {
        self.stored_ack_message_id.get()
    }
    pub fn set_ack_message_id(&self, message_id: Option<Id>) {
        self.stored_ack_message_id.set(message_id);
    }

    pub fn oldest_unread_message_id(&self) -> Option<Id> {
        self.stored_oldest_unread_message_id.get()
    }
    pub fn set_oldest_unread_message_id(&self, message_id: Option<Id>) {
        self.stored_oldest_unread_message_id.set(message_id);
        self.oldest_unread_needs_recompute.set(false);
    }

    pub fn sticky_unread_message_id(&self) -> Option<Id> {
        self.stored_sticky_unread_message_id.get()
    }
    pub fn set_sticky_unread_message_id(&self, message_id: Option<Id>) {
        self.stored_sticky_unread_message_id.set(message_id);
    }

    pub fn visual_unread_message_id(&self) -> Option<Id> {
        self.sticky_unread_message_id().or(self.oldest_unread_message_id())
    }

    pub fn clear_sticky_unread(&self) {
        self.stored_sticky_unread_message_id.set(None);
    }

    pub fn unread_count(&self) -> u32 {
        self.stored_unread_count.get()
    }
    pub fn set_unread_count(&self, count: u32) {
        self.stored_unread_count.set(count);
    }

    pub fn mention_count(&self) -> u32 {
        self.stored_mention_count.get()
    }
    pub fn set_mention_count(&self, count: u32) {
        self.stored_mention_count.set(count);
    }

    pub fn ack_timestamp(&self) -> f64 {
        let stored = snowflake_timestamp(self.ack_message_id());
        if stored != 0.0 { stored } else { self.ack_floor_timestamp() }
    }

    /// Without a read message: since joining, or since the channel exists.
    fn ack_floor_timestamp(&self) -> f64 {
        let joined_at = self.guild_id().and_then(|id| guilds().get_guild(id)).and_then(|guild| guild.joined_at);
        joined_at.filter(|at| *at != 0.0).unwrap_or_else(|| snowflake_timestamp(Some(self.channel_id)))
    }

    pub fn is_newer_than_ack(&self, message_id: Id) -> bool {
        match self.ack_message_id() {
            Some(ack) => message_id > ack,
            None => message_id.timestamp() > self.ack_timestamp(),
        }
    }

    pub fn is_private(&self) -> bool {
        channels().get_channel(self.channel_id).is_some_and(|channel| channel.is_private())
    }

    pub fn supports_unread_tracking(&self) -> bool {
        let channel = channels().get_channel(self.channel_id);
        let stored = self.stored_guild_id.get();
        let guild_id = channel.as_ref().and_then(|channel| channel.guild_id).or(stored);
        if guild_id.and_then(|id| guilds().get_guild(id)).is_some_and(|guild| guild.visiting) {
            return false;
        }
        channel.is_some() || stored.is_some()
    }

    fn status_model(&self) -> ReadStateEntryStatusModel {
        resolve_read_state_entry_status(ReadStateEntryStatusInput {
            supports_unread_tracking: self.supports_unread_tracking(),
            has_blocked_direct_message_recipient: self.has_blocked_direct_message_recipient(),
            last_message_id: self.last_message_id(),
            ack_message_id: self.ack_message_id(),
            ack_timestamp: self.ack_timestamp(),
            last_message_timestamp: snowflake_timestamp(self.last_message_id()),
            mention_count: self.mention_count(),
        })
    }

    pub fn can_be_unread(&self) -> bool {
        self.status_model().can_be_unread
    }
    pub fn supports_mentions(&self) -> bool {
        self.status_model().supports_mentions
    }
    pub fn has_unread(&self) -> bool {
        self.status_model().has_unread
    }
    pub fn is_unread_or_mentioned(&self) -> bool {
        self.status_model().is_unread_or_mentioned
    }
    pub fn has_mentions(&self) -> bool {
        self.mention_count() > 0
    }

    fn has_blocked_direct_message_recipient(&self) -> bool {
        let Some(channel) = channels().get_channel(self.channel_id) else { return false };
        channel.kind == channel_types::DM && channel.recipient_id().is_some_and(|id| relationships().is_blocked(id))
    }

    fn loaded_messages(&self) -> LoadedMessages {
        get_messages_including_deferred(self.channel_id).unwrap_or_else(|| get_messages(self.channel_id))
    }

    /// Counts again from the messages that are loaded.
    pub fn rebuild(&self, ack_message_id: Option<Id>, recompute_mentions: bool) {
        let previous_unread_count = self.unread_count();
        let previous_oldest_unread_message_id = self.oldest_unread_message_id();
        let ack = ack_message_id.or(self.ack_message_id()).or_else(|| self.guess_ack_message_id());
        self.set_ack_message_id(ack);
        self.set_oldest_unread_message_id(None);
        self.estimated.set(false);
        self.set_unread_count(0);
        if recompute_mentions {
            self.set_mention_count(0);
        }
        if !self.has_unread() {
            return;
        }
        let Some(user) = users().get_current_user() else { return };
        let messages = self.loaded_messages();
        let is_private = self.is_private();
        let mut found_ack_message = false;
        let mut loaded_older_messages = false;
        let mut after_ack = None;
        let mut oldest_unread = None;
        let mut loaded_unread_count = 0;
        for message in &messages.buffered {
            if !found_ack_message {
                found_ack_message = Some(message.id) == ack;
            } else if after_ack.is_none() {
                after_ack = Some(message.id);
            }
            if !self.is_newer_than_ack(message.id) {
                loaded_older_messages = true;
                continue;
            }
            if is_quiet_stage_message(message.kind, message.mention_everyone) {
                continue;
            }
            loaded_unread_count += 1;
            if recompute_mentions && self.should_mention_for_record(message, user.id, is_private) {
                self.set_mention_count(self.mention_count() + 1);
            }
            oldest_unread = oldest_unread.or(Some(message.id));
        }
        let has_unread_boundary = found_ack_message || loaded_older_messages || !messages.has_more_before;
        let estimated =
            !messages.has_newest_messages || (!has_unread_boundary && messages.list.len() == loaded_unread_count as usize);
        self.estimated.set(estimated);
        self.set_unread_count(if estimated { previous_unread_count.max(loaded_unread_count) } else { loaded_unread_count });
        let kept = previous_oldest_unread_message_id.filter(|_| estimated && self.unread_count() > 0);
        self.set_oldest_unread_message_id(after_ack.or(oldest_unread).or(kept));
    }

    fn guess_ack_message_id(&self) -> Option<Id> {
        if !self.is_private() {
            return None;
        }
        let messages = self.loaded_messages();
        if !messages.has_newest_messages {
            return None;
        }
        if !self.has_mentions() {
            return self.last_message_id();
        }
        let me = users().get_current_user().map(|user| user.id);
        let mut remaining = self.mention_count();
        for candidate in messages.buffered.iter().rev() {
            if remaining > 0 && Some(candidate.author.id) != me {
                remaining -= 1;
            } else if remaining == 0 {
                return Some(candidate.id);
            }
        }
        None
    }

    pub fn should_mention_for(&self, message: &wire::Message, user_id: Id, is_private: bool) -> bool {
        let mentioned = message.mentions.value().is_some_and(|people| people.iter().any(|user| user.id == user_id));
        let roles = message.mention_roles.value().map_or(&[][..], |roles| roles);
        let author = message.author.value().map(|author| author.id);
        self.should_mention(author, mentioned, message.mention_everyone.or(false), roles, user_id, is_private)
    }

    /// `shouldMentionFor` for a message that is loaded.
    pub fn should_mention_for_record(&self, message: &Message, user_id: Id, is_private: bool) -> bool {
        let mentioned = message.mentions.iter().any(|user| user.id == user_id);
        let author = Some(message.author.id);
        self.should_mention(author, mentioned, message.mention_everyone, &message.mention_roles, user_id, is_private)
    }

    fn should_mention(&self, author: Option<Id>, mentioned: bool, everyone: bool, roles: &[Id], me: Id, is_private: bool) -> bool {
        let guild_id = self.guild_id();
        let settings = user_guild_settings();
        resolve_read_state_mention(ReadStateMentionInput {
            author_blocked: author.is_some_and(|id| relationships().is_blocked(id)),
            has_user_mention: mentioned,
            has_everyone_mention: everyone
                && !settings.is_everyone_mention_suppressed(guild_id)
                && !self.is_non_member_thread(),
            has_role_mention: !roles.is_empty()
                && !settings.is_role_mention_suppressed(guild_id)
                && self.has_matching_member_role_mention(me, roles),
            is_private,
            is_muted: settings.is_guild_or_channel_muted(guild_id, self.channel_id),
        })
        .should_mention
    }

    fn is_non_member_thread(&self) -> bool {
        channels().get_channel(self.channel_id).is_some_and(|channel| channel.is_thread())
            && !thread_memberships().is_member(self.channel_id)
    }

    fn has_matching_member_role_mention(&self, user_id: Id, mention_roles: &[Id]) -> bool {
        let member = self.guild_id().and_then(|guild_id| guild_members().get_member(guild_id, user_id));
        member.is_some_and(|member| mention_roles.iter().any(|role| member.roles.contains(role)))
    }

    pub fn compute_mention_count_after_ack(&self, message_id: Id) -> u32 {
        let Some(user) = users().get_current_user() else { return 0 };
        let ack_timestamp = message_id.timestamp();
        if ack_timestamp == 0.0 {
            return 0;
        }
        let is_private = self.is_private();
        let messages = self.loaded_messages();
        let counts = |message: &&std::rc::Rc<Message>| {
            message.id.timestamp() > ack_timestamp && self.should_mention_for_record(message, user.id, is_private)
        };
        messages.buffered.iter().filter(counts).count() as u32
    }

    /// Is what was read here behind the newest message?
    pub fn is_ack_behind(&self) -> bool {
        self.ack_message_id().is_none() || compare_message_ids(self.ack_message_id(), self.last_message_id()).is_lt()
    }
}
