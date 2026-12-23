// SPDX-License-Identifier: AGPL-3.0-or-later
// After animejs/src/animation, core and easings/spring

//! `animate` of animejs, as far as the window uses it.

use super::frame;
use super::mix::{with_unit, Mix};
use super::transition::{Ease, Kind, Parts, Transition};
use super::{css, Target, Val};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;

/// Moves the values of `to` from where they are, or from the first to the second of two:
/// `anime(&surface, &target! { "opacity" => [0, 1], "translateY" => [8, 0] }, &Transition::tween(0.2))`.
///
/// Names are those of animejs: `translateX`, `scale`, `rotate`..., else CSS. Without an ease it is
/// `Ease::Out(3.0)`, which is also what `Ease::EaseOut` means here; without a duration 0.2 s.
pub fn anime(element: &web::Element, to: &Target, how: &Transition) -> Anime {
    Anime::start(element.unchecked_ref::<HtmlElement>().clone(), to, how)
}

/// A movement on its way. Letting go of it does not stop it.
#[derive(Clone)]
pub struct Anime(Rc<Run>);

struct Run {
    element: HtmlElement,
    tweens: Vec<Tween>,
    /// The functions of the inline transform.
    parts: RefCell<Vec<(Str, Str)>>,
    start: f64,
    delay: f64,
    total: f64,
    is_done: Cell<bool>,
    is_cancelled: Cell<bool>,
    on_complete: RefCell<Option<Box<dyn FnOnce()>>>,
}

struct Tween {
    name: Str,
    is_part: bool,
    way: Way,
    ease: Curve,
    delay: f64,
    duration: f64,
    /// What stood in the element's own style.
    was: Option<Str>,
}
enum Way {
    Number { from: f64, to: f64, unit: Str },
    Other(Mix),
}

// ---- time ----

enum Curve {
    Ease(Ease),
    Spring(Spring),
}
impl Curve {
    fn at(&self, p: f64) -> f64 {
        match self {
            _ if p <= 0.0 => 0.0,
            _ if p >= 1.0 => 1.0,
            Curve::Ease(ease) => ease.at(p),
            Curve::Spring(spring) => spring.at(p * spring.settles),
        }
    }
}

