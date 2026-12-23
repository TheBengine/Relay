// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/Channels.ts

use crate::channel::channel::Channel;
use crate::channel::channel_ordering::filter_viewable_channels;
use crate::channel::channel_utils::compare_channels;
use crate::navigation::navigation::NavigationMode;
use crate::navigation::{navigation_commands, router_utils, routes};
use crate::{channel_display_name, initialization, runtime_config, thread_guilds, users};
use base::constants::channel_constants::{channel_types, message_states, message_types, TEXT_BASED_CHANNEL_TYPES};
use base::constants::thread_constants::THREAD_FEATURE_CHANNEL_TYPES;
use base::wire::{self, Field};
use base::Id;
use host::gateway::event;
use host::session::session;
use rx::{untracked, Computed, Obs, ObsMap};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

type List = Rc<[Rc<Channel>]>;

pub struct ChannelsStore {
    channels_by_id: ObsMap<Id, Rc<Channel>>,
    /// In the order of `compare_channels`, without threads.
    channels_by_guild_id: ObsMap<Id, List>,
    private_channel_list: Obs<List>,
    optimistic_channel_backups: RefCell<HashMap<Id, Rc<Channel>>>,
    dm_channels: Computed<List>,
}

fn no_channels() -> List {
    Rc::from([])
}

/// The newest message first, then those without messages.
fn sort_dms(a: &Channel, b: &Channel) -> Ordering {
    match (a.last_message_id, b.last_message_id) {
        (Some(a), Some(b)) => b.timestamp().total_cmp(&a.timestamp()),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => b.created_at().total_cmp(&a.created_at()),
    }
}

fn is_private_channel(channel: &Channel) -> bool {
    matches!(channel.kind, channel_types::DM | channel_types::GROUP_DM)
}

fn insert_sorted(channels: &[Rc<Channel>], channel: Rc<Channel>) -> List {
    let at = channels.partition_point(|other| compare_channels(other, &channel) != Ordering::Greater);
    let mut next = channels.to_vec();
    next.insert(at, channel);
    next.into()
}

fn personal_notes_enabled() -> bool {
    runtime_config().personal_notes_enabled()
}

impl Default for ChannelsStore {
    fn default() -> Self {
        Self {
            channels_by_id: ObsMap::new(),
            channels_by_guild_id: ObsMap::new(),
            private_channel_list: Obs::new(no_channels()),
            optimistic_channel_backups: RefCell::default(),
            dm_channels: Computed::new(|| {
                let mut sorted = channels().private_channel_list.get().to_vec();
                sorted.sort_by(|a, b| sort_dms(a, b));
                sorted.into()
            }),
        }
    }
}

impl ChannelsStore {
    pub fn channels(&self) -> Vec<Rc<Channel>> {
        self.channels_by_id.values()
    }
    pub fn all_channels(&self) -> Vec<Rc<Channel>> {
        self.channels()
    }
    /// `channelGroups.byGuild`
    pub fn channels_by_guild(&self) -> &ObsMap<Id, List> {
        &self.channels_by_guild_id
    }
    /// The one spoken in last stands first.
    pub fn dm_channels(&self) -> List {
        self.dm_channels.get()
    }
    pub fn get_channel(&self, id: Id) -> Option<Rc<Channel>> {
        self.channels_by_id.get(&id)
    }
    pub fn get_guild_channels(&self, guild_id: Id) -> List {
        self.channels_by_guild_id.get(&guild_id).unwrap_or_else(no_channels)
    }
    pub fn get_private_channels(&self) -> List {
        self.private_channel_list.get()
    }

    fn known(&self, id: Id) -> Option<Rc<Channel>> {
        untracked(|| self.channels_by_id.get(&id))
    }

    pub fn remove_channel_optimistically(&self, channel_id: Id) {
        if self.optimistic_channel_backups.borrow().contains_key(&channel_id) {
            return;
        }
        let Some(channel) = self.known(channel_id) else { return };
        self.optimistic_channel_backups.borrow_mut().insert(channel_id, channel);
        self.delete_channel_record(channel_id);
    }

