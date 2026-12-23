// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useSaveData.ts

use js_sys::Reflect;
use view::prelude::*;
use wasm_bindgen::JsValue;

fn connection() -> Option<JsValue> {
    let connection = Reflect::get(&dom::window().navigator(), &"connection".into()).ok()?;
    connection.is_object().then_some(connection)
}
fn read_save_data() -> bool {
    connection().and_then(|connection| Reflect::get(&connection, &"saveData".into()).ok()?.as_bool()).unwrap_or(false)
}

/// Does the person ask their browser to load less?
pub fn use_save_data() -> bool {
    let save_data = use_state(read_save_data);
    use_effect((), move || {
        save_data.set(read_save_data());
        let connection = connection()?.dyn_into::<web::EventTarget>().ok()?;
        Some(Listener::new(&connection, "change", move |_: web::Event| save_data.set(read_save_data())))
    });
    save_data.get()
}
