// SPDX-License-Identifier: AGPL-3.0-or-later

//! Waiting for several things, or for not too long.

use std::cell::{Cell, RefCell};
use std::future::{poll_fn, Future};
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Poll, Waker};
use view::Timer;

/// What `work` gives, or `None` when it takes longer; the rest of it is then not done.
pub async fn wait_at_most<T>(ms: i32, work: impl Future<Output = T>) -> Option<T> {
    let mut work = Box::pin(work);
    let late = Rc::new((Cell::new(false), RefCell::<Option<Waker>>::default()));
    let _timer = Timer::after(ms, {
        let late = late.clone();
        move || {
            late.0.set(true);
            let waker = late.1.take();
            if let Some(waker) = waker {
                waker.wake();
            }
        }
    });
    poll_fn(|cx| {
        if let Poll::Ready(value) = work.as_mut().poll(cx) {
            return Poll::Ready(Some(value));
        }
        if late.0.get() {
            return Poll::Ready(None);
        }
        late.1.replace(Some(cx.waker().clone()));
        Poll::Pending
    })
    .await
}

/// `Promise.all` of two different answers; both are asked for at once.
pub async fn both<A: Future, B: Future>(one: A, other: B) -> (A::Output, B::Output) {
    let (mut one, mut other) = (Box::pin(one), Box::pin(other));
    let (mut first, mut second) = (None, None);
    poll_fn(|cx| {
        if first.is_none() {
            first = answered(one.as_mut().poll(cx));
        }
        if second.is_none() {
            second = answered(other.as_mut().poll(cx));
        }
        if first.is_some() && second.is_some() { Poll::Ready(()) } else { Poll::Pending }
    })
    .await;
    (first.expect("answered"), second.expect("answered"))
}
fn answered<T>(poll: Poll<T>) -> Option<T> {
    match poll {
        Poll::Ready(value) => Some(value),
        Poll::Pending => None,
    }
}

/// `Promise.all`.
pub async fn join_all<F: Future>(all: impl IntoIterator<Item = F>) -> Vec<F::Output> {
    let mut all: Vec<(Pin<Box<F>>, Option<F::Output>)> = all.into_iter().map(|one| (Box::pin(one), None)).collect();
    poll_fn(|cx| {
        let mut waiting = false;
        for (work, done) in all.iter_mut().filter(|(_, done)| done.is_none()) {
            match work.as_mut().poll(cx) {
                Poll::Ready(value) => *done = Some(value),
                Poll::Pending => waiting = true,
            }
        }
        if waiting { Poll::Pending } else { Poll::Ready(()) }
    })
    .await;
    all.into_iter().filter_map(|(_, done)| done).collect()
}