    pub fn rollback_channel_deletion(&self, channel_id: Id) {
        let backup = self.optimistic_channel_backups.borrow_mut().remove(&channel_id);
        if let Some(channel) = backup {
            self.set_channel(channel);
        }
    }

    pub fn clear_optimistically_removed_channel(&self, channel_id: Id) {
        self.optimistic_channel_backups.borrow_mut().remove(&channel_id);
    }

    fn remove_channel(&self, channel_id: Id) {
        self.clear_optimistically_removed_channel(channel_id);
        self.delete_channel_record(channel_id);
    }

    fn delete_channel_record(&self, channel_id: Id) {
        rx::batch(|| {
            if let Some(channel) = self.channels_by_id.remove(&channel_id) {
                self.remove_channel_from_index(&channel);
            }
            channel_display_name().remove_channel(channel_id);
        });
    }

    fn set_wire(&self, channel: &wire::Channel) {
        self.set_channel(Rc::new(Channel::new(channel)));
    }

    fn set_channel(&self, record: Rc<Channel>) {
        if THREAD_FEATURE_CHANNEL_TYPES.contains(&record.kind) && !untracked(|| thread_guilds().is_active(record.guild_id)) {
            return;
        }
        let existing = self.known(record.id);
        if existing.as_ref().is_some_and(|existing| !Rc::ptr_eq(existing, &record) && existing.equals(&record)) {
            return;
        }
        rx::batch(|| {
            self.channels_by_id.insert_always(record.id, record.clone());
            self.index_channel(existing.as_deref(), &record);
            channel_display_name().sync_channel(&record);
        });
    }

    fn index_channel(&self, previous: Option<&Channel>, next: &Rc<Channel>) {
        if let Some(previous) = previous {
            if previous.guild_id == next.guild_id && is_private_channel(previous) == is_private_channel(next) {
                self.replace_channel_in_index(previous, next);
                return;
            }
            self.remove_channel_from_index(previous);
        }
        self.add_channel_to_index(next);
    }

    fn guild_list(&self, guild_id: Id) -> List {
        untracked(|| self.get_guild_channels(guild_id))
    }

    fn add_channel_to_index(&self, channel: &Rc<Channel>) {
        if channel.is_thread() {
            return;
        }
        if let Some(guild_id) = channel.guild_id {
            let list = insert_sorted(&self.guild_list(guild_id), channel.clone());
            self.channels_by_guild_id.insert_always(guild_id, list);
        } else if is_private_channel(channel) {
            let list = self.private_channel_list.get_untracked();
            self.private_channel_list.set_always(list.iter().chain([channel]).cloned().collect());
        }
    }

    fn remove_channel_from_index(&self, channel: &Channel) {
        if channel.is_thread() {
            return;
        }
        let without = |list: &List| -> Option<List> {
            let next: List = list.iter().filter(|entry| entry.id != channel.id).cloned().collect();
            (next.len() != list.len()).then_some(next)
        };
        if let Some(guild_id) = channel.guild_id {
            match without(&self.guild_list(guild_id)) {
                None => {}
                Some(next) if next.is_empty() => {
                    self.channels_by_guild_id.remove(&guild_id);
                }
                Some(next) => self.channels_by_guild_id.insert_always(guild_id, next),
            }
        } else if is_private_channel(channel) {
            if let Some(next) = without(&self.private_channel_list.get_untracked()) {
                self.private_channel_list.set_always(next);
            }
        }
    }

    fn replace_channel_in_index(&self, previous: &Channel, next: &Rc<Channel>) {
        if next.is_thread() {
            return;
        }
        let list = match next.guild_id {
            Some(guild_id) => self.guild_list(guild_id),
            None if is_private_channel(next) => self.private_channel_list.get_untracked(),
            None => return,
        };
        let mut updated = list.to_vec();
        let Some(place) = updated.iter_mut().find(|entry| entry.id == next.id) else {
            self.add_channel_to_index(next);
            return;
        };
        *place = next.clone();
        if let Some(guild_id) = next.guild_id {
            if compare_channels(previous, next) != Ordering::Equal {
                updated.sort_by(|a, b| compare_channels(a, b));
            }
            self.channels_by_guild_id.insert_always(guild_id, updated.into());
        } else {
            self.private_channel_list.set_always(updated.into());
        }
    }

