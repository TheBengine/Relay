// SPDX-License-Identifier: AGPL-3.0-or-later

//! Waiting without a runtime: work that takes turns, and waiting until something holds.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::future::{poll_fn, Future};
use std::task::{Poll, Waker};

/// Starts work whose answer nobody waits for.
#[cfg(target_arch = "wasm32")]
pub(crate) fn spawn(work: impl Future<Output = ()> + 'static) {
    view::spawn(work);
}

/// Tests have no event loop, and nothing in them waits for the outside.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn spawn(work: impl Future<Output = ()> + 'static) {
    let mut work = Box::pin(work);
    let done = work.as_mut().poll(&mut std::task::Context::from_waker(Waker::noop())).is_ready();
    assert!(done, "this work waits for something that only exists in the browser");
}

#[derive(Default)]
pub(crate) struct Waiting(RefCell<Vec<Waker>>);

impl Waiting {
    pub const fn new() -> Self {
        Self(RefCell::new(Vec::new()))
    }

    /// Whoever waits looks again.
    pub fn look_again(&self) {
        self.0.take().into_iter().for_each(Waker::wake);
    }

    /// Goes on when `holds` answers true; it is asked at the start and after each [`Waiting::look_again`].
    pub async fn until(&self, holds: impl Fn() -> bool) {
        poll_fn(|context| {
            if holds() {
                return Poll::Ready(());
            }
            self.0.borrow_mut().push(context.waker().clone());
            Poll::Pending
        })
        .await;
    }
}

/// One piece of work at a time, in the order they asked.
pub(crate) struct Turns {
    next: Cell<u64>,
    now: Cell<u64>,
    given_up: RefCell<BTreeSet<u64>>,
    waiting: Waiting,
}

impl Turns {
    pub const fn new() -> Self {
        Self { next: Cell::new(0), now: Cell::new(0), given_up: RefCell::new(BTreeSet::new()), waiting: Waiting::new() }
    }

    pub async fn take(&self) -> Turn<'_> {
        let turn = Turn { of: self, number: self.next.replace(self.next.get() + 1) };
        self.waiting.until(|| self.now.get() == turn.number).await;
        turn
    }
}

/// The turn lasts until this is dropped.
pub(crate) struct Turn<'a> {
    of: &'a Turns,
    number: u64,
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let Turns { now, given_up, waiting, .. } = self.of;
        given_up.borrow_mut().insert(self.number);
        while given_up.borrow_mut().remove(&now.get()) {
            now.set(now.get() + 1);
        }
        waiting.look_again();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::pin::pin;
    use std::task::Context;

    #[test]
    fn in_order() {
        let turns = Turns::new();
        let mut context = Context::from_waker(Waker::noop());
        let (mut one, mut three) = (pin!(turns.take()), pin!(turns.take()));
        let Poll::Ready(first) = one.as_mut().poll(&mut context) else { panic!() };
        let mut two = Box::pin(turns.take());
        assert!(two.as_mut().poll(&mut context).is_pending());
        assert!(three.as_mut().poll(&mut context).is_pending());
        drop(two);
        assert!(three.as_mut().poll(&mut context).is_pending());
        drop(first);
        assert!(three.as_mut().poll(&mut context).is_ready());
    }
}
