// SPDX-License-Identifier: AGPL-3.0-or-later

//! Tasks and promises of sending. Native tests have no event loop; there [`settle`] runs what was started.

use std::cell::RefCell;
use std::future::{poll_fn, Future};
#[cfg(not(target_arch = "wasm32"))]
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Poll, Waker};

#[cfg(not(target_arch = "wasm32"))]
type Task = Pin<Box<dyn Future<Output = ()>>>;

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    static STARTED: RefCell<Vec<Task>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn spawn(work: impl Future<Output = ()> + 'static) {
    #[cfg(target_arch = "wasm32")]
    view::spawn(work);
    #[cfg(not(target_arch = "wasm32"))]
    STARTED.with_borrow_mut(|started| started.push(Box::pin(work)));
}

/// For tests: runs every task as far as it gets.
#[cfg(test)]
pub(crate) fn settle() {
    let mut context = std::task::Context::from_waker(Waker::noop());
    for _ in 0..50 {
        let tasks = STARTED.take();
        let left: Vec<Task> = tasks.into_iter().filter_map(|mut task| task.as_mut().poll(&mut context).is_pending().then_some(task)).collect();
        STARTED.with_borrow_mut(|started| {
            started.splice(0..0, left);
        });
    }
}

/// A promise that several can wait for ([`Shared::wait`]). The work goes on whether or not anybody does.
pub struct Shared<T>(Rc<Inner<T>>);
struct Inner<T> {
    answer: RefCell<Option<T>>,
    waiting: RefCell<Vec<Waker>>,
}
impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<T: Clone + 'static> Shared<T> {
    pub fn start(work: impl Future<Output = T> + 'static) -> Self {
        let inner = Rc::new(Inner { answer: RefCell::new(None), waiting: RefCell::default() });
        let done = inner.clone();
        spawn(async move {
            let answer = work.await;
            *done.answer.borrow_mut() = Some(answer);
            done.waiting.take().into_iter().for_each(Waker::wake);
        });
        Self(inner)
    }
    /// `Promise.resolve`
    pub fn ready(answer: T) -> Self {
        Self(Rc::new(Inner { answer: RefCell::new(Some(answer)), waiting: RefCell::default() }))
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

/// `Promise.all`: the answers in the order of the work, or the first error; the rest is dropped then.
pub(crate) async fn all<T, E>(work: impl IntoIterator<Item = impl Future<Output = Result<T, E>>>) -> Result<Vec<T>, E> {
    let mut work: Vec<_> = work.into_iter().map(|one| (Some(Box::pin(one)), None)).collect();
    poll_fn(move |context| {
        for (one, answer) in &mut work {
            let Some(waiting) = one else { continue };
            match waiting.as_mut().poll(context) {
                Poll::Ready(Ok(value)) => (*one, *answer) = (None, Some(value)),
                Poll::Ready(Err(error)) => return Poll::Ready(Err(error)),
                Poll::Pending => {}
            }
        }
        if work.iter().any(|(one, _)| one.is_some()) {
            return Poll::Pending;
        }
        Poll::Ready(Ok(work.iter_mut().filter_map(|(_, answer)| answer.take()).collect()))
    })
    .await
}
