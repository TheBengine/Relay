// SPDX-License-Identifier: AGPL-3.0-or-later

//! Timers that also exist in tests without a browser, where time stands still until [`pass`], and waiting that
//! takes no time there.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

/// Stops when it is dropped.
#[must_use = "it stops when it is dropped"]
pub struct Timer {
    #[allow(dead_code)]
    browser: Option<view::Timer>,
    #[cfg(not(target_arch = "wasm32"))]
    _still: Rc<still::Waiting>,
}

#[cfg(target_arch = "wasm32")]
impl Timer {
    pub fn after(ms: impl Into<f64>, run: impl FnOnce() + 'static) -> Self {
        Self { browser: Some(view::Timer::after(whole(ms.into()), run)) }
    }
    pub fn every(ms: impl Into<f64>, run: impl Fn() + 'static) -> Self {
        Self { browser: Some(view::Timer::every(whole(ms.into()), run)) }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Timer {
    pub fn after(ms: impl Into<f64>, run: impl FnOnce() + 'static) -> Self {
        let run = Cell::new(Some(run));
        let run = move || if let Some(run) = run.take() { run() };
        Self { browser: None, _still: still::wait(ms.into(), None, Box::new(run)) }
    }
    pub fn every(ms: impl Into<f64>, run: impl Fn() + 'static) -> Self {
        let ms = ms.into();
        Self { browser: None, _still: still::wait(ms, Some(ms), Box::new(run)) }
    }
}

/// For tests without a browser: lets time go on, and runs the timers that end in it.
#[cfg(not(target_arch = "wasm32"))]
pub fn pass(ms: f64) {
    still::pass(ms);
}

#[cfg(not(target_arch = "wasm32"))]
mod still {
    use super::*;

    pub struct Waiting {
        due: Cell<f64>,
        every: Option<f64>,
        run: Box<dyn Fn()>,
    }

    thread_local! {
        static NOW: Cell<f64> = Cell::new(std::time::UNIX_EPOCH.elapsed().map_or(0.0, |since| since.as_millis() as f64));
        static TIMERS: RefCell<Vec<Weak<Waiting>>> = const { RefCell::new(Vec::new()) };
    }

    pub fn now() -> f64 {
        NOW.get()
    }

    pub fn wait(ms: f64, every: Option<f64>, run: Box<dyn Fn()>) -> Rc<Waiting> {
        let waiting = Rc::new(Waiting { due: Cell::new(now() + ms.max(0.0)), every, run });
        TIMERS.with_borrow_mut(|timers| timers.push(Rc::downgrade(&waiting)));
        waiting
    }

    pub fn pass(ms: f64) {
        let end = now() + ms;
        loop {
            let next = TIMERS.with_borrow_mut(|timers| {
                timers.retain(|timer| timer.strong_count() > 0);
                let waiting = timers.iter().filter_map(Weak::upgrade).filter(|timer| timer.due.get() <= end);
                waiting.min_by(|a, b| a.due.get().total_cmp(&b.due.get()))
            });
            let Some(next) = next else { break };
            NOW.set(next.due.get().max(now()));
            next.due.set(next.every.map_or(f64::INFINITY, |every| now() + every.max(1.0)));
            rx::batch(|| (next.run)());
        }
        NOW.set(end);
    }
}

/// The browser counts whole milliseconds in 32 bits; more would run at once.
#[cfg(target_arch = "wasm32")]
fn whole(ms: f64) -> i32 {
    ms as i32
}

pub async fn sleep(ms: f64) {
    if cfg!(not(target_arch = "wasm32")) || ms <= 0.0 {
        return;
    }
    let done = Rc::new(Cell::new(false));
    let waiting = Rc::new(crate::turns::Waiting::new());
    let _timer = Timer::after(ms, {
        let (done, waiting) = (done.clone(), waiting.clone());
        move || {
            done.set(true);
            waiting.look_again();
        }
    });
    waiting.until(|| done.get()).await;
}

struct Calls<A> {
    run: Box<dyn Fn(A)>,
    last: RefCell<Option<A>>,
    timer: RefCell<Option<Timer>>,
}

impl<A: 'static> Calls<A> {
    fn new(run: impl Fn(A) + 'static) -> Rc<Self> {
        Rc::new(Self { run: Box::new(run), last: RefCell::new(None), timer: RefCell::new(None) })
    }
    fn later(self: &Rc<Self>, ms: f64, then: impl FnOnce(Rc<Self>) + 'static) {
        let this: Weak<Self> = Rc::downgrade(self);
        let timer = Timer::after(ms, move || if let Some(this) = this.upgrade() { then(this) });
        self.timer.replace(Some(timer));
    }
    fn cancel(&self) {
        self.timer.take();
        self.last.take();
    }
    fn flush(&self) {
        self.timer.take();
        let last = self.last.take();
        if let Some(last) = last {
            (self.run)(last);
        }
    }
}

/// `lodash.debounce`: runs with the newest argument when no call came for `ms`.
pub struct Debounce<A = ()> {
    ms: f64,
    calls: Rc<Calls<A>>,
}

impl<A: 'static> Debounce<A> {
    pub fn new(ms: impl Into<f64>, run: impl Fn(A) + 'static) -> Self {
        Self { ms: ms.into(), calls: Calls::new(run) }
    }
    pub fn call(&self, argument: A) {
        self.calls.last.replace(Some(argument));
        self.calls.later(self.ms, |calls| calls.flush());
    }
    pub fn cancel(&self) {
        self.calls.cancel();
    }
    /// Runs now if something waits.
    pub fn flush(&self) {
        self.calls.flush();
    }
}

