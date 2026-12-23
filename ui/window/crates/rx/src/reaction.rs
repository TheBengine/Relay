// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::graph::{untracked, Observer};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

/// Keeps a reaction alive; dropping it (or calling [`Disposer::dispose`]) ends the reaction.
#[must_use = "the reaction ends when this is dropped; use `.forever()` to keep it"]
pub struct Disposer(Option<Rc<Observer>>);

impl Disposer {
    pub fn dispose(mut self) {
        self.stop();
    }

    /// For reactions of stores that live as long as the page.
    pub fn forever(mut self) {
        std::mem::forget(self.0.take());
    }

    fn stop(&mut self) {
        if let Some(observer) = self.0.take() {
            observer.stop();
        }
    }
}

impl Drop for Disposer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Runs `f` now and again whenever something it read changes.
pub fn autorun(f: impl Fn() + 'static) -> Disposer {
    autorun_of(Rc::new(f))
}

fn autorun_of(f: Rc<dyn Fn()>) -> Disposer {
    let observer = Rc::new_cyclic(|this: &Weak<Observer>| {
        let this = this.clone();
        let again = f.clone();
        let observer = Observer::new(move || {
            if let Some(observer) = this.upgrade() {
                observer.run(|| again());
            }
        });
        observer.run(|| f());
        observer
    });
    Disposer(Some(observer))
}

/// Calls `effect(new, old)` when what `data` answers becomes a different value; not at the start.
pub fn reaction<T: PartialEq + Clone + 'static>(
    data: impl Fn() -> T + 'static,
    effect: impl Fn(T, T) + 'static,
) -> Disposer {
    let last: RefCell<Option<T>> = RefCell::new(None);
    autorun(move || {
        let new = data();
        let old = last.replace(Some(new.clone()));
        if let Some(old) = old {
            if old != new {
                untracked(|| effect(new, old));
            }
        }
    })
}

/// Calls `then` once, as soon as `ready` answers true (possibly at once).
pub fn when(ready: impl Fn() -> bool + 'static, then: impl FnOnce() + 'static) -> Disposer {
    let then = RefCell::new(Some(then));
    let done = Cell::new(false);
    autorun(move || {
        if !done.get() && ready() {
            done.set(true);
            if let Some(then) = then.borrow_mut().take() {
                untracked(then);
            }
        }
    })
}
