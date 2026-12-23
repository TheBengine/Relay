// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/components/router/RouterHistory.ts

use crate::browser_navigation::browser_navigation;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::{dom, Listener, Timer};
use wasm_bindgen::JsValue;
use web_sys::{Event, Url};

const TRAVERSAL_SETTLE_TIMEOUT_MS: i32 = 500;

/// The browser goes back and forth later than asked. What is written meanwhile waits for it.
#[derive(Default)]
struct Traversals {
    pending: Cell<u32>,
    timer: RefCell<Option<Timer>>,
    listening: Cell<bool>,
    writes: RefCell<Vec<Box<dyn FnOnce()>>>,
}

thread_local! {
    static TRAVERSALS: Rc<Traversals> = Rc::default();
    static HISTORY: Rc<BrowserHistory> = BrowserHistory::new();
}

/// The one history of this page.
pub fn history() -> Rc<BrowserHistory> {
    HISTORY.with(Rc::clone)
}

impl Traversals {
    fn flush(&self) {
        self.pending.set(0);
        self.timer.take();
        for write in self.writes.take() {
            write();
        }
    }
    fn settle(&self) {
        match self.pending.get() {
            0 => {}
            1 => self.flush(),
            n => self.pending.set(n - 1),
        }
    }
    fn begin(self: &Rc<Self>) {
        if !self.listening.replace(true) {
            let this = self.clone();
            Listener::new(&dom::window(), "popstate", move |_: Event| this.settle()).forever();
        }
        self.pending.set(self.pending.get() + 1);
        let this = self.clone();
        self.timer.replace(Some(Timer::after(TRAVERSAL_SETTLE_TIMEOUT_MS, move || this.flush())));
    }
    fn write(&self, write: impl FnOnce() + 'static) {
        if self.pending.get() > 0 {
            self.writes.borrow_mut().push(Box::new(write));
        } else {
            write();
        }
    }
}
fn traversals() -> Rc<Traversals> {
    TRAVERSALS.with(Rc::clone)
}

type Heard = Rc<dyn Fn(Url, JsValue)>;

#[derive(Default)]
pub struct BrowserHistory {
    listeners: RefCell<Vec<(u32, Heard)>>,
    next_listener: Cell<u32>,
    back_depth: Cell<i32>,
    forward_depth: Cell<i32>,
    own: Cell<u32>,
    returning: Cell<u32>,
    /// First and last entry that may be reached; set by `mark_boundary`.
    range: Cell<Option<(i32, i32)>>,
}

fn entry_index() -> Option<i32> {
    browser_navigation()?.entry_index()
}
fn browser() -> web_sys::History {
    dom::window().history().expect("a page has a history")
}

impl BrowserHistory {
    fn new() -> Rc<Self> {
        let this = Rc::new(Self::default());
        let heard = this.clone();
        Listener::new(&dom::window(), "popstate", move |_: Event| heard.popped()).forever();
        this
    }

    fn popped(&self) {
        if self.returning.get() > 0 {
            self.returning.set(self.returning.get() - 1);
            return;
        }
        if self.return_inside_boundary() {
            return;
        }
        let own = self.own.get() > 0;
        if own {
            self.own.set(self.own.get() - 1);
        }
        if !self.sync_depth() && !own {
            self.move_by(-1);
        }
        self.notify();
    }
    fn move_by(&self, delta: i32) {
        self.back_depth.set((self.back_depth.get() + delta).max(0));
        self.forward_depth.set((self.forward_depth.get() - delta).max(0));
    }
    fn return_inside_boundary(&self) -> bool {
        let (Some((floor, ceiling)), Some(index)) = (self.range.get(), entry_index()) else { return false };
        let target = index.max(floor).min(ceiling);
        if target == index {
            return false;
        }
        traversals().begin();
        self.returning.set(self.returning.get() + 1);
        let _ = browser().go_with_delta(target - index);
        true
    }
    fn sync_depth(&self) -> bool {
        let (Some((floor, ceiling)), Some(index)) = (self.range.get(), entry_index()) else { return false };
        self.back_depth.set(index - floor);
        self.forward_depth.set(ceiling - index);
        true
    }
    fn notify(&self) {
        let (url, state) = (self.url(), self.state());
        let listeners: Vec<Heard> = self.listeners.borrow().iter().map(|(_, heard)| heard.clone()).collect();
        for heard in listeners {
            heard(url.clone(), state.clone());
        }
    }

    pub fn url(&self) -> Url {
        dom::window().location().href().and_then(|href| Url::new(&href)).expect("the page's own address")
    }
    pub fn state(&self) -> JsValue {
        browser().state().ok().filter(|state| !state.is_undefined()).unwrap_or(JsValue::NULL)
    }
    pub fn push(self: &Rc<Self>, url: Url, state: JsValue) {
        let this = self.clone();
        traversals().write(move || {
            let _ = browser().push_state_with_url(&state, "", Some(&url.href()));
            this.back_depth.set(this.back_depth.get() + 1);
            this.forward_depth.set(0);
            if let (Some((floor, _)), Some(index)) = (this.range.get(), entry_index()) {
                this.range.set(Some((floor, index)));
            }
            this.notify();
        });
    }
    pub fn replace(self: &Rc<Self>, url: Url, state: JsValue) {
        let this = self.clone();
        traversals().write(move || {
            let _ = browser().replace_state_with_url(&state, "", Some(&url.href()));
            this.notify();
        });
    }
    pub(crate) fn listen(&self, heard: impl Fn(Url, JsValue) + 'static) -> u32 {
        let id = self.next_listener.get();
        self.next_listener.set(id + 1);
        self.listeners.borrow_mut().push((id, Rc::new(heard)));
        id
    }
    pub(crate) fn unlisten(&self, id: u32) {
        self.listeners.borrow_mut().retain(|(other, _)| *other != id);
    }
    pub fn go(&self, delta: i32) {
        if delta == 0 {
            return;
        }
        traversals().begin();
        self.own.set(self.own.get() + 1);
        self.move_by(delta);
        let _ = browser().go_with_delta(delta);
    }
    pub fn back(&self) {
        self.go(-1);
    }
    /// From here on nothing before this entry can be reached (after signing in or out).
    pub fn mark_boundary(&self) {
        self.back_depth.set(0);
        self.forward_depth.set(0);
        self.range.set(entry_index().map(|index| (index, index)));
    }
    pub fn can_go(&self, delta: i32) -> bool {
        if delta < 0 { self.back_depth.get() >= -delta } else { self.forward_depth.get() >= delta }
    }
}
