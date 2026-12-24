// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/gateway/transport/GatewayDispatchScheduling.ts

//! Collects what the socket has to tell, so that a burst of events draws the window once.

use crate::timers::Timer;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const FLUSH_DELAY: f64 = 50.0;
const MOST: usize = 1024;
const MOST_BYTES: usize = 16 * 1024 * 1024;

const IMMEDIATE: [&str; 3] = ["READY", "RESUMED", "STAGE_INSTANCE_DELETE"];
const CRITICAL: [&str; 17] = [
    "READY",
    "RESUMED",
    "VOICE_STATE_UPDATE",
    "VOICE_SERVER_UPDATE",
    "VOICE_SIGNAL",
    "VOICE_JOIN_QUEUED",
    "STAGE_INSTANCE_CREATE",
    "STAGE_INSTANCE_UPDATE",
    "STAGE_INSTANCE_DELETE",
    "CALL_CREATE",
    "CALL_UPDATE",
    "CALL_DELETE",
    "SESSIONS_REPLACE",
    "STREAM_CREATE",
    "STREAM_UPDATE",
    "STREAM_DELETE",
    "STREAM_SERVER_UPDATE",
];

type Tell<T> = Box<dyn Fn(T)>;

pub(super) struct Queue<T> {
    tell: Tell<T>,
    waiting: RefCell<Vec<T>>,
    bytes: Cell<usize>,
    /// Something that waits cannot also wait for an idle moment.
    critical: Cell<bool>,
    timer: RefCell<Option<Timer>>,
    idle: RefCell<Option<idle::Idle>>,
}

impl<T: 'static> Queue<T> {
    pub fn new(tell: impl Fn(T) + 'static) -> Rc<Self> {
        Rc::new(Self {
            tell: Box::new(tell),
            waiting: RefCell::new(Vec::new()),
            bytes: Cell::new(0),
            critical: Cell::new(false),
            timer: RefCell::new(None),
            idle: RefCell::new(None),
        })
    }

    /// Connection news have no `event` and are told at once, after everything that already waits.
    pub fn push(self: &Rc<Self>, item: T, event: Option<&str>, bytes: usize) {
        if self.waiting.borrow().len() >= MOST || self.bytes.get() + bytes > MOST_BYTES {
            self.flush();
        }
        self.waiting.borrow_mut().push(item);
        self.bytes.set(self.bytes.get() + bytes);
        let Some(event) = event else { return self.flush() };
        if CRITICAL.contains(&event) {
            self.critical.set(true);
        }
        if IMMEDIATE.contains(&event) {
            return self.flush();
        }
        if self.timer.borrow().is_some() || self.idle.borrow().is_some() {
            return;
        }
        let this = Rc::downgrade(self);
        let timer = Timer::after(FLUSH_DELAY, move || {
            let Some(this) = this.upgrade() else { return };
            this.timer.take();
            if this.critical.get() || idle::hidden() {
                return this.flush();
            }
            let again = Rc::downgrade(&this);
            let idle = idle::Idle::wait(move || if let Some(this) = again.upgrade() { this.flush() });
            match idle {
                Some(idle) => drop(this.idle.replace(Some(idle))),
                None => this.flush(),
            }
        });
        self.timer.replace(Some(timer));
    }

    fn flush(&self) {
        self.timer.take();
        self.idle.take();
        self.critical.set(false);
        self.bytes.set(0);
        let waiting = self.waiting.take();
        for item in waiting {
            (self.tell)(item);
        }
    }

    pub fn clear(&self) {
        self.timer.take();
        self.idle.take();
        self.critical.set(false);
        self.bytes.set(0);
        self.waiting.take();
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod idle {
    pub struct Idle;
    impl Idle {
        pub fn wait(_run: impl FnOnce() + 'static) -> Option<Self> {
            None
        }
    }
    pub fn hidden() -> bool {
        false
    }
}

#[cfg(target_arch = "wasm32")]
mod idle {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use view::dom::window;
    use wasm_bindgen::prelude::*;
    use web_sys::{IdleDeadline, IdleRequestOptions, VisibilityState};

    const TIMEOUT: u32 = 1000;
    const RETRY_TIMEOUT: u32 = 200;
    /// An eighth of a frame.
    const LEAST: f64 = 1000.0 / 60.0 / 8.0;

    struct Request {
        id: u32,
        _run: Closure<dyn FnMut(IdleDeadline)>,
    }

    /// Waits for a moment with time to spare. Stops when it is dropped.
    pub struct Idle(Rc<RefCell<Vec<Request>>>);

    impl Idle {
        pub fn wait(run: impl FnOnce() + 'static) -> Option<Self> {
            let requests = Rc::new(RefCell::new(Vec::new()));
            let (own, run) = (Rc::downgrade(&requests), Rc::new(Cell::new(Some(run))));
            let first = request(TIMEOUT, move |deadline| {
                if !deadline.did_timeout() && deadline.time_remaining() < LEAST {
                    let (Some(requests), again) = (own.upgrade(), run.clone()) else { return };
                    let second = request(RETRY_TIMEOUT, move |_| {
                        if let Some(run) = again.take() {
                            rx::batch(run);
                        }
                    });
                    if let Some(second) = second {
                        return requests.borrow_mut().push(second);
                    }
                }
                if let Some(run) = run.take() {
                    rx::batch(run);
                }
            })?;
            requests.borrow_mut().push(first);
            Some(Self(requests))
        }
    }

    impl Drop for Idle {
        fn drop(&mut self) {
            self.0.borrow().iter().for_each(|request| window().cancel_idle_callback(request.id));
        }
    }

    fn request(timeout: u32, run: impl FnMut(IdleDeadline) + 'static) -> Option<Request> {
        let run = Closure::<dyn FnMut(IdleDeadline)>::new(run);
        let options = IdleRequestOptions::new();
        options.set_timeout(timeout);
        let id = window().request_idle_callback_with_options(run.as_ref().unchecked_ref(), &options).ok()?;
        Some(Request { id, _run: run })
    }

    pub fn hidden() -> bool {
        window().document().is_some_and(|document| document.visibility_state() == VisibilityState::Hidden)
    }
}
