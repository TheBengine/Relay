// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/slowmode/state/Slowmode.ts

use base::constants::limit_constants::CHANNEL_RATE_LIMIT_PER_USER_MAX;
use base::Id;
use rx::{untracked, Obs};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

const MAX_TRACKED_CHANNELS: usize = 512;
const PRUNE_INTERVAL_MS: f64 = 60.0 * 1000.0;
const RETENTION_MS: f64 = CHANNEL_RATE_LIMIT_PER_USER_MAX as f64 * 1000.0;

type Moments = BTreeMap<Id, f64>;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct SlowmodeEntry {
    last_send_timestamp: Option<f64>,
    explicit_expires_at: Option<f64>,
}

fn is_valid_timestamp(value: f64, now: f64) -> bool {
    value.fract() == 0.0 && value > 0.0 && value <= now + RETENTION_MS
}

/// When the present user may write again in a slow channel.
#[derive(Default)]
pub struct SlowmodeStore {
    last_send_timestamps: Obs<Moments>,
    cooldown_expires_at: Obs<Moments>,
    next_prune_at: Cell<f64>,
}

impl SlowmodeStore {
    pub fn record_message_send(&self, channel_id: Id) -> f64 {
        let now = base::time::now();
        self.prune_expired(now);
        self.set_entry(channel_id, SlowmodeEntry { last_send_timestamp: Some(now), ..self.known(channel_id) });
        now
    }

    pub fn update_slowmode_timestamp(&self, channel_id: Id, timestamp: Option<f64>) {
        let now = base::time::now();
        if timestamp.is_some_and(|at| !is_valid_timestamp(at, now)) {
            return;
        }
        let last_send_timestamp = timestamp.map(|at| at.min(now));
        self.prune_expired(now);
        let current = self.known(channel_id);
        if current.last_send_timestamp != last_send_timestamp {
            self.set_entry(channel_id, SlowmodeEntry { last_send_timestamp, ..current });
        }
    }

    /// Nonsense, which the source throws at, is ignored.
    pub fn update_slowmode_remaining(&self, channel_id: Id, retry_after_ms: f64) {
        if retry_after_ms.fract() != 0.0 || !(0.0..=RETENTION_MS).contains(&retry_after_ms) {
            return;
        }
        let now = base::time::now();
        self.prune_expired(now);
        if retry_after_ms == 0.0 {
            self.clear_channel(channel_id);
            return;
        }
        let explicit_expires_at = Some(now + retry_after_ms);
        self.set_entry(channel_id, SlowmodeEntry { explicit_expires_at, ..self.known(channel_id) });
    }

    pub fn clear_channel(&self, channel_id: Id) {
        if self.known(channel_id) != SlowmodeEntry::default() {
            self.write_entry(channel_id, SlowmodeEntry::default());
        }
    }
    pub fn delete_channel(&self, channel_id: Id) {
        self.clear_channel(channel_id);
    }

    pub fn get_last_send_timestamp(&self, channel_id: Id) -> Option<f64> {
        self.get_entry(channel_id).last_send_timestamp
    }

    /// Milliseconds.
    pub fn get_slowmode_remaining(&self, channel_id: Id, rate_limit_per_user: u32) -> f64 {
        let entry = self.get_entry(channel_id);
        let now = base::time::now();
        let explicit = entry.explicit_expires_at.map_or(0.0, |at| (at - now).max(0.0));
        let wait = f64::from(rate_limit_per_user) * 1000.0;
        let local = entry.last_send_timestamp.map_or(0.0, |sent| (wait - (now - sent).max(0.0)).max(0.0));
        local.max(explicit)
    }

    fn get_entry(&self, channel_id: Id) -> SlowmodeEntry {
        let now = base::time::now();
        let of = |moments: &Obs<Moments>| {
            moments.with(|moments| moments.get(&channel_id).copied()).filter(|at| is_valid_timestamp(*at, now))
        };
        SlowmodeEntry {
            last_send_timestamp: of(&self.last_send_timestamps),
            explicit_expires_at: of(&self.cooldown_expires_at),
        }
    }

    fn known(&self, channel_id: Id) -> SlowmodeEntry {
        untracked(|| self.get_entry(channel_id))
    }

