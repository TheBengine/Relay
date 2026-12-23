// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/state/AccountScopedWork.ts

//! Work that belongs to the account that is signed in: it ends when the account changes or signs out.

use crate::abort::Abort;
use crate::listeners::{Listeners, Subscription};
use crate::log::Logger;
use crate::timers;
use crate::turns::Waiting;
use rx::Obs;
use std::cell::{Cell, RefCell};
use std::future::Future;

const IDLE_TIMEOUT: f64 = 5000.0;
static LOG: Logger = Logger::new("AccountScopedWork");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Transition {
    Logout,
    AccountSwitch,
}

/// The parts of a transition, for stores that have to stop and go on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    /// Everything of the old account is being stopped.
    Suspend,
    /// The new account's work may be prepared.
    Resume,
    /// New work is let in again.
    Released,
}

struct Work {
    suspended: Obs<Option<Transition>>,
    generation: Cell<u64>,
    abort: RefCell<Abort>,
    outstanding: Cell<usize>,
    idle: Waiting,
    phases: Listeners<(Phase, Transition)>,
}

rx::store! {
    fn work() -> Work = Work {
        suspended: Obs::new(None),
        generation: Cell::new(0),
        abort: RefCell::default(),
        outstanding: Cell::new(0),
        idle: Waiting::new(),
        phases: Listeners::new(),
    };
}

/// Permission for one piece of work. It counts as going on until this is dropped.
pub struct Ticket {
    generation: u64,
    pub abort: Abort,
}

impl Ticket {
    pub fn is_stale(&self) -> bool {
        self.generation != work().generation.get()
    }
}
impl Drop for Ticket {
    fn drop(&mut self) {
        let work = work();
        work.outstanding.set(work.outstanding.get() - 1);
        work.idle.look_again();
    }
}

fn ticket() -> Ticket {
    let work = work();
    work.outstanding.set(work.outstanding.get() + 1);
    Ticket { generation: work.generation.get(), abort: work.abort.borrow().clone() }
}

/// `None` while the account changes.
pub fn begin() -> Option<Ticket> {
    work().suspended.get_untracked().is_none().then(ticket)
}

/// Shows that the account is being changed; only [`run_suspended`] gives one.
#[derive(Clone, Copy)]
pub struct Suspension(pub Transition);

impl Suspension {
    pub fn begin(self) -> Ticket {
        ticket()
    }
}

pub fn is_suspended() -> bool {
    work().suspended.get().is_some()
}

pub fn on_transition(handle: impl Fn(Phase, Transition) + 'static) -> Subscription {
    work().phases.add(move |(phase, transition)| handle(*phase, *transition))
}

fn end_all() {
    let work = work();
    work.generation.set(work.generation.get() + 1);
    work.abort.take().abort();
}

/// Stops all work of the account, waits for it to end (at most five seconds), runs `operation` and lets work in again.
/// `None` when a transition is going on already.
pub async fn run_suspended<T, F: Future<Output = T>>(transition: Transition, operation: impl FnOnce(Suspension) -> F) -> Option<T> {
    let work = work();
    if work.suspended.get_untracked().is_some() {
        return None;
    }
    work.suspended.set(Some(transition));
    end_all();
    crate::http::forget_pacing();
    work.phases.tell(&(Phase::Suspend, transition));
    let idle = Abort::new();
    let _limit = timers::Timer::after(IDLE_TIMEOUT, {
        let idle = idle.clone();
        move || idle.abort()
    });
    if idle.race(work.idle.until(|| work.outstanding.get() == 0)).await.is_none() {
        LOG.warn(format!("{} pieces of work did not stop in time", work.outstanding.get()));
    }
    let result = operation(Suspension(transition)).await;
    work.phases.tell(&(Phase::Resume, transition));
    end_all();
    work.suspended.set(None);
    work.phases.tell(&(Phase::Released, transition));
    Some(result)
}
