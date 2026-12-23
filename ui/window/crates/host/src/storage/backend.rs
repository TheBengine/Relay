// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/state/PersistentStorageBackend.ts

//! Where values are kept: the browser's database, or memory for this window when there is none.

use super::Failure;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use wasm_bindgen::prelude::*;

mod js {
    use super::*;
    #[wasm_bindgen(module = "/src/storage/database.js")]
    extern "C" {
        pub fn is_temporary(error: &JsValue) -> bool;
        #[wasm_bindgen(catch)]
        pub async fn open() -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn load(scope: &str) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn read(scope: &str, key: &str) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn write(writes: js_sys::Array) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn remove(scope: &str, key: &str) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn clear_scope(scope: &str) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn clear_except(keys: js_sys::Array) -> Result<JsValue, JsValue>;
        pub fn listen(receive: &Closure<dyn Fn(String, String, Option<String>)>);
        pub fn publish(kind: &str, scope: &str, key: Option<&str>, generation: f64);
        pub async fn lock(name: &str) -> JsValue;
    }
}

pub(super) struct Write {
    pub scope: String,
    pub key: String,
    pub value: String,
    pub if_absent: bool,
}

pub(super) struct Backend {
    in_memory: Cell<bool>,
    opened: Cell<bool>,
    memory: RefCell<BTreeMap<(String, String), String>>,
}

fn failure(error: JsValue) -> Failure {
    let text = error.dyn_ref::<js_sys::Error>().map_or_else(|| format!("{error:?}"), |error| String::from(error.to_string()));
    text.into()
}

impl Backend {
    pub const fn new() -> Self {
        Self {
            in_memory: Cell::new(cfg!(not(target_arch = "wasm32"))),
            opened: Cell::new(false),
            memory: RefCell::new(BTreeMap::new()),
        }
    }

    pub fn is_memory(&self) -> bool {
        self.in_memory.get()
    }

    /// Everything stays in memory from now on, starting empty.
    pub fn switch_to_memory(&self) {
        self.in_memory.set(true);
    }

    /// Answers whether memory is used. A database that is only busy is an error, so nothing is lost silently.
    async fn uses_memory(&self) -> Result<bool, Failure> {
        if self.in_memory.get() || self.opened.get() {
            return Ok(self.in_memory.get());
        }
        match js::open().await {
            Ok(_) => self.opened.set(true),
            Err(error) if js::is_temporary(&error) => return Err(failure(error)),
            Err(error) => {
                web_sys::console::warn_2(&"[Storage] No database, everything stays in memory for this window".into(), &error);
                self.in_memory.set(true);
            }
        }
        Ok(self.in_memory.get())
    }

    pub async fn load(&self, scope: &str) -> Result<Vec<(String, String)>, Failure> {
        if self.uses_memory().await? {
            let memory = self.memory.borrow();
            let own = memory.iter().filter(|((of, _), _)| of == scope);
            return Ok(own.map(|((_, key), value)| (key.clone(), value.clone())).collect());
        }
        let all: js_sys::Array = js::load(scope).await.map_err(failure)?.unchecked_into();
        let text = |at| all.get(at).as_string().unwrap_or_default();
        Ok((0..all.length() / 2).map(|at| (text(at * 2), text(at * 2 + 1))).collect())
    }

    pub async fn read(&self, scope: &str, key: &str) -> Result<Option<String>, Failure> {
        if self.uses_memory().await? {
            return Ok(self.memory.borrow().get(&(scope.into(), key.into())).cloned());
        }
        Ok(js::read(scope, key).await.map_err(failure)?.as_string())
    }

    pub async fn write(&self, writes: &[Write]) -> Result<(), Failure> {
        if self.uses_memory().await? {
            let mut memory = self.memory.borrow_mut();
            for Write { scope, key, value, if_absent } in writes {
                let place = (scope.clone(), key.clone());
                if !(*if_absent && memory.contains_key(&place)) {
                    memory.insert(place, value.clone());
                }
            }
            return Ok(());
        }
        let mut all = js_sys::Array::new();
        for Write { scope, key, value, if_absent } in writes {
            all.extend([scope.into(), key.into(), value.into(), JsValue::from(*if_absent)]);
        }
        js::write(all).await.map(drop).map_err(failure)
    }

    pub async fn remove(&self, scope: &str, key: &str) -> Result<(), Failure> {
        if self.uses_memory().await? {
            self.memory.borrow_mut().remove(&(scope.into(), key.into()));
            return Ok(());
        }
        js::remove(scope, key).await.map(drop).map_err(failure)
    }

    pub async fn clear_scope(&self, scope: &str) -> Result<(), Failure> {
        if self.uses_memory().await? {
            self.memory.borrow_mut().retain(|(of, _), _| of != scope);
            return Ok(());
        }
        js::clear_scope(scope).await.map(drop).map_err(failure)
    }

    pub async fn clear_except(&self, keep: &BTreeSet<&str>) -> Result<(), Failure> {
        if self.uses_memory().await? {
            self.memory.borrow_mut().retain(|(_, key), _| keep.contains(key.as_str()));
            return Ok(());
        }
        js::clear_except(keep.iter().map(|key| JsValue::from(*key)).collect()).await.map(drop).map_err(failure)
    }
}

/// What another window did.
pub(super) enum Told {
    Commit(String, String),
    ScopeCleared(String),
    Reset,
}

pub(super) fn listen(receive: impl Fn(Told) + 'static) {
    if cfg!(not(target_arch = "wasm32")) {
        return;
    }
    let receive = Closure::<dyn Fn(String, String, Option<String>)>::new(move |kind: String, scope, key| {
        match (kind.as_str(), key) {
            ("reset", _) => receive(Told::Reset),
            ("scope-cleared", _) => receive(Told::ScopeCleared(scope)),
            ("commit", Some(key)) => receive(Told::Commit(scope, key)),
            _ => {}
        }
    });
    js::listen(&receive);
    receive.forget();
}

pub(super) fn publish(told: &Told, generation: u64) {
    if cfg!(not(target_arch = "wasm32")) {
        return;
    }
    let generation = generation as f64;
    match told {
        Told::Commit(scope, key) => js::publish("commit", scope, Some(key), generation),
        Told::ScopeCleared(scope) => js::publish("scope-cleared", scope, None, 0.0),
        Told::Reset => js::publish("reset", "", None, 0.0),
    }
}

/// No other window has the lock until the answer is dropped.
pub(super) async fn lock(name: &str) -> Lock {
    if cfg!(not(target_arch = "wasm32")) {
        return Lock(None);
    }
    Lock(js::lock(name).await.dyn_into().ok())
}

pub(super) struct Lock(Option<js_sys::Function>);

impl Drop for Lock {
    fn drop(&mut self) {
        if let Some(release) = &self.0 {
            let _ = release.call0(&JsValue::NULL);
        }
    }
}
