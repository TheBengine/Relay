// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/ComponentBus.ts

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::{Cleanup, IntoCleanup};

/// One kind of message between components that do not know each other: one of the source's `ComponentActionType`s,
/// with the types of what is sent and answered. The crate that knows those types declares it:
/// ```ignore
/// rx::store!(pub fn escape_pressed() -> ComponentAction<Id> = ComponentAction::default(););
/// use_effect(channel_id, move || escape_pressed().subscribe(move |id| ...));
/// escape_pressed().dispatch(channel_id);
/// ```
pub struct ComponentAction<A = (), R = ()> {
    listeners: Rc<RefCell<Vec<Listener<A, R>>>>,
    waiting: RefCell<Vec<A>>,
    next: Cell<u64>,
}

type Listener<A, R> = (u64, Rc<dyn Fn(A) -> R>);

impl<A, R> Default for ComponentAction<A, R> {
    fn default() -> Self {
        Self { listeners: Rc::default(), waiting: RefCell::default(), next: Cell::new(0) }
    }
}

impl<A: Clone + 'static, R: 'static> ComponentAction<A, R> {
    /// To everybody who listens now, first come, first told.
    pub fn dispatch(&self, argument: A) {
        let listeners = self.listeners.borrow().clone();
        for (_, run) in listeners {
            run(argument.clone());
        }
    }
    /// Keeps it for the first who will listen, when nobody does.
    pub fn dispatch_or_buffer(&self, argument: A) {
        if self.has_subscribers() {
            self.dispatch(argument);
        } else {
            self.waiting.borrow_mut().push(argument);
        }
    }
    /// Asks one after the other until an answer satisfies.
    pub fn dispatch_to_first_result(&self, argument: A, satisfies: impl Fn(&R) -> bool) -> Option<R> {
        let listeners = self.listeners.borrow().clone();
        listeners.into_iter().map(|(_, run)| run(argument.clone())).find(satisfies)
    }
    pub fn has_subscribers(&self) -> bool {
        !self.listeners.borrow().is_empty()
    }
    pub fn subscribe(&self, run: impl Fn(A) -> R + 'static) -> Subscribed {
        let id = self.next.replace(self.next.get() + 1);
        self.listeners.borrow_mut().push((id, Rc::new(run)));
        let waiting = self.waiting.take();
        for argument in waiting {
            self.dispatch(argument);
        }
        let listeners = self.listeners.clone();
        Subscribed(Some(Box::new(move || {
            let gone = {
                let mut listeners = listeners.borrow_mut();
                let place = listeners.iter().position(|(known, _)| *known == id);
                place.map(|place| listeners.remove(place))
            };
            drop(gone);
        })))
    }
}

/// Listens until it is dropped; an effect can answer it.
#[must_use = "nobody listens any more when this is dropped"]
pub struct Subscribed(Option<Box<dyn FnOnce()>>);

impl Drop for Subscribed {
    fn drop(&mut self) {
        if let Some(end) = self.0.take() {
            end();
        }
    }
}
impl IntoCleanup for Subscribed {
    fn into_cleanup(self) -> Cleanup {
        Cleanup::new(move || drop(self))
    }
}
