// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/state/MentionFeed.ts

use crate::messaging::messaging_message::{message_mentions_current_user, MentionSuppression, MessageOptions};
use crate::notification::mention_feed_filters::{message_matches_mention_type_filters, MentionFilters, DEFAULT_MENTION_FILTERS};
use crate::{channels, guild_mature_content_agree, guilds, relationships, selected_guild, user_guild_settings, Channel, Message};
use base::constants::channel_constants::{channel_types, message_types};
use base::constants::limit_constants::MAX_MESSAGES_PER_CHANNEL;
use base::{wire, Id};
use host::session::session;
use host::synced::preferences::RecentMentionsSettings;
use host::synced::{field, synced_field};
use rx::Obs;
use std::cell::Cell;
use std::rc::Rc;

type Mentions = Rc<[Rc<Message>]>;

pub struct MentionFeedStore {
    recent_mentions: Obs<Mentions>,
    fetched: Obs<bool>,
    has_more: Obs<bool>,
    is_loading_more: Obs<bool>,
    filters: Obs<MentionFilters>,
    fetch_generation: Cell<u32>,
}

impl Default for MentionFeedStore {
    fn default() -> Self {
        Self {
            recent_mentions: Obs::new(Rc::from([])),
            fetched: Obs::new(false),
            has_more: Obs::new(true),
            is_loading_more: Obs::new(false),
            filters: Obs::new(DEFAULT_MENTION_FILTERS),
            fetch_generation: Cell::new(0),
        }
    }
}

rx::store!(pub fn mention_feed() -> MentionFeedStore = MentionFeedStore::default(););

fn record(message: &wire::Message) -> Rc<Message> {
    Rc::new(Message::with_options(message, MessageOptions { preserve_missing_reactions: true, ..MessageOptions::default() }))
}

impl MentionFeedStore {
    /// The newest first.
    pub fn recent_mentions(&self) -> Mentions {
        self.recent_mentions.get()
    }
    pub fn fetched(&self) -> bool {
        self.fetched.get()
    }

    /// The one community whose mentions are asked for, when not all are.
    pub fn scoped_guild_id(&self) -> Option<Id> {
        if self.filters.get().include_guilds { None } else { selected_guild().selected_guild_id() }
    }

    pub fn get_filters(&self) -> MentionFilters {
        self.filters.get()
    }
    pub fn get_has_more(&self) -> bool {
        self.has_more.get()
    }
    pub fn get_is_loading_more(&self) -> bool {
        self.is_loading_more.get()
    }

    pub fn get_accessible_mentions(&self) -> Vec<Rc<Message>> {
        let mut mentions = self.recent_mentions.get().to_vec();
        mentions.retain(|message| self.is_message_accessible(message) && !relationships().is_blocked(message.author.id));
        mentions
    }

    fn is_message_accessible(&self, message: &Message) -> bool {
        let Some(channel) = channels().get_channel(message.channel_id) else { return false };
        match channel.kind {
            channel_types::DM | channel_types::DM_PERSONAL_NOTES => true,
            channel_types::GROUP_DM => !channel.recipient_ids.is_empty(),
            channel_types::GUILD_TEXT
            | channel_types::GUILD_ANNOUNCEMENT
            | channel_types::GUILD_VOICE
            | channel_types::GUILD_STAGE_VOICE
            | channel_types::ANNOUNCEMENT_THREAD
            | channel_types::PUBLIC_THREAD
            | channel_types::PRIVATE_THREAD => channel.guild_id.is_some_and(|id| guilds().get_guild(id).is_some()),
            _ => false,
        }
    }

    fn next_generation(&self) -> u32 {
        self.fetch_generation.set(self.fetch_generation.get().wrapping_add(1));
        self.fetch_generation.get()
    }

    fn start_over(&self) {
        self.fetched.set(false);
        self.has_more.set(true);
        self.is_loading_more.set(false);
        self.next_generation();
    }

    pub fn handle_gateway_ready(&self) {
        rx::batch(|| {
            self.recent_mentions.set_always(Rc::from([]));
            self.start_over();
        });
    }

    /// The answer goes with what the fetch brings.
    pub fn handle_fetch_pending(&self) -> u32 {
        self.is_loading_more.set(true);
        self.next_generation()
    }

