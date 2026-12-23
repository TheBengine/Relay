// SPDX-License-Identifier: AGPL-3.0-or-later

//! The live connection.

mod connection;
pub mod event;
mod guild_sync;
mod outgoing;
mod queue;
mod socket;
#[cfg(test)]
mod socket_tests;
mod transport;
mod wakeups;

pub use connection::{connection, Connection, Geo, Live, Problem, Surroundings};
pub use event::Event;
pub use outgoing::*;

use crate::listeners::{Listeners, Subscription};

rx::store! { fn handlers() -> Listeners<Event> = Listeners::new(); }

/// Calls `handle` with every event, in the order the handlers were added, until the answer is dropped.
/// All handlers of one event run in one [`rx::batch`].
pub fn on_event(handle: impl Fn(&Event) + 'static) -> Subscription {
    handlers().add(handle)
}

/// Gives an event to every handler. The connection calls it; tests can too.
pub fn dispatch(event: &Event) {
    handlers().tell(event);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn tells_everybody() {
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
