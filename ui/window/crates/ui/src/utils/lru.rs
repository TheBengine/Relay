// SPDX-License-Identifier: AGPL-3.0-or-later
// After the npm package lru-cache, as far as pictures need it.

use std::collections::HashMap;
use view::Str;

/// Keeps what was used last. `most` entries whose sizes together stay under `most_size`.
pub struct Lru<V> {
    kept: HashMap<Str, Entry<V>>,
    most: usize,
    most_size: u64,
    size: u64,
    clock: u64,
}

struct Entry<V> {
    value: V,
    size: u64,
    used: u64,
}

impl<V: Clone> Lru<V> {
    pub fn new(most: usize, most_size: u64) -> Self {
        Self { kept: HashMap::new(), most, most_size, size: 0, clock: 0 }
    }

    pub fn get(&mut self, key: &str) -> Option<V> {
        self.clock += 1;
        let entry = self.kept.get_mut(key)?;
        entry.used = self.clock;
        Some(entry.value.clone())
    }

    /// Looks without counting it as used.
    pub fn peek(&self, key: &str) -> Option<V> {
        self.kept.get(key).map(|entry| entry.value.clone())
    }

    pub fn remove(&mut self, key: &str) -> Option<V> {
        let entry = self.kept.remove(key)?;
        self.size -= entry.size;
        Some(entry.value)
    }

    /// Answers what had to make room.
    #[must_use = "what went out may have to be let go"]
    pub fn insert(&mut self, key: Str, value: V, size: u64) -> Vec<V> {
        let mut gone: Vec<V> = self.remove(&key).into_iter().collect();
        while !self.kept.is_empty() && (self.kept.len() >= self.most || self.size + size > self.most_size) {
            let oldest = self.kept.iter().min_by_key(|(_, entry)| entry.used).map(|(key, _)| key.clone());
            gone.extend(oldest.and_then(|key| self.remove(&key)));
        }
        self.clock += 1;
        self.size += size;
        self.kept.insert(key, Entry { value, size, used: self.clock });
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_goes_first() {
        let mut lru = Lru::new(2, 100);
        assert!(lru.insert("a".into(), 1, 10).is_empty());
        assert!(lru.insert("b".into(), 2, 10).is_empty());
        assert_eq!(lru.get("a"), Some(1));
        assert_eq!(lru.peek("b"), Some(2));
        assert_eq!(lru.insert("c".into(), 3, 10), [2]);
        assert_eq!(lru.insert("d".into(), 4, 95), [1, 3]);
        assert_eq!(lru.insert("d".into(), 5, 1), [4]);
        assert_eq!(lru.remove("d"), Some(5));
        assert_eq!(lru.size, 0);
    }
}
