// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/state/UsageFrecency.ts

//! What was used here and what was used on another computer become one.

use crate::emoji::usage_frecency::*;
use base::Str;
use host::synced::preferences::UsageStat;
use host::synced::proto::Message;
use host::synced::SyncedField;
use indexmap::map::Entry;
use indexmap::IndexMap;
use rx::Obs;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub type WireUsage = IndexMap<Str, UsageStat>;

fn merge_entries(a: &UsageEntry, b: &UsageEntry) -> UsageEntry {
    let uses = a.recent_uses.iter().chain(&b.recent_uses).copied().collect();
    UsageEntry { count: (a.count + b.count).min(MAX_USAGE_COUNT), recent_uses: newest_uses(uses) }
}

fn usage_entry_from_wire(stat: &UsageStat, now: i64) -> Option<UsageEntry> {
    if stat.count < 1 {
        return None;
    }
    let count = stat.count.min(MAX_USAGE_COUNT);
    let mut uses: Vec<i64> = stat.recent_uses_ms.iter().filter(|at| **at > 0).map(|at| (*at).min(now)).collect();
    if uses.is_empty() {
        if stat.last_used_ms <= 0 {
            return None;
        }
        uses = vec![stat.last_used_ms.min(now); count.min(10) as usize];
    }
    let recent_uses = newest_uses(uses);
    Some(UsageEntry { count: count.max(recent_uses.len() as u32), recent_uses })
}

fn usage_entry_to_wire(entry: &UsageEntry) -> UsageStat {
    let last_used = last_use(entry);
    UsageStat {
        count: entry.count,
        last_used_ms: last_used,
        score: usage_score(entry, last_used).round(),
        recent_uses_ms: entry.recent_uses.clone(),
        ..Default::default()
    }
}

pub fn read_usage_map(input: &WireUsage, now: i64, normalize: UsageKeyNormalizer) -> UsageMap {
    let mut by_identity: IndexMap<Str, (Str, UsageEntry)> = IndexMap::new();
    for (raw_key, stat) in input {
        let Some(normalized) = normalize(raw_key).filter(|_| is_valid_usage_key(raw_key)) else { continue };
        let Some(entry) = usage_entry_from_wire(stat, now) else { continue };
        match by_identity.entry(normalized.identity) {
            Entry::Vacant(place) => {
                place.insert((normalized.key, entry));
            }
            Entry::Occupied(mut existing) => {
                let (key, known) = existing.get_mut();
                *known = merge_entries(known, &entry);
                if base::text::utf16_len(&normalized.key) > base::text::utf16_len(key) {
                    *key = normalized.key;
                }
            }
        }
    }
    by_identity.into_values().collect()
}

pub fn write_usage_map(usage: &UsageMap) -> WireUsage {
    let used: Vec<_> = usage.iter().filter(|(_, entry)| !entry.recent_uses.is_empty()).collect();
    let mut newest = used.clone();
    newest.sort_by_key(|(_, entry)| std::cmp::Reverse(last_use(entry)));
    let kept: HashSet<&Str> = newest.into_iter().take(MAX_SAVED_USAGE_KEYS).map(|(key, _)| key).collect();
    let saved = used.into_iter().filter(|(key, _)| kept.contains(key));
    saved.map(|(key, entry)| (key.clone(), usage_entry_to_wire(entry))).collect()
}

fn count_times(uses: &[i64]) -> HashMap<i64, usize> {
    let mut times = HashMap::new();
    uses.iter().for_each(|at| *times.entry(*at).or_insert(0) += 1);
    times
}

/// One of `at` is taken away, if there is one.
fn take_time(times: &mut HashMap<i64, usize>, at: i64) -> bool {
    match times.get_mut(&at) {
        Some(left) if *left > 0 => {
            *left -= 1;
            true
        }
        _ => false,
    }
}

/// What came after the last use that `usage` holds already.
fn uncovered_pending_uses(usage: &UsageMap, pending: &PendingUses, normalize: UsageKeyNormalizer) -> Vec<PendingUse> {
    let mut index = UsageIdentityIndex::new(usage, normalize);
    let mut remaining_by_key: HashMap<Str, HashMap<i64, usize>> = HashMap::new();
    let mut resolved: Vec<PendingUse> = Vec::new();
    // How many are saved, counted from the first.
    let mut saved = 0;
    for used in pending.0.iter() {
        let Some(key) = index.resolve(&used.key) else { continue };
        if let Some(entry) = usage.get(&key) {
            let remaining = remaining_by_key.entry(key.clone()).or_insert_with(|| count_times(&entry.recent_uses));
            if take_time(remaining, used.at) {
                saved = resolved.len() + 1;
            }
        }
        resolved.push(PendingUse { key, at: used.at });
    }
    // What was used in the same moment was saved with it.
    if let Some(last_saved) = saved.checked_sub(1).and_then(|last| resolved.get(last)).map(|last| last.at) {
        saved += resolved[saved..].iter().take_while(|used| used.at == last_saved).count();
    }
    resolved.split_off(saved)
}

