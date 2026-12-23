// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/CountedSetManager.ts

//! Where the source calls listeners of a message or an item, here everybody who read it is told:
//! a component that draws `get_items(..)` or `get_users(..)` follows them by itself.

use super::counted_set_state_machine::{transition_counted_map, CountedMap, CountedSetEvent};
use super::reaction_users_state_machine::{
    create_reaction_users_snapshot, transition_reaction_users_snapshot, FetchSuccess, ReactionUsersEvent, ReactionUsersSnapshot,
};
use crate::{users, User};
use base::{Id, Str};
use rustc_hash::{FxHashMap, FxHashSet};
use rx::{Disposer, ObsMap};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub use super::counted_set_state_machine::{CountedEntry, CountedItem, CountedRecord};
pub use super::reaction_users_state_machine::{FetchMode, FetchStatus};

const MAX_TRACKED_REQUEST_KEYS: usize = 512;

/// One item of one message.
type EntryKey = (Id, Str);

struct MessageState<K: CountedItem> {
    map: CountedMap<K>,
    items: Rc<[K::Wire]>,
    current_user_id: Option<Id>,
    version: u32,
}
impl<K: CountedItem> Clone for MessageState<K> {
    fn clone(&self) -> Self {
        Self { map: self.map.clone(), items: self.items.clone(), ..*self }
    }
}

pub struct CountedSetManager<K: CountedItem> {
    message_states: RefCell<FxHashMap<Id, MessageState<K>>>,
    users_entries: RefCell<FxHashMap<EntryKey, Rc<ReactionUsersSnapshot>>>,
    keys_by_message: RefCell<FxHashMap<Id, FxHashSet<Str>>>,
    retired_requests: RefCell<FxHashMap<EntryKey, u32>>,
    /// The oldest first.
    in_flight_requests: RefCell<indexmap::IndexMap<EntryKey, FxHashSet<u32>, rustc_hash::FxBuildHasher>>,
    message_notices: ObsMap<Id, u32>,
    item_notices: ObsMap<EntryKey, u32>,
    notices: Cell<u32>,
}

impl<K: CountedItem> Default for CountedSetManager<K> {
    fn default() -> Self {
        Self {
            message_states: RefCell::default(),
            users_entries: RefCell::default(),
            keys_by_message: RefCell::default(),
            retired_requests: RefCell::default(),
            in_flight_requests: RefCell::default(),
            message_notices: ObsMap::new(),
            item_notices: ObsMap::new(),
            notices: Cell::new(0),
        }
    }
}

fn is_me(user_id: Option<Id>) -> bool {
    user_id.is_some() && users().current_user_id() == user_id
}

impl<K: CountedItem> CountedSetManager<K> {
    pub fn get_items(&self, message_id: Id) -> Rc<[K::Wire]> {
        self.message_notices.get(&message_id);
        self.message_states.borrow().get(&message_id).map(|state| state.items.clone()).unwrap_or_default()
    }

    pub fn get_version(&self, message_id: Id) -> u32 {
        self.message_notices.get(&message_id);
        self.message_states.borrow().get(&message_id).map_or(0, |state| state.version)
    }

    pub fn hydrate(&self, message_id: Id, entries: &[CountedEntry<K>]) {
        self.commit_event(message_id, CountedSetEvent::Hydrate { entries, current_user_id: users().current_user_id() });
    }

    /// `is_current_user`: `None` finds it out.
    pub fn handle_add(&self, message_id: Id, user_id: Option<Id>, item: &K, is_current_user: Option<bool>) {
        let is_current_user = is_current_user.unwrap_or_else(|| is_me(user_id));
        rx::batch(|| {
            self.commit_event(message_id, CountedSetEvent::Add { item, user_id, is_current_user });
            if let Some(user) = user_id.and_then(|id| users().get_user(id)) {
                let key = (message_id, item.key_of());
                let entry = self.get_or_create_users_entry(&key);
                self.commit_users_event(&key, &entry, ReactionUsersEvent::UserAdd { user });
            }
        });
    }

