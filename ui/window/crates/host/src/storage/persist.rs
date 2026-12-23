// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/MobXPersistence.ts, with what it uses of mobx-persist-store

//! Stores whose values are there again at the next start: `makePersistent`.

use super::app::{app, ScopeChange};
use super::complain;
use rx::{Obs, ObsMap, ObsSet, Observer};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::value::RawValue;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::hash::Hash;
use std::rc::{Rc, Weak};

const WRITE_DELAY: i32 = 500;

/// A value of a store that can be written as JSON and read back.
pub trait Persist {
    /// Its JSON; `None` leaves the name out. What it reads makes the store be written again when it changes.
    fn write(&self) -> Option<String>;
    fn read(&self, json: &str) -> serde_json::Result<()>;
    /// Something that puts the present value back.
    fn keep(&'static self) -> Box<dyn Fn()>;
}

fn json<T: Serialize + ?Sized>(value: &T) -> Option<String> {
    serde_json::to_string(value).map_err(|error| complain(&format!("a value cannot be written: {error}"))).ok()
}

impl<T: Serialize + DeserializeOwned + PartialEq + Clone + 'static> Persist for Obs<T> {
    fn write(&self) -> Option<String> {
        self.with(json)
    }
    fn read(&self, json: &str) -> serde_json::Result<()> {
        self.set(serde_json::from_str(json)?);
        Ok(())
    }
    fn keep(&'static self) -> Box<dyn Fn()> {
        let value = self.get_untracked();
        Box::new(move || self.set(value.clone()))
    }
}

/// As the source writes a `Map`: `[[key, value], ...]`.
impl<K, V> Persist for ObsMap<K, V>
where
    K: Serialize + DeserializeOwned + Hash + Eq + Clone + 'static,
    V: Serialize + DeserializeOwned + PartialEq + Clone + 'static,
{
    fn write(&self) -> Option<String> {
        self.with_all(|entries| json(&entries.iter().collect::<Vec<_>>()))
    }
    fn read(&self, json: &str) -> serde_json::Result<()> {
        self.replace(serde_json::from_str::<Vec<(K, V)>>(json)?);
        Ok(())
    }
    fn keep(&'static self) -> Box<dyn Fn()> {
        let entries: Vec<(K, V)> = rx::untracked(|| self.with_all(|all| all.iter().map(|(k, v)| (k.clone(), v.clone())).collect()));
        Box::new(move || self.replace(entries.iter().cloned()))
    }
}

impl<K: Serialize + DeserializeOwned + Hash + Eq + Clone + 'static> Persist for ObsSet<K> {
    fn write(&self) -> Option<String> {
        json(&self.values())
    }
    fn read(&self, json: &str) -> serde_json::Result<()> {
        self.replace(serde_json::from_str::<Vec<K>>(json)?);
        Ok(())
    }
    fn keep(&'static self) -> Box<dyn Fn()> {
        let values = rx::untracked(|| self.values());
        Box::new(move || self.replace(values.iter().cloned()))
    }
}

/// For a value that stands in another form in the store than in the storage.
pub struct Field<W, R, D> {
    write: W,
    read: R,
    reset: D,
}

impl<W, R, D> Persist for Field<W, R, D>
where
    W: Fn() -> Option<String>,
    R: Fn(&str) -> serde_json::Result<()>,
    D: Fn(),
{
    fn write(&self) -> Option<String> {
        (self.write)()
    }
    fn read(&self, json: &str) -> serde_json::Result<()> {
        (self.read)(json)
    }
    fn keep(&'static self) -> Box<dyn Fn()> {
        Box::new(|| (self.reset)())
    }
}

/// Starts the description of a persisted store; `name` is the one the source uses. End it with `.start()`.
pub fn persist(name: &'static str) -> Persistent {
    Persistent { name, version: 1, delay: WRITE_DELAY, sync: false, fields: Vec::new(), rehydrated: None }
}

#[must_use = "nothing is persisted before `.start()`"]
pub struct Persistent {
    name: &'static str,
    version: u32,
    delay: i32,
    sync: bool,
    fields: Vec<(&'static str, &'static dyn Persist)>,
    rehydrated: Option<Box<dyn Fn(&ScopeChange)>>,
}

impl Persistent {
    /// `name` is the property's name in the source.
    pub fn field(mut self, name: &'static str, value: &'static dyn Persist) -> Self {
        self.fields.push((name, value));
        self
    }

