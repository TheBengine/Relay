// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/state/ChannelThreads.ts

#[allow(unused_imports)]
use crate::channel::awaited::*;
use crate::channel::channel::Channel;
use crate::channel::channel_delete::cleanup_channel_local_state;
use crate::navigation::{router_utils, routes};
use crate::threads::thread_action_rules::can_view_thread_channel;
use crate::{channels, guild_read_state, initialization, navigation, permission, read_states, thread_guilds, thread_memberships};
use base::constants::thread_constants::THREAD_CHANNEL_TYPES;
use base::wire::{self, Field};
use base::{Id, Permissions};
use host::gateway::event;
use host::session::session;
use indexmap::IndexMap;
use rx::{untracked, ObsMap};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

type Ids = Rc<[Id]>;

#[derive(Clone, Copy, PartialEq)]
struct Place {
    guild_id: Id,
    parent_id: Id,
}

/// Which threads there are, by channel and community.
#[derive(Default)]
pub struct ChannelThreadsStore {
    thread_ids_by_parent: ObsMap<Id, Ids>,
    thread_ids_by_guild: ObsMap<Id, Ids>,
    parent_by_thread: RefCell<IndexMap<Id, Place>>,
}

fn insert_sorted_id(ids: &Ids, id: Id) -> Ids {
    match ids.binary_search(&id) {
        Ok(_) => ids.clone(),
        Err(at) => {
            let mut next = ids.to_vec();
            next.insert(at, id);
            next.into()
        }
    }
}

pub fn last_activity_id(thread: &Channel) -> Id {
    thread.last_message_id.filter(|last| *last > thread.id).unwrap_or(thread.id)
}

fn is_parent_viewable(parent_id: Option<Id>) -> bool {
    parent_id
        .and_then(|id| channels().get_channel(id))
        .is_some_and(|parent| permission().can(Permissions::VIEW_CHANNEL, &parent))
}

/// The own membership comes beside the threads, not in them.
pub(crate) fn members_by_thread(members: &[wire::ThreadMember]) -> HashMap<Id, &wire::ThreadMember> {
    members.iter().filter_map(|member| Some((member.id.cloned()?, member))).collect()
}

impl ChannelThreadsStore {
    pub fn get_thread_ids_for_parent(&self, parent_id: Id) -> Ids {
        self.thread_ids_by_parent.get(&parent_id).unwrap_or_default()
    }
    pub fn get_guild_thread_ids(&self, guild_id: Id) -> Ids {
        self.thread_ids_by_guild.get(&guild_id).unwrap_or_default()
    }
    pub fn has_thread(&self, thread_id: Id) -> bool {
        self.parent_by_thread.borrow().contains_key(&thread_id)
    }

    /// Only when the present user may see it.
    pub fn get_thread(&self, thread_id: Id) -> Option<Rc<Channel>> {
        let channel = channels().get_channel(thread_id).filter(|channel| channel.is_thread())?;
        (is_parent_viewable(channel.parent_id) && can_view_thread_channel(&channel)).then_some(channel)
    }

    pub fn get_threads_for_parent(&self, parent_id: Id) -> Vec<Rc<Channel>> {
        let ids = self.get_thread_ids_for_parent(parent_id);
        if ids.is_empty() || !is_parent_viewable(Some(parent_id)) {
            return Vec::new();
        }
        let threads = ids.iter().filter_map(|id| channels().get_channel(*id));
        threads.filter(|thread| thread.is_thread() && can_view_thread_channel(thread)).collect()
    }

    pub fn get_active_threads_for_parent(&self, parent_id: Id) -> Vec<Rc<Channel>> {
        self.get_threads_for_parent(parent_id).into_iter().filter(|thread| !thread.is_archived()).collect()
    }

    pub fn get_sidebar_threads(&self, parent_id: Id, open_thread_id: Option<Id>) -> Vec<Rc<Channel>> {
        let shown = |thread: &Rc<Channel>| {
            Some(thread.id) == open_thread_id || (!thread.is_archived() && thread_memberships().is_member(thread.id))
        };
        self.get_threads_for_parent(parent_id).into_iter().filter(shown).collect()
    }

    pub fn get_guild_threads(&self, guild_id: Id) -> Vec<Rc<Channel>> {
        self.get_guild_thread_ids(guild_id).iter().filter_map(|id| self.get_thread(*id)).collect()
    }

    fn known_in_guild(&self, guild_id: Id) -> Ids {
        untracked(|| self.get_guild_thread_ids(guild_id))
    }

    fn index(&self, place: Place, thread_id: Id) {
        if self.parent_by_thread.borrow().get(&thread_id) == Some(&place) {
            return;
        }
        rx::batch(|| {
            self.unindex(thread_id);
            self.parent_by_thread.borrow_mut().insert(thread_id, place);
            let beside = untracked(|| self.get_thread_ids_for_parent(place.parent_id));
            self.thread_ids_by_parent.insert(place.parent_id, insert_sorted_id(&beside, thread_id));
            let beside = self.known_in_guild(place.guild_id);
            self.thread_ids_by_guild.insert(place.guild_id, insert_sorted_id(&beside, thread_id));
        });
    }