    /// Every channel of the start: the private ones and those of all communities.
    pub fn handle_gateway_ready(&self, channels: &[&wire::Channel]) {
        let me = untracked(|| session().user_id());
        if !untracked(|| initialization().is_stale()) {
            self.replace_channels_from_snapshot(channels, me);
            return;
        }
        rx::batch(|| {
            let incoming: HashSet<Id> = channels.iter().map(|channel| channel.id).collect();
            for id in untracked(|| self.channels_by_id.keys()) {
                if !incoming.contains(&id) {
                    self.remove_channel(id);
                }
            }
            self.optimistic_channel_backups.borrow_mut().clear();
            for channel in channels {
                if let Some(people) = channel.recipients.value() {
                    users().cache_users(people);
                }
                self.set_wire(channel);
            }
            self.sync_personal_notes_channel(me, untracked(personal_notes_enabled));
        });
    }

    pub fn hydrate_from_snapshot(&self, channels: &[&wire::Channel], self_user_id: Id) {
        self.replace_channels_from_snapshot(channels, Some(self_user_id));
    }

    fn replace_channels_from_snapshot(&self, channels: &[&wire::Channel], self_user_id: Option<Id>) {
        rx::batch(|| {
            self.channels_by_id.clear();
            self.channels_by_guild_id.clear();
            self.private_channel_list.set_always(no_channels());
            self.optimistic_channel_backups.borrow_mut().clear();
            channel_display_name().clear();
            users().cache_users(channels.iter().filter_map(|channel| channel.recipients.value()).flatten());
            for channel in channels {
                self.set_wire(channel);
            }
            self.sync_personal_notes_channel(self_user_id, untracked(personal_notes_enabled));
        });
    }

    fn sync_personal_notes_channel(&self, self_user_id: Option<Id>, enabled: bool) {
        let Some(id) = self_user_id else { return };
        if enabled {
            self.set_wire(&wire::Channel {
                id,
                r#type: Field::Is(channel_types::DM_PERSONAL_NOTES),
                ..Default::default()
            });
        } else if self.known(id).is_some_and(|channel| channel.is_personal_notes()) {
            self.remove_channel(id);
        }
    }

    pub fn handle_guild_create(&self, guild: &wire::GuildReady) {
        if guild.unavailable.or(false) {
            return;
        }
        let synced = guild.channels.value().map(Vec::as_slice).unwrap_or_default();
        rx::batch(|| {
            let ids: HashSet<Id> = synced.iter().map(|channel| channel.id).collect();
            for channel in self.guild_list(guild.id).iter().filter(|channel| !ids.contains(&channel.id)) {
                self.remove_channel(channel.id);
            }
            for channel in synced {
                self.set_wire(channel);
            }
        });
    }

    pub fn handle_guild_delete(&self, guild_id: Id) {
        rx::batch(|| {
            for channel in self.guild_list(guild_id).iter() {
                self.remove_channel(channel.id);
            }
        });
    }

    pub fn handle_channel_create(&self, channel: &wire::Channel) {
        self.set_wire(channel);
    }
    pub fn upsert_thread(&self, channel: &wire::Channel) {
        self.set_wire(channel);
    }
    pub fn remove_thread(&self, channel_id: Id) {
        self.remove_channel(channel_id);
    }

    pub fn handle_thread_message_delete(&self, channel_id: Id, message_id: Id) {
        self.handle_thread_message_delete_bulk(channel_id, &[message_id]);
    }

