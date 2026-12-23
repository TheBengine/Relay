// SPDX-License-Identifier: AGPL-3.0-or-later

use std::rc::Rc;
use view::Str;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ease {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    CircIn,
    CircOut,
    CircInOut,
    BackIn,
    BackOut,
    BackInOut,
    Anticipate,
    Bezier(f64, f64, f64, f64),
    /// Powers, as animejs writes them: `in(3)`, `out(3)`, `inOut(3)`.
    In(f64),
    Out(f64),
    InOut(f64),
}
impl From<[f64; 4]> for Ease {
    fn from([a, b, c, d]: [f64; 4]) -> Self {
        Ease::Bezier(a, b, c, d)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Repeat {
    Loop,
    Reverse,
    Mirror,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kind {
    Tween,
    Spring,
}

/// How to get there. Times are seconds, as in framer-motion. What is not said
/// is chosen per value, as there: a spring for `x`, `scale` and the like, 0.3 s for the rest.
///
/// `Transition::tween(0.2).ease(Ease::EaseOut)`, `Transition::spring(400.0, 30.0).mass(0.8)`,
/// `Transition::new().of("opacity", Transition::tween(0.1))`.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Transition(pub(crate) Rc<Parts>);

#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Parts {
    pub kind: Option<Kind>,
    pub duration: Option<f64>,
    pub delay: f64,
    /// One for the whole way, or one for each step between keyframes.
    pub ease: Option<Rc<[Ease]>>,
    pub times: Option<Rc<[f64]>>,
    pub stiffness: Option<f64>,
    pub damping: Option<f64>,
    pub mass: Option<f64>,
    pub bounce: Option<f64>,
    pub visual_duration: Option<f64>,
    pub velocity: Option<f64>,
    pub rest_speed: Option<f64>,
    pub rest_delta: Option<f64>,
    /// `f64::INFINITY` for ever.
    pub repeat: f64,
    pub repeat_type: Option<Repeat>,
    pub repeat_delay: f64,
    pub of: Vec<(Str, Transition)>,
}

macro_rules! setters {
    ($($(#[$doc:meta])* $name:ident: $ty:ty => $field:ident = $value:expr;)*) => {$(
        $(#[$doc])*
        pub fn $name(mut self, $name: $ty) -> Self {
            Rc::make_mut(&mut self.0).$field = $value;
            self
        }
    )*};
}

impl Transition {
    pub fn new() -> Self {
        Self::default()
    }
    /// `{duration: seconds}`.
    pub fn tween(seconds: f64) -> Self {
        Self::default().duration(seconds)
    }
    /// `{type: 'spring', stiffness, damping}`.
    pub fn spring(stiffness: f64, damping: f64) -> Self {
        Self::default().any_spring().stiffness(stiffness).damping(damping)
    }
    /// `{duration: 0}`.
    pub fn none() -> Self {
        Self::tween(0.0)
    }
    /// `{type: 'spring'}` without more.
    pub fn any_spring(mut self) -> Self {
        Rc::make_mut(&mut self.0).kind = Some(Kind::Spring);
        self
    }
    /// `{type: 'tween'}` without more.
    pub fn any_tween(mut self) -> Self {
        Rc::make_mut(&mut self.0).kind = Some(Kind::Tween);
        self
    }
    setters! {
        duration: f64 => duration = Some(duration);
        delay: f64 => delay = delay;
        ease: impl Into<Ease> => ease = Some(Rc::new([ease.into()]));
        /// One for each step between keyframes.
        eases: Vec<Ease> => ease = Some(eases.into());
        /// When each keyframe is reached, 0 to 1.
        times: Vec<f64> => times = Some(times.into());
        stiffness: f64 => stiffness = Some(stiffness);
        damping: f64 => damping = Some(damping);
        mass: f64 => mass = Some(mass);
        bounce: f64 => bounce = Some(bounce);
        visual_duration: f64 => visual_duration = Some(visual_duration);
        velocity: f64 => velocity = Some(velocity);
        rest_speed: f64 => rest_speed = Some(rest_speed);
        rest_delta: f64 => rest_delta = Some(rest_delta);
        repeat: f64 => repeat = repeat;
        repeat_type: Repeat => repeat_type = Some(repeat_type);
        repeat_delay: f64 => repeat_delay = repeat_delay;
    }
    /// Whether anything but waiting and repeating is said.
    pub(crate) fn is_defined(&self) -> bool {
        let plain = Parts { delay: 0.0, repeat: 0.0, repeat_type: None, repeat_delay: 0.0, ..(*self.0).clone() };
        plain != Parts::default()
    }
    /// The part of this that is for the value `name`.
    pub(crate) fn for_value(&self, name: &str) -> Transition {
        let find = |wanted: &str| self.0.of.iter().rev().find(|(known, _)| known == wanted).map(|(_, own)| own.clone());
        find(name).or_else(|| find("default")).unwrap_or_else(|| self.clone())
    }
    /// Another way for one value: `{opacity: {duration: 0.1}}`; `"default"` for those not named.
    pub fn of(mut self, name: &'static str, transition: Transition) -> Self {
        Rc::make_mut(&mut self.0).of.push((name.into(), transition));
        self
    }
}