    pub fn handle_recent_mentions_fetch_success(&self, request_id: u32, messages: &[wire::Message]) {
        if request_id != self.fetch_generation.get() {
            return;
        }
        rx::batch(|| {
            let new = messages.iter().filter(|message| self.is_fetched_message_shown(message)).map(record);
            let is_load_more = self.is_loading_more.get_untracked() && self.fetched.get_untracked();
            let old = if is_load_more { self.recent_mentions.get_untracked() } else { Rc::from([]) };
            self.recent_mentions.set_always(old.iter().cloned().chain(new).collect());
            self.fetched.set(true);
            self.has_more.set(messages.len() == MAX_MESSAGES_PER_CHANNEL as usize);
            self.is_loading_more.set(false);
        });
    }

    pub fn handle_recent_mentions_fetch_error(&self, request_id: u32) {
        if request_id == self.fetch_generation.get() {
            self.is_loading_more.set(false);
        }
    }

    /// `update_filters(MentionFilters { include_roles: false, ..mention_feed().get_filters() })`
    pub fn update_filters(&self, filters: MentionFilters) {
        rx::batch(|| {
            self.filters.set(filters);
            self.start_over();
        });
    }

    fn is_fetched_message_shown(&self, message: &wire::Message) -> bool {
        let is_blocked = message.author.value().is_some_and(|author| relationships().is_blocked(author.id));
        let Some(channel) = channels().get_channel(message.channel_id).filter(|_| !is_blocked) else { return false };
        !guild_mature_content_agree().should_show_gate(Some(channel.id), channel.guild_id)
    }

    fn is_message_included_by_filters(&self, message: &wire::Message, channel: &Channel) -> bool {
        let filters = self.filters.get();
        let is_in_scope = filters.include_guilds || (channel.guild_id.is_some() && channel.guild_id == self.scoped_guild_id());
        is_in_scope && message_matches_mention_type_filters(message, filters)
    }

    fn retain(&self, keep: impl Fn(&Message) -> bool) {
        let mentions = self.recent_mentions.get_untracked();
        if !mentions.iter().all(|message| keep(message)) {
            self.recent_mentions.set_always(mentions.iter().filter(|message| keep(message)).cloned().collect());
        }
    }

    pub fn handle_channel_delete(&self, channel: &wire::Channel) {
        self.retain(|message| message.channel_id != channel.id);
    }

    pub fn handle_guild_delete(&self, guild_id: Id) {
        self.retain(|message| {
            channels().get_channel(message.channel_id).is_none_or(|channel| channel.guild_id != Some(guild_id))
        });
    }

    fn update(&self, message_id: Id, updates: &wire::Message) {
        let mentions = self.recent_mentions.get_untracked();
        if !mentions.iter().any(|message| message.id == message_id) {
            return;
        }
        let updated = |message: &Rc<Message>| {
            if message.id == message_id { Rc::new(message.with_updates(updates)) } else { message.clone() }
        };
        self.recent_mentions.set_always(mentions.iter().map(updated).collect());
    }

    pub fn handle_message_update(&self, message: &wire::Message) {
        self.update(message.id, message);
    }

    pub fn handle_message_delete(&self, message_id: Id) {
        self.retain(|message| message.id != message_id);
    }

    pub fn handle_messages_delete(&self, message_ids: &[Id]) {
        self.retain(|message| !message_ids.contains(&message.id));
    }