    /// `write` gives the JSON, `read` takes it, `reset` puts back the value that a fresh store has.
    pub fn custom(
        self,
        name: &'static str,
        write: impl Fn() -> Option<String> + 'static,
        read: impl Fn(&str) -> serde_json::Result<()> + 'static,
        reset: impl Fn() + 'static,
    ) -> Self {
        self.field(name, Box::leak(Box::new(Field { write, read, reset })))
    }

    /// What was written with another version is thrown away.
    pub fn version(mut self, version: u32) -> Self {
        self.version = version;
        self
    }

    pub fn write_delay(mut self, ms: i32) -> Self {
        self.delay = ms;
        self
    }

    /// Follows what other windows write.
    pub fn sync_across_tabs(mut self) -> Self {
        self.sync = true;
        self
    }

    /// Called when the values of another account have been read, not at the start.
    pub fn on_rehydrated(mut self, run: impl Fn(&ScopeChange) + 'static) -> Self {
        self.rehydrated = Some(Box::new(run));
        self
    }

    /// Reads the stored values now, and writes every change half a second after it. Only once per name.
    pub fn start(self) {
        let name = self.name;
        if STORES.with_borrow(|stores| stores.contains_key(name)) {
            return;
        }
        flush_when_closing();
        let defaults = self.fields.iter().map(|(_, field)| field.keep()).collect();
        let sync = self.sync;
        let store = Rc::new_cyclic(|this: &Weak<Store>| {
            let this = this.clone();
            Store { of: self, defaults, watch: Observer::new(move || if let Some(store) = this.upgrade() { store.schedule() }), pending: RefCell::new(None) }
        });
        store.hydrate();
        store.watch();
        if sync {
            let store = store.clone();
            let follow = app().on_change(move |change| {
                if change.external && change.key.as_ref().is_none_or(|key| **key == *name) {
                    store.pause();
                    store.hydrate();
                    store.watch();
                }
            });
            follow.forever();
        }
        STORES.with_borrow_mut(|stores| stores.insert(name, store));
    }
}

struct Store {
    of: Persistent,
    defaults: Vec<Box<dyn Fn()>>,
    watch: Observer,
    pending: RefCell<Option<view::Timer>>,
}

thread_local! {
    static STORES: RefCell<BTreeMap<&'static str, Rc<Store>>> = const { RefCell::new(BTreeMap::new()) };
    static PENDING: RefCell<BTreeMap<&'static str, Rc<Store>>> = const { RefCell::new(BTreeMap::new()) };
}

impl Store {
    fn text(&self) -> String {
        let mut text = String::from("{");
        for (name, field) in &self.of.fields {
            if let (Some(name), Some(value)) = (json(name), field.write()) {
                text += &format!("{name}:{value},");
            }
        }
        text + &format!("\"__mps__\":{{\"version\":{}}}}}", self.of.version)
    }

    fn watch(&self) {
        self.watch.run(|| self.text());
    }

    fn pause(&self) {
        self.watch.stop();
        self.pending.take();
        PENDING.with_borrow_mut(|pending| pending.remove(self.of.name));
    }

    fn schedule(self: Rc<Self>) {
        let name = self.of.name;
        if PENDING.with_borrow_mut(|pending| pending.insert(name, self.clone())).is_some() {
            return;
        }
        if self.of.delay <= 0 {
            return self.save();
        }
        // Tests write with `flush_pending`.
        if cfg!(target_arch = "wasm32") {
            let store = self.clone();
            let timer = view::Timer::after(self.of.delay, move || store.save());
            self.pending.replace(Some(timer));
        }
    }

    fn save(&self) {
        if PENDING.with_borrow_mut(|pending| pending.remove(self.of.name)).is_some() {
            let text = self.watch.run(|| self.text());
            app().set(self.of.name, text);
        }
    }

    fn hydrate(&self) {
        #[derive(serde::Deserialize)]
        struct Mark {
            version: u32,
        }
        let name = self.of.name;
        let Some(text) = app().get(name) else { return };
        let stored: BTreeMap<String, &RawValue> = serde_json::from_str(&text).unwrap_or_default();
        let version = stored.get("__mps__").and_then(|mark| serde_json::from_str::<Mark>(mark.get()).ok());
        if version.is_none_or(|mark| mark.version != self.of.version) {
            return app().remove(name);
        }
        rx::batch(|| {
            for (key, field) in &self.of.fields {
                let Some(value) = stored.get(*key) else { continue };
                if let Err(error) = field.read(value.get()) {
                    complain(&format!("\"{key}\" of \"{name}\" cannot be read and keeps its value: {error}"));
                }
            }
        });
    }
}

