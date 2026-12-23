// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/lib/list/ListLruMap.ts

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

/// Keeps the `capacity` entries used last. For entries with a size of their own see `lru`.
pub struct LruMap<K, V> {
    capacity: usize,
    clock: u64,
    kept: HashMap<K, (u64, V)>,
    order: BTreeMap<u64, K>,
}

impl<K: Clone + Eq + Hash, V> LruMap<K, V> {
    /// A capacity of 0 counts as 1.
    pub fn new(capacity: usize) -> Self {
        Self { capacity: capacity.max(1), clock: 0, kept: HashMap::new(), order: BTreeMap::new() }
    }

    pub fn len(&self) -> usize {
        self.kept.len()
    }

    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }

    pub fn contains(&self, key: &K) -> bool {
        self.kept.contains_key(key)
    }

    pub fn get(&mut self, key: &K) -> Option<&V> {
        let (used, value) = self.kept.get_mut(key)?;
        self.clock += 1;
        let key = self.order.remove(used)?;
        self.order.insert(self.clock, key);
        *used = self.clock;
        Some(value)
    }

    /// Looks without counting it as used.
    pub fn peek(&self, key: &K) -> Option<&V> {
        self.kept.get(key).map(|(_, value)| value)
    }

    pub fn set(&mut self, key: K, value: V) {
        if self.remove(&key).is_none() && self.kept.len() >= self.capacity {
            if let Some((_, oldest)) = self.order.pop_first() {
                self.kept.remove(&oldest);
            }
        }
        self.clock += 1;
        self.order.insert(self.clock, key.clone());
        self.kept.insert(key, (self.clock, value));
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let (used, value) = self.kept.remove(key)?;
        self.order.remove(&used);
        Some(value)
    }

    pub fn clear(&mut self) {
        self.kept.clear();
        self.order.clear();
    }

    /// Those not used for longest come first.
    pub fn entries(&self) -> impl Iterator<Item = (&K, &V)> {
        self.order.values().filter_map(|key| Some((key, self.peek(key)?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_goes() {
        let mut map = LruMap::new(2);
        map.set('a', 1);
        map.set('b', 2);
        assert_eq!(map.get(&'a'), Some(&1));
        assert_eq!(map.peek(&'b'), Some(&2));
        map.set('c', 3);
        map.set('a', 4);
        assert_eq!(map.entries().collect::<Vec<_>>(), [(&'c', &3), (&'a', &4)]);
        assert_eq!((map.remove(&'c'), map.len(), map.contains(&'b')), (Some(3), 1, false));
    }
}
