// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/state/PersistentStorage.ts

use super::backend::{self, Told};
use super::queue::Queue;
use super::{complain, keys, raw, Failure};
use crate::listeners::{Listeners, Subscription};
use crate::turns::{spawn, Turns};
use rx::Obs;
use serde::{de::DeserializeOwned, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use view::Str;

const GLOBAL: &str = "global";
pub const UNAUTHENTICATED_SCOPE: &str = "unauthenticated";
const MIRROR_PREFIX: &str = "fluxer:app-storage-mirror:";
const SCOPE_LOCK: &str = "fluxer:app-storage:scope";

/// A value changed, here or in another window.
#[derive(Clone, Debug)]
pub struct StorageChange {
    /// `None`: anything may have changed.
    pub key: Option<Str>,
    pub old: Option<Str>,
    pub new: Option<Str>,
    /// Another window did it, or another account's values were loaded.
    pub external: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScopeChange {
    pub previous: Str,
    pub next: Str,
}

struct Loaded {
    values: BTreeMap<String, Str>,
    tombstones: Option<BTreeSet<String>>,
    deleted: BTreeSet<String>,
}

/// Texts by name, per account or for the whole computer; the name decides which.
pub struct AppStorage {
    scope: RefCell<Str>,
    /// Before [`AppStorage::start`] everything is read from and written to `localStorage`.
    engaged: Cell<bool>,
    blocked: Cell<bool>,
    cache: RefCell<BTreeMap<String, Str>>,
    tombstones: RefCell<BTreeSet<String>>,
    deleted: RefCell<BTreeSet<String>>,
    queue: Queue,
    transitions: Turns,
    changes: Listeners<StorageChange>,
    before_scope: Listeners<ScopeChange>,
    after_scope: Listeners<ScopeChange>,
    degraded: Obs<Option<Failure>>,
}

rx::store! {
    /// `AppStorage` of the TypeScript window.
    pub fn app() -> AppStorage = AppStorage {
        scope: RefCell::new(UNAUTHENTICATED_SCOPE.into()),
        engaged: Cell::new(false),
        blocked: Cell::new(false),
        cache: RefCell::default(),
        tombstones: RefCell::default(),
        deleted: RefCell::default(),
        queue: Queue::new(),
        transitions: Turns::new(),
        changes: Listeners::new(),
        before_scope: Listeners::new(),
        after_scope: Listeners::new(),
        degraded: Obs::new(None),
    };
}

fn mirror_name(scope: &str, key: &str) -> String {
    if scope == GLOBAL { key.into() } else { format!("{MIRROR_PREFIX}{scope}::{key}") }
}

fn names(json: Option<&Str>) -> Option<BTreeSet<String>> {
    let list: Vec<serde_json::Value> = serde_json::from_str(json?).map_err(|error| complain(&format!("a list of names: {error}"))).ok()?;
    Some(list.iter().filter_map(|name| name.as_str().map(String::from)).collect())
}

fn reset_tombstones(kept: &BTreeSet<String>) -> BTreeSet<String> {
    keys::legacy_of_account().filter(|name| !kept.contains(*name)).map(String::from).collect()
}

impl AppStorage {
    pub fn get(&'static self, key: &str) -> Option<Str> {
        if !self.engaged.get() || keys::RAW_ONLY.contains(&key) {
            return raw::get(key).map(Str::from);
        }
        if let Some(value) = self.cache.borrow().get(key) {
            return Some(value.clone());
        }
        if self.tombstones.borrow().contains(key) {
            return None;
        }
        self.read_through(key)
    }

    pub fn set(&'static self, key: &str, value: impl Into<Str>) {
        self.change(key, Some(value.into()));
    }

    pub fn remove(&'static self, key: &str) {
        self.change(key, None);
    }

    /// `None` when there is nothing or it cannot be read as `T`.
    pub fn get_json<T: DeserializeOwned>(&'static self, key: &str) -> Option<T> {
        let text = self.get(key)?;
        serde_json::from_str(&text).map_err(|error| complain(&format!("\"{key}\" cannot be read: {error}"))).ok()
    }

    pub fn set_json<T: Serialize + ?Sized>(&'static self, key: &str, value: &T) {
        match serde_json::to_string(value) {
            Ok(text) => self.set(key, text),
            Err(error) => complain(&format!("\"{key}\" cannot be written: {error}")),
        }
    }

    pub fn keys(&'static self) -> Vec<String> {
        if !self.engaged.get() {
            return raw::keys();
        }
        let cache = self.cache.borrow();
        let raw_only = keys::RAW_ONLY.iter().filter(|key| !cache.contains_key(**key) && raw::get(key).is_some());
        cache.keys().cloned().chain(raw_only.map(|key| key.to_string())).collect()
    }

    /// Told of every change; look at [`StorageChange::key`] and `external`.
    pub fn on_change(&'static self, listen: impl Fn(&StorageChange) + 'static) -> Subscription {
        self.changes.add(listen)
    }

    /// The account whose values are read now: its key, or [`UNAUTHENTICATED_SCOPE`].
    pub fn scope(&self) -> Str {
        self.scope.borrow().clone()
    }

    /// While the old account's values can still be written.
    pub fn before_scope_change(&'static self, listen: impl Fn(&ScopeChange) + 'static) -> Subscription {
        self.before_scope.add(listen)
    }

    /// When the new account's values can be read. Persisted stores have read them by then.
    pub fn on_scope_change(&'static self, listen: impl Fn(&ScopeChange) + 'static) -> Subscription {
        self.after_scope.add(listen)
    }

    /// Why settings are lost when the window closes, if they are.
    pub fn degraded(&self) -> Option<Failure> {
        self.degraded.get()
    }

    /// Goes on when everything written so far is in the database.
    pub async fn flush(&'static self) {
        self.queue.flush().await;
    }

    /// Opens the database and loads what belongs to nobody signed in. Await it before the first store is made.
    pub async fn start(&'static self) {
        let _turn = self.transitions.take().await;
        if self.engaged.replace(true) {
            return;
        }
        backend::listen(|told| spawn(app().hear(told)));
        match self.load(&self.scope()).await {
            Ok(loaded) => self.adopt(loaded, true),
            Err(error) => {
                complain(&format!("the database could not be read: {error}"));
                self.cache.take();
                self.degrade(error);
            }
        }
        self.replay_mirror(&self.scope());
        if self.queue.backend.is_memory() {
            self.degrade("IndexedDB is not available in this browser".into());
        }
        self.tell(None, None, None, true);
    }

    /// Changes to the values of an account (its key), or of nobody. An error means that they are kept in memory only.
    pub async fn activate_scope(&'static self, scope: Option<&str>) -> Result<(), Failure> {
        let next: Str = scope.filter(|scope| !scope.trim().is_empty()).unwrap_or(UNAUTHENTICATED_SCOPE).to_string().into();
        let _turn = self.transitions.take().await;
        if !self.engaged.get() {
            self.scope.replace(next);
            return Ok(());
        }
        let lock = backend::lock(SCOPE_LOCK).await;
        let change = ScopeChange { previous: self.scope(), next };
        let Err(cause) = self.change_scope(&change).await else { return Ok(()) };
        drop(lock);
        complain(&format!("the account's values could not be read, they stay in memory: {cause}"));
        self.queue.backend.switch_to_memory();
        for (key, value) in self.cache.borrow().iter().filter(|(key, _)| keys::is_global(key)) {
            self.queue.put(GLOBAL, key, Some(value.to_string()));
        }
        self.degrade(cause.clone());
        self.change_scope(&change).await?;
        Err(cause)
    }

    async fn change_scope(&'static self, change: &ScopeChange) -> Result<(), Failure> {
        let other = change.previous != change.next;
        if other {
            self.before_scope.tell(change);
        }
        self.flush().await;
        self.blocked.set(true);
        let loaded = self.load(&change.next).await;
        self.blocked.set(false);
        let loaded = loaded?;
        self.scope.replace(change.next.clone());
        self.adopt(loaded, other);
        self.replay_mirror(&change.next);
        self.tell(None, None, None, true);
        if other {
            super::persist::rehydrate_all(change);
            self.after_scope.tell(change);
        }
        Ok(())
    }

    /// Forgets everything of an account.
    pub async fn delete_scope(&'static self, scope: &str) -> Result<(), Failure> {
        let _turn = self.transitions.take().await;
        if !self.engaged.get() {
            self.keys().iter().for_each(|key| self.remove(key));
            return Ok(());
        }
        self.flush().await;
        self.queue.backend.clear_scope(scope).await.inspect_err(|error| complain(&format!("an account's values were not deleted: {error}")))?;
        self.queue.invalidate(Some(scope));
        self.clear_mirror(scope, &BTreeSet::new());
        if scope == &*self.scope() || scope == GLOBAL {
            self.drop_from_cache(|key| self.scope_of(key) == scope);
        }
        backend::publish(&Told::ScopeCleared(scope.into()), 0);
        Ok(())
    }

    /// Forgets everything of the present account except these.
    pub async fn reset_account(&'static self, keep: &[&str]) {
        let _turn = self.transitions.take().await;
        if !self.engaged.get() {
            self.keys().iter().filter(|key| !keep.contains(&key.as_str())).for_each(|key| self.remove(key));
            return;
        }
        let scope = self.scope();
        let kept: BTreeSet<&str> = keep.iter().copied().collect();
        let gone: Vec<String> = {
            let cache = self.cache.borrow();
            cache.keys().filter(|key| !kept.contains(key.as_str()) && !keys::is_global(key)).cloned().collect()
        };
        gone.iter().for_each(|key| self.queue.put(&scope, key, None));
        self.tombstones.borrow_mut().extend(reset_tombstones(&keep.iter().map(|key| key.to_string()).collect()));
        self.queue.put(&scope, keys::ACCOUNT_RESET_KEPT_KEYS, serde_json::to_string(&kept).ok());
        self.clear_mirror(&scope, &kept);
        self.drop_from_cache(|key| gone.iter().any(|name| name == key));
        self.flush().await;
    }

    /// Forgets everything of everybody except these.
    pub async fn reset(&'static self, keep: &[&str]) {
        let _turn = self.transitions.take().await;
        let kept: BTreeSet<&str> = keep.iter().copied().collect();
        if !self.engaged.get() {
            self.keys().iter().filter(|key| !kept.contains(key.as_str())).for_each(|key| self.remove(key));
            return;
        }
        self.flush().await;
        if let Err(error) = self.queue.backend.clear_except(&kept).await {
            return complain(&format!("the values were not deleted: {error}"));
        }
        self.queue.invalidate(None);
        self.clear_mirror(&self.scope(), &kept);
        self.clear_mirror(GLOBAL, &kept);
        self.drop_from_cache(|key| !kept.contains(key));
        backend::publish(&Told::Reset, 0);
    }

    fn change(&'static self, key: &str, new: Option<Str>) {
        if self.blocked.get() {
            return complain(&format!("\"{key}\" was written while the account changes; it is ignored"));
        }
        let old = self.get(key);
        let engaged = self.engaged.get() && !keys::RAW_ONLY.contains(&key);
        if old == new && !(engaged && self.queue.has_failed(self.scope_of(key).as_str(), key)) {
            return;
        }
        if engaged {
            self.write(key, new.clone());
        } else {
            raw::set(key, new.as_deref());
        }
        if old != new {
            self.tell(Some(key), old, new, false);
        }
    }

    fn write(&'static self, key: &str, value: Option<Str>) {
        let scope = self.scope_of(key);
        match &value {
            Some(value) => {
                self.cache.borrow_mut().insert(key.into(), value.clone());
                self.forget_deleted(&scope, key);
            }
            None => {
                self.cache.borrow_mut().remove(key);
                self.remember_deleted(&scope, key);
            }
        }
        if keys::RAW_MIRRORED.contains(&key) {
            raw::set(&mirror_name(&scope, key), value.as_deref());
        }
        self.queue.put(&scope, key, value.map(|value| value.to_string()));
    }

    fn scope_of(&self, key: &str) -> String {
        if keys::is_global(key) { GLOBAL.into() } else { self.scope.borrow().to_string() }
    }

    fn raw_names(&self, key: &str) -> Vec<String> {
        let scope = self.scope_of(key);
        let mirror = (keys::RAW_MIRRORED.contains(&key) && scope != GLOBAL).then(|| mirror_name(&scope, key));
        mirror.into_iter().chain([key.to_string()]).collect()
    }

    /// A value from before there was a database.
    fn read_through(&'static self, key: &str) -> Option<Str> {
        let content = keys::is_content(key);
        if content && self.cache.borrow().contains_key(keys::LEGACY_MIGRATION_MARKER) {
            return None;
        }
        let value: Str = self.raw_names(key).iter().find_map(|name| raw::get(name))?.into();
        self.cache.borrow_mut().insert(key.into(), value.clone());
        let scope = self.scope_of(key);
        if !content && !self.blocked.get() && !self.queue.is_outstanding(&scope, key) {
            self.queue.put_if_absent(&scope, key, value.to_string());
        }
        Some(value)
    }

    /// A removed value that still stands in `localStorage` must not come back from there.
    fn remember_deleted(&'static self, scope: &str, key: &str) {
        if self.raw_names(key).iter().all(|name| raw::get(name).is_none()) {
            return;
        }
        self.tombstones.borrow_mut().insert(key.into());
        if self.deleted.borrow_mut().insert(key.into()) {
            self.write_deleted(scope);
        }
    }

    fn forget_deleted(&'static self, scope: &str, key: &str) {
        self.tombstones.borrow_mut().remove(key);
        if self.deleted.borrow_mut().remove(key) {
            self.write_deleted(scope);
        }
    }

    fn write_deleted(&'static self, scope: &str) {
        let deleted = self.deleted.borrow();
        let own: Vec<&String> = deleted.iter().filter(|key| self.scope_of(key) == scope).collect();
        let text = if own.is_empty() { None } else { serde_json::to_string(&own).ok() };
        self.queue.put(scope, keys::DELETED_KEYS, text);
    }

    async fn load(&'static self, scope: &str) -> Result<Loaded, Failure> {
        let mut values = BTreeMap::new();
        let mut deleted = BTreeSet::new();
        for from in [GLOBAL, scope] {
            for (key, value) in self.queue.backend.load(from).await? {
                if from == GLOBAL || !keys::is_global(&key) {
                    values.insert(key, Str::from(value));
                }
            }
            deleted.extend(names(values.remove(keys::DELETED_KEYS).as_ref()).unwrap_or_default());
        }
        let kept = names(values.remove(keys::ACCOUNT_RESET_KEPT_KEYS).as_ref());
        Ok(Loaded { values, tombstones: kept.as_ref().map(reset_tombstones), deleted })
    }

    fn adopt(&self, Loaded { values, tombstones, deleted }: Loaded, fresh: bool) {
        self.adopt_names(tombstones.unwrap_or_default(), deleted, fresh);
        self.cache.replace(values);
    }

    fn adopt_names(&self, tombstones: BTreeSet<String>, deleted: BTreeSet<String>, fresh: bool) {
        let (mut own_tombstones, mut own_deleted) = (self.tombstones.borrow_mut(), self.deleted.borrow_mut());
        if fresh {
            own_tombstones.clear();
            own_deleted.clear();
        }
        own_tombstones.extend(tombstones);
        own_tombstones.extend(deleted.iter().cloned());
        own_deleted.extend(deleted);
    }

    /// What was written just before the window closed may only have reached `localStorage`.
    fn replay_mirror(&'static self, scope: &str) {
        for key in keys::RAW_MIRRORED.iter().filter(|key| !keys::RAW_ONLY.contains(key)) {
            let scope = if keys::is_global(key) { GLOBAL } else { scope };
            let Some(value) = raw::get(&mirror_name(scope, key)) else { continue };
            if self.cache.borrow().get(*key).is_some_and(|cached| **cached == value) {
                continue;
            }
            self.cache.borrow_mut().insert(key.to_string(), value.clone().into());
            self.queue.put(scope, key, Some(value));
        }
    }

    fn clear_mirror(&self, scope: &str, keep: &BTreeSet<&str>) {
        let own = keys::RAW_MIRRORED.iter().filter(|key| keys::is_global(key) == (scope == GLOBAL) && !keep.contains(**key));
        own.for_each(|key| raw::set(&mirror_name(scope, key), None));
    }

    fn drop_from_cache(&'static self, gone: impl Fn(&str) -> bool) {
        let mut dropped = Vec::new();
        self.cache.borrow_mut().retain(|key, value| {
            let gone = gone(key);
            if gone {
                dropped.push((key.clone(), value.clone()));
            }
            !gone
        });
        dropped.into_iter().for_each(|(key, old)| self.tell(Some(&key), Some(old), None, false));
    }

    fn degrade(&self, reason: Failure) {
        if self.degraded.get_untracked().is_none() {
            self.degraded.set(Some(reason));
        }
    }

    fn tell(&self, key: Option<&str>, old: Option<Str>, new: Option<Str>, external: bool) {
        self.changes.tell(&StorageChange { key: key.map(|key| key.to_string().into()), old, new, external });
    }

    /// Another window wrote something.
    async fn hear(&'static self, told: Told) {
        let result = match told {
            Told::Commit(scope, key) => self.hear_commit(&scope, &key).await,
            Told::ScopeCleared(scope) => self.reload(&scope).await,
            Told::Reset => self.reload(&self.scope()).await,
        };
        if let Err(error) = result {
            complain(&format!("what another window wrote could not be read: {error}"));
        }
    }

    fn is_shown(&self, scope: &str) -> bool {
        scope == GLOBAL || scope == &**self.scope.borrow()
    }

    async fn hear_commit(&'static self, scope: &str, key: &str) -> Result<(), Failure> {
        if !self.is_shown(scope) || self.queue.is_outstanding(scope, key) {
            return Ok(());
        }
        let generation = self.queue.generation(scope, key);
        let new = self.queue.backend.read(scope, key).await?.map(Str::from);
        if !self.is_shown(scope) {
            return Ok(());
        }
        match key {
            keys::ACCOUNT_RESET_KEPT_KEYS => {
                let kept = names(new.as_ref()).map(|kept| reset_tombstones(&kept));
                self.adopt_names(kept.unwrap_or_default(), BTreeSet::new(), false);
                return Ok(());
            }
            keys::DELETED_KEYS => {
                self.adopt_names(BTreeSet::new(), names(new.as_ref()).unwrap_or_default(), false);
                return Ok(());
            }
            _ => {}
        }
        if self.queue.is_outstanding(scope, key) || self.queue.generation(scope, key) != generation {
            return Ok(());
        }
        let old = match &new {
            Some(new) => self.cache.borrow_mut().insert(key.into(), new.clone()),
            None => self.cache.borrow_mut().remove(key),
        };
        if old != new {
            self.tell(Some(key), old, new, true);
        }
        Ok(())
    }

    async fn reload(&'static self, cleared: &str) -> Result<(), Failure> {
        if !self.is_shown(cleared) {
            return Ok(());
        }
        let scope = self.scope();
        let mut loaded = self.load(&scope).await?;
        if scope != self.scope() {
            return Ok(());
        }
        // Own writes that are still on their way are newer than what was read.
        let known: BTreeSet<String> = loaded.values.keys().chain(self.cache.borrow().keys()).cloned().collect();
        for key in known.into_iter().filter(|key| self.queue.is_outstanding(&self.scope_of(key), key)) {
            match self.cache.borrow().get(&key) {
                Some(value) => loaded.values.insert(key, value.clone()),
                None => loaded.values.remove(&key),
            };
        }
        self.adopt(loaded, false);
        self.tell(None, None, None, true);
        Ok(())
    }
}
