// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useModalBackHandler.ts

use js_sys::{Object, Reflect};
use router::history;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use wasm_bindgen::JsValue;

const MODAL: &str = "modal";

thread_local! { static GLOBAL_CLEANUP_IN_PROGRESS: Cell<bool> = const { Cell::new(false) }; }

fn modal_history_id(state: &JsValue) -> Option<String> {
    Reflect::get(state, &MODAL.into()).ok()?.as_string()
}
fn copy_of(state: &JsValue) -> Object {
    match state.dyn_ref::<Object>() {
        Some(state) => Object::assign(&Object::new(), state),
        None => Object::new(),
    }
}
fn with_modal_history_id(state: &JsValue, id: &str) -> JsValue {
    let next = copy_of(state);
    let _ = Reflect::set(&next, &MODAL.into(), &id.into());
    next.into()
}
fn without_modal_history_id(state: &JsValue) -> JsValue {
    if state.is_undefined() {
        return JsValue::NULL;
    }
    if !state.is_object() || !Reflect::has(state, &MODAL.into()).unwrap_or(false) {
        return state.clone();
    }
    let next = copy_of(state);
    let _ = Reflect::delete_property(&next, &MODAL.into());
    if Object::keys(&next).length() > 0 { next.into() } else { JsValue::NULL }
}
fn same_history_url(a: &web::Url, b: &web::Url) -> bool {
    a.pathname() == b.pathname() && a.search() == b.search() && a.hash() == b.hash()
}

/// The place in the browser's history that an open dialog holds, so that "back" closes it.
struct Entry {
    id: String,
    url: web::Url,
    pushed: Cell<bool>,
    closed_via_back_button: Cell<bool>,
    restore: RefCell<Option<Timer>>,
}
impl Entry {
    fn is_active(&self) -> bool {
        modal_history_id(&history().state()).as_deref() == Some(&self.id)
    }
    /// A dialog that refused to close gets its place back.
    fn restore_if_still_open(&self) {
        let history = history();
        if self.pushed.get() || !same_history_url(&history.url(), &self.url) {
            return;
        }
        if !self.is_active() {
            history.push(history.url(), with_modal_history_id(&history.state(), &self.id));
        }
        self.pushed.set(true);
        self.closed_via_back_button.set(false);
    }
    fn leave(&self) {
        self.restore.take();
        let history = history();
        if self.closed_via_back_button.get() || !self.is_active() {
            return;
        }
        if self.pushed.replace(false) && same_history_url(&history.url(), &self.url) {
            GLOBAL_CLEANUP_IN_PROGRESS.set(true);
            history.back();
            view::set_timeout(100, || GLOBAL_CLEANUP_IN_PROGRESS.set(false));
        } else {
            history.replace(history.url(), without_modal_history_id(&history.state()));
        }
    }
}

pub fn use_modal_back_handler(on_close: impl Fn() + 'static, disable_history_management: bool) {
    let on_close = use_latest(move |()| on_close());
    use_effect(disable_history_management, move || {
        if disable_history_management {
            return None;
        }
        let history = history();
        let random = (js_sys::Math::random() * 1e9) as u32;
        let entry = Rc::new(Entry {
            id: format!("modal-{}-{random:x}", base::time::now()),
            url: history.url(),
            pushed: Cell::new(true),
            closed_via_back_button: Cell::new(false),
            restore: RefCell::default(),
        });
        history.push(history.url(), with_modal_history_id(&history.state(), &entry.id));
        let listener = Listener::new(&dom::window(), "popstate", with!((entry) move |event: web::PopStateEvent| {
            if GLOBAL_CLEANUP_IN_PROGRESS.get()
                || !entry.pushed.get()
                || modal_history_id(&event.state()).as_deref() == Some(&entry.id)
            {
                return;
            }
            entry.closed_via_back_button.set(true);
            entry.pushed.set(false);
            on_close.call(());
            // Weak: the entry holds the timer.
            let still = Rc::downgrade(&entry);
            entry.restore.replace(Some(Timer::after(0, move || {
                if let Some(entry) = still.upgrade() {
                    entry.restore_if_still_open();
                }
            })));
        }));
        Some(move || {
            drop(listener);
            entry.leave();
        })
    });
}
