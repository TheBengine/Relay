// SPDX-License-Identifier: AGPL-3.0-or-later
// lodash/debounce, as it is with only a waiting time: runs once the calls have stopped for that long.

use super::later;
use crate::hooks::swipe_velocity::now;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::Timer;

/// `let save = Debounced::new(200, |text| ...); save.call(text)`: the last argument counts.
/// Calling it off happens with `cancel`, or when the last clone is dropped.
pub struct Debounced<A = ()>(Rc<Inner<A>>);

struct Inner<A> {
    wait: f64,
    run: Box<dyn Fn(A)>,
    argument: RefCell<Option<A>>,
    last_call: Cell<f64>,
    timer: RefCell<Option<Timer>>,
}

impl<A> Clone for Debounced<A> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<A: 'static> Debounced<A> {
    pub fn new(wait_ms: i32, run: impl Fn(A) + 'static) -> Self {
        Self(Rc::new(Inner {
            wait: f64::from(wait_ms),
            run: Box::new(run),
            argument: RefCell::new(None),
            last_call: Cell::new(0.0),
            timer: RefCell::new(None),
        }))
    }

    pub fn call(&self, argument: A) {
        self.0.argument.replace(Some(argument));
        self.0.last_call.set(now());
        if self.0.timer.borrow().is_none() {
            self.start(self.0.wait);
        }
    }

    fn start(&self, ms: f64) {
        let weak = Rc::downgrade(&self.0);
        let timer = Timer::after(ms.ceil() as i32, move || {
            let Some(this) = weak.upgrade().map(Self) else { return };
            let left = this.0.wait - (now() - this.0.last_call.get());
            if left > 0.0 {
                this.start(left);
            } else {
                this.flush();
            }
        });
        later(self.0.timer.replace(Some(timer)));
    }

    pub fn is_pending(&self) -> bool {
        self.0.timer.borrow().is_some()
    }

    /// Runs now what waits.
    pub fn flush(&self) {
        later(self.0.timer.take());
        let argument = self.0.argument.take();
        if let Some(argument) = argument {
            (self.0.run)(argument);
        }
    }

    pub fn cancel(&self) {
        self.0.argument.take();
        later(self.0.timer.take());
    }
}
