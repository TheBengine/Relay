// SPDX-License-Identifier: AGPL-3.0-or-later

use view::prelude::*;
use wasm_bindgen::closure::Closure;

/// Drops a `Timer`, `Listener` or the like a moment later. Dropping one from
/// inside its own call would free the code that is running.
pub fn later<T: 'static>(guard: T) {
    view::queue_microtask(move || drop(guard));
}

/// `requestAnimationFrame(run)` that nobody can call off.
pub fn next_frame(run: impl FnOnce() + 'static) {
    let run = Closure::once_into_js(move |_: f64| rx::batch(run));
    let _ = view::dom::window().request_animation_frame(run.unchecked_ref());
}