    pub fn handle_thread_message_delete_bulk(&self, channel_id: Id, message_ids: &[Id]) {
        let Some(channel) = self.known(channel_id).filter(|channel| channel.is_thread() && channel.message_count() != 0) else {
            return;
        };
        let counted = message_ids.iter().filter(|id| **id != channel_id).count() as u32;
        if counted == 0 {
            return;
        }
        let mut thread = (*channel).clone();
        Rc::make_mut(&mut thread.thread_fields).message_count = Some(channel.message_count().saturating_sub(counted));
        self.set_channel(Rc::new(thread));
    }

    pub fn handle_passive_last_message_updates(&self, guild_id: Id, channels: &BTreeMap<Id, Id>) -> bool {
        let mut changed = false;
        rx::batch(|| {
            for (channel_id, last_message_id) in channels {
                let Some(channel) = self.known(*channel_id).filter(|channel| {
                    channel.guild_id == Some(guild_id)
                        && (channel.is_thread() || TEXT_BASED_CHANNEL_TYPES.contains(&channel.kind))
                        && channel.last_message_id.is_none_or(|known| *last_message_id > known)
                }) else {
                    continue;
                };
                self.set_last_message(&channel, *last_message_id);
                changed = true;
            }
        });
        changed
    }

    fn set_last_message(&self, channel: &Channel, message_id: Id) {
        self.set_channel(Rc::new(Channel { last_message_id: Some(message_id), ..channel.clone() }));
    }

    fn set_recipients(&self, channel: &Channel, recipient_ids: Vec<Id>) {
        if is_private_channel(channel) {
            self.set_channel(Rc::new(Channel { recipient_ids: recipient_ids.into(), ..channel.clone() }));
        }
    }

    pub fn handle_channel_recipient_add(&self, event: &event::ChannelRecipient) {
        let Some(channel) = self.known(event.channel_id) else { return };
        users().cache_users([&event.user]);
        self.set_recipients(&channel, channel.recipient_ids.iter().copied().chain([event.user.id]).collect());
    }

    pub fn handle_channel_recipient_remove(&self, event: &event::ChannelRecipient) {
        let Some(channel) = self.known(event.channel_id) else { return };
        if Some(event.user.id) == untracked(|| session().user_id()) {
            self.delete_channel_record(channel.id);
            if untracked(router_utils::get_current_path).starts_with(routes::dm_channel(channel.id).as_str()) {
                navigation_commands::select_channel(Some(Id::ME), None, None, NavigationMode::Push);
            }
            return;
        }
        self.set_recipients(&channel, channel.recipient_ids.iter().copied().filter(|id| *id != event.user.id).collect());
    }

    pub fn handle_channel_delete(&self, channel: &wire::Channel) {
        self.remove_channel(channel.id);
        let guild_id = channel.guild_id.cloned().filter(|id| *id != Id::ME);
        let expected = guild_id.map_or_else(|| routes::dm_channel(channel.id), |id| routes::guild_channel(id, Some(channel.id)));
        if !untracked(router_utils::get_current_path).starts_with(expected.as_str()) {
            return;
        }
        let next = guild_id.and_then(|id| filter_viewable_channels(&self.guild_list(id)).first().map(|channel| channel.id));
        navigation_commands::select_channel(Some(guild_id.unwrap_or(Id::ME)), next, None, NavigationMode::Push);
    }

    pub fn handle_message_create(&self, message: &wire::Message) {
        let Some(channel) = self.known(message.channel_id) else { return };
        if channel.is_thread() {
            self.bump_thread_counters(&channel, message);
        } else if TEXT_BASED_CHANNEL_TYPES.contains(&channel.kind) && channel.last_message_id != Some(message.id) {
            self.set_last_message(&channel, message.id);
        }
    }

    fn bump_thread_counters(&self, channel: &Channel, message: &wire::Message) {
        if channel.last_message_id.is_some_and(|known| message.id <= known) {
            return;
        }
        let skip_counters = message.id == channel.id
            || message.r#type.value() == Some(&message_types::THREAD_STARTER_MESSAGE)
            || message.state.value().is_some_and(|state| *state != message_states::SENT);
        let mut thread = Channel { last_message_id: Some(message.id), ..channel.clone() };
        if !skip_counters {
            let fields = Rc::make_mut(&mut thread.thread_fields);
            fields.message_count = Some(channel.message_count() + 1);
            fields.total_message_sent = Some(channel.total_message_sent() + 1);
        }
        self.set_channel(Rc::new(thread));
    }

