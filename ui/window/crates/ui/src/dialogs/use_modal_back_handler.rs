// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useModalBackHandler.ts

//! Going back in the browser (a mouse button) closes the window instead: it stands in the history as an entry.

use std::cell::Cell;
use view::prelude::*;
use view::web::Url;

thread_local! { static CLEANING_UP: Cell<bool> = const { Cell::new(false) }; }

fn modal_history_id(state: &JsValue) -> Option<String> {
    state.is_object().then(|| js_sys::Reflect::get(state, &"modal".into()).ok()?.as_string())?
}

fn with_modal_history_id(state: &JsValue, id: Option<&str>) -> JsValue {
    let next = js_sys::Object::new();
    if let Some(state) = state.dyn_ref::<js_sys::Object>() {
        js_sys::Object::assign(&next, state);
    }
    let key = JsValue::from("modal");
    let _ = match id {
        Some(id) => js_sys::Reflect::set(&next, &key, &id.into()),
        None => js_sys::Reflect::delete_property(&next, &key),
    };
    if js_sys::Object::keys(&next).length() == 0 { JsValue::NULL } else { next.into() }
}

fn same_page(a: &Url, b: &Url) -> bool {
    a.pathname() == b.pathname() && a.search() == b.search() && a.hash() == b.hash()
}

pub(super) fn use_modal_back_handler(on_close: Callback, disabled: bool) {
    let on_close_ref = use_ref(|| on_close.clone());
    on_close_ref.set(on_close);
    let entry_pushed = use_ref(|| false);
    let closed_by_back = use_ref(|| false);
    let restore = use_ref(|| None::<Timer>);
    use_effect(disabled, move || {
        if disabled || entry_pushed.get() {
            return None;
        }
        let history = router::history();
        let id = format!("modal-{}-{}", js_sys::Date::now(), (js_sys::Math::random() * 1e9) as u32);
        let entry_url = history.url();
        history.push(history.url(), with_modal_history_id(&history.state(), Some(&id)));
        entry_pushed.set(true);
        closed_by_back.set(false);

        let restore_if_still_open = with!((history, id, entry_url) move || {
            if entry_pushed.get() || !same_page(&history.url(), &entry_url) {
                return;
            }
            let state = history.state();
            if modal_history_id(&state).as_ref() != Some(&id) {
                history.push(history.url(), with_modal_history_id(&state, Some(&id)));
            }
            entry_pushed.set(true);
            closed_by_back.set(false);
        });
        let heard = Listener::new(&dom::window(), "popstate", with!((id) move |event: web::PopStateEvent| {
            if CLEANING_UP.get() || !entry_pushed.get() || modal_history_id(&event.state()).as_ref() == Some(&id) {
                return;
            }
            closed_by_back.set(true);
            entry_pushed.set(false);
            on_close_ref.get().run();
            restore.set(Some(Timer::after(0, restore_if_still_open.clone())));
        }));
        Some(move || {
            restore.set(None);
            drop(heard);
            let state = history.state();
            if closed_by_back.get() || modal_history_id(&state).as_ref() != Some(&id) {
                return;
            }
            if entry_pushed.get() && same_page(&history.url(), &entry_url) {
                CLEANING_UP.set(true);
                history.back();
                view::set_timeout(100, || CLEANING_UP.set(false));
            } else {
                history.replace(history.url(), with_modal_history_id(&state, None));
            }
            entry_pushed.set(false);
        })
    });
}
