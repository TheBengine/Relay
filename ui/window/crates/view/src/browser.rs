// SPDX-License-Identifier: AGPL-3.0-or-later

//! Timers, listeners and observers that undo themselves when dropped, so an
//! effect can simply answer them.

use crate::dom::window;
use crate::hooks::{Cleanup, IntoCleanup};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use web_sys::{AddEventListenerOptions, EventTarget};

macro_rules! guard {
    ($($ty:ty)*) => {$(
        impl IntoCleanup for $ty {
            fn into_cleanup(self) -> Cleanup { Cleanup::new(move || drop(self)) }
        }
    )*};
}
guard!(Listener Timer Frame ResizeWatch IntersectionWatch MutationWatch);

/// A listener on a window, document or element; dropping it takes it off.
#[must_use = "the listener is taken off when this is dropped"]
pub struct Listener {
    on: EventTarget,
    kind: &'static str,
    run: Closure<dyn Fn(web_sys::Event)>,
    capture: bool,
}

#[derive(Clone, Copy, Default)]
pub struct Listen {
    pub capture: bool,
    pub passive: Option<bool>,
    pub once: bool,
}
impl Listen {
    pub const CAPTURE: Listen = Listen { capture: true, passive: None, once: false };
    pub const PASSIVE: Listen = Listen { capture: false, passive: Some(true), once: false };
    pub const ACTIVE: Listen = Listen { capture: false, passive: Some(false), once: false };
}

impl Listener {
    /// `Listener::new(&window(), "keydown", |e: web::KeyboardEvent| ...)`; the browser's own event type.
    pub fn new<E: JsCast + 'static>(on: &EventTarget, kind: &'static str, run: impl Fn(E) + 'static) -> Self {
        Self::with(on, kind, Listen::default(), run)
    }

    pub fn with<E: JsCast + 'static>(
        on: &EventTarget,
        kind: &'static str,
        how: Listen,
        run: impl Fn(E) + 'static,
    ) -> Self {
        Self::of(on, kind, how, Box::new(move |event| run(event.unchecked_into())))
    }

    /// Made once; [`Listener::with`] is made for every closure.
    fn of(on: &EventTarget, kind: &'static str, how: Listen, run: Box<dyn Fn(web_sys::Event)>) -> Self {
        let run = Closure::<dyn Fn(web_sys::Event)>::new(move |event: web_sys::Event| rx::batch(|| run(event)));
        let options = AddEventListenerOptions::new();
        options.set_capture(how.capture);
        options.set_once(how.once);
        if let Some(passive) = how.passive {
            options.set_passive(passive);
        }
        let _ = on.add_event_listener_with_callback_and_add_event_listener_options(
            kind,
            run.as_ref().unchecked_ref(),
            &options,
        );
        Self { on: on.clone(), kind, run, capture: how.capture }
    }

    /// For listeners that stay as long as the page.
    pub fn forever(self) {
        std::mem::forget(self);
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.on.remove_event_listener_with_callback_and_bool(
            self.kind,
            self.run.as_ref().unchecked_ref(),
            self.capture,
        );
    }
}

/// `setTimeout`/`setInterval`; dropping it stops it.
#[must_use = "the timer stops when this is dropped"]
pub struct Timer {
    id: i32,
    every: bool,
    _run: Closure<dyn Fn()>,
}

impl Timer {
    pub fn after(ms: i32, run: impl FnOnce() + 'static) -> Self {
        Self::after_boxed(ms, Box::new(run))
    }

    fn after_boxed(ms: i32, run: Box<dyn FnOnce()>) -> Self {
        let run = Cell::new(Some(run));
        let run = Closure::<dyn Fn()>::new(move || {
            if let Some(run) = run.take() {
                rx::batch(run);
            }
        });
        let id = window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(run.as_ref().unchecked_ref(), ms)
            .unwrap_or(0);
        Self { id, every: false, _run: run }
    }

    pub fn every(ms: i32, run: impl Fn() + 'static) -> Self {
        Self::every_boxed(ms, Box::new(run))
    }

    fn every_boxed(ms: i32, run: Box<dyn Fn()>) -> Self {
        let run = Closure::<dyn Fn()>::new(move || rx::batch(&run));
        let id = window()
            .set_interval_with_callback_and_timeout_and_arguments_0(run.as_ref().unchecked_ref(), ms)
            .unwrap_or(0);
        Self { id, every: true, _run: run }
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        if self.every {
            window().clear_interval_with_handle(self.id);
        } else {
            window().clear_timeout_with_handle(self.id);
        }
    }
}

/// Runs once after `ms`, whatever happens to the caller.
pub fn set_timeout(ms: i32, run: impl FnOnce() + 'static) {
    let run = Closure::once_into_js(move || rx::batch(run));
    let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(run.unchecked_ref(), ms);
}

/// `await new Promise((done) => setTimeout(done, ms))`
pub async fn sleep(ms: i32) {
    let done = js_sys::Promise::new(&mut |done, _| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, ms);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(done).await;
}

pub fn queue_microtask(run: impl FnOnce() + 'static) {
    let run = Closure::once_into_js(move || rx::batch(run));
    window().queue_microtask(run.unchecked_ref());
}

