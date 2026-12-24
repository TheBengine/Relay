// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/utils/ExpressionImageCache.ts

use base::Str;
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    type Idle;
    #[wasm_bindgen(method, js_name = requestIdleCallback)]
    fn request_idle_callback(this: &Idle, run: &JsValue, options: &JsValue);
}

thread_local! {
    static FAILED_AT: RefCell<HashMap<Str, f64>> = RefCell::default();
}
