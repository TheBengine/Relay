// SPDX-License-Identifier: AGPL-3.0-or-later
// After motion-dom/src/frameloop

//! One clock and one `requestAnimationFrame` for everything that moves by script.
//! Each frame: read the page, move the values, write them. Without work no frame is asked for.

use super::track::Track;
use super::visual::Moving;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use wasm_bindgen::prelude::*;

type Job = Box<dyn FnOnce()>;

#[derive(Default)]
struct Loop {
    asked: Cell<bool>,
    /// The time of the frame that runs now.
    time: Cell<Option<f64>>,
    /// The time this task has used already.
    seen: Cell<Option<f64>>,
    measure: RefCell<Vec<Rc<Track>>>,
    update: RefCell<Vec<Job>>,
    tracks: RefCell<Vec<Rc<Track>>>,
    write: RefCell<Vec<Weak<Moving>>>,
}

thread_local! {
    static LOOP: Loop = Loop::default();
    static RUN: Closure<dyn Fn()> = Closure::new(|| rx::batch(run));
    static FORGET: Closure<dyn Fn()> = Closure::new(|| LOOP.with(|l| l.seen.set(None)));
}

/// The time in ms; the same all through one frame and one task.
pub(crate) fn now() -> f64 {
    LOOP.with(|l| {
        l.time.get().or(l.seen.get()).unwrap_or_else(|| {
            let window = view::dom::window();
            let now = window.performance().map_or(0.0, |performance| performance.now());
            l.seen.set(Some(now));
            FORGET.with(|forget| window.queue_microtask(forget.as_ref().unchecked_ref()));
            now
        })
    })
}

fn ask() {
    LOOP.with(|l| {
        if l.time.get().is_none() && !l.asked.replace(true) {
            RUN.with(|run| {
                let _ = view::dom::window().request_animation_frame(run.as_ref().unchecked_ref());
            });
        }
    });
}

/// Reads and measures what `track` starts from and goes to, before the next picture.
pub(crate) fn measure(track: Rc<Track>) {
    LOOP.with(|l| l.measure.borrow_mut().push(track));
    ask();
}
/// Runs `job` when the values of the next frame are worked out.
pub(crate) fn update(job: impl FnOnce() + 'static) {
    LOOP.with(|l| l.update.borrow_mut().push(Box::new(job)));
    ask();
}
/// Calls `track.tick` in every frame until it says that it is over.
pub(crate) fn follow(track: Rc<Track>) {
    LOOP.with(|l| {
        let mut tracks = l.tracks.borrow_mut();
        if !tracks.iter().any(|known| Rc::ptr_eq(known, &track)) {
            tracks.push(track);
        }
    });
    ask();
}
pub(crate) fn write(moving: Weak<Moving>) {
    LOOP.with(|l| l.write.borrow_mut().push(moving));
    ask();
}

/// Drops something that may be what is running right now.
pub(crate) fn drop_later(what: impl Sized + 'static) {
    view::queue_microtask(move || drop(what));
}

fn run() {
    LOOP.with(|l| {
        l.asked.set(false);
        l.seen.set(None);
        let now = now();
        l.time.set(Some(now));
        let measured = l.measure.take();
        if !measured.is_empty() {
            super::track::measure_all(measured);
        }
        l.update.take().into_iter().for_each(|job| job());
        let tracks = l.tracks.borrow().clone();
        for track in &tracks {
            if !track.tick(now) {
                l.tracks.borrow_mut().retain(|known| !Rc::ptr_eq(known, track));
            }
        }
        loop {
            let write = l.write.take();
            if write.is_empty() {
                break;
            }
            write.iter().filter_map(Weak::upgrade).for_each(|moving| moving.write_changed());
        }
        l.time.set(None);
        l.seen.set(None);
        if !(l.measure.borrow().is_empty() && l.update.borrow().is_empty() && l.tracks.borrow().is_empty()) {
            ask();
        }
    });
}
