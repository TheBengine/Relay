// SPDX-License-Identifier: AGPL-3.0-or-later

use super::target::Val;
use std::cell::RefCell;
use std::rc::{Rc, Weak};
use view::prelude::*;

type Told = Rc<dyn Fn(&Val)>;

struct Inner {
    value: RefCell<Val>,
    told: RefCell<Vec<(u32, Told)>>,
    next: std::cell::Cell<u32>,
    /// What this one is worked out from, kept as long as it is.
    from: RefCell<Vec<Box<dyn std::any::Any>>>,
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
        Self(Rc::new(Inner {
            value: RefCell::new(value.into()),
            told: RefCell::default(),
            next: Default::default(),
            from: RefCell::default(),
        }))
    }
    /// The number in it; 0 for text without one.
    pub fn get(&self) -> f64 {
        match &*self.0.value.borrow() {
            Val::Num(number) => *number,
            Val::Text(text) => leading_number(text),
            Val::Frames(_) => 0.0,
        }
    }
    pub fn val(&self) -> Val {
        self.0.value.borrow().clone()
    }
    pub fn set(&self, value: impl Into<Val>) {
        let value = value.into();
        if *self.0.value.borrow() == value {
            return;
        }
        *self.0.value.borrow_mut() = value.clone();
        let told: Vec<Told> = self.0.told.borrow().iter().map(|(_, told)| told.clone()).collect();
        told.iter().for_each(|told| told(&value));
    }
    /// `value.on('change', ...)`, `useMotionValueEvent`.
    pub fn on_change(&self, told: impl Fn(&Val) + 'static) -> Following {
        let id = self.0.next.replace(self.0.next.get() + 1);
        self.0.told.borrow_mut().push((id, Rc::new(told)));
        Following(Rc::downgrade(&self.0), id)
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
