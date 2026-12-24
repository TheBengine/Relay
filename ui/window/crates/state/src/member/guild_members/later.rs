// SPDX-License-Identifier: AGPL-3.0-or-later

//! Timers, tasks and promises for the member stores. Without a browser (native tests) a timer never fires,
//! what is due soon runs at once, and a task runs as far as it gets without waiting.

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};
use view::Timer;

/// `setTimeout`
pub(crate) fn after(ms: i32, run: impl FnOnce() + 'static) -> Option<Timer> {
    if cfg!(target_arch = "wasm32") {
        Some(Timer::after(ms, run))
    } else {
        drop(run);
        None
    }
}

/// `queueMicrotask`
pub(crate) fn soon(run: impl FnOnce() + 'static) {
    if cfg!(target_arch = "wasm32") {
        view::spawn(async move { rx::batch(run) });
    } else {
        run();
    }
}

pub(crate) fn spawn(task: impl Future<Output = ()> + 'static) {
    if cfg!(target_arch = "wasm32") {
        view::spawn(task);
    } else {
        let _ = Box::pin(task).as_mut().poll(&mut Context::from_waker(Waker::noop()));
    }
}

struct Shared<T> {
    value: Option<T>,
    waker: Option<Waker>,
}

pub(crate) struct Resolver<T>(Rc<RefCell<Shared<T>>>);
pub(crate) struct Promise<T>(Rc<RefCell<Shared<T>>>);

pub(crate) fn promise<T>() -> (Resolver<T>, Promise<T>) {
    let shared = Rc::new(RefCell::new(Shared { value: None, waker: None }));
    (Resolver(shared.clone()), Promise(shared))
}

impl<T> Resolver<T> {
    pub fn resolve(self, value: T) {
        let waker = {
            let mut shared = self.0.borrow_mut();
            shared.value = Some(value);
            shared.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

impl<T> Future for Promise<T> {
    type Output = T;
    fn poll(self: Pin<&mut Self>, context: &mut Context) -> Poll<T> {
        let mut shared = self.0.borrow_mut();
        match shared.value.take() {
            Some(value) => Poll::Ready(value),
            None => {
                shared.waker = Some(context.waker().clone());
                Poll::Pending
            }
        }
    }
}
