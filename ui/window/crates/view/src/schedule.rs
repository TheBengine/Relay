// SPDX-License-Identifier: AGPL-3.0-or-later

//! When components render again and when their effects run.

use crate::{dom, events};
use crate::instance::Instance;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use wasm_bindgen::prelude::*;

/// An effect that waits: which component, which hook; or an element and [`REFS`].
pub(crate) type Waiting = (Weak<Instance>, usize);
pub(crate) const REFS: usize = usize::MAX;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum When {
    Insertion,
    Layout,
    Passive,
}

#[derive(Default)]
struct Schedule {
    dirty: RefCell<Vec<Weak<Instance>>>,
    insertion: RefCell<Vec<Waiting>>,
    layout: RefCell<Vec<Waiting>>,
    passive: RefCell<Vec<Waiting>>,
    asked: Cell<bool>,
    /// Asked for while the browser told of a key or a click, outside of our own handlers.
    asked_by_input: Cell<bool>,
    asked_passive: Cell<bool>,
    flushing: Cell<bool>,
    /// The page is being changed; events that causes are not for anyone.
    changing: Cell<bool>,
}

type Watcher = Rc<dyn Fn()>;
thread_local! {
    static BEFORE: RefCell<Vec<Watcher>> = RefCell::default();
    static SCHEDULE: Schedule = Schedule::default();
    static FLUSH: Closure<dyn FnMut(JsValue)> = Closure::new(|_| {
        SCHEDULE.with(|s| s.asked.set(false));
        // As in React, whose effects then do not wait for the next picture either.
        if SCHEDULE.with(|s| s.asked_by_input.replace(false)) {
            flush_with_effects();
        } else {
            flush();
        }
    });
    static GONE: RefCell<Vec<Vec<Rc<Instance>>>> = const { RefCell::new(Vec::new()) };
    static ASKED_TO_CLEAR: Cell<bool> = const { Cell::new(false) };
    static CLEAR: Closure<dyn Fn()> = Closure::new(|| {
        ASKED_TO_CLEAR.with(|asked| asked.set(false));
        drop(GONE.take());
    });
    static PASSIVE: Closure<dyn Fn()> = Closure::new(|| {
        SCHEDULE.with(|s| s.asked_passive.set(false));
        flush_with_effects();
    });
}

/// Runs `run` each time just before components change the page: the last moment to read where
/// things are, as `getSnapshotBeforeUpdate`. For good; it must be cheap.
pub fn before_changes(run: impl Fn() + 'static) {
    BEFORE.with(|before| before.borrow_mut().push(Rc::new(run)));
}

pub(crate) fn events_on() -> bool {
    SCHEDULE.with(|s| !s.changing.get())
}

pub(crate) fn mark_dirty(instance: Weak<Instance>) {
    SCHEDULE.with(|s| {
        s.dirty.borrow_mut().push(instance);
        if !s.flushing.get() && !s.asked.replace(true) {
            s.asked_by_input.set(dom::window().event().dyn_ref::<web_sys::Event>().is_some_and(|event| events::is_discrete(&event.type_())));
            FLUSH.with(|flush| {
                let _ = js_sys::Promise::resolve(&JsValue::UNDEFINED).then(flush);
            });
        }
    });
}

pub(crate) fn wait_insertion(waiting: Vec<Waiting>) {
    SCHEDULE.with(|s| s.insertion.borrow_mut().extend(waiting));
}

pub(crate) fn wait_layout(waiting: Vec<Waiting>) {
    SCHEDULE.with(|s| s.layout.borrow_mut().extend(waiting));
}

pub(crate) fn wait_passive(waiting: Vec<Waiting>) {
    SCHEDULE.with(|s| {
        s.passive.borrow_mut().extend(waiting);
        if !s.asked_passive.replace(true) {
            PASSIVE.with(|passive| dom::soon(passive.as_ref().unchecked_ref()));
        }
    });
}