struct Spring {
    w0: f64,
    zeta: f64,
    wd: f64,
    b: f64,
    /// Seconds.
    settles: f64,
}
impl Spring {
    fn new(how: &Parts) -> Self {
        const STEP: f64 = 0.02;
        let physical = how.stiffness.is_some() || how.damping.is_some();
        let (stiffness, damping) = match how.duration.filter(|_| !physical) {
            // Half of the bounce, as is its default.
            Some(seconds) => {
                let seconds = seconds.clamp(0.01, 10.0);
                let turn = std::f64::consts::TAU / seconds;
                (thousandth(turn * turn), thousandth((turn).min(300.0)))
            }
            None => (how.stiffness.unwrap_or(100.0), how.damping.unwrap_or(10.0)),
        };
        let w0 = stiffness.max(1e-7).sqrt().min(1000.0);
        let zeta = damping / (2.0 * stiffness.max(1e-7).sqrt());
        let (wd, b) = if zeta == 1.0 {
            (0.0, w0)
        } else {
            let wd = w0 * (1.0 - zeta * zeta).abs().sqrt();
            (wd, zeta * w0 / wd)
        };
        let mut spring = Self { w0, zeta, wd, b, settles: 0.0 };
        let (mut time, mut rests) = (0.0, 0);
        for _ in 0..=3000 {
            rests = if (1.0 - spring.at(time)).abs() < 0.0005 { rests + 1 } else { 0 };
            spring.settles = time;
            time += STEP;
            if rests > 10 {
                break;
            }
        }
        spring
    }
    fn at(&self, t: f64) -> f64 {
        let Self { w0, zeta, wd, b, .. } = *self;
        let away = if zeta < 1.0 {
            (-t * zeta * w0).exp() * ((wd * t).cos() + b * (wd * t).sin())
        } else if zeta == 1.0 {
            (1.0 + b * t) * (-t * w0).exp()
        } else {
            ((1.0 + b) * ((wd - zeta * w0) * t).exp() + (1.0 - b) * ((-zeta * w0 - wd) * t).exp()) / 2.0
        };
        1.0 - away
    }
}
fn thousandth(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

fn timing(how: &Transition) -> (Curve, f64, f64) {
    let parts = &how.0;
    let delay = parts.delay * 1000.0;
    if parts.kind == Some(Kind::Spring) || parts.stiffness.is_some() || parts.damping.is_some() {
        let spring = Spring::new(parts);
        let duration = (spring.settles * 1000.0).round();
        return (Curve::Spring(spring), delay, duration);
    }
    let ease = match parts.ease.as_ref().and_then(|eases| eases.first().copied()) {
        None | Some(Ease::EaseOut) => Ease::Out(3.0),
        Some(Ease::EaseIn) => Ease::In(3.0),
        Some(Ease::EaseInOut) => Ease::InOut(3.0),
        Some(other) => other,
    };
    (Curve::Ease(ease), delay, parts.duration.unwrap_or(0.2) * 1000.0)
}

// ---- values ----

pub(super) const TRANSFORMS: [&str; 8] = ["translateX", "translateY", "scale", "scaleX", "scaleY", "rotate", "rotateX", "rotateY"];

/// The functions of an inline transform by name; `translate(a, b)` is two of them.
fn read_parts(transform: &str) -> Vec<(Str, Str)> {
    let mut all: Vec<(Str, Str)> = Vec::new();
    let mut put = |name: String, value: &str| {
        all.retain(|(known, _)| known.as_ref() as &str != name);
        all.push((name.into(), value.trim().to_owned().into()));
    };
    let mut rest = transform.trim();
    while let Some((name, after)) = rest.split_once('(') {
        let (mut depth, mut end) = (1, after.len());
        let mut cuts = vec![0];
        for (at, letter) in after.char_indices() {
            match letter {
                '(' => depth += 1,
                ')' => depth -= 1,
                ',' if depth == 1 => cuts.push(at + 1),
                _ => {}
            }
            if depth == 0 {
                end = at;
                break;
            }
        }
        cuts.push(end + 1);
        let arguments: Vec<&str> = cuts.windows(2).filter_map(|cut| after.get(*cut.first()?..cut.last()?.checked_sub(1)?)).collect();
        match name.trim() {
            "translate" | "translate3d" | "scale" | "scale3d" if arguments.len() > 1 => {
                let name = name.trim().trim_end_matches("3d");
                arguments.iter().zip(["X", "Y", "Z"]).for_each(|(value, axis)| put(format!("{name}{axis}"), value));
            }
            "translate" => put("translateX".into(), after.get(..end).unwrap_or_default()),
            name => put(name.to_owned(), after.get(..end).unwrap_or_default()),
        }
        rest = after.get(end + 1..).unwrap_or_default().trim_start();
    }
    all
}
fn write_parts(parts: &[(Str, Str)]) -> String {
    const ORDER: [&str; 17] = [
        "perspective", "translateX", "translateY", "translateZ", "rotate", "rotateX", "rotateY", "rotateZ", "rotate3d", "scale",
        "scaleX", "scaleY", "scaleZ", "skew", "skewX", "skewY", "matrix",
    ];
    let place = |name: &str| ORDER.iter().position(|known| *known == name).unwrap_or(ORDER.len());
    let mut parts: Vec<&(Str, Str)> = parts.iter().collect();
    parts.sort_by_key(|(name, _)| place(name));
    parts.iter().map(|(name, value)| format!("{name}({value})")).collect::<Vec<_>>().join(" ")
}

fn computed(element: &HtmlElement, name: &str) -> Str {
    let style = view::dom::window().get_computed_style(element).ok().flatten();
    style.and_then(|style| style.get_property_value(name).ok()).unwrap_or_default().trim().to_owned().into()
}
/// What the element's own style says, else what is computed.
fn read_style(element: &HtmlElement, name: &str) -> (Str, Option<Str>) {
    let own: Str = element.style().get_property_value(name).unwrap_or_default().into();
    let own = Some(own).filter(|own| !own.is_empty());
    let is_word = |text: &str| text != "auto" && text.bytes().all(|byte| byte.is_ascii_alphabetic());
    let value = own.clone().filter(|own| !is_word(own)).unwrap_or_else(|| computed(element, name));
    (if &*value == "auto" { "0".into() } else { value }, own)
}

/// How many `to` are one `from`, measured in the place of the element.
fn unit_factor(element: &HtmlElement, from: &str, to: &str) -> f64 {
    let turn = |unit: &str| match unit {
        "deg" => Some(1.0),
        "rad" => Some(180.0 / std::f64::consts::PI),
        "turn" => Some(360.0),
        _ => None,
    };
    if let (Some(from), Some(to)) = (turn(from), turn(to)) {
        return from / to;
    }
    let measure = || {
        let copy: HtmlElement = element.clone_node().ok()?.unchecked_into();
        let parent = element.parent_node().filter(|parent| parent.node_type() != web::Node::DOCUMENT_NODE);
        let parent = parent.unwrap_or_else(|| view::dom::body().into());
        parent.append_child(&copy).ok()?;
        let style = copy.style();
        style.set_css_text(&format!("{}display:block;padding:0;border:0;min-width:0;max-width:none;flex:none;", style.css_text()));
        let width = |unit: &str| {
            let _ = style.set_property("width", &format!("100{unit}"));
            match copy.offset_width() {
                0 => 100.0,
                width => f64::from(width),
            }
        };
        let factor = width(from) / width(to);
        let _ = parent.remove_child(&copy);
        Some(factor)
    };
    measure().unwrap_or(1.0)
}

/// A number with its unit, or neither.
fn split(value: &Val) -> Option<(f64, Str)> {
    match value {
        Val::Num(number) => Some((*number, Str::default())),
        Val::Text(text) => with_unit(text).map(|(number, unit)| (number, unit.to_owned().into())),
        Val::Frames(_) => None,
    }
}

impl Way {
    fn new(element: &HtmlElement, from: Option<Val>, to: &Val, now: Str) -> Self {
        let resolved = |value: &Val| match value {
            Val::Text(text) if text.starts_with("var(") => {
                let (name, other) = text.trim_start_matches("var(").trim_end_matches(')').split_once(',').unwrap_or((text.trim_start_matches("var(").trim_end_matches(')'), ""));
                let found = computed(element, name.trim());
                Val::Text(if found.is_empty() { other.trim().to_owned().into() } else { found })
            }
            other => other.clone(),
        };
        let is_given = from.is_some();
        let from = resolved(&from.unwrap_or(Val::Text(now.clone())));
        let to = resolved(to);
        match (split(&from), split(&to)) {
            (Some((from, mut unit)), Some((mut to, wanted))) => {
                if is_given && unit.is_empty() {
                    unit = split(&Val::Text(now)).map(|(_, unit)| unit).unwrap_or_default();
                }
                let mut from = from;
                if unit.is_empty() || (wanted.is_empty() && !unit.is_empty()) {
                    unit = if unit.is_empty() { wanted } else { unit };
                } else if unit != wanted {
                    from *= unit_factor(element, &unit, &wanted);
                    unit = wanted;
                }
                to += 0.0;
                Way::Number { from, to, unit }
            }
            _ => Way::Other(Mix::new(&from, &to)),
        }
    }
    fn at(&self, p: f64) -> Str {
        match self {
            Way::Number { from, to, unit } => {
                let value = from + (to - from) * p;
                let value = if p == 0.0 || p == 1.0 { value } else { (value * 10_000.0).round() / 10_000.0 };
                format!("{}{unit}", value + 0.0).into()
            }
            Way::Other(mix) => match mix.at(p) {
                Val::Text(text) => text,
                other => format!("{}", other.number()).into(),
            },
        }
    }
}

// ---- the movement ----

impl Anime {
    fn start(element: HtmlElement, to: &Target, how: &Transition) -> Self {
        let parts = read_parts(&element.style().get_property_value("transform").unwrap_or_default());
        let tweens: Vec<Tween> = to
            .values
            .iter()
            .map(|(name, value)| {
                let is_part = TRANSFORMS.contains(&&**name);
                let name = if is_part { name.clone() } else { css::kebab(name) };
                let (now, was) = if is_part {
                    let own = parts.iter().find(|(known, _)| *known == name).map(|(_, value)| value.clone());
                    let rest = if name.starts_with("scale") { "1" } else if name.starts_with("rotate") { "0deg" } else { "0px" };
                    (own.clone().unwrap_or_else(|| rest.into()), own)
                } else {
                    read_style(&element, &name)
                };
                let (from, to) = match value {
                    Val::Frames(frames) => {
                        (frames.first().cloned().flatten(), frames.last().cloned().flatten().unwrap_or(Val::Num(0.0)))
                    }
                    value => (None, value.clone()),
                };
                let own = how.0.of.iter().rev().find(|(known, _)| css::kebab(known) == css::kebab(&name)).map(|(_, own)| own);
                let (ease, delay, duration) = timing(own.unwrap_or(how));
                Tween { way: Way::new(&element, from, &to, now), name, is_part, ease, delay, duration, was }
            })
            .collect();
        let delay = tweens.iter().map(|tween| tween.delay).reduce(f64::min).unwrap_or(0.0);
        let total = tweens.iter().map(|tween| tween.delay + tween.duration).fold(0.0, f64::max);
        let run = Rc::new(Run {
            element,
            tweens,
            parts: RefCell::new(parts),
            // It begins a little ahead, as there.
            start: frame::now() - 12.0,
            delay,
            total,
            is_done: Cell::new(false),
            is_cancelled: Cell::new(false),
            on_complete: RefCell::default(),
        });
        if total <= 0.0 {
            run.write(0.0);
            run.is_done.set(true);
        } else {
            run.clone().follow();
        }
        Self(run)
    }

    /// Called once when all has arrived; at once if it has already.
    pub fn on_complete(self, told: impl FnOnce() + 'static) -> Self {
        if self.0.is_done.get() && !self.0.is_cancelled.get() {
            told();
        } else {
            *self.0.on_complete.borrow_mut() = Some(Box::new(told));
        }
        self
    }
    pub fn is_done(&self) -> bool {
        self.0.is_done.get()
    }
    /// Stays where it is; nobody is told.
    pub fn cancel(&self) {
        self.0.is_cancelled.set(true);
        let told = self.0.on_complete.take();
        drop(told);
    }
    /// Takes away what it has written: the element's style is as it was before.
    pub fn revert(&self) {
        self.cancel();
        let run = &self.0;
        let style = run.element.style();
        for tween in &run.tweens {
            if tween.is_part {
                run.put(&tween.name, tween.was.clone());
                continue;
            }
            let _ = match &tween.was {
                Some(was) => style.set_property(&tween.name, was),
                None => style.remove_property(&tween.name).map(drop),
            };
        }
        if run.tweens.iter().any(|tween| tween.is_part) {
            run.write_transform();
        }
        if run.element.get_attribute("style").is_some_and(|style| style.is_empty()) {
            let _ = run.element.remove_attribute("style");
        }
    }
}

impl Run {
    fn follow(self: Rc<Self>) {
        frame::update(move || self.tick());
    }
    fn tick(self: Rc<Self>) {
        if self.is_cancelled.get() {
            return;
        }
        let time = frame::now() - self.start;
        if time > self.delay {
            self.write(time);
        }
        if time < self.total {
            return self.follow();
        }
        self.is_done.set(true);
        let told = self.on_complete.take();
        if let Some(told) = told {
            told();
        }
    }
    fn put(&self, name: &Str, value: Option<Str>) {
        let mut parts = self.parts.borrow_mut();
        let place = parts.iter().position(|(known, _)| known == name);
        match (place.and_then(|place| parts.get_mut(place)), value) {
            (Some(part), Some(value)) => part.1 = value,
            (None, Some(value)) => parts.push((name.clone(), value)),
            (_, None) => parts.retain(|(known, _)| known != name),
        }
    }
    fn write_transform(&self) {
        let _ = self.element.style().set_property("transform", &write_parts(&self.parts.borrow()));
    }
    fn write(&self, time: f64) {
        let style = self.element.style();
        let mut has_parts = false;
        for tween in &self.tweens {
            let since = time - tween.delay;
            let p = if tween.duration <= 0.0 { f64::from(since >= 0.0) } else { (since / tween.duration).clamp(0.0, 1.0) };
            let value = tween.way.at(tween.ease.at(p));
            if tween.is_part {
                self.put(&tween.name, Some(value));
                has_parts = true;
            } else {
                let _ = style.set_property(&tween.name, &value);
            }
        }
        if has_parts {
            self.write_transform();
        }
    }
}
