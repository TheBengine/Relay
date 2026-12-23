// SPDX-License-Identifier: AGPL-3.0-or-later

//! The live connection.

pub mod event;

pub use event::Event;

use std::cell::RefCell;
use std::rc::{Rc, Weak};

type Handler = Rc<dyn Fn(&Event)>;

thread_local! {
    static HANDLERS: RefCell<Vec<Handler>> = const { RefCell::new(Vec::new()) };
}

/// Calls `handle` with every event, in the order the handlers were added, until the answer is dropped.
/// All handlers of one event run in one [`rx::batch`].
#[must_use = "dropping it stops the calls"]
pub fn on_event(handle: impl Fn(&Event) + 'static) -> Subscription {
    let handler: Handler = Rc::new(handle);
    let subscription = Subscription(Some(Rc::downgrade(&handler)));
    HANDLERS.with_borrow_mut(|handlers| handlers.push(handler));
    subscription
}

/// Gives an event to every handler. The connection calls it; tests can too.
pub fn dispatch(event: &Event) {
    let handlers = HANDLERS.with_borrow(Clone::clone);
    rx::batch(|| handlers.iter().for_each(|handler| handler(event)));
}

pub struct Subscription(Option<Weak<dyn Fn(&Event)>>);

impl Subscription {
    /// For stores, which live as long as the page.
    pub fn forever(mut self) {
        self.0 = None;
    }
}
impl Drop for Subscription {
    fn drop(&mut self) {
        let Some(own) = self.0.take() else { return };
        let gone = HANDLERS.with_borrow_mut(|handlers| {
            let at = handlers.iter().position(|handler| own.ptr_eq(&Rc::downgrade(handler)))?;
            Some(handlers.remove(at))
        });
        drop(gone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn handlers() {
        let seen = Rc::new(Cell::new(0));
        let add = |by| {
            let seen = seen.clone();
            on_event(move |_| seen.set(seen.get() * 10 + by))
        };
        let event = Event::read("MESSAGE_DELETE", r#"{"id":"1","channel_id":"2"}"#).unwrap();
        let first = add(1);
        add(2).forever();
        dispatch(&event);
        assert_eq!(seen.get(), 12);
        drop(first);
        dispatch(&event);
        assert_eq!(seen.get(), 122);
    }
}
