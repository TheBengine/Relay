// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/state/MentionFrecency.ts

use base::{Id, Str};
use host::synced::preferences::{MentionFrecencyState, MentionFrecencyStateEntry, MentionFrecencyStateScope};
use host::synced::{field, synced_field};
use indexmap::IndexMap;
use rx::ObsMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrecencyEntry {
    pub count: u32,
    pub last_at: f64,
}

const HALF_LIFE_MS: f64 = 14.0 * 24.0 * 60.0 * 60.0 * 1000.0;
const MAX_ENTRIES_PER_SCOPE: usize = 100;

/// The community, or `None` for direct messages, and the person.
type Key = (Option<Id>, Id);

/// Whom the person here mentions often, and when last.
#[derive(Default)]
pub struct MentionFrecencyStore {
    pub entries: ObsMap<Key, FrecencyEntry>,
}

rx::store!(pub fn mention_frecency() -> MentionFrecencyStore = MentionFrecencyStore::default(););

fn score(entry: FrecencyEntry, now: f64) -> f64 {
    let decay = 0.5f64.powf((now - entry.last_at).max(0.0) / HALF_LIFE_MS);
    (f64::from(entry.count) + 1.0).log2() * decay
}

impl MentionFrecencyStore {
    fn all(&self) -> Vec<(Key, FrecencyEntry)> {
        self.entries.with_all(|entries| entries.iter().map(|(key, entry)| (*key, *entry)).collect())
    }

    pub fn record_mention(&self, guild_id: Option<Id>, user_id: Id) {
        let key = (guild_id, user_id);
        let now = base::time::now();
        rx::untracked(|| {
            rx::batch(|| {
                let count = self.entries.get(&key).map_or(0, |entry| entry.count) + 1;
                self.entries.insert(key, FrecencyEntry { count, last_at: now });
                self.prune_if_needed(guild_id, now);
            })
        });
    }

    fn prune_if_needed(&self, scope: Option<Id>, now: f64) {
        let mut in_scope = self.all();
        in_scope.retain(|((guild_id, _), _)| *guild_id == scope);
        in_scope.sort_by(|(_, a), (_, b)| score(*b, now).total_cmp(&score(*a, now)));
        for (key, _) in in_scope.iter().skip(MAX_ENTRIES_PER_SCOPE) {
            self.entries.remove(key);
        }
    }

    fn to_message(&self) -> MentionFrecencyState {
        let mut by_scope: IndexMap<Option<Id>, Vec<MentionFrecencyStateEntry>> = IndexMap::new();
        for ((guild_id, user_id), entry) in self.all() {
            by_scope.entry(guild_id).or_default().push(MentionFrecencyStateEntry {
                user_id: user_id.to_string().into(),
                count: entry.count,
                last_at_ms: entry.last_at as i64,
                ..Default::default()
            });
        }
        let scope = |(guild_id, entries): (Option<Id>, _)| MentionFrecencyStateScope {
            guild_id: guild_id.map_or_else(Str::default, |id| id.to_string().into()),
            entries,
            ..Default::default()
        };
        MentionFrecencyState { scopes: by_scope.into_iter().map(scope).collect(), ..Default::default() }
    }

    fn apply_message(&self, message: &MentionFrecencyState) {
        let mut entries = Vec::new();
        for scope in &message.scopes {
            let guild_id = Id::parse(&scope.guild_id);
            if guild_id.is_none() && !scope.guild_id.is_empty() {
                continue;
            }
            for entry in &scope.entries {
                let Some(user_id) = Id::parse(&entry.user_id) else { continue };
                entries.push(((guild_id, user_id), FrecencyEntry { count: entry.count, last_at: entry.last_at_ms as f64 }));
            }
        }
        self.entries.replace(entries);
    }
}

pub fn start() {
    let (to_message, apply_message) = (MentionFrecencyStore::to_message, MentionFrecencyStore::apply_message);
    synced_field(field::MENTION_FRECENCY, mention_frecency(), to_message, apply_message).start();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_hundred_in_each_community() {
        let store = MentionFrecencyStore::default();
        store.record_mention(None, Id(7));
        store.record_mention(Some(Id(1)), Id(500));
        store.record_mention(Some(Id(1)), Id(500));
        for user in 0..100 {
            store.record_mention(Some(Id(1)), Id(1000 + user));
        }
        assert_eq!(store.entries.len(), 101);
        assert_eq!(store.entries.get(&(Some(Id(1)), Id(500))).map(|entry| entry.count), Some(2));
        assert!(store.entries.contains(&(None, Id(7))));
        let message = store.to_message();
        let again = MentionFrecencyStore::default();
        let (to, apply) = (MentionFrecencyStore::to_message, MentionFrecencyStore::apply_message);
        assert!(host::synced::verify_roundtrip_stability(&again, to, apply, &message));
        assert_eq!(again.entries.len(), 101);
    }
}
