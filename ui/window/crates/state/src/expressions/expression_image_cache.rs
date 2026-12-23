// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/utils/ExpressionImageCache.ts

use base::Str;
use indexmap::IndexSet;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use ui::utils::image_cache_utils::{has_image, load_image};
use view::prelude::use_effect;
use wasm_bindgen::prelude::*;

const IDLE_PRELOAD_BATCH_SIZE: usize = 12;
const IMAGE_PRELOAD_ERROR_RETRY_DELAY_MS: f64 = 5_000.0;
const MAX_TRACKED_FAILURES: usize = 512;

#[wasm_bindgen]
extern "C" {
    type Idle;
    #[wasm_bindgen(method, js_name = requestIdleCallback)]
    fn request_idle_callback(this: &Idle, run: &JsValue, options: &JsValue);
}

thread_local! {
    static FAILED_AT: RefCell<HashMap<Str, f64>> = RefCell::default();
}

fn schedule_image_preload(run: impl FnOnce() + 'static) {
    let run = Closure::once_into_js(|_: JsValue| run());
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"timeout".into(), &250.into());
    view::dom::window().unchecked_ref::<Idle>().request_idle_callback(&run, &options);
}

fn is_in_failure_backoff(url: &str) -> bool {
    FAILED_AT.with_borrow_mut(|failed| {
        let is_recent = failed.get(url).is_some_and(|at| js_sys::Date::now() - at < IMAGE_PRELOAD_ERROR_RETRY_DELAY_MS);
        if !is_recent {
            failed.remove(url);
        }
        is_recent
    })
}

fn preload_expression_image(url: &Str) {
    if has_image(url) || is_in_failure_backoff(url) {
        return;
    }
    let (loaded, failed) = (url.clone(), url.clone());
    let forget = move || {
        FAILED_AT.with_borrow_mut(|all| all.remove(&loaded));
    };
    let note = move || {
        FAILED_AT.with_borrow_mut(|all| {
            if all.len() >= MAX_TRACKED_FAILURES {
                all.clear();
            }
            all.insert(failed.clone(), js_sys::Date::now());
        });
    };
    let _call_off = load_image(url, forget, note);
}

fn preload_from(urls: Rc<[Str]>, start: usize) {
    if start < urls.len() {
        schedule_image_preload(move || {
            urls.iter().skip(start).take(IDLE_PRELOAD_BATCH_SIZE).for_each(preload_expression_image);
            preload_from(urls, start + IDLE_PRELOAD_BATCH_SIZE);
        });
    }
}

/// Fetches pictures beside the page, twelve whenever there is time.
pub fn use_expression_images_preload(urls: Rc<[Str]>) {
    use_effect(urls.clone(), move || {
        let unique: IndexSet<Str> = urls.iter().filter(|url| !url.is_empty()).cloned().collect();
        preload_from(unique.into_iter().collect(), 0);
    });
}
