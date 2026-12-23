// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildCount.ts

use base::{wire, Id};
use host::gateway::event;
use rx::ObsMap;
use std::cell::RefCell;
use std::collections::HashMap;
use view::Timer;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuildCounts {
    pub member_count: u32,
    pub online_count: u32,
    pub fetched_at: f64,
}

const MAX_ENTRIES: usize = 256;
pub const FRESH_TTL_MS: f64 = 60.0 * 1000.0;
const REQUEST_DEBOUNCE_MS: i32 = 100;
const IN_FLIGHT_TIMEOUT_MS: f64 = 10.0 * 1000.0;

#[derive(Default)]
pub struct GuildCountStore {
    cache: ObsMap<Id, GuildCounts>,
    pending: RefCell<Vec<Id>>,
    in_flight: RefCell<HashMap<Id, f64>>,
    flush_timer: RefCell<Option<Timer>>,
}

impl GuildCountStore {
    pub fn get_counts(&self, guild_id: Id) -> Option<GuildCounts> {
        self.cache.get(&guild_id)
    }

    pub fn is_stale(&self, guild_id: Id, ttl_ms: f64) -> bool {
        self.cache.get(&guild_id).is_none_or(|entry| base::time::now() - entry.fetched_at >= ttl_ms)
    }

    /// `ttl_ms` is a minute when not given.
    pub fn request_counts(&'static self, guild_id: Id, force: bool, ttl_ms: Option<f64>) {
        if self.pending.borrow().contains(&guild_id) || self.is_in_flight(guild_id) {
            return;
        }
        if !force && !self.is_stale(guild_id, ttl_ms.unwrap_or(FRESH_TTL_MS)) {
            return;
        }
        self.pending.borrow_mut().push(guild_id);
        if self.flush_timer.borrow().is_none() {
            *self.flush_timer.borrow_mut() = Some(Timer::after(REQUEST_DEBOUNCE_MS, || {
                let timer = self.flush_timer.take();
                self.flush_pending();
                drop(timer);
            }));
        }
    }

    pub fn handle_gateway_ready(&self, guilds: &[wire::GuildReady]) {
        let now = base::time::now();
        rx::batch(|| {
            for guild in guilds.iter().filter(|guild| !guild.unavailable.or(false)) {
                if let (Some(member_count), Some(online_count)) = (guild.member_count.cloned(), guild.online_count.cloned()) {
                    self.touch(guild.id, GuildCounts { member_count, online_count, fetched_at: now });
                }
            }
        });
    }

    pub fn handle_guild_create(&self, guild: &wire::GuildReady) {
        self.handle_gateway_ready(std::slice::from_ref(guild));
    }

    pub fn handle_counts_response(&self, entries: &[event::GuildCount]) {
        let now = base::time::now();
        rx::batch(|| {
            for entry in entries {
                let counts =
                    GuildCounts { member_count: entry.member_count, online_count: entry.online_count, fetched_at: now };
                self.touch(entry.guild_id, counts);
                self.in_flight.borrow_mut().remove(&entry.guild_id);
            }
        });
    }

    pub fn handle_guild_delete(&self, guild_id: Id) {
        self.pending.borrow_mut().retain(|id| *id != guild_id);
        self.in_flight.borrow_mut().remove(&guild_id);
        self.cache.remove(&guild_id);
    }

    pub fn handle_session_invalidated(&self) {
        self.pending.borrow_mut().clear();
        self.in_flight.borrow_mut().clear();
        self.flush_timer.take();
        self.cache.clear();
    }

    fn is_in_flight(&self, guild_id: Id) -> bool {
        let mut in_flight = self.in_flight.borrow_mut();
        let Some(sent_at) = in_flight.get(&guild_id) else { return false };
        if base::time::now() - sent_at < IN_FLIGHT_TIMEOUT_MS {
            return true;
        }
        in_flight.remove(&guild_id);
        false
    }

    /// Puts it at the end; the ones not heard of for the longest time are forgotten first.
    fn touch(&self, guild_id: Id, counts: GuildCounts) {
        rx::batch(|| {
            self.cache.remove(&guild_id);
            self.cache.insert(guild_id, counts);
            let ids = rx::untracked(|| self.cache.keys());
            for id in ids.iter().take(ids.len().saturating_sub(MAX_ENTRIES)) {
                self.cache.remove(id);
            }
        });
    }

    fn flush_pending(&self) {
        let ids = self.pending.take();
        let connection = host::gateway::connection();
        if ids.is_empty() || !connection.connected.get_untracked() {
            return;
        }
        let now = base::time::now();
        self.in_flight.borrow_mut().extend(ids.iter().map(|id| (*id, now)));
        connection.request_guild_counts(&ids);
    }
}

rx::store!(pub fn guild_count() -> GuildCountStore = GuildCountStore::default(););

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_newest() {
        let store = GuildCountStore::default();
        let counts = |id| event::GuildCount { guild_id: Id(id), member_count: id as u32, online_count: 1 };
        store.handle_counts_response(&(1..=256).map(counts).collect::<Vec<_>>());
        store.handle_counts_response(&[counts(1), counts(300)]);
        assert!(store.get_counts(Id(1)).is_some() && store.get_counts(Id(2)).is_none() && store.get_counts(Id(300)).is_some());
        assert!(!store.is_stale(Id(1), FRESH_TTL_MS) && store.is_stale(Id(1), 0.0) && store.is_stale(Id(2), 1.0));
    }
}