pub fn replay_pending_uses(usage: UsageMap, pending: &PendingUses, normalize: UsageKeyNormalizer) -> UsageMap {
    let uncovered = uncovered_pending_uses(&usage, pending, normalize);
    let mut replayed = usage;
    for PendingUse { key, at } in uncovered {
        let entry = record_use(replayed.get(&key), at);
        replayed.insert(key, entry);
    }
    replayed
}

pub fn prune_pushed_uses(pending: &PendingUses, pushed: &WireUsage, normalize: UsageKeyNormalizer) -> PendingUses {
    let pushed = read_usage_map(pushed, now(), normalize);
    PendingUses(Rc::new(uncovered_pending_uses(&pushed, pending, normalize)))
}

pub fn rebase_wire_usage(incoming: &WireUsage, pending: &PendingUses, normalize: UsageKeyNormalizer) -> WireUsage {
    write_usage_map(&replay_pending_uses(read_usage_map(incoming, now(), normalize), pending, normalize))
}

fn union_use_times(a: &[i64], b: &[i64]) -> Vec<i64> {
    let mut times = count_times(a);
    let only_in_b = b.iter().filter(|at| !take_time(&mut times, **at));
    newest_uses(a.iter().chain(only_in_b).copied().collect())
}

/// The second answer: whether `local` had something that `incoming` had not.
pub fn merge_saved_wire_usage(
    local: &WireUsage,
    incoming: &WireUsage,
    normalize: UsageKeyNormalizer,
) -> (WireUsage, bool) {
    let now = now();
    let identity = |key: &str| normalize(key).map(|normalized| normalized.identity);
    let mut local: IndexMap<Str, (Str, UsageEntry)> = read_usage_map(local, now, normalize)
        .into_iter()
        .filter_map(|(key, entry)| Some((identity(&key)?, (key, entry))))
        .collect();
    let mut local_added = false;
    let mut merged = UsageMap::new();
    for (key, entry) in read_usage_map(incoming, now, normalize) {
        let next = match identity(&key).and_then(|identity| local.shift_remove(&identity)) {
            None => entry,
            Some((_, here)) => {
                let recent_uses = union_use_times(&entry.recent_uses, &here.recent_uses);
                let next = UsageEntry { count: entry.count.max(here.count), recent_uses };
                local_added |= next != entry;
                next
            }
        };
        merged.insert(key, next);
    }
    local_added |= !local.is_empty();
    merged.extend(local.into_values());
    (write_usage_map(&merged), local_added)
}

/// One counted list of a message, and where the uses wait that the server does not have.
pub struct UsageSyncSource<T, M> {
    pub read: fn(&M) -> &WireUsage,
    pub write: fn(&mut M, WireUsage),
    pub pending: fn(&T) -> &Obs<PendingUses>,
    pub normalize: UsageKeyNormalizer,
}
impl<T, M> Clone for UsageSyncSource<T, M> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T, M> Copy for UsageSyncSource<T, M> {}

/// `makeUsageSyncHooks`; `lists` copies what is not counted from the first message into the second.
pub struct UsageSyncHooks<T: 'static, M: 'static> {
    pub store: &'static T,
    pub sources: &'static [UsageSyncSource<T, M>],
    pub lists: fn(&M, &mut M),
}
impl<T, M> Clone for UsageSyncHooks<T, M> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T, M> Copy for UsageSyncHooks<T, M> {}

impl<T: 'static, M: Message> UsageSyncHooks<T, M> {
    pub fn rebase(&self, incoming: &M, lists_of: &M) -> M {
        let mut message = M::default();
        for source in self.sources {
            let pending = (source.pending)(self.store).get_untracked();
            (source.write)(&mut message, rebase_wire_usage((source.read)(incoming), &pending, source.normalize));
        }
        (self.lists)(lists_of, &mut message);
        message
    }

    pub fn merge_settled(&self, local: &M, incoming: &M) -> M {
        let mut message = M::default();
        let mut local_added = false;
        for source in self.sources {
            let (usage, added) =
                merge_saved_wire_usage((source.read)(local), (source.read)(incoming), source.normalize);
            (source.write)(&mut message, usage);
            local_added |= added;
        }
        (self.lists)(if local_added { local } else { incoming }, &mut message);
        message
    }

    pub fn on_pushed(&self, pushed: &M) {
        for source in self.sources {
            let pending = (source.pending)(self.store);
            pending.set(prune_pushed_uses(&pending.get_untracked(), (source.read)(pushed), source.normalize));
        }
    }

    pub fn follow(self, field: SyncedField<T, M>) -> SyncedField<T, M> {
        field
            .merge_remote(move |_, incoming| self.rebase(incoming, incoming))
            .rebase_unsaved(move |local, incoming| self.rebase(incoming, local))
            .merge_settled(move |local, incoming| self.merge_settled(local, incoming))
            .on_pushed(move |_, pushed| self.on_pushed(pushed))
    }
}
