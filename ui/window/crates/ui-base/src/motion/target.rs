// SPDX-License-Identifier: AGPL-3.0-or-later

use super::transition::Transition;
use super::value::MotionValue;
use std::rc::Rc;
use view::prelude::*;

/// One value of a target: `1`, `"30%"`, or several to go through (`["-100%", "333%"]`).
#[derive(Clone, PartialEq, Debug)]
pub enum Val {
    Num(f64),
    Text(Str),
    /// Goes through all of them; `None` at the start is where it is now.
    Frames(Rc<[Option<Val>]>),
}

macro_rules! numbers {
    ($($ty:ty)*) => {$( impl From<$ty> for Val { fn from(value: $ty) -> Self { Val::Num(value as f64) } } )*};
}
numbers!(f64 f32 i32 u32 usize);
impl From<&'static str> for Val {
    fn from(text: &'static str) -> Self {
        Val::Text(text.into())
    }
}
impl From<String> for Val {
    fn from(text: String) -> Self {
        Val::Text(text.into())
    }
}
impl From<Str> for Val {
    fn from(text: Str) -> Self {
        Val::Text(text)
    }
}
impl<T: Into<Val>, const N: usize> From<[T; N]> for Val {
    fn from(frames: [T; N]) -> Self {
        Val::Frames(frames.into_iter().map(|frame| Some(frame.into())).collect())
    }
}
impl<T: Into<Val>> From<Vec<T>> for Val {
    fn from(frames: Vec<T>) -> Self {
        Val::Frames(frames.into_iter().map(|frame| Some(frame.into())).collect())
    }
}

/// Where values go: `target! { "opacity" => 1, "x" => "-100%" }`. A value of `None` is left out.
/// With a transition of its own: `target! {...}.with_transition(...)`.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Target {
    pub(crate) values: Rc<Vec<(Str, Val)>>,
    pub(crate) transition: Option<Transition>,
}

impl Target {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with<V: Into<Val>>(mut self, name: impl Into<Str>, value: impl Into<Option<V>>) -> Self {
        let name = name.into();
        let list = Rc::make_mut(&mut self.values);
        list.retain(|(known, _)| *known != name);
        if let Some(value) = value.into() {
            list.push((name, value.into()));
        }
        self
    }
    pub fn with_transition(mut self, transition: Transition) -> Self {
        self.transition = Some(transition);
        self
    }
    pub fn get(&self, name: &str) -> Option<&Val> {
        self.values.iter().find(|(known, _)| known == name).map(|(_, value)| value)
    }
}

#[macro_export]
macro_rules! target {
    ($($name:expr => $value:expr),* $(,)?) => { $crate::motion::Target::new()$(.with($name, $value))* };
}

/// Named targets: `Variants::new([("up", target! {...}), ("down", target! {...})])`.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Variants(Rc<Vec<(Str, Target)>>);
impl Variants {
    pub fn new<N: Into<Str>>(all: impl IntoIterator<Item = (N, Target)>) -> Self {
        Self(Rc::new(all.into_iter().map(|(name, target)| (name.into(), target)).collect()))
    }
    pub fn get(&self, name: &str) -> Option<&Target> {
        self.0.iter().find(|(known, _)| known == name).map(|(_, target)| target)
    }
}

/// `animate`, `exit`, `whileHover`...: a target, or the name of a variant.
#[derive(Clone, PartialEq, Debug)]
pub enum Animate {
    To(Target),
    Variant(Str),
}
impl From<Target> for Animate {
    fn from(target: Target) -> Self {
        Animate::To(target)
    }
}
impl From<&Target> for Animate {
    fn from(target: &Target) -> Self {
        Animate::To(target.clone())
    }
}
impl From<&'static str> for Animate {
    fn from(name: &'static str) -> Self {
        Animate::Variant(name.into())
    }
}

/// `initial`: as [`Animate`], or `false` to begin where `animate` ends.
#[derive(Clone, PartialEq, Debug)]
pub enum Initial {
    AtRest,
    From(Animate),
}
impl From<bool> for Initial {
    /// Only `false` has a meaning, as in the source.
    fn from(_: bool) -> Self {
        Initial::AtRest
    }
}
impl<T: Into<Animate>> From<T> for Initial {
    fn from(target: T) -> Self {
        Initial::From(target.into())
    }
}

/// `style` of a moving element: ordinary CSS, and motion values that are
/// written without rendering again.
/// `MotionStyle::from(style! {...}).with("x", &x).with("scale", 0.5)`.
#[derive(Clone, Default, PartialEq)]
pub struct MotionStyle {
    pub(crate) plain: Style,
    pub(crate) fixed: Vec<(Str, Val)>,
    pub(crate) moving: Vec<(Str, MotionValue)>,
}
impl From<Style> for MotionStyle {
    fn from(plain: Style) -> Self {
        Self { plain, ..Self::default() }
    }
}
impl From<&Style> for MotionStyle {
    fn from(plain: &Style) -> Self {
        plain.clone().into()
    }
}
/// What [`MotionStyle::with`] takes: a value, or a [`MotionValue`] that keeps moving.
pub enum StylePart {
    Fixed(Val),
    Moving(MotionValue),
}
impl<T: Into<Val>> From<T> for StylePart {
    fn from(value: T) -> Self {
        StylePart::Fixed(value.into())
    }
}
impl From<&MotionValue> for StylePart {
    fn from(value: &MotionValue) -> Self {
        StylePart::Moving(value.clone())
    }
}
impl MotionStyle {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with(mut self, name: &'static str, part: impl Into<StylePart>) -> Self {
        match part.into() {
            StylePart::Fixed(value) => self.fixed.push((name.into(), value)),
            StylePart::Moving(value) => self.moving.push((name.into(), value)),
        }
        self
    }
}