/// Runs once in the next frame, whatever happens to the caller.
pub fn next_frame(run: impl FnOnce() + 'static) {
    let run = Closure::once_into_js(move |_: f64| rx::batch(run));
    let _ = window().request_animation_frame(run.unchecked_ref());
}

/// `requestAnimationFrame`, once ([`Frame::next`]) or until dropped ([`Frame::each`]).
#[must_use = "the frame is called off when this is dropped"]
pub struct Frame {
    id: Rc<Cell<i32>>,
    /// The closure holds itself while it asks for the next frame.
    run: Rc<RefCell<Option<Closure<dyn Fn(f64)>>>>,
}

impl Frame {
    pub fn next(run: impl FnOnce(f64) + 'static) -> Self {
        let run = Cell::new(Some(run));
        Self::start(move |time| {
            if let Some(run) = run.take() {
                run(time);
            }
            false
        })
    }

    /// Calls `run` with the time of each frame until it answers false.
    pub fn each(run: impl Fn(f64) -> bool + 'static) -> Self {
        Self::start(run)
    }

    fn start(run: impl Fn(f64) -> bool + 'static) -> Self {
        let id = Rc::new(Cell::new(0));
        let kept: Rc<RefCell<Option<Closure<dyn Fn(f64)>>>> = Rc::default();
        let (next_id, again) = (id.clone(), Rc::downgrade(&kept));
        let closure = Closure::<dyn Fn(f64)>::new(move |time| {
            next_id.set(0);
            if rx::batch(|| run(time)) {
                if let Some(kept) = again.upgrade() {
                    if let Some(closure) = &*kept.borrow() {
                        next_id.set(ask(closure));
                    }
                }
            }
        });
        id.set(ask(&closure));
        *kept.borrow_mut() = Some(closure);
        Self { id, run: kept }
    }
}

fn ask(closure: &Closure<dyn Fn(f64)>) -> i32 {
    window().request_animation_frame(closure.as_ref().unchecked_ref()).unwrap_or(0)
}

impl Drop for Frame {
    fn drop(&mut self) {
        if self.id.get() != 0 {
            let _ = window().cancel_animation_frame(self.id.get());
        }
        // Dropped from inside its own call: the closure must outlive the call.
        if let Some(closure) = self.run.borrow_mut().take() {
            let closure = Cell::new(Some(closure));
            set_timeout(0, move || drop(closure.take()));
        }
    }
}

macro_rules! watch {
    ($(#[$meta:meta])* $name:ident, $observer:ident, $entry:ident) => {
        $(#[$meta])*
        #[must_use = "watching ends when this is dropped"]
        pub struct $name {
            observer: web_sys::$observer,
            _run: Closure<dyn Fn(js_sys::Array)>,
        }
        impl Drop for $name {
            fn drop(&mut self) {
                self.observer.disconnect();
            }
        }
        impl $name {
            fn closure(run: impl Fn(Vec<web_sys::$entry>) + 'static) -> Closure<dyn Fn(js_sys::Array)> {
                Closure::new(move |entries: js_sys::Array| {
                    let entries = entries.iter().map(|entry| entry.unchecked_into()).collect();
                    rx::batch(|| run(entries));
                })
            }
            pub fn observer(&self) -> &web_sys::$observer {
                &self.observer
            }
        }
    };
}

watch!(
    /// `ResizeObserver`. As there, `run` is called once at the start for each element.
    ResizeWatch, ResizeObserver, ResizeObserverEntry
);
watch!(
    /// `IntersectionObserver`.
    IntersectionWatch, IntersectionObserver, IntersectionObserverEntry
);
watch!(
    /// `MutationObserver`.
    MutationWatch, MutationObserver, MutationRecord
);

impl ResizeWatch {
    pub fn new(elements: &[&web_sys::Element], run: impl Fn(Vec<web_sys::ResizeObserverEntry>) + 'static) -> Self {
        let run = Self::closure(run);
        let observer = web_sys::ResizeObserver::new(run.as_ref().unchecked_ref()).expect("the browser has it");
        elements.iter().for_each(|element| observer.observe(element));
        Self { observer, _run: run }
    }
}
impl IntersectionWatch {
    pub fn new(
        elements: &[&web_sys::Element],
        options: &web_sys::IntersectionObserverInit,
        run: impl Fn(Vec<web_sys::IntersectionObserverEntry>) + 'static,
    ) -> Self {
        let run = Self::closure(run);
        let observer = web_sys::IntersectionObserver::new_with_options(run.as_ref().unchecked_ref(), options)
            .expect("the browser has it");
        elements.iter().for_each(|element| observer.observe(element));
        Self { observer, _run: run }
    }
}
impl MutationWatch {
    pub fn new(
        node: &web_sys::Node,
        options: &web_sys::MutationObserverInit,
        run: impl Fn(Vec<web_sys::MutationRecord>) + 'static,
    ) -> Self {
        let run = Self::closure(run);
        let observer = web_sys::MutationObserver::new(run.as_ref().unchecked_ref()).expect("the browser has it");
        let _ = observer.observe_with_options(node, options);
        Self { observer, _run: run }
    }
}
