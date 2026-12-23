// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/state/PrebootMirror.ts

//! `localStorage`, or memory where there is none (tests, a browser that refuses it).

use std::cell::RefCell;
use std::collections::BTreeMap;

thread_local! {
    static MEMORY: RefCell<BTreeMap<String, String>> = const { RefCell::new(BTreeMap::new()) };
    #[cfg(target_arch = "wasm32")]
    static LOCAL: Option<web_sys::Storage> = usable();
}

#[cfg(target_arch = "wasm32")]
fn usable() -> Option<web_sys::Storage> {
    const PROBE: &str = "fluxer:preboot:storage-probe";
    let storage = view::dom::window().local_storage().ok()??;
    let before = storage.get_item(PROBE).ok()?;
    storage.set_item(PROBE, "1").ok()?;
    match before {
        Some(before) => storage.set_item(PROBE, &before).ok()?,
        None => storage.remove_item(PROBE).ok()?,
    }
    Some(storage)
}

fn with<R>(local: impl FnOnce(&web_sys::Storage) -> R, memory: impl FnOnce(&mut BTreeMap<String, String>) -> R) -> R {
    #[cfg(target_arch = "wasm32")]
    if let Some(storage) = LOCAL.with(Clone::clone) {
        return local(&storage);
    }
    let _ = local;
    MEMORY.with_borrow_mut(memory)
}

pub fn get(name: &str) -> Option<String> {
    with(|local| local.get_item(name).ok().flatten(), |memory| memory.get(name).cloned())
}

pub fn set(name: &str, value: Option<&str>) {
    with(
        |local| {
            let written = match value {
                Some(value) => local.set_item(name, value),
                None => local.remove_item(name),
            };
            if let Err(error) = written {
                web_sys::console::warn_2(&"[Storage] localStorage refused a write".into(), &error);
            }
        },
        |memory| {
            match value {
                Some(value) => memory.insert(name.into(), value.into()),
                None => memory.remove(name),
            };
        },
    );
}

pub fn keys() -> Vec<String> {
    with(
        |local| (0..local.length().unwrap_or(0)).filter_map(|at| local.key(at).ok().flatten()).collect(),
        |memory| memory.keys().cloned().collect(),
    )
}
