// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/state/ThreadSubscriptions.ts

use crate::{guilds, selected_guild, thread_guilds, thread_roster};
use base::Id;
use host::gateway::connection::{connection, GuildSubscription};
use rx::{untracked, Obs};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Debug, PartialEq)]
struct Desired {
    epoch: u32,
    ready: bool,
    guild_id: Option<Id>,
    active: bool,
    member_lists: Vec<Id>,
}

/// Tells the server in which community threads and their members are looked at.
#[derive(Default)]
pub struct ThreadSubscriptionsStore {
    connection_epoch: Obs<u32>,
    armed: Obs<bool>,
    /// The member lists that were asked for, by community.
    sent: RefCell<HashMap<Id, Vec<Id>>>,
    last_guild_id: Cell<Option<Id>>,
    list_guilds: RefCell<HashSet<Id>>,
}

fn is_ready() -> bool {
    connection().ready.get()
}

fn is_connected() -> bool {
    connection().connected.get_untracked()
}

fn subscription(threads: Option<bool>, thread_member_lists: Vec<Id>) -> GuildSubscription {
    GuildSubscription { threads, thread_member_lists: Some(thread_member_lists), ..Default::default() }
}

impl ThreadSubscriptionsStore {
    pub fn handle_connection_ready(&self) {
        self.sent.borrow_mut().clear();
        rx::batch(|| {
            self.armed.set(true);
            self.connection_epoch.set(self.connection_epoch.get_untracked().wrapping_add(1));
        });
    }

    pub fn reset(&self) {
        self.sent.borrow_mut().clear();
        self.list_guilds.borrow_mut().clear();
        self.last_guild_id.set(None);
    }

    fn handle_connection_lost(&self) {
        self.sent.borrow_mut().clear();
        self.armed.set(false);
    }

    fn desired(&self) -> Desired {
        let guild_id = selected_guild().selected_guild_id();
        let active = thread_guilds().is_active(guild_id);
        Desired {
            epoch: self.connection_epoch.get(),
            ready: self.armed.get() && is_ready(),
            guild_id,
            active,
            member_lists: guild_id.filter(|_| active).map(|id| thread_roster().subscribed_thread_ids(id)).unwrap_or_default(),
        }
    }

    fn apply(&self, desired: Desired) {
        if desired.guild_id != self.last_guild_id.get() {
            if let Some(last) = self.last_guild_id.replace(desired.guild_id) {
                self.sent.borrow_mut().remove(&last);
            }
        }
        if !desired.ready {
            return;
        }
        let guild_id = desired.guild_id.filter(|_| desired.active);
        let mut subscriptions: BTreeMap<Id, GuildSubscription> = BTreeMap::new();
        for other in self.list_guilds.borrow().iter().filter(|id| Some(**id) != guild_id) {
            subscriptions.insert(*other, subscription(None, Vec::new()));
        }
        let visiting = guild_id.and_then(|id| guilds().get_guild(id)).is_some_and(|guild| guild.visiting);
        let member_lists = if visiting { Vec::new() } else { desired.member_lists };
        let news = guild_id.filter(|id| self.sent.borrow().get(id) != Some(&member_lists));
        if let Some(guild_id) = news {
            subscriptions.insert(guild_id, subscription(Some(true), member_lists.clone()));
        }
        if subscriptions.is_empty() || !is_connected() {
            return;
        }
        let mut list_guilds = self.list_guilds.borrow_mut();
        list_guilds.retain(|id| Some(*id) == guild_id);
        if let Some(guild_id) = news {
            if member_lists.is_empty() {
                list_guilds.remove(&guild_id);
            } else {
                list_guilds.insert(guild_id);
            }
            self.sent.borrow_mut().insert(guild_id, member_lists);
        }
        drop(list_guilds);
        connection().update_subscriptions(subscriptions);
    }

    fn handle_active_guilds_changed(&self, active: &[Id]) {
        let gone: Vec<Id> = self.sent.borrow().keys().copied().filter(|id| !active.contains(id)).collect();
        for guild_id in gone {
            self.sent.borrow_mut().remove(&guild_id);
            if is_connected() {
                self.list_guilds.borrow_mut().remove(&guild_id);
                connection().update_subscriptions(BTreeMap::from([(guild_id, subscription(Some(false), Vec::new()))]));
            }
        }
    }
}

rx::store!(pub fn thread_subscriptions() -> ThreadSubscriptionsStore = ThreadSubscriptionsStore::default(););

pub fn start() {
    let store = thread_subscriptions();
    // Looked at in a microtask, when everything that changes together has changed.
    let applied: &'static RefCell<Option<Desired>> = Box::leak(Box::default());
    let asked: &'static Cell<bool> = Box::leak(Box::default());
    let look = move || {
        if asked.replace(true) {
            return;
        }
        view::queue_microtask(move || {
            asked.set(false);
            let desired = untracked(|| store.desired());
            if applied.borrow().as_ref() != Some(&desired) {
                *applied.borrow_mut() = Some(desired.clone());
                untracked(|| store.apply(desired));
            }
        });
    };
    look();
    rx::reaction(|| store.desired(), move |_, _| look()).forever();
    rx::reaction(is_ready, |ready, _| {
        if !ready {
            store.handle_connection_lost();
        }
    })
    .forever();
    rx::reaction(|| thread_guilds().guild_ids(), |active, _| store.handle_active_guilds_changed(&active)).forever();
}
