// SPDX-License-Identifier: AGPL-3.0-or-later
// Stands in for fluxer_app/src/features/platform/state/PersistentStorage.ts

//! Where this crate keeps settings. Plain `localStorage` for now: when `host`
//! has the present window's storage (IndexedDB by account, with mirrors), the
//! bodies of these functions call it and nothing else changes.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    /// Another window or tab wrote it.
    External,
    Any,
}

struct Subscriber {
    id: u32,
    key: Option<&'static str>,
    source: Source,
    /// Gets the key, or `None` when everything was cleared.
    told: Rc<dyn Fn(Option<&str>)>,
}

thread_local! {
    static SUBSCRIBERS: RefCell<Vec<Subscriber>> = const { RefCell::new(Vec::new()) };
    static NEXT_ID: Cell<u32> = const { Cell::new(0) };
}

fn local() -> Option<web::Storage> {
    dom::window().local_storage().ok().flatten()
}

pub fn get(key: &str) -> Option<String> {
    local()?.get_item(key).ok().flatten()
}

pub fn set(key: &str, value: &str) {
    write(key, Some(value));
}

pub fn remove(key: &str) {
    write(key, None);
}

fn write(key: &str, value: Option<&str>) {
    set_raw(key, value);
    tell(Some(key), false);
}

/// `writeRawStorageItem`: always `localStorage`, read by the page before the program starts; nobody is told.
pub fn set_raw(key: &str, value: Option<&str>) {
    let Some(storage) = local() else { return };
    let _ = match value {
        Some(value) => storage.set_item(key, value),
        None => storage.remove_item(key),
    };
}

/// `readRawStorageItem`.
pub fn get_raw(key: &str) -> Option<String> {
    get(key)
}

fn tell(key: Option<&str>, external: bool) {
    let told: Vec<_> = SUBSCRIBERS.with_borrow(|all| {
        all.iter()
            .filter(|one| (one.source == Source::Any || external) && (one.key.is_none() || key.is_none() || one.key == key))
            .map(|one| one.told.clone())
            .collect()
    });
    told.iter().for_each(|told| told(key));
}

/// Unsubscribes when dropped.
#[must_use = "it is not told any more when this is dropped"]
pub struct Subscription(u32);
impl Subscription {
    pub fn forever(self) {
        std::mem::forget(self);
    }
}
impl Drop for Subscription {
    fn drop(&mut self) {
        let _gone = SUBSCRIBERS.with_borrow_mut(|all| {
            let place = all.iter().position(|one| one.id == self.0)?;
            Some(all.remove(place))
        });
    }
}

/// `AppStorage.subscribe(told, {key, source})`.
pub fn subscribe(key: Option<&'static str>, source: Source, told: impl Fn(Option<&str>) + 'static) -> Subscription {
    let id = NEXT_ID.replace(NEXT_ID.get() + 1);
    if id == 0 {
        let window = dom::window();
        Listener::new(&window, "storage", |event: web::StorageEvent| {
            if event.storage_area() == local() {
                tell(event.key().as_deref(), true);
            }
        })
        .forever();
    }
    SUBSCRIBERS.with_borrow_mut(|all| all.push(Subscriber { id, key, source, told: Rc::new(told) }));
    Subscription(id)
}

/// `readStoredSessionUserId`: whose account is signed in.
pub fn session_user_id() -> Option<String> {
    get(SESSION_USER_ID_KEY).filter(|id| !id.is_empty() && id != "undefined" && id != "null")
}
pub const SESSION_USER_ID_KEY: &str = "userId";
