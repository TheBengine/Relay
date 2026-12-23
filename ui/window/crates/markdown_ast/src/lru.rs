// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/lib/list/ListLruMap.ts

use std::borrow::Borrow;
use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

/// Keeps the entries that were used last. The owner decides when one must go.
pub struct Lru<K, V> {
    entries: HashMap<K, (u64, V)>,
    by_age: BTreeMap<u64, K>,
    clock: u64,
}

impl<K, V> Default for Lru<K, V> {
    fn default() -> Self {
        Self { entries: HashMap::new(), by_age: BTreeMap::new(), clock: 0 }
    }
}

impl<K: Hash + Eq + Clone, V> Lru<K, V> {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contains<Q: Hash + Eq + ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.entries.contains_key(key)
    }

    pub fn get<Q: Hash + Eq + ?Sized>(&mut self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        let (age, value) = self.entries.get_mut(key)?;
        self.clock += 1;
        if let Some(key) = self.by_age.remove(age) {
            self.by_age.insert(self.clock, key);
        }
        *age = self.clock;
        Some(value)
    }

    pub fn peek<Q: Hash + Eq + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        self.entries.get(key).map(|(_, value)| value)
    }

    pub fn set(&mut self, key: K, value: V) {
        self.clock += 1;
        self.by_age.insert(self.clock, key.clone());
        if let Some((age, _)) = self.entries.insert(key, (self.clock, value)) {
            self.by_age.remove(&age);
        }
    }

    pub fn remove<Q: Hash + Eq + ?Sized>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
    {
        let (age, value) = self.entries.remove(key)?;
        self.by_age.remove(&age);
        Some(value)
    }

    /// Takes out the entry that was not used for the longest time.
    pub fn pop_oldest(&mut self) -> Option<(K, V)> {
        let (_, key) = self.by_age.pop_first()?;
        let (_, value) = self.entries.remove(&key)?;
        Some((key, value))
    }

    /// From the longest unused to the last used.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (&K, &V)> {
        self.by_age.values().filter_map(|key| self.entries.get(key).map(|(_, value)| (key, value)))
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.by_age.clear();
    }
}