    pub fn handle_remove(&self, message_id: Id, user_id: Option<Id>, item: &K, is_current_user: Option<bool>) {
        let is_current_user = is_current_user.unwrap_or_else(|| is_me(user_id));
        rx::batch(|| {
            self.commit_event(message_id, CountedSetEvent::Remove { item, user_id, is_current_user });
            let key = (message_id, item.key_of());
            if let (Some(user_id), Some(entry)) = (user_id, self.users_entry(&key)) {
                self.commit_users_event(&key, &entry, ReactionUsersEvent::UserRemove { user_id });
            }
        });
    }

    pub fn set_mine(&self, message_id: Id, items: &[K]) {
        self.commit_event(message_id, CountedSetEvent::SetMine { items });
    }

    pub fn handle_remove_all(&self, message_id: Id) {
        rx::batch(|| {
            self.commit_event(message_id, CountedSetEvent::RemoveAll);
            self.prune_all_users_entries(message_id);
        });
    }

    pub fn handle_remove_item(&self, message_id: Id, item: &K) {
        rx::batch(|| {
            self.commit_event(message_id, CountedSetEvent::RemoveItem { item });
            let key = (message_id, item.key_of());
            if self.users_entry(&key).is_some() {
                self.forget_key(&key);
            }
        });
    }

    pub fn handle_message_delete(&self, message_id: Id) {
        rx::batch(|| {
            self.prune_all_users_entries(message_id);
            if self.message_states.borrow_mut().remove(&message_id).is_some() {
                self.notify_message(message_id);
            }
        });
    }

    pub fn handle_gateway_ready(&self) {
        let items: Vec<EntryKey> = self.users_entries.borrow().keys().cloned().collect();
        for key in &items {
            self.retire_users_entry(key);
        }
        let messages: Vec<Id> = self.message_states.take().into_keys().collect();
        self.keys_by_message.take();
        rx::batch(|| {
            messages.into_iter().for_each(|id| self.notify_message(id));
            items.into_iter().for_each(|key| self.notify_item(key));
        });
    }

    pub fn batch(&self, run: impl FnOnce()) {
        rx::batch(run);
    }

    pub fn get_users(&self, message_id: Id, item: &K) -> Rc<[Rc<User>]> {
        self.read_users_entry(message_id, item).map(|entry| entry.user_snapshot.clone()).unwrap_or_default()
    }
    pub fn get_fetch_status(&self, message_id: Id, item: &K) -> FetchStatus {
        self.read_users_entry(message_id, item).map(|entry| entry.status).unwrap_or_default()
    }
    pub fn get_has_more(&self, message_id: Id, item: &K) -> bool {
        self.read_users_entry(message_id, item).is_none_or(|entry| entry.has_more)
    }
    pub fn get_last_user_id(&self, message_id: Id, item: &K) -> Option<Id> {
        self.read_users_entry(message_id, item).and_then(|entry| entry.last_user_id)
    }
    pub fn get_initial_fetch_limit(&self, message_id: Id, item: &K) -> u32 {
        self.read_users_entry(message_id, item).map_or(0, |entry| entry.initial_fetch_limit)
    }
    pub fn get_users_version(&self, message_id: Id, item: &K) -> u32 {
        self.read_users_entry(message_id, item).map_or(0, |entry| entry.version)
    }

    /// The number to hand back with the answer.
    pub fn handle_fetch_pending(&self, message_id: Id, item: &K) -> u32 {
        let key = (message_id, item.key_of());
        let entry = self.get_or_create_users_entry(&key);
        let entry = self.commit_users_event(&key, &entry, ReactionUsersEvent::FetchPending);
        let request_id = entry.active_request_id.unwrap_or(entry.request_serial);
        self.track_in_flight_request(key, request_id);
        request_id
    }

    pub fn handle_fetch_success(&self, message_id: Id, item: &K, page: FetchSuccess) {
        let key = (message_id, item.key_of());
        let ignored = self.should_ignore_fetch_result(&key, page.request_id);
        self.settle_in_flight_request(&key, page.request_id);
        if ignored {
            return;
        }
        rx::batch(|| {
            let entry = self.get_or_create_users_entry(&key);
            let people = page.users;
            users().cache_users(people);
            self.commit_users_event(&key, &entry, ReactionUsersEvent::FetchSuccess(page));
            if !people.is_empty() && self.message_states.borrow().contains_key(&message_id) {
                let user_ids: Vec<Id> = people.iter().map(|user| user.id).collect();
                self.commit_event(message_id, CountedSetEvent::TrackMembers { item, user_ids: &user_ids });
            }
        });
    }

