// SPDX-License-Identifier: AGPL-3.0-or-later

use super::frame::now;
use super::target::Val;
use super::track::{start, Clock, Start, Track};
use super::transition::Transition;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use view::prelude::*;

type Told = Rc<dyn Fn(&Val)>;

struct Inner {
    /// Nothing for as long as the page has not been asked.
    value: RefCell<Option<Val>>,
    told: RefCell<Vec<(u32, Told)>>,
    next: Cell<u32>,
    /// What this one is worked out from, kept as long as it is.
    from: RefCell<Vec<Box<dyn std::any::Any>>>,
    track: RefCell<Option<Rc<Track>>>,
    /// Made by an element for itself: the browser may move it unseen.
    owned: bool,
    /// When it was written last, and what it was in the frame before: its speed.
    at: Cell<f64>,
    before: RefCell<Option<(Val, f64)>>,
}

/// A value that moves without rendering anything again. Two are equal when they are the same one.
#[derive(Clone)]
pub struct MotionValue(Rc<Inner>);
impl PartialEq for MotionValue {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Tells no more when dropped.
#[must_use = "it is told no more when this is dropped"]
pub struct Following(Weak<Inner>, u32);
impl Drop for Following {
    fn drop(&mut self) {
        if let Some(inner) = self.0.upgrade() {
            inner.told.borrow_mut().retain(|(id, _)| *id != self.1);
        }
    }
}
impl view::IntoCleanup for Following {
    fn into_cleanup(self) -> Cleanup {
        Cleanup::new(move || drop(self))
    }
}

impl MotionValue {
    pub fn new(value: impl Into<Val>) -> Self {
        Self::make(Some(value.into()), false)
    }
    pub(crate) fn make(value: Option<Val>, owned: bool) -> Self {
        Self(Rc::new(Inner {
            value: RefCell::new(value),
            told: RefCell::default(),
            next: Default::default(),
            from: RefCell::default(),
            track: RefCell::default(),
            owned,
            at: Cell::new(now()),
            before: RefCell::default(),
        }))
    }
    /// The number in it; 0 for text without one.
    pub fn get(&self) -> f64 {
        self.val().number()
    }
    pub fn val(&self) -> Val {
        self.current().unwrap_or(Val::Num(0.0))
    }
    pub(crate) fn current(&self) -> Option<Val> {
        let track = self.0.track.borrow().clone();
        track.and_then(|track| track.live()).or_else(|| self.0.value.borrow().clone())
    }
    /// Without stopping what moves it, as in the source; see [`MotionValue::jump`].
    pub fn set(&self, value: impl Into<Val>) {
        let (value, now) = (value.into(), now());
        if self.0.at.get() != now {
            *self.0.before.borrow_mut() = self.0.value.borrow().clone().map(|value| (value, self.0.at.get()));
        }
        self.set_in_same_frame(value);
    }
    /// Stops what moves it and puts it there without a speed.
    pub fn jump(&self, value: impl Into<Val>) {
        self.stop();
        self.set_in_same_frame(value.into());
        *self.0.before.borrow_mut() = None;
    }
    /// Stops the movement where it is.
    pub fn stop(&self) {
        let track = self.0.track.borrow_mut().take();
        if let Some(track) = track {
            track.stop();
        }
    }
    pub fn is_animating(&self) -> bool {
        self.0.track.borrow().is_some()
    }
    /// Units per second.
    pub fn velocity(&self) -> f64 {
        const LONGEST: f64 = 30.0;
        let (before, value) = (self.0.before.borrow(), self.0.value.borrow());
        let (Some((before, then)), Some(value)) = (&*before, &*value) else { return 0.0 };
        let passed = (self.0.at.get() - then).min(LONGEST);
        if now() - self.0.at.get() > LONGEST || passed <= 0.0 {
            return 0.0;
        }
        (value.number() - before.number()) * 1000.0 / passed
    }