    pub fn handle_guild_role_delete(&self, event: &event::GuildRoleDelete) {
        rx::batch(|| {
            for channel in self.guild_list(event.guild_id).iter() {
                if channel.overwrite(event.role_id).is_some() {
                    let left = channel.permission_overwrites.iter().filter(|rule| rule.id != event.role_id).copied().collect();
                    self.set_channel(Rc::new(Channel { permission_overwrites: left, ..(**channel).clone() }));
                }
            }
        });
    }
}

rx::store!(pub fn channels() -> ChannelsStore = ChannelsStore::default(););

pub fn start() {
    rx::reaction(personal_notes_enabled, |enabled, _| channels().sync_personal_notes_channel(session().user_id(), enabled)).forever();
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUILD: Id = Id(1);

    fn wire(id: u64, kind: u32, position: i32) -> wire::Channel {
        wire::Channel {
            id: Id(id),
            guild_id: Field::Is(GUILD),
            r#type: Field::Is(kind),
            position: Field::Is(position),
            ..Default::default()
        }
    }
    fn dm(id: u64, last: Option<u64>) -> wire::Channel {
        wire::Channel {
            id: Id(id),
            r#type: Field::Is(channel_types::DM),
            last_message_id: last.map(Id).into(),
            ..Default::default()
        }
    }
    fn ids(list: &[Rc<Channel>]) -> Vec<u64> {
        list.iter().map(|channel| channel.id.0).collect()
    }

    #[test]
    fn keeps_a_community_in_order() {
        let store = channels();
        for channel in [wire(12, 0, 2), wire(11, 0, 1), wire(13, 0, 1), wire(10, 4, 0)] {
            store.handle_channel_create(&channel);
        }
        assert_eq!(ids(&store.get_guild_channels(GUILD)), [10, 11, 13, 12]);
        store.handle_channel_create(&wire(10, 4, 9));
        assert_eq!(ids(&store.get_guild_channels(GUILD)), [11, 13, 12, 10]);
        store.handle_channel_delete(&wire(13, 0, 1));
        assert_eq!(ids(&store.get_guild_channels(GUILD)), [11, 12, 10]);
        store.remove_channel_optimistically(Id(11));
        assert!(store.get_channel(Id(11)).is_none());
        store.rollback_channel_deletion(Id(11));
        assert_eq!(ids(&store.get_guild_channels(GUILD)), [11, 12, 10]);
        // Threads are not ingested where they are not on.
        store.upsert_thread(&wire(20, 11, 0));
        assert!(store.get_channel(Id(20)).is_none());
        let newest = BTreeMap::from([(Id(11), Id(500)), (Id(12), Id(600)), (Id(99), Id(1))]);
        assert!(store.handle_passive_last_message_updates(GUILD, &newest));
        assert!(!store.handle_passive_last_message_updates(GUILD, &newest));
        assert_eq!(store.get_channel(Id(12)).unwrap().last_message_id, Some(Id(600)));
        store.handle_guild_delete(GUILD);
        assert!(store.get_guild_channels(GUILD).is_empty() && store.channels().is_empty());
    }

    #[test]
    fn the_newest_conversation_first() {
        let store = channels();
        let day = |n: u64| n << 40;
        for channel in [dm(day(1), None), dm(day(2), Some(day(5))), dm(day(3), Some(day(9))), dm(day(4), None)] {
            store.handle_channel_create(&channel);
        }
        assert_eq!(ids(&store.dm_channels()), [day(3), day(2), day(4), day(1)]);
        assert_eq!(ids(&store.get_private_channels()), [day(1), day(2), day(3), day(4)]);
        store.handle_message_create(&wire::Message { id: Id(day(10)), channel_id: Id(day(1)), ..Default::default() });
        assert_eq!(store.dm_channels()[0].id.0, day(1));
    }
}