    pub fn handle_fetch_error(&self, message_id: Id, item: &K, request_id: Option<u32>) {
        let key = (message_id, item.key_of());
        let ignored = self.should_ignore_fetch_result(&key, request_id);
        self.settle_in_flight_request(&key, request_id);
        if !ignored {
            let entry = self.get_or_create_users_entry(&key);
            self.commit_users_event(&key, &entry, ReactionUsersEvent::FetchError { request_id });
        }
    }

    pub fn subscribe_message(&'static self, message_id: Id, listener: impl Fn() + 'static) -> Disposer {
        rx::reaction(move || self.message_notices.get(&message_id), move |_, _| listener())
    }

    pub fn subscribe_item(&'static self, message_id: Id, item: &K, listener: impl Fn() + 'static) -> Disposer {
        let key = (message_id, item.key_of());
        rx::reaction(move || self.item_notices.get(&key), move |_, _| listener())
    }

    fn users_entry(&self, key: &EntryKey) -> Option<Rc<ReactionUsersSnapshot>> {
        self.users_entries.borrow().get(key).cloned()
    }

    fn read_users_entry(&self, message_id: Id, item: &K) -> Option<Rc<ReactionUsersSnapshot>> {
        let key = (message_id, item.key_of());
        self.item_notices.get(&key);
        self.users_entry(&key)
    }

    fn commit_event(&self, message_id: Id, event: CountedSetEvent<K>) {
        let current = self.message_states.borrow().get(&message_id).cloned();
        let is_empty_hydration = matches!(&event, CountedSetEvent::Hydrate { entries, .. } if entries.is_empty());
        let changes_nothing_missing = match &event {
            CountedSetEvent::Hydrate { .. } => is_empty_hydration,
            CountedSetEvent::Add { .. } => false,
            CountedSetEvent::SetMine { items } => items.is_empty(),
            _ => true,
        };
        if current.is_none() && changes_nothing_missing {
            if is_empty_hydration {
                self.prune_all_users_entries(message_id);
            }
            return;
        }
        let known_user = current.as_ref().and_then(|state| state.current_user_id).or_else(|| users().current_user_id());
        let map = current.as_ref().map(|state| state.map.clone()).unwrap_or_default();
        let next = transition_counted_map(&map, &event, known_user);
        let next_user = match event {
            CountedSetEvent::Hydrate { current_user_id, .. } => current_user_id.or(known_user),
            _ => known_user,
        };
        self.commit_map(message_id, current, next, next_user);
    }

    fn commit_map(&self, message_id: Id, current: Option<MessageState<K>>, map: CountedMap<K>, current_user_id: Option<Id>) {
        if current.as_ref().is_some_and(|current| Rc::ptr_eq(&current.map, &map)) {
            if let Some(state) = self.message_states.borrow_mut().get_mut(&message_id) {
                state.current_user_id = current_user_id;
            }
            return;
        }
        rx::batch(|| {
            if map.is_empty() {
                self.prune_all_users_entries(message_id);
                if current.is_some() {
                    self.message_states.borrow_mut().remove(&message_id);
                    self.notify_message(message_id);
                }
                return;
            }
            self.prune_users_entries(message_id, &map);
            let items = map.values().filter(|record| record.count > 0 || record.me).map(K::to_wire).collect();
            let version = current.map_or(0, |state| state.version) + 1;
            self.message_states.borrow_mut().insert(message_id, MessageState { map, items, current_user_id, version });
            self.notify_message(message_id);
        });
    }

    fn get_or_create_users_entry(&self, key: &EntryKey) -> Rc<ReactionUsersSnapshot> {
        if let Some(entry) = self.users_entry(key) {
            return entry;
        }
        let serial = self.retired_requests.borrow().get(key).copied().unwrap_or(0);
        let entry = Rc::new(create_reaction_users_snapshot(serial));
        self.users_entries.borrow_mut().insert(key.clone(), entry.clone());
        self.keys_by_message.borrow_mut().entry(key.0).or_default().insert(key.1.clone());
        entry
    }