    pub(crate) fn is_owned(&self) -> bool {
        self.0.owned
    }
    pub(crate) fn is_older_than(&self, now: f64) -> bool {
        self.0.at.get() != now
    }
    pub(crate) fn set_track(&self, track: Option<Rc<Track>>) {
        *self.0.track.borrow_mut() = track;
    }
    pub(crate) fn track(&self) -> Option<Rc<Track>> {
        self.0.track.borrow().clone()
    }
    pub(crate) fn forget_track(&self, track: &Rc<Track>) {
        let mut mine = self.0.track.borrow_mut();
        if mine.as_ref().is_some_and(|mine| Rc::ptr_eq(mine, track)) {
            *mine = None;
        }
    }
    /// The first keyframe, read from the page: nothing has changed there.
    pub(crate) fn begin_at(&self, value: Val) {
        *self.0.value.borrow_mut() = Some(value);
        self.0.at.set(now());
    }
    pub(crate) fn jump_quietly(&self, value: Val) {
        self.begin_at(value);
        *self.0.before.borrow_mut() = None;
    }
    pub(crate) fn set_with_speed(&self, before: Val, value: Val, passed: f64) {
        self.set_in_same_frame(value);
        *self.0.before.borrow_mut() = Some((before, self.0.at.get() - passed));
    }
    pub(crate) fn set_in_same_frame(&self, value: Val) {
        self.0.at.set(now());
        if self.0.value.borrow().as_ref() == Some(&value) {
            return;
        }
        *self.0.value.borrow_mut() = Some(value.clone());
        let told: Vec<Told> = self.0.told.borrow().iter().map(|(_, told)| told.clone()).collect();
        told.iter().for_each(|told| told(&value));
    }
    /// `value.on('change', ...)`, `useMotionValueEvent`.
    pub fn on_change(&self, told: impl Fn(&Val) + 'static) -> Following {
        let id = self.0.next.replace(self.0.next.get() + 1);
        self.0.told.borrow_mut().push((id, Rc::new(told)));
        Following(Rc::downgrade(&self.0), id)
    }
    /// `useTransform(value, [0, 200], [1, 0])`: stays at the ends outside the range.
    pub fn map_range(&self, from: [f64; 2], to: [f64; 2]) -> MotionValue {
        self.map(move |value| {
            let part = if from[0] == from[1] { 1.0 } else { (value - from[0]) / (from[1] - from[0]) };
            to[0] + (to[1] - to[0]) * part.clamp(0.0, 1.0)
        })
    }
    /// One that follows this one: `useTransform(value, f)`.
    pub fn map<T: Into<Val>>(&self, f: impl Fn(f64) -> T + 'static) -> MotionValue {
        let made = MotionValue::new(f(self.get()));
        let (weak, from) = (Rc::downgrade(&made.0), self.clone());
        let following = self.on_change(move |_| {
            if let Some(made) = weak.upgrade() {
                MotionValue(made).set(f(from.get()));
            }
        });
        made.0.from.borrow_mut().push(Box::new((following, self.clone())));
        made
    }
}

pub(crate) fn leading_number(text: &str) -> f64 {
    let end = text
        .char_indices()
        .find(|(at, letter)| !(letter.is_ascii_digit() || *letter == '.' || (*at == 0 && matches!(letter, '-' | '+'))))
        .map_or(text.len(), |(at, _)| at);
    text[..end].parse().unwrap_or(0.0)
}

pub fn use_motion_value(start: impl Into<Val>) -> MotionValue {
    use_memo((), || MotionValue::new(start))
}

/// `useTransform(value, f)`. `f` is that of the first render.
pub fn use_transform<T: Into<Val>>(value: &MotionValue, f: impl Fn(f64) -> T + 'static) -> MotionValue {
    use_memo(value.clone(), || value.map(f))
}

/// `useMotionValueEvent(value, 'change', told)`: the closure of the last render is called.
pub fn use_motion_value_event(value: &MotionValue, told: impl Fn(&Val) + 'static) {
    let told = use_latest(move |value: Val| told(&value));
    use_insertion_effect(value.clone(), {
        let value = value.clone();
        move || value.on_change(move |value| told.call(value.clone()))
    });
}

/// `animate(value, to, options)`. It goes on when this is dropped; `stop` ends it.
///
/// `animate(&x, 200, Transition::spring(300.0, 20.0)).on_complete(|| ...)`; for a number that
/// belongs to no element: `animate(&MotionValue::new(0), 1, ...).on_update(|part| ...)`.
pub fn animate(value: &MotionValue, to: impl Into<Val>, transition: Transition) -> Playing {
    let told: Rc<Tell> = Rc::default();
    let (complete, update) = (told.clone(), told.clone());
    start(Start {
        clock: &Clock::new(),
        name: &Str::default(),
        value,
        to: &to.into(),
        transition: &transition.for_value("default"),
        delay: 0.0,
        owner: None,
        on_update: Some(Rc::new(move |value| {
            let told = update.update.borrow().clone();
            if let Some(told) = told {
                told(value);
            }
        })),
        done: Box::new(move || {
            complete.done.set(true);
            if let Some(told) = complete.complete.take() {
                told();
            }
        }),
    });
    Playing { value: value.clone(), track: value.track(), told }
}

#[derive(Default)]
struct Tell {
    update: RefCell<Option<Told>>,
    complete: Cell<Option<Box<dyn FnOnce()>>>,
    done: Cell<bool>,
}

/// A movement started with [`animate`].
#[derive(Clone)]
pub struct Playing {
    value: MotionValue,
    track: Option<Rc<Track>>,
    told: Rc<Tell>,
}
impl Playing {
    pub fn on_update(self, told: impl Fn(f64) + 'static) -> Self {
        *self.told.update.borrow_mut() = Some(Rc::new(move |value| told(value.number())));
        self
    }
    /// Called when it arrives, not when it is stopped.
    pub fn on_complete(self, told: impl FnOnce() + 'static) -> Self {
        self.told.complete.set(Some(Box::new(told)));
        self
    }
    pub fn stop(&self) {
        let own = self.track.as_ref().filter(|own| self.value.track().is_some_and(|track| Rc::ptr_eq(own, &track)));
        if own.is_some() {
            self.value.stop();
        }
    }
    pub fn is_done(&self) -> bool {
        self.told.done.get()
    }
}

/// `useReducedMotion()`: what the system asks for, as it was in the first render.
pub fn use_reduced_motion() -> bool {
    use_memo((), || {
        let asked = dom::window().match_media("(prefers-reduced-motion)").ok().flatten();
        asked.is_some_and(|query| query.matches())
    })
}
