// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/state/ThreadSubscriptions.ts
use crate::{selected_guild, thread_guilds};
use base::Id;
use host::gateway::{connection, GuildSubscription};
use rx::{untracked, Obs};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, PartialEq)]
struct Desired {
    epoch: u32,
    ready: bool,
    guild_id: Option<Id>,
    active: bool,
}

/// Tells the server in which community threads are looked at.
#[derive(Default)]
pub struct ThreadSubscriptionsStore {
    connection_epoch: Obs<u32>,
    armed: Obs<bool>,
    /// The communities whose threads were asked for.
    sent: RefCell<HashSet<Id>>,
    last_guild_id: Cell<Option<Id>>,
}

fn is_ready() -> bool {
    connection().ready.get()
}

fn is_connected() -> bool {
    connection().connected.get_untracked()
}

fn subscription(threads: bool) -> GuildSubscription {
    // Relay does not offer the list of a thread's members.
    GuildSubscription { threads: Some(threads), thread_member_lists: Some(Vec::new()), ..Default::default() }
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
        let Some(guild_id) = desired.guild_id.filter(|id| desired.active && !self.sent.borrow().contains(id)) else { return };
        if is_connected() {
            self.sent.borrow_mut().insert(guild_id);
            connection().update_subscriptions(&BTreeMap::from([(guild_id, subscription(true))]));
        }
    }

    fn handle_active_guilds_changed(&self, active: &[Id]) {
        let gone: Vec<Id> = self.sent.borrow().iter().copied().filter(|id| !active.contains(id)).collect();
        for guild_id in gone {
            self.sent.borrow_mut().remove(&guild_id);
            if is_connected() {
                connection().update_subscriptions(&BTreeMap::from([(guild_id, subscription(false))]));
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
