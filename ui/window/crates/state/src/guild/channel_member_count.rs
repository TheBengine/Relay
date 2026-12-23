// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/ChannelMemberCount.ts

use base::Id;
use host::gateway::event;
use indexmap::{IndexMap, IndexSet};
use rx::Obs;
use std::cell::RefCell;
use view::Timer;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelMemberCounts {
    pub member_count: u32,
    pub online_count: u32,
    pub fetched_at: f64,
}

const MAX_ENTRIES: usize = 512;
pub const FRESH_TTL_MS: f64 = 30.0 * 1000.0;
const REQUEST_DEBOUNCE_MS: i32 = 50;

/// By community and channel. All of it is told at once, through `cache_version`.
#[derive(Default)]
pub struct ChannelMemberCountStore {
    cache: RefCell<IndexMap<(Id, Id), ChannelMemberCounts>>,
    pending: RefCell<IndexSet<(Id, Id)>>,
    flush_timer: RefCell<Option<Timer>>,
    cache_version: Obs<u32>,
}

impl ChannelMemberCountStore {
    pub fn get_counts(&self, guild_id: Id, channel_id: Id) -> Option<ChannelMemberCounts> {
        self.cache_version.get();
        self.cache.borrow().get(&(guild_id, channel_id)).copied()
    }

    pub fn is_stale(&self, guild_id: Id, channel_id: Id, ttl_ms: f64) -> bool {
        let entry = self.cache.borrow().get(&(guild_id, channel_id)).copied();
        entry.is_none_or(|entry| base::time::now() - entry.fetched_at >= ttl_ms)
    }

    /// `ttl_ms` is half a minute when not given.
    pub fn request_counts(&'static self, guild_id: Id, channel_ids: &[Id], force: bool, ttl_ms: Option<f64>) {
        let ttl_ms = ttl_ms.unwrap_or(FRESH_TTL_MS);
        for channel_id in channel_ids {
            if force || self.is_stale(guild_id, *channel_id, ttl_ms) {
                self.pending.borrow_mut().insert((guild_id, *channel_id));
            }
        }
        let waits = self.pending.borrow().iter().any(|(guild, _)| *guild == guild_id);
        if !channel_ids.is_empty() && waits && self.flush_timer.borrow().is_none() {
            *self.flush_timer.borrow_mut() = Some(Timer::after(REQUEST_DEBOUNCE_MS, || {
                let timer = self.flush_timer.take();
                self.flush_pending();
                drop(timer);
            }));
        }
    }

    pub fn handle_counts_response(&self, entries: &[event::ChannelMemberCount]) {
        let now = base::time::now();
        for entry in entries {
            let key = (entry.guild_id, entry.channel_id);
            let mut cache = self.cache.borrow_mut();
            cache.shift_remove(&key);
            cache.insert(
                key,
                ChannelMemberCounts { member_count: entry.member_count, online_count: entry.online_count, fetched_at: now },
            );
            while cache.len() > MAX_ENTRIES {
                cache.shift_remove_index(0);
            }
            self.pending.borrow_mut().shift_remove(&key);
        }
        if !entries.is_empty() {
            self.bump();
        }
    }

    pub fn handle_guild_delete(&self, guild_id: Id) {
        self.pending.borrow_mut().retain(|(guild, _)| *guild != guild_id);
        let before = self.cache.borrow().len();
        self.cache.borrow_mut().retain(|(guild, _), _| *guild != guild_id);
        if self.cache.borrow().len() != before {
            self.bump();
        }
    }

    pub fn handle_session_invalidated(&self) {
        self.cache.borrow_mut().clear();
        self.pending.borrow_mut().clear();
        self.flush_timer.take();
        self.bump();
    }

    fn bump(&self) {
        self.cache_version.update(|version| *version = version.wrapping_add(1));
    }

    fn flush_pending(&self) {
        let wanted: Vec<(Id, Id)> = self.pending.take().into_iter().collect();
        let connection = host::gateway::connection();
        if !wanted.is_empty() && connection.ready.get_untracked() {
            let mut by_guild: Vec<(Id, Vec<Id>)> = Vec::new();
            for (guild, channel) in wanted {
                match by_guild.iter_mut().find(|(id, _)| *id == guild) {
                    Some((_, channels)) => channels.push(channel),
                    None => by_guild.push((guild, vec![channel])),
                }
            }
            for (guild, channels) in by_guild {
                connection.request_channel_member_counts(guild, channels, None);
            }
        }
    }
}

rx::store!(pub fn channel_member_count() -> ChannelMemberCountStore = ChannelMemberCountStore::default(););
