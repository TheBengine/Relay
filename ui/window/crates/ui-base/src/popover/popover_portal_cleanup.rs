// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/popover/PopoverPortalCleanup.ts

use crate::floating::elements::listed;
use std::cell::{Cell, RefCell};
use view::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
extern "C" {
    type Idle;
    #[wasm_bindgen(method, js_name = requestIdleCallback)]
    fn request_idle_callback(this: &Idle, run: &JsValue, options: &JsValue);
}

thread_local! {
    static SCHEDULED: Cell<bool> = const { Cell::new(false) };
    static SWEEP: Cell<bool> = const { Cell::new(false) };
    static KEYS: RefCell<Vec<Str>> = const { RefCell::new(Vec::new()) };
}

fn clean_up() {
    SCHEDULED.set(false);
    let (keys, sweeps) = (KEYS.take(), SWEEP.replace(false));
    if keys.is_empty() && !sweeps {
        return;
    }
    for portal in listed(dom::document().query_selector_all("[data-floating-ui-portal]")) {
        let belongs = portal.get_attribute("aria-describedby").is_some_and(|by| keys.iter().any(|key| *key == by));
        let is_orphan = || !portal.has_child_nodes() || !dom::body().contains(portal.parent_element().as_deref());
        if belongs || (sweeps && is_orphan()) {
            portal.remove();
        }
    }
}

fn schedule() {
    if SCHEDULED.replace(true) {
        return;
    }
    let run = Closure::once_into_js(|_: JsValue| batch(clean_up));
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"timeout".into(), &200.into());
    dom::window().unchecked_ref::<Idle>().request_idle_callback(&run, &options);
}

/// Takes away what a popout that is gone may have left on the page, when there is time.
pub fn schedule_popout_portal_cleanup(key: &Str) {
    KEYS.with_borrow_mut(|keys| keys.push(key.clone()));
    schedule();
}

pub fn schedule_floating_portal_sweep() {
    SWEEP.set(true);
    schedule();
}