    fn commit_users_event(
        &self,
        key: &EntryKey,
        entry: &Rc<ReactionUsersSnapshot>,
        event: ReactionUsersEvent,
    ) -> Rc<ReactionUsersSnapshot> {
        let Some(next) = transition_reaction_users_snapshot(entry, event) else { return entry.clone() };
        let next = Rc::new(next);
        self.users_entries.borrow_mut().insert(key.clone(), next.clone());
        self.notify_item(key.clone());
        next
    }

    fn prune_users_entries(&self, message_id: Id, next: &CountedMap<K>) {
        let gone: Vec<Str> = match self.keys_by_message.borrow().get(&message_id) {
            Some(keys) => keys.iter().filter(|key| !next.contains_key(*key)).cloned().collect(),
            None => return,
        };
        for key in gone {
            self.forget_key(&(message_id, key));
        }
    }

    fn prune_all_users_entries(&self, message_id: Id) {
        let keys = self.keys_by_message.borrow_mut().remove(&message_id);
        for key in keys.into_iter().flatten() {
            let key = (message_id, key);
            self.retire_users_entry(&key);
            self.notify_item(key);
        }
    }

    fn forget_key(&self, key: &EntryKey) {
        self.retire_users_entry(key);
        {
            let mut all = self.keys_by_message.borrow_mut();
            if let Some(keys) = all.get_mut(&key.0) {
                keys.remove(&key.1);
                if keys.is_empty() {
                    all.remove(&key.0);
                }
            }
        }
        self.notify_item(key.clone());
    }

    /// The answers to what was asked before must not come into a new entry.
    fn retire_users_entry(&self, key: &EntryKey) {
        let entry = self.users_entries.borrow_mut().remove(key);
        let mut retired = self.retired_requests.borrow_mut();
        if !self.in_flight_requests.borrow().contains_key(key) {
            retired.remove(key);
            return;
        }
        let serial = entry.map_or(0, |entry| entry.request_serial);
        let known = retired.entry(key.clone()).or_default();
        *known = serial.max(*known);
    }

    fn track_in_flight_request(&self, key: EntryKey, request_id: u32) {
        let mut in_flight = self.in_flight_requests.borrow_mut();
        let mut requests = in_flight.shift_remove(&key).unwrap_or_default();
        requests.insert(request_id);
        in_flight.insert(key, requests);
        while in_flight.len() > MAX_TRACKED_REQUEST_KEYS {
            let Some((oldest, _)) = in_flight.shift_remove_index(0) else { break };
            self.retired_requests.borrow_mut().remove(&oldest);
        }
    }

    fn settle_in_flight_request(&self, key: &EntryKey, request_id: Option<u32>) {
        let Some(request_id) = request_id else { return };
        let mut in_flight = self.in_flight_requests.borrow_mut();
        let Some(requests) = in_flight.get_mut(key) else { return };
        requests.remove(&request_id);
        if requests.is_empty() {
            in_flight.shift_remove(key);
            self.retired_requests.borrow_mut().remove(key);
        }
    }

    fn should_ignore_fetch_result(&self, key: &EntryKey, request_id: Option<u32>) -> bool {
        let retired = self.retired_requests.borrow().get(key).copied();
        matches!((request_id, retired), (Some(request), Some(retired)) if request <= retired)
    }

    fn next_notice(&self) -> u32 {
        self.notices.set(self.notices.get().wrapping_add(1));
        self.notices.get()
    }

    fn notify_message(&self, message_id: Id) {
        let is_known = self.message_states.borrow().contains_key(&message_id);
        if is_known {
            self.message_notices.insert(message_id, self.next_notice());
        } else {
            self.message_notices.remove(&message_id);
        }
    }

    fn notify_item(&self, key: EntryKey) {
        let is_known = self.users_entries.borrow().contains_key(&key);
        if is_known {
            self.item_notices.insert(key, self.next_notice());
        } else {
            self.item_notices.remove(&key);
        }
    }
}
