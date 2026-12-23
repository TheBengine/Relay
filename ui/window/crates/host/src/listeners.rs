// SPDX-License-Identifier: AGPL-3.0-or-later

use std::cell::RefCell;
use std::rc::Rc;

type Listener<E> = Rc<dyn Fn(&E)>;

/// Who wants to be told of something.
pub(crate) struct Listeners<E: ?Sized + 'static>(RefCell<Vec<Listener<E>>>);

impl<E: ?Sized> Listeners<E> {
    pub const fn new() -> Self {
        Self(RefCell::new(Vec::new()))
    }

    pub fn add(&'static self, listen: impl Fn(&E) + 'static) -> Subscription {
        let listener: Listener<E> = Rc::new(listen);
        let own = Rc::downgrade(&listener);
        self.0.borrow_mut().push(listener);
        Subscription(Some(Box::new(move || {
            let at = self.0.borrow().iter().position(|listener| own.ptr_eq(&Rc::downgrade(listener)));
            let gone = at.map(|at| self.0.borrow_mut().remove(at));
            drop(gone);
        })))
    }

    /// Tells everybody, in the order they were added, in one [`rx::batch`].
    pub fn tell(&self, event: &E) {
        let listeners = self.0.borrow().clone();
        rx::batch(|| listeners.iter().for_each(|listener| listener(event)));
    }
}

/// The calls stop when this is dropped.
#[must_use = "dropping it stops the calls; use `.forever()` to keep them"]
pub struct Subscription(Option<Box<dyn FnOnce()>>);

impl Subscription {
    /// For stores, which live as long as the page.
    pub fn forever(mut self) {
        self.0 = None;
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        if let Some(stop) = self.0.take() {
            stop();
        }
    }
}
