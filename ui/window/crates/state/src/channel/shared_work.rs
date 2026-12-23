// SPDX-License-Identifier: AGPL-3.0-or-later

//! Work that several wait for: a JavaScript promise kept in a map.

use std::cell::RefCell;
use std::future::{poll_fn, Future};
use std::rc::Rc;
use std::task::{Poll, Waker};

struct Inner<T> {
    answer: RefCell<Option<T>>,
    waiting: RefCell<Vec<Waker>>,
}

pub struct SharedWork<T>(Rc<Inner<T>>);

impl<T> Clone for SharedWork<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: Clone + 'static> SharedWork<T> {
    /// Starts at the next opportunity and goes on whether or not anybody waits.
    pub fn start(work: impl Future<Output = T> + 'static) -> Self {
        let inner = Rc::new(Inner { answer: RefCell::new(None), waiting: RefCell::default() });
        let done = inner.clone();
        view::spawn(async move {
            let answer = work.await;
            *done.answer.borrow_mut() = Some(answer);
            let waiting = done.waiting.take();
            waiting.into_iter().for_each(Waker::wake);
        });
        Self(inner)
    }

    pub async fn wait(&self) -> T {
        poll_fn(|context| {
            if let Some(answer) = self.0.answer.borrow().clone() {
                return Poll::Ready(answer);
            }
            self.0.waiting.borrow_mut().push(context.waker().clone());
            Poll::Pending
        })
        .await
    }
}

pub(crate) trait LogError<T> {
    /// Logs why it failed and hands it on.
    fn or_log(self, logger: host::log::Logger, what: impl std::fmt::Display) -> Self;
}
impl<T> LogError<T> for Result<T, host::http::Error> {
    fn or_log(self, logger: host::log::Logger, what: impl std::fmt::Display) -> Self {
        if let Err(error) = &self {
            logger.error(format!("{what}: {error:?}"));
        }
        self
    }
}