/// `lodash.throttle`: runs at once, then at most every `ms` with the newest argument.
pub struct Throttle<A = ()> {
    ms: f64,
    calls: Rc<Calls<A>>,
}

impl<A: 'static> Throttle<A> {
    pub fn new(ms: impl Into<f64>, run: impl Fn(A) + 'static) -> Self {
        Self { ms: ms.into(), calls: Calls::new(run) }
    }
    pub fn call(&self, argument: A) {
        if self.calls.timer.borrow().is_some() {
            self.calls.last.replace(Some(argument));
            return;
        }
        (self.calls.run)(argument);
        rest(&self.calls, self.ms);
    }
    pub fn cancel(&self) {
        self.calls.cancel();
    }
    pub fn flush(&self) {
        self.calls.flush();
    }
}

fn rest<A: 'static>(calls: &Rc<Calls<A>>, ms: f64) {
    calls.later(ms, move |calls| {
        if calls.last.borrow().is_some() {
            calls.flush();
            rest(&calls, ms);
        } else {
            calls.timer.take();
        }
    });
}

/// 0 up to 1.
pub(crate) fn random() -> f64 {
    if cfg!(target_arch = "wasm32") { js_sys::Math::random() } else { 0.5 }
}

/// Milliseconds since 1970; in tests without a browser it only moves with [`pass`].
pub(crate) fn now() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::now();
    #[cfg(not(target_arch = "wasm32"))]
    return still::now();
}

/// `ExponentialBackoff` of RetryScheduler.ts.
pub struct Backoff {
    min: f64,
    max: f64,
    jitter: f64,
    attempts: Cell<i32>,
}

impl Backoff {
    pub const fn new(min: f64, max: f64) -> Self {
        Self { min, max, jitter: 0.25, attempts: Cell::new(0) }
    }
    pub const fn jitter(mut self, part: f64) -> Self {
        self.jitter = part;
        self
    }
    /// Milliseconds to wait before the next attempt.
    pub fn next(&self) -> f64 {
        let base = (self.min * 2f64.powi(self.attempts.get())).min(self.max);
        self.attempts.set(self.attempts.get() + 1);
        (base + (random() * 2.0 - 1.0) * base * self.jitter).min(self.max).max(self.min)
    }
    pub fn reset(&self) {
        self.attempts.set(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debounce_and_throttle() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let note = |name: &'static str| {
            let seen = seen.clone();
            move |n: i32| seen.borrow_mut().push((name, n))
        };
        let (debounce, throttle) = (Debounce::new(100.0, note("debounce")), Throttle::new(100.0, note("throttle")));
        for n in 1..=3 {
            debounce.call(n);
            throttle.call(n);
            pass(40.0);
        }
        assert_eq!(seen.take(), [("throttle", 1), ("throttle", 3)]);
        pass(100.0);
        assert_eq!(seen.take(), [("debounce", 3)]);
        pass(500.0);
        throttle.call(4);
        assert_eq!(seen.take(), [("throttle", 4)]);
    }
}
