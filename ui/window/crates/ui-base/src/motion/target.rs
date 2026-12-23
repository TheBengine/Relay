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

impl Val {
    /// `parseFloat`; 0 for text without a number.
    pub(crate) fn number(&self) -> f64 {
        match self {
            Val::Num(number) => *number,
            Val::Text(text) => super::value::leading_number(text),
            Val::Frames(_) => 0.0,
        }
    }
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

type Made = Rc<dyn Fn(f64) -> Target>;
#[derive(Clone)]
enum Variant {
    Fixed(Target),
    /// Worked out from `custom`.
    Of(Made),
}
impl PartialEq for Variant {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Variant::Fixed(a), Variant::Fixed(b)) => a == b,
            (Variant::Of(a), Variant::Of(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// Named targets: `Variants::new([("up", target! {...}), ("down", target! {...})])`.
/// One that depends on `custom`: `.with("enter", |direction| target! { "x" => 24.0 * direction })`;
/// `custom` is an attribute of the element, and for those that leave one of `AnimatePresence`.
#[derive(Clone, Default, PartialEq)]
pub struct Variants(Rc<Vec<(Str, Variant)>>);
impl Variants {
    pub fn new<N: Into<Str>>(all: impl IntoIterator<Item = (N, Target)>) -> Self {
        Self(Rc::new(all.into_iter().map(|(name, target)| (name.into(), Variant::Fixed(target))).collect()))
    }
    pub fn with(mut self, name: impl Into<Str>, make: impl Fn(f64) -> Target + 'static) -> Self {
        Rc::make_mut(&mut self.0).push((name.into(), Variant::Of(Rc::new(make))));
        self
    }
    pub fn get(&self, name: &str, custom: f64) -> Option<Target> {
        self.0.iter().find(|(known, _)| known == name).map(|(_, variant)| match variant {
            Variant::Fixed(target) => target.clone(),
            Variant::Of(make) => make(custom),
        })
    }
}

impl From<&Variants> for Variants {
    fn from(all: &Variants) -> Self {
        all.clone()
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
/// One value of a style that the element keeps as a moving value.
pub(crate) enum Styled<'a> {
    Fixed(&'a Val),
    Moving(&'a MotionValue),
}
impl<'a> Styled<'a> {
    pub(crate) fn val(&self) -> Val {
        match self {
            Styled::Fixed(value) => (*value).clone(),
            Styled::Moving(value) => value.val(),
        }
    }
    pub(crate) fn moving(&self) -> Option<&'a MotionValue> {
        match self {
            Styled::Fixed(_) => None,
            Styled::Moving(value) => Some(value),
        }
    }
    pub(crate) fn is_same(&self, other: &Styled) -> bool {
        match (self, other) {
            (Styled::Fixed(a), Styled::Fixed(b)) => a == b,
            (Styled::Moving(a), Styled::Moving(b)) => a == b,
            _ => false,
        }
    }
}

impl MotionStyle {
    /// Motion values, and parts of the transform.
    pub(crate) fn values(&self) -> Vec<(Str, Styled<'_>)> {
        let fixed = self.fixed.iter().filter(|(name, _)| super::css::is_transform(name) || name.starts_with("origin"));
        let fixed = fixed.map(|(name, value)| (name.clone(), Styled::Fixed(value)));
        fixed.chain(self.moving.iter().map(|(name, value)| (name.clone(), Styled::Moving(value)))).collect()
    }
    /// What is ordinary CSS.
    pub(crate) fn as_style(&self) -> Style {
        let plain = self.fixed.iter().filter(|(name, _)| !super::css::is_transform(name) && !name.starts_with("origin"));
        plain.fold(self.plain.clone(), |style, (name, value)| style.with(super::css::kebab(name), super::css::text(name, value)))
    }
    pub(crate) fn get(&self, name: &str) -> Option<Val> {
        let fixed = self.fixed.iter().find(|(known, _)| known == name).map(|(_, value)| value.clone());
        fixed.or_else(|| {
            let text = self.plain.get(&super::css::kebab(name))?;
            Some(text.parse().map_or_else(|_| Val::Text(text.clone()), Val::Num))
        })
    }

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