    fn set_entry(&self, channel_id: Id, entry: SlowmodeEntry) {
        rx::batch(|| {
            let tracked = self.get_tracked_channel_ids();
            if !tracked.contains(&channel_id) && tracked.len() >= MAX_TRACKED_CHANNELS {
                self.evict_oldest_entry(&tracked);
            }
            self.write_entry(channel_id, entry);
        });
    }

    fn write_entry(&self, channel_id: Id, entry: SlowmodeEntry) {
        let now = base::time::now();
        let write = |to: &Obs<Moments>, moment: Option<f64>| {
            let mut next = to.get_untracked();
            next.retain(|id, at| *id != channel_id && id.is_snowflake() && is_valid_timestamp(*at, now));
            next.extend(moment.map(|at| (channel_id, at)));
            to.set(next);
        };
        rx::batch(|| {
            write(&self.last_send_timestamps, entry.last_send_timestamp);
            write(&self.cooldown_expires_at, entry.explicit_expires_at);
        });
    }

    fn evict_oldest_entry(&self, tracked: &BTreeSet<Id>) {
        let activity = |id: Id| {
            let entry = self.known(id);
            entry.last_send_timestamp.unwrap_or(0.0).max(entry.explicit_expires_at.unwrap_or(0.0))
        };
        if let Some(oldest) = tracked.iter().copied().min_by(|a, b| activity(*a).total_cmp(&activity(*b))) {
            self.write_entry(oldest, SlowmodeEntry::default());
        }
    }

    fn prune_expired(&self, now: f64) {
        if now < self.next_prune_at.get() {
            return;
        }
        self.next_prune_at.set(now + PRUNE_INTERVAL_MS);
        rx::batch(|| {
            let mut sent = self.last_send_timestamps.get_untracked();
            sent.retain(|id, at| id.is_snowflake() && is_valid_timestamp(*at, now) && now - *at <= RETENTION_MS);
            self.last_send_timestamps.set(sent);
            let mut expires = self.cooldown_expires_at.get_untracked();
            expires.retain(|id, at| id.is_snowflake() && is_valid_timestamp(*at, now) && *at > now);
            self.cooldown_expires_at.set(expires);
            loop {
                let tracked = self.get_tracked_channel_ids();
                if tracked.len() <= MAX_TRACKED_CHANNELS {
                    break;
                }
                self.evict_oldest_entry(&tracked);
            }
        });
    }

    fn get_tracked_channel_ids(&self) -> BTreeSet<Id> {
        let ids = |of: &Obs<Moments>| of.get_untracked().into_keys().filter(|id| id.is_snowflake());
        ids(&self.last_send_timestamps).chain(ids(&self.cooldown_expires_at)).collect()
    }
}

rx::store!(pub fn slowmode() -> SlowmodeStore = SlowmodeStore::default(););

pub fn start() {
    let store = slowmode();
    host::storage::persist("Slowmode")
        .field("lastSendTimestamps", &store.last_send_timestamps)
        .field("cooldownExpiresAt", &store.cooldown_expires_at)
        .start();
    store.next_prune_at.set(0.0);
    store.prune_expired(base::time::now());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longer_wait_counts() {
        let store = SlowmodeStore::default();
        let now = store.record_message_send(Id(5));
        let left = store.get_slowmode_remaining(Id(5), 10);
        assert!(left > 9_000.0 && left <= 10_000.0);
        store.update_slowmode_remaining(Id(5), 60_000.0);
        assert!(store.get_slowmode_remaining(Id(5), 10) > 59_000.0);
        store.update_slowmode_timestamp(Id(5), Some(now - 5_000.0));
        assert_eq!(store.get_last_send_timestamp(Id(5)), Some(now - 5_000.0));
        store.update_slowmode_remaining(Id(5), 0.0);
        assert_eq!(store.get_slowmode_remaining(Id(5), 10), 0.0);
    }

    #[test]
    fn forgets_the_oldest_beyond_512() {
        let store = SlowmodeStore::default();
        let now = base::time::now();
        for n in 1..=513 {
            store.update_slowmode_timestamp(Id(n), Some(now.trunc() - 1000.0 + n as f64));
        }
        assert_eq!(store.get_tracked_channel_ids().len(), 512);
        assert_eq!(store.get_last_send_timestamp(Id(1)), None);
    }
}