    pub fn handle_message_create(&self, message: &wire::Message) {
        let author = message.author.value().map(|author| author.id);
        if author.is_some() && author == session().user_id() && message.r#type.or(0) != message_types::POLL_RESULT {
            return;
        }
        let Some(channel) = channels().get_channel(message.channel_id) else { return };
        let suppressed = MentionSuppression {
            everyone: user_guild_settings().is_everyone_mention_suppressed(channel.guild_id),
            roles: user_guild_settings().is_role_mention_suppressed(channel.guild_id),
        };
        if !message_mentions_current_user(message, suppressed)
            || author.is_some_and(|id| relationships().is_blocked(id))
            || !self.is_message_included_by_filters(message, &channel)
            || guild_mature_content_agree().should_show_gate(Some(channel.id), channel.guild_id)
        {
            return;
        }
        let record = record(message);
        let mentions = self.recent_mentions.get_untracked();
        let others = mentions.iter().filter(|known| known.id != record.id).cloned();
        self.recent_mentions.set_always(std::iter::once(record.clone()).chain(others).collect());
    }

    /// Its reactions stand elsewhere; the message only tells that it changed.
    pub fn handle_message_reaction_change(&self, message_id: Id) {
        self.update(message_id, &wire::Message { id: message_id, ..Default::default() });
    }

    fn to_message(&self) -> RecentMentionsSettings {
        let filters = self.filters.get();
        // Missing is the usual: all three are on.
        let changed = |value: bool, usual: bool| (value != usual).then_some(value);
        RecentMentionsSettings {
            include_everyone: changed(filters.include_everyone, DEFAULT_MENTION_FILTERS.include_everyone),
            include_roles: changed(filters.include_roles, DEFAULT_MENTION_FILTERS.include_roles),
            include_guilds: changed(filters.include_guilds, DEFAULT_MENTION_FILTERS.include_guilds),
            ..Default::default()
        }
    }

    fn apply_message(&self, message: &RecentMentionsSettings) {
        self.filters.set(MentionFilters {
            include_everyone: message.include_everyone.unwrap_or(DEFAULT_MENTION_FILTERS.include_everyone),
            include_roles: message.include_roles.unwrap_or(DEFAULT_MENTION_FILTERS.include_roles),
            include_guilds: message.include_guilds.unwrap_or(DEFAULT_MENTION_FILTERS.include_guilds),
        });
    }
}

pub fn start() {
    synced_field(field::RECENT_MENTIONS, mention_feed(), MentionFeedStore::to_message, MentionFeedStore::apply_message).start();
    let start_over = |_, _| mention_feed().update_filters(mention_feed().get_filters());
    rx::reaction(|| mention_feed().scoped_guild_id(), start_over).forever();
    crate::app::resettable_states::register("MentionFeed", || mention_feed().handle_gateway_ready());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_filters_in_the_account() {
        let (to, apply) = (MentionFeedStore::to_message, MentionFeedStore::apply_message);
        let message = RecentMentionsSettings { include_roles: Some(false), ..Default::default() };
        let store = MentionFeedStore::default();
        assert!(host::synced::verify_roundtrip_stability(&store, to, apply, &message));
        assert!(!store.get_filters().include_roles && store.get_filters().include_everyone);
    }

    #[test]
    fn follows_the_messages() {
        host::session::session().pretend(Id(1), "token");
        let user = |id: &str| serde_json::json!({"id": id, "username": "u"});
        let me: wire::User = serde_json::from_value(user("1")).unwrap();
        crate::users().handle_gateway_ready(&session().account_key().unwrap(), &me, false);
        let dm: wire::Channel = serde_json::from_value(serde_json::json!({"id": "40", "type": 1, "recipients": [user("3")]})).unwrap();
        channels().handle_gateway_ready(&[&dm]);
        let message = |id: u32, author: &str, mentioned: &str| -> wire::Message {
            let json = serde_json::json!({
                "id": id.to_string(), "channel_id": "40", "type": 0, "content": "a", "author": user(author),
                "timestamp": "2026-01-01T00:00:00Z", "mentions": [user(mentioned)],
            });
            serde_json::from_value(json).unwrap()
        };
        let feed = mention_feed();
        let ids = || feed.get_accessible_mentions().iter().map(|message| message.id.0).collect::<Vec<_>>();
        for (id, author, mentioned) in [(100, "3", "1"), (101, "3", "3"), (102, "1", "1"), (103, "3", "1"), (100, "3", "1")] {
            feed.handle_message_create(&message(id, author, mentioned));
        }
        assert_eq!(ids(), [100, 103], "only of others to me, the newest first, each once");

        let old = feed.handle_fetch_pending();
        let new = feed.handle_fetch_pending();
        feed.handle_recent_mentions_fetch_success(old, &[message(90, "3", "1")]);
        assert_eq!(ids(), [100, 103], "an answer that came too late");
        feed.handle_recent_mentions_fetch_success(new, &[message(103, "3", "1"), message(100, "3", "1")]);
        assert_eq!((ids(), feed.get_has_more(), feed.fetched()), (vec![103, 100], false, true));
        let more = feed.handle_fetch_pending();
        feed.handle_recent_mentions_fetch_success(more, &[message(90, "3", "1")]);
        assert_eq!(ids(), [103, 100, 90]);
        feed.handle_messages_delete(&[Id(103), Id(90)]);
        assert_eq!(ids(), [100]);
        feed.update_filters(feed.get_filters());
        assert!(!feed.fetched() && feed.get_has_more());
    }
}