/// What was taken off the page is freed when the browser has nothing else to do: many small pieces, which would hold up
/// the picture that comes in its place. Their effects have ended and their hooks are free already.
pub(crate) fn drop_later(gone: Vec<Rc<Instance>>) {
    if gone.is_empty() {
        return;
    }
    GONE.with_borrow_mut(|all| all.push(gone));
    if !ASKED_TO_CLEAR.with(|asked| asked.replace(true)) {
        CLEAR.with(|clear| dom::when_idle(clear.as_ref().unchecked_ref()));
    }
}

/// Runs `f` and has its changes on the page when it returns.
pub fn flush_sync<R>(f: impl FnOnce() -> R) -> R {
    let result = rx::batch(f);
    flush();
    result
}

/// Changes the page inside `f`; keeps focus and selection where they were.
pub(crate) fn change_page(f: impl FnOnce()) {
    let outer = SCHEDULE.with(|s| s.changing.replace(true));
    if outer {
        f();
        return;
    }
    let active = dom::document().active_element();
    let selection = active.as_ref().map(dom::selection_of);
    rx::batch(f);
    if let Some(active) = active {
        if dom::document().active_element().as_ref() != Some(&active) {
            dom::refocus(&active, &selection.unwrap_or(JsValue::UNDEFINED));
        }
    }
    SCHEDULE.with(|s| s.changing.set(false));
}

/// Renders everything that is behind, then runs layout effects, until nothing is behind.
pub fn flush() {
    if SCHEDULE.with(|s| s.flushing.replace(true)) {
        return;
    }
    // A root was just drawn: its refs and layout effects come before any ordinary effect of it.
    run_layout();
    let mut rounds = 0;
    // Rendering itself asked for more (a context changed): still the same change of the page.
    let mut goes_on = false;
    loop {
        let mut dirty: Vec<Rc<Instance>> =
            SCHEDULE.with(|s| s.dirty.take()).iter().filter_map(Weak::upgrade).filter(|i| i.is_dirty()).collect();
        if dirty.is_empty() && SCHEDULE.with(|s| s.insertion.borrow().is_empty() && s.layout.borrow().is_empty()) {
            break;
        }
        rounds += 1;
        assert!(rounds < 100, "components keep changing each other while rendering: {}", names(&dirty));
        if !dirty.is_empty() {
            // As in React, effects of the last picture run before the next one is made, also
            // when a layout effect asked for it.
            run_passive();
            if !goes_on {
                let before = BEFORE.with(|before| before.borrow().clone());
                before.iter().for_each(|run| run());
            }
        }
        dirty.sort_by_key(|instance| instance.depth());
        change_page(|| {
            for instance in &dirty {
                if instance.is_dirty() {
                    instance.render_again();
                }
            }
        });
        goes_on = SCHEDULE.with(|s| !s.dirty.borrow().is_empty());
        run_layout();
    }
    SCHEDULE.with(|s| s.flushing.set(false));
}

fn names(dirty: &[Rc<Instance>]) -> String {
    dirty.iter().map(|instance| instance.name()).collect::<Vec<_>>().join(", ")
}

fn run_layout() {
    let (insertion, layout) = SCHEDULE.with(|s| (s.insertion.take(), s.layout.take()));
    rx::batch(|| {
        run_effects(&insertion);
        run_effects(&layout);
    });
}

fn run_passive() {
    let passive = SCHEDULE.with(|s| s.passive.take());
    rx::batch(|| run_effects(&passive));
}

fn run_effects(waiting: &[Waiting]) {
    let waiting: Vec<(Rc<Instance>, usize)> =
        waiting.iter().filter_map(|(instance, hook)| Some((instance.upgrade()?, *hook))).collect();
    for (instance, hook) in waiting.iter().filter(|(_, hook)| *hook != REFS) {
        instance.clean_effect(*hook);
    }
    for (instance, hook) in &waiting {
        if *hook == REFS {
            instance.attach_refs();
        } else {
            instance.run_effect(*hook);
        }
    }
}

/// [`flush`], then the ordinary effects and what they changed.
pub fn flush_with_effects() {
    if SCHEDULE.with(|s| s.flushing.get()) {
        return;
    }
    flush();
    let mut rounds = 0;
    while SCHEDULE.with(|s| !s.passive.borrow().is_empty()) {
        rounds += 1;
        assert!(rounds < 100, "effects keep starting each other");
        run_passive();
        flush();
    }
}