    fn unindex(&self, thread_id: Id) {
        let Some(place) = self.parent_by_thread.borrow_mut().shift_remove(&thread_id) else { return };
        let take = |from: &ObsMap<Id, Ids>, key: Id| {
            let ids = untracked(|| from.get(&key)).unwrap_or_default();
            let left: Ids = ids.iter().copied().filter(|id| *id != thread_id).collect();
            if left.is_empty() {
                from.remove(&key);
            } else {
                from.insert(key, left);
            }
        };
        rx::batch(|| {
            take(&self.thread_ids_by_parent, place.parent_id);
            take(&self.thread_ids_by_guild, place.guild_id);
        });
    }

    /// `silent`: the start, which works out permissions and unread marks itself.
    pub fn upsert(&self, wire: &wire::Channel, guild_id: Option<Id>, silent: bool) -> Option<Rc<Channel>> {
        self.upsert_with(wire, wire.member.value(), guild_id, silent)
    }

    pub(crate) fn upsert_with(
        &self,
        wire: &wire::Channel,
        member: Option<&wire::ThreadMember>,
        guild_id: Option<Id>,
        silent: bool,
    ) -> Option<Rc<Channel>> {
        let guild_id = wire.guild_id.cloned().or(guild_id)?;
        let parent_id = wire.parent_id.cloned()?;
        if !untracked(|| thread_guilds().is_active(guild_id)) || !THREAD_CHANNEL_TYPES.contains(&wire.r#type.or(0)) {
            return None;
        }
        let known = || untracked(|| channels().get_channel(wire.id));
        let channel = wire::Channel {
            guild_id: Field::Is(guild_id),
            last_message_id: wire.last_message_id.cloned().max(known().and_then(|known| known.last_message_id)).into(),
            member: Field::Absent,
            newly_created: Field::Absent,
            ..wire.clone()
        };
        rx::batch(|| {
            channels().upsert_thread(&channel);
            self.index(Place { guild_id, parent_id }, wire.id);
            if let Some(member) = member {
                thread_memberships().set(wire.id, member);
            }
            if !silent {
                permission().handle_channel_update(wire.id);
                read_states().handle_channel_create(&channel);
                guild_read_state().handle_generic_update(wire.id);
            }
            known()
        })
    }

    pub fn remove(&self, thread_id: Id) {
        rx::batch(|| {
            self.unindex(thread_id);
            thread_memberships().remove(thread_id);
            channels().remove_thread(thread_id);
        });
    }

    pub fn delete_thread(&self, thread_id: Id) {
        let channel = untracked(|| channels().get_channel(thread_id));
        rx::batch(|| {
            self.unindex(thread_id);
            thread_memberships().remove(thread_id);
            let Some(channel) = channel else { return };
            if let (Some(guild_id), Some(parent_id)) = (channel.guild_id, channel.parent_id) {
                if untracked(|| navigation().channel_id()) == Some(thread_id) {
                    router_utils::replace_with(routes::guild_channel(guild_id, Some(parent_id)));
                }
            }
            cleanup_channel_local_state(&channel.to_wire());
        });
    }

    pub fn handle_thread_delete(&self, payload: &event::ThreadDelete) {
        self.delete_thread(payload.id);
    }

    pub fn ingest_guild_threads(&self, guild_id: Id, threads: &[wire::Channel]) {
        let incoming: HashSet<Id> = threads.iter().map(|thread| thread.id).collect();
        rx::batch(|| {
            for id in self.known_in_guild(guild_id).iter().filter(|id| !incoming.contains(id)) {
                if !untracked(|| channels().get_channel(*id)).is_some_and(|thread| thread.is_archived()) {
                    thread_memberships().remove(*id);
                }
            }
            for thread in threads {
                if thread.member.value().is_none() {
                    thread_memberships().remove(thread.id);
                }
                self.upsert(thread, Some(guild_id), false);
            }
        });
    }

    pub fn handle_list_sync(&self, payload: &event::ThreadListSync, keep_thread_ids: &HashSet<Id>) {
        let parents = payload.channel_ids.value();
        let incoming: HashSet<Id> = payload.threads.iter().map(|thread| thread.id).collect();
        rx::batch(|| {
            for id in self.known_in_guild(payload.guild_id).iter() {
                if incoming.contains(id) || keep_thread_ids.contains(id) {
                    continue;
                }
                let thread = untracked(|| channels().get_channel(*id)).filter(|thread| !thread.is_archived());
                let Some(thread) = thread else { continue };
                if parents.is_none_or(|parents| thread.parent_id.is_some_and(|parent| parents.contains(&parent))) {
                    self.remove(*id);
                }
            }
            let members = members_by_thread(&payload.members);
            for thread in &payload.threads {
                let member = members.get(&thread.id).copied();
                if member.is_none() {
                    thread_memberships().remove(thread.id);
                }
                self.upsert_with(thread, member.or(thread.member.value()), Some(payload.guild_id), false);
            }
        });
    }

