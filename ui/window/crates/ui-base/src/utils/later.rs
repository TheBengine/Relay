// SPDX-License-Identifier: AGPL-3.0-or-later

/// Drops a `Timer`, `Listener` or the like a moment later. Dropping one from
/// inside its own call would free the code that is running.
pub fn later<T: 'static>(guard: T) {
    view::queue_microtask(move || drop(guard));
}