/// Another account's values have been loaded.
pub(super) fn rehydrate_all(change: &ScopeChange) {
    let stores: Vec<Rc<Store>> = STORES.with_borrow(|stores| stores.values().cloned().collect());
    for store in stores {
        store.pause();
        rx::batch(|| {
            store.defaults.iter().for_each(|reset| reset());
            store.hydrate();
        });
        store.watch();
        if let Some(run) = &store.of.rehydrated {
            run(change);
        }
    }
}

/// Writes now what would be written within half a second.
pub fn flush_pending() {
    let pending: Vec<Rc<Store>> = PENDING.with_borrow(|pending| pending.values().cloned().collect());
    for store in pending {
        store.pending.take();
        store.save();
    }
}

fn flush_when_closing() {
    thread_local! { static STARTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    if STARTED.replace(true) {
        return;
    }
    app().before_scope_change(|_| flush_pending()).forever();
    if cfg!(target_arch = "wasm32") {
        let window = view::dom::window();
        for kind in ["pagehide", "beforeunload"] {
            view::Listener::new(&window, kind, |_: web_sys::Event| flush_pending()).forever();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{keys, raw};
    use crate::turns::spawn;

    #[derive(Default)]
    struct Things {
        last: Obs<Option<String>>,
        volumes: ObsMap<String, u32>,
        muted: ObsSet<String>,
    }
    rx::store! { fn things() -> Things = Things::default(); }

    /// One after the other, because the storage is one per thread.
    #[test]
    fn a_store_comes_back() {
        raw::set("SelectedGuild", Some("{\"lastSelectedGuildId\":\"5\",\"volumes\":[[\"a\",3]],\"muted\":[\"x\"],\"__mps__\":{\"version\":1}}"));
        raw::set("fluxer:app-storage-mirror:me::Drafts", Some("draft"));
        spawn(async {
            app().start().await;
            persist("SelectedGuild").field("lastSelectedGuildId", &things().last).field("volumes", &things().volumes).field("muted", &things().muted).start();
        });
        // from before the database
        assert_eq!((things().last.get().as_deref(), things().volumes.get("a"), things().muted.contains("x")), (Some("5"), Some(3), true));

        spawn(async { app().activate_scope(Some("me")).await.unwrap() });
        assert_eq!(app().get(keys::MESSAGING_DRAFTS).as_deref(), Some("draft"));
        things().last.set(Some("6".into()));
        things().volumes.insert("b".into(), 4);
        flush_pending();
        let written = "{\"lastSelectedGuildId\":\"6\",\"volumes\":[[\"a\",3],[\"b\",4]],\"muted\":[\"x\"],\"__mps__\":{\"version\":1}}";
        assert_eq!(app().get("SelectedGuild").as_deref(), Some(written));

        // Another account starts from the old value in localStorage, and the first finds its own again.
        things().last.set(Some("7".into()));
        spawn(async { app().activate_scope(Some("other")).await.unwrap() });
        assert_eq!(things().last.get().as_deref(), Some("5"));
        app().remove("SelectedGuild");
        assert_eq!(app().get("SelectedGuild"), None);
        spawn(async { app().activate_scope(Some("me")).await.unwrap() });
        assert_eq!((things().last.get().as_deref(), things().volumes.len()), (Some("7"), 2));
        spawn(async { app().activate_scope(Some("other")).await.unwrap() });
        assert_eq!((app().get("SelectedGuild"), things().last.get()), (None, None));

        // For the whole computer, and only in localStorage.
        app().set("VoiceSettings", "{}");
        app().set(keys::AUTH_SESSION_TOKEN, "t");
        spawn(async { app().activate_scope(None).await.unwrap() });
        assert_eq!((app().get("VoiceSettings").as_deref(), raw::get("token").as_deref()), (Some("{}"), Some("t")));

        spawn(async { app().delete_scope("me").await.unwrap() });
        spawn(async { app().activate_scope(Some("me")).await.unwrap() });
        assert_eq!(app().get(keys::MESSAGING_DRAFTS), None);
        spawn(async { app().reset(&["VoiceSettings"]).await });
        assert_eq!((app().get("VoiceSettings").as_deref(), app().get("token")), (Some("{}"), None));
    }

    #[test]
    fn another_version_is_thrown_away() {
        rx::store! { fn engines() -> Obs<u32> = Obs::new(1); }
        app().set("SearchEngine", "{\"engines\":9,\"__mps__\":{\"version\":1}}");
        persist("SearchEngine").field("engines", engines()).version(2).start();
        assert_eq!((engines().get(), app().get("SearchEngine")), (1, None));
    }
}
