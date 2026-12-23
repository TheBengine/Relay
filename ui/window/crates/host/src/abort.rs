// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::turns::Waiting;
use std::cell::{Cell, RefCell};
use std::future::{poll_fn, Future};
use std::pin::pin;
use std::rc::{Rc, Weak};
use std::task::Poll;

/// `AbortController` and `AbortSignal` in one: clones belong together.
#[derive(Clone, Default)]
pub struct Abort(Rc<State>);

#[derive(Default)]
struct State {
    aborted: Cell<bool>,
    waiting: Waiting,
    after: RefCell<Vec<Weak<State>>>,
}

impl Abort {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn abort(&self) {
        if self.0.aborted.replace(true) {
            return;
        }
        self.0.waiting.look_again();
        let after = self.0.after.take();
        after.iter().filter_map(Weak::upgrade).for_each(|state| Abort(state).abort());
    }

    pub fn is_aborted(&self) -> bool {
        self.0.aborted.get()
    }

    /// One that is also aborted when this is.
    pub fn child(&self) -> Self {
        let child = Self::new();
        if self.is_aborted() {
            child.abort();
        } else {
            let mut after = self.0.after.borrow_mut();
            after.retain(|state| state.strong_count() > 0);
            after.push(Rc::downgrade(&child.0));
        }
        child
    }

    /// Goes on when it is aborted.
    pub async fn aborted(&self) {
        self.0.waiting.until(|| self.is_aborted()).await;
    }

    /// The answer of `work`, or `None` as soon as this is aborted; `work` is dropped then.
    pub async fn race<T>(&self, work: impl Future<Output = T>) -> Option<T> {
        let (mut work, mut aborted) = (pin!(work), pin!(self.aborted()));
        poll_fn(|context| {
            if aborted.as_mut().poll(context).is_ready() {
                return Poll::Ready(None);
            }
            work.as_mut().poll(context).map(Some)
        })
        .await
    }
}

impl PartialEq for Abort {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
