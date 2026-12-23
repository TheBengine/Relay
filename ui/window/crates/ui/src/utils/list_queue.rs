// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/lib/list/ListQueue.ts

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};
use view::prelude::*;

type Drain<M, T> = dyn Fn(M, Completion<M, T>);

struct Entry<M, T> {
    message: M,
    success: Rc<dyn Fn(T)>,
}

struct Inner<M: 'static, T: 'static> {
    drain: Box<Drain<M, T>>,
    default_retry_after: i32,
    waiting: RefCell<VecDeque<Entry<M, T>>>,
    retry: RefCell<Option<Timer>>,
    is_draining: Cell<bool>,
}

/// Works through messages one at a time. `drain` does one and then says so with its [`Completion`].
pub struct Queue<M: 'static, T: 'static>(Rc<Inner<M, T>>);

/// Told once how a message went; calling uses it up, so there is no second time.
pub struct Completion<M: 'static, T: 'static> {
    queue: Weak<Inner<M, T>>,
    entry: Entry<M, T>,
}

impl<M: Clone + 'static, T: 'static> Queue<M, T> {
    pub fn new(default_retry_after: i32, drain: impl Fn(M, Completion<M, T>) + 'static) -> Self {
        Self(Rc::new(Inner {
            drain: Box::new(drain),
            default_retry_after,
            waiting: RefCell::default(),
            retry: RefCell::default(),
            is_draining: Cell::new(false),
        }))
    }

    pub fn enqueue(&self, message: M, success: impl Fn(T) + 'static) {
        self.0.waiting.borrow_mut().push_back(Entry { message, success: Rc::new(success) });
        self.0.process_next();
    }

    pub fn len(&self) -> usize {
        self.0.waiting.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.waiting.borrow().is_empty()
    }

    pub fn clear(&self) {
        self.0.retry.take();
        self.0.waiting.borrow_mut().clear();
        self.0.is_draining.set(false);
    }

    pub fn peek(&self) -> Option<M> {
        self.0.waiting.borrow().front().map(|entry| entry.message.clone())
    }
}

impl<M: Clone + 'static, T: 'static> Inner<M, T> {
    fn process_next(self: &Rc<Self>) {
        if self.retry.borrow().is_some() || self.is_draining.get() {
            return;
        }
        let Some(entry) = self.waiting.borrow_mut().pop_front() else { return };
        self.is_draining.set(true);
        (self.drain)(entry.message.clone(), Completion { queue: Rc::downgrade(self), entry });
    }
}

impl<M: Clone + 'static, T: 'static> Completion<M, T> {
    /// The next message begins in a moment of its own, after `success` has heard the result.
    pub fn done(self, result: T) {
        if let Some(queue) = self.queue.upgrade() {
            queue.is_draining.set(false);
            view::set_timeout(0, move || queue.process_next());
        }
        (self.entry.success)(result);
    }

    /// The same message again after so many milliseconds, before all others.
    pub fn retry(self, after: Option<i32>) {
        let Some(queue) = self.queue.upgrade() else { return };
        queue.is_draining.set(false);
        let Self { queue: later, entry } = self;
        let timer = Timer::after(after.unwrap_or(queue.default_retry_after), move || {
            let Some(queue) = later.upgrade() else { return };
            queue.waiting.borrow_mut().push_front(entry);
            queue.retry.take();
            queue.process_next();
        });
        queue.retry.replace(Some(timer));
    }
}