    pub fn ingest_message_threads<'a>(&self, messages: impl IntoIterator<Item = &'a wire::Message>) {
        for message in messages {
            let Some(thread) = message.thread.value() else { continue };
            self.upsert(thread, message.guild_id.cloned(), false);
        }
    }

    pub fn purge_guild(&self, guild_id: Id) -> Ids {
        let ids = self.known_in_guild(guild_id);
        rx::batch(|| {
            ids.iter().for_each(|id| self.delete_thread(*id));
            self.thread_ids_by_guild.remove(&guild_id);
        });
        ids
    }

    pub fn handle_guild_removed(&self, guild_id: Id) {
        rx::batch(|| self.known_in_guild(guild_id).iter().for_each(|id| self.remove(*id)));
    }

    pub fn handle_parent_delete(&self, parent_id: Id) {
        let ids = untracked(|| self.get_thread_ids_for_parent(parent_id));
        rx::batch(|| ids.iter().for_each(|id| self.delete_thread(*id)));
    }

    pub fn handle_gateway_ready(&self, guilds: &[wire::GuildReady]) {
        rx::batch(|| {
            if untracked(|| initialization().is_stale()) {
                let there = guilds.iter().filter(|guild| !guild.unavailable.or(false)).filter_map(|guild| guild.threads.value());
                let threads: Vec<&wire::Channel> = there.flatten().collect();
                let incoming: HashSet<Id> = threads.iter().map(|thread| thread.id).collect();
                let known: Vec<Id> = self.parent_by_thread.borrow().keys().copied().collect();
                known.into_iter().filter(|id| !incoming.contains(id)).for_each(|id| self.remove(id));
                for thread in threads.iter().filter(|thread| thread.member.is_absent()) {
                    thread_memberships().remove(thread.id);
                }
            } else {
                self.thread_ids_by_parent.clear();
                self.thread_ids_by_guild.clear();
                self.parent_by_thread.borrow_mut().clear();
                thread_memberships().clear();
            }
            guilds.iter().for_each(|guild| self.hydrate_guild_from_snapshot(guild));
        });
    }

    pub fn hydrate_guild_from_snapshot(&self, guild: &wire::GuildReady) {
        if guild.unavailable.or(false) {
            return;
        }
        for thread in guild.threads.value().into_iter().flatten() {
            self.upsert(thread, Some(guild.id), true);
        }
    }

    pub fn is_current_user(&self, user_id: Option<Id>) -> bool {
        user_id.is_some() && user_id == session().user_id()
    }
}

rx::store!(pub fn channel_threads() -> ChannelThreadsStore = ChannelThreadsStore::default(););

#[cfg(test)]
mod tests {
    use super::*;
    use base::wire::When;

    fn thread(id: u64, parent: u64, last: Option<u64>, joined: bool) -> wire::Channel {
        let member = wire::ThreadMember { id: Field::Is(Id(id)), join_timestamp: When::from_ms(1.0), ..Default::default() };
        wire::Channel {
            id: Id(id),
            r#type: Field::Is(11),
            parent_id: Field::Is(Id(parent)),
            last_message_id: last.map(Id).into(),
            member: if joined { Field::Is(member) } else { Field::Absent },
            ..Default::default()
        }
    }
    fn guild(threads: Vec<wire::Channel>) -> wire::GuildReady {
        wire::GuildReady { id: Id(1), threads: Field::Is(threads), ..Default::default() }
    }

    #[test]
    fn keeps_threads_by_channel_and_community() {
        let store = channel_threads();
        let first = guild(vec![thread(30, 10, Some(35), true), thread(20, 10, None, false), thread(25, 11, None, true)]);
        store.handle_gateway_ready(std::slice::from_ref(&first));
        assert!(!store.has_thread(Id(30)), "not where threads are off");
        thread_guilds().handle_guild(&first);
        store.handle_gateway_ready(&[first]);
        assert_eq!(*store.get_thread_ids_for_parent(Id(10)), [Id(20), Id(30)]);
        assert_eq!(*store.get_guild_thread_ids(Id(1)), [Id(20), Id(25), Id(30)]);
        assert!(thread_memberships().is_member(Id(30)) && !thread_memberships().is_member(Id(20)));
        // An older last message does not replace a newer one, and a thread can move.
        store.upsert(&thread(30, 11, Some(32), false), Some(Id(1)), true);
        assert_eq!(channels().get_channel(Id(30)).unwrap().last_message_id, Some(Id(35)));
        assert_eq!(*store.get_thread_ids_for_parent(Id(11)), [Id(25), Id(30)]);
        store.handle_guild_removed(Id(1));
        assert!(store.get_guild_thread_ids(Id(1)).is_empty() && channels().get_channel(Id(25)).is_none());
    }
}
