// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::graph::{batch, Node};
use indexmap::IndexMap;
use rustc_hash::{FxBuildHasher, FxHashMap};
use std::borrow::Borrow;
use std::cell::RefCell;
use std::hash::Hash;
use std::rc::Rc;

type Entries<K, V> = IndexMap<K, V, FxBuildHasher>;

/// An observable map that keeps the order in which keys were added, like
/// JavaScript's `Map`. Reading one key depends on that key only.
pub struct ObsMap<K, V> {
    entries: RefCell<Entries<K, V>>,
    /// Made when a key is first read, also for keys that are not there yet.
    keys: RefCell<FxHashMap<K, Rc<Node>>>,
    /// Keys came, went or moved.
    shape: Rc<Node>,
    /// Anything at all changed.
    any: Rc<Node>,
}

impl<K: Hash + Eq + Clone + 'static, V: 'static> ObsMap<K, V> {
    pub fn new() -> Self {
        Self {
            entries: RefCell::default(),
            keys: RefCell::default(),
            shape: Node::source(),
            any: Node::source(),
        }
    }

    fn track_key<Q: Hash + Eq + ToOwned<Owned = K> + ?Sized>(&self, key: &Q)
    where
        K: Borrow<Q>,
    {
        let mut keys = self.keys.borrow_mut();
        match keys.get(key) {
            Some(node) => node.track(),
            None => {
                let node = Node::source();
                node.track();
                keys.insert(key.to_owned(), node);
            }
        }
    }

    fn key_changed<Q: Hash + Eq + ?Sized>(&self, key: &Q)
    where
        K: Borrow<Q>,
    {
        let node = self.keys.borrow().get(key).cloned();
        if let Some(node) = node {
            node.changed();
        }
    }

    pub fn get<Q: Hash + Eq + ToOwned<Owned = K> + ?Sized>(&self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        V: Clone,
    {
        self.with(key, |value| value.cloned())
    }

    /// `f` must not write to this map.
    pub fn with<Q: Hash + Eq + ToOwned<Owned = K> + ?Sized, R>(
        &self,
        key: &Q,
        f: impl FnOnce(Option<&V>) -> R,
    ) -> R
    where
        K: Borrow<Q>,
    {
        self.track_key(key);
        f(self.entries.borrow().get(key))
    }

    pub fn contains<Q: Hash + Eq + ToOwned<Owned = K> + ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.with(key, |value| value.is_some())
    }

    /// Adds or replaces; nothing is told when the value is equal to the present one.
    pub fn insert(&self, key: K, value: V)
    where
        V: PartialEq,
    {
        if self.entries.borrow().get(&key) != Some(&value) {
            self.insert_always(key, value);
        }
    }

    pub fn insert_always(&self, key: K, value: V) {
        let old = self.entries.borrow_mut().insert(key.clone(), value);
        batch(|| {
            self.key_changed(&key);
            if old.is_none() {
                self.shape.changed();
            }
            self.any.changed();
        });
    }

    /// Changes one value in place; answers `None` when the key is not there.
    pub fn update<Q: Hash + Eq + ?Sized, R>(
        &self,
        key: &Q,
        f: impl FnOnce(&mut V) -> R,
    ) -> Option<R>
    where
        K: Borrow<Q>,
    {
        let result = self.entries.borrow_mut().get_mut(key).map(f)?;
        batch(|| {
            self.key_changed(key);
            self.any.changed();
        });
        Some(result)
    }

    pub fn remove<Q: Hash + Eq + ?Sized>(&self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
    {
        let old = self.entries.borrow_mut().shift_remove(key)?;
        batch(|| {
            self.key_changed(key);
            self.shape.changed();
            self.any.changed();
        });
        Some(old)
    }

    /// Replaces everything at once.
    pub fn replace(&self, entries: impl IntoIterator<Item = (K, V)>)
    where
        V: PartialEq,
    {
        let new: Entries<K, V> = entries.into_iter().collect();
        let old = self.entries.replace(new);
        let changed: Vec<Rc<Node>> = {
            let new = self.entries.borrow();
            let keys = self.keys.borrow();
            keys.iter()
                .filter(|(key, _)| old.get(*key) != new.get(*key))
                .map(|(_, node)| node.clone())
                .collect()
        };
        let (same_shape, same) = {
            let new = self.entries.borrow();
            let same_shape = old.len() == new.len() && old.keys().eq(new.keys());
            (same_shape, same_shape && old.values().eq(new.values()))
        };
        batch(|| {
            for node in changed {
                node.changed();
            }
            if !same_shape {
                self.shape.changed();
            }
            if !same {
                self.any.changed();
            }
        });
    }

    pub fn clear(&self)
    where
        V: PartialEq,
    {
        self.replace([]);
    }

    pub fn len(&self) -> usize {
        self.shape.track();
        self.entries.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn keys(&self) -> Vec<K> {
        self.shape.track();
        self.entries.borrow().keys().cloned().collect()
    }

    pub fn values(&self) -> Vec<V>
    where
        V: Clone,
    {
        self.with_all(|entries| entries.values().cloned().collect())
    }

    /// Depends on the whole map. `f` must not write to it.
    pub fn with_all<R>(&self, f: impl FnOnce(&Entries<K, V>) -> R) -> R {
        self.any.track();
        f(&self.entries.borrow())
    }
}

impl<K: Hash + Eq + Clone + 'static, V: 'static> Default for ObsMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

/// An observable set that keeps the order in which values were added.
pub struct ObsSet<K>(ObsMap<K, ()>);

impl<K: Hash + Eq + Clone + 'static> ObsSet<K> {
    pub fn new() -> Self {
        Self(ObsMap::new())
    }

    pub fn contains<Q: Hash + Eq + ToOwned<Owned = K> + ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.0.contains(key)
    }

    pub fn insert(&self, key: K) {
        self.0.insert(key, ());
    }

    pub fn remove<Q: Hash + Eq + ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.0.remove(key).is_some()
    }

    pub fn replace(&self, keys: impl IntoIterator<Item = K>) {
        self.0.replace(keys.into_iter().map(|key| (key, ())));
    }

    pub fn clear(&self) {
        self.0.clear();
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn values(&self) -> Vec<K> {
        self.0.keys()
    }
}

impl<K: Hash + Eq + Clone + 'static> Default for ObsSet<K> {
    fn default() -> Self {
        Self::new()
    }
}
