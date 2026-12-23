// SPDX-License-Identifier: AGPL-3.0-or-later

use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;

/// Drops a `Timer`, `Listener` or the like a moment later. Dropping one from
/// inside its own call would free the code that is running.
pub fn later<T: 'static>(guard: T) {
    view::queue_microtask(move || drop(guard));
}

/// `requestAnimationFrame(run)` that nobody can call off.
pub fn next_frame(run: impl FnOnce() + 'static) {
    let kept: Rc<RefCell<Option<Frame>>> = Rc::default();
    let frame = Frame::next(with!((kept) move |_| {
        kept.take();
        run();
    }));
    kept.replace(Some(frame));
}
