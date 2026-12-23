// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/presence/state/MemberPresenceSubscription.ts

use crate::guilds;
use base::{time, Id};
use host::gateway::connection::{connection, GuildSubscription};
use host::timers::Timer;
use indexmap::{IndexMap, IndexSet};
use rx::Obs;
use std::cell::RefCell;
use std::collections::BTreeMap;

const MEMBER_SUBSCRIPTION_MAX_SIZE: usize = 100;
const MEMBER_SUBSCRIPTION_TTL_MS: f64 = 5.0 * time::MINUTE;
const MEMBER_SUBSCRIPTION_SYNC_DEBOUNCE_MS: i32 = 500;
const MEMBER_SUBSCRIPTION_PRUNE_INTERVAL_MS: i32 = 30_000;

/// Members of a community and when they were last looked at; the longest ago stands first.
type Members = IndexMap<Id, f64>;

/// Of whom the server is asked to tell the presence, besides those in the member list.
#[derive(Default)]
pub struct MemberPresenceSubscriptionStore {
    subscriptions: RefCell<IndexMap<Id, Members>>,
    pending_sync_guilds: RefCell<IndexSet<Id>>,
    sync_timeout: RefCell<Option<Timer>>,
    prune_interval: RefCell<Option<Timer>>,
    subscription_version: Obs<u32>,
}

fn touch(members: &mut Members, user_id: Id, now: f64) {
    members.shift_remove(&user_id);
    members.insert(user_id, now);
    if members.len() > MEMBER_SUBSCRIPTION_MAX_SIZE {
        members.sort_by(|_, a, _, b| a.total_cmp(b));
        members.drain(..members.len() - MEMBER_SUBSCRIPTION_MAX_SIZE);
    }
}

/// Forgets who was last looked at before `cutoff`; answers the communities where somebody went.
fn prune(subscriptions: &mut IndexMap<Id, Members>, cutoff: f64) -> Vec<Id> {
    let mut changed = Vec::new();
    subscriptions.retain(|guild_id, members| {
        let before = members.len();
        members.retain(|_, last_accessed| *last_accessed >= cutoff);
        if members.len() != before {
            changed.push(*guild_id);
        }
        !members.is_empty()
    });
    changed
}

impl MemberPresenceSubscriptionStore {
    pub fn subscription_version(&self) -> u32 {
        self.subscription_version.get()
    }

    pub fn touch_member(&self, guild_id: Id, user_id: Id) {
        touch(self.subscriptions.borrow_mut().entry(guild_id).or_default(), user_id, time::now());
        self.sync_prune_interval();
        self.schedule_sync_to_gateway(guild_id);
        self.bump_version();
    }

    pub fn unsubscribe(&self, guild_id: Id, user_id: Id) {
        {
            let mut subscriptions = self.subscriptions.borrow_mut();
            let Some(members) = subscriptions.get_mut(&guild_id) else { return };
            members.shift_remove(&user_id);
            if members.is_empty() {
                subscriptions.shift_remove(&guild_id);
            }
        }
        self.sync_prune_interval();
        self.bump_version();
        self.sync_to_gateway_immediate(guild_id);
    }

    pub fn clear_all(&self) {
        let guild_ids: Vec<Id> = self.subscriptions.take().into_keys().collect();
        for guild_id in guild_ids {
            send_members(guild_id, Vec::new());
        }
        self.sync_prune_interval();
        let timer = self.sync_timeout.take();
        drop(timer);
        self.pending_sync_guilds.borrow_mut().clear();
        self.bump_version();
    }

    fn sync_prune_interval(&self) {
        let wanted = !self.subscriptions.borrow().is_empty();
        let running = self.prune_interval.borrow().is_some();
        if wanted && !running {
            let every = Timer::every(MEMBER_SUBSCRIPTION_PRUNE_INTERVAL_MS, || member_presence_subscription().prune_expired_entries());
            *self.prune_interval.borrow_mut() = Some(every);
        } else if !wanted && running {
            let timer = self.prune_interval.take();
            drop(timer);
        }
    }

    fn bump_version(&self) {
        self.subscription_version.set(self.subscription_version.get_untracked().wrapping_add(1));
    }

    fn prune_expired_entries(&self) {
        let changed = prune(&mut self.subscriptions.borrow_mut(), time::now() - MEMBER_SUBSCRIPTION_TTL_MS);
        self.sync_prune_interval();
        if !changed.is_empty() {
            changed.into_iter().for_each(|guild_id| self.schedule_sync_to_gateway(guild_id));
            self.bump_version();
        }
    }

    fn schedule_sync_to_gateway(&self, guild_id: Id) {
        self.pending_sync_guilds.borrow_mut().insert(guild_id);
        if self.sync_timeout.borrow().is_some() {
            return;
        }
        let timer = Timer::after(MEMBER_SUBSCRIPTION_SYNC_DEBOUNCE_MS, || {
            let store = member_presence_subscription();
            let timer = store.sync_timeout.take();
            drop(timer);
            let guild_ids = store.pending_sync_guilds.take();
            guild_ids.into_iter().for_each(|guild_id| store.sync_to_gateway_immediate(guild_id));
        });
        *self.sync_timeout.borrow_mut() = Some(timer);
    }

    fn sync_to_gateway_immediate(&self, guild_id: Id) {
        if rx::untracked(|| guilds().get_guild(guild_id)).is_some_and(|guild| guild.visiting) {
            return;
        }
        let mut members: Vec<Id> = self.subscriptions.borrow().get(&guild_id).map(|members| members.keys().copied().collect()).unwrap_or_default();
        members.sort_unstable();
        send_members(guild_id, members);
    }
}

fn send_members(guild_id: Id, members: Vec<Id>) {
    let asked = GuildSubscription { members: Some(members), ..Default::default() };
    connection().update_subscriptions(BTreeMap::from([(guild_id, asked)]));
}

rx::store!(pub fn member_presence_subscription() -> MemberPresenceSubscriptionStore = MemberPresenceSubscriptionStore::default(););

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_unseen_go_first() {
        let mut members = Members::new();
        for id in 1..=100 {
            touch(&mut members, Id(id), id as f64);
        }
        touch(&mut members, Id(1), 200.0);
        touch(&mut members, Id(101), 201.0);
        assert_eq!((members.len(), members.contains_key(&Id(1)), members.contains_key(&Id(2))), (100, true, false));
        let mut all = IndexMap::from([(Id(7), members), (Id(8), Members::from([(Id(1), 200.0)]))]);
        assert_eq!(prune(&mut all, 100.5), [Id(7)]);
        assert_eq!(all[&Id(7)].len(), 2);
        assert_eq!((prune(&mut all, 300.0).len(), all.len()), (2, 0));
    }
}
