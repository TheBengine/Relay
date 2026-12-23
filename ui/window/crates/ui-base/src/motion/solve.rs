// SPDX-License-Identifier: AGPL-3.0-or-later
// After motion-dom/src/animation/generators and motion-utils/src/easing

//! Where a movement is at a given time: nothing here knows of the page.

use super::mix::Mix;
use super::transition::{Ease, Parts, Repeat};
use std::f64::consts::PI;
use std::rc::Rc;

// ---- eases ----

/// A point of the curve by its x, as `cubicBezier` finds it.
pub(crate) fn bezier(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    if x1 == y1 && x2 == y2 {
        return x;
    }
    let at = |t: f64, a: f64, b: f64| t * (3.0 * (1.0 - t) * ((1.0 - t) * a + t * b) + t * t);
    let (mut low, mut high, mut t) = (0.0, 1.0, x);
    for step in 0..=40 {
        if !(t >= low && t <= high) {
            t = (low + high) / 2.0;
        }
        let off = at(t, x1, x2) - x;
        if off * off < 1e-28 || step == 40 {
            break;
        }
        if off > 0.0 {
            high = t;
        } else {
            low = t;
        }
        t -= (off * 1e-7) / (at(t + 1e-7, x1, x2) - x - off);
    }
    at(t, y1, y2)
}

fn mirror(p: f64, half: impl Fn(f64) -> f64) -> f64 {
    if p <= 0.5 {
        half(2.0 * p) / 2.0
    } else {
        (2.0 - half(2.0 * (1.0 - p))) / 2.0
    }
}

impl Ease {
    pub(crate) fn at(self, p: f64) -> f64 {
        let circ_in = |p: f64| 1.0 - p.acos().sin();
        let back_out = |p| bezier(0.33, 1.53, 0.69, 0.99, p);
        let back_in = |p: f64| 1.0 - back_out(1.0 - p);
        match self {
            Ease::Linear => p,
            Ease::EaseIn => bezier(0.42, 0.0, 1.0, 1.0, p),
            Ease::EaseOut => bezier(0.0, 0.0, 0.58, 1.0, p),
            Ease::EaseInOut => bezier(0.42, 0.0, 0.58, 1.0, p),
            Ease::CircIn => circ_in(p),
            Ease::CircOut => 1.0 - circ_in(1.0 - p),
            Ease::CircInOut => mirror(p, circ_in),
            Ease::BackIn => back_in(p),
            Ease::BackOut => back_out(p),
            Ease::BackInOut => mirror(p, back_in),
            Ease::Anticipate if p >= 1.0 => 1.0,
            Ease::Anticipate if p * 2.0 < 1.0 => 0.5 * back_in(p * 2.0),
            Ease::Anticipate => 0.5 * (2.0 - 2f64.powf(-10.0 * (p * 2.0 - 1.0))),
            Ease::Bezier(a, b, c, d) => bezier(a, b, c, d, p),
            Ease::In(power) => p.powf(power),
            Ease::Out(power) => 1.0 - (1.0 - p).powf(power),
            Ease::InOut(power) => mirror(p, |p| p.powf(power)),
        }
    }

    /// For the browser's own animations.
    pub(crate) fn css(self, duration: f64) -> String {
        match self {
            Ease::Linear => "linear".into(),
            Ease::EaseIn => "ease-in".into(),
            Ease::EaseOut => "ease-out".into(),
            Ease::EaseInOut => "ease-in-out".into(),
            Ease::Bezier(a, b, c, d) => format!("cubic-bezier({a}, {b}, {c}, {d})"),
            Ease::BackIn => "cubic-bezier(0.31, 0.01, 0.66, -0.59)".into(),
            Ease::BackOut => "cubic-bezier(0.33, 1.53, 0.69, 0.99)".into(),
            other => linear(|p| other.at(p), duration),
        }
    }
}

/// `linear(...)`: the curve in steps of 10 ms.
pub(crate) fn linear(ease: impl Fn(f64) -> f64, duration: f64) -> String {
    let points = ((duration / 10.0).round() as usize).max(2);
    let steps: Vec<String> = (0..points)
        .map(|step| ((ease(step as f64 / (points - 1) as f64) * 10000.0).round() / 10000.0).to_string())
        .collect();
    format!("linear({})", steps.join(", "))
}

// ---- spring ----

/// Goes from one number to another; times are milliseconds, speeds are per second.
#[derive(Clone, Debug)]
pub(crate) struct Spring {
    to: f64,
    delta: f64,
    velocity: f64,
    ratio: f64,
    freq: f64,
    rest_speed: f64,
    rest_delta: f64,
    /// Said by `duration` instead of physics: ends exactly then.
    lasts: Option<f64>,
    time_defined: bool,
}

const LEAST_DAMPING: f64 = 0.05;
fn ratio_of(bounce: f64) -> f64 {
    if bounce < 0.0 { 1.0 / (1.0 + bounce).max(LEAST_DAMPING) } else { (1.0 - bounce).max(LEAST_DAMPING) }
}
fn root(f: impl Fn(f64) -> f64, slope: impl Fn(f64) -> f64, guess: f64) -> f64 {
    (1..12).fold(guess, |at, _| at - f(at) / slope(at))
}
fn overdamped_scale(ratio: f64, critical: f64) -> f64 {
    if ratio <= 1.0 || ratio.is_nan() {
        return 1.0;
    }
    let r = (ratio * ratio - 1.0).sqrt();
    let (slow, fast) = (ratio - r, ratio + r);
    let target = 2.0 * r * (-critical).exp() * (1.0 + critical);
    root(
        |t| fast * (-slow * t).exp() - slow * (-fast * t).exp() - target,
        |t| (-fast * t).exp() - (-slow * t).exp(),
        critical,
    ) / critical
}
/// Stiffness, damping and duration in ms.
fn find(duration_ms: f64, bounce: f64) -> (f64, f64, f64) {
    const LEAST: f64 = 0.001;
    let ratio = ratio_of(bounce);
    let duration = (duration_ms / 1000.0).clamp(0.01, 10.0);
    let critical = if ratio < 1.0 {
        let damped = |freq: f64| freq * (1.0 - ratio * ratio).sqrt();
        let off = |freq: f64| LEAST - (freq * ratio / damped(freq)) * (-freq * ratio * duration).exp();
        root(
            off,
            |freq| {
                let e = ratio * ratio * freq * freq * duration;
                let sign = if -off(freq) + LEAST > 0.0 { -1.0 } else { 1.0 };
                sign * -e * (-freq * ratio * duration).exp() / damped(freq * freq)
            },
            5.0 / duration,
        )
    } else {
        root(
            |freq| (-freq * duration).exp() * (freq * duration + 1.0) - LEAST,
            |freq| (-freq * duration).exp() * (-freq * duration * duration),
            5.0 / duration,
        )
    };
    let freq = critical * overdamped_scale(ratio, critical * duration);
    let stiffness = freq * freq;
    (stiffness, ratio * 2.0 * stiffness.sqrt(), duration * 1000.0)
}

impl Spring {
    pub(crate) fn new(options: &Parts, from: f64, to: f64, velocity: f64) -> Self {
        let valid = |value: Option<f64>, zero: bool| {
            value.filter(|value| (*value > 0.0 || (zero && *value == 0.0)) && value.is_finite())
        };
        let given = (valid(options.stiffness, false), valid(options.damping, true), valid(options.mass, false));
        let (mut stiffness, mut damping, mass) = (given.0.unwrap_or(100.0), given.1.unwrap_or(10.0), given.2.unwrap_or(1.0));
        let time_defined = given == (None, None, None) && (options.duration.is_some() || options.bounce.is_some());
        let mut lasts = None;
        if time_defined {
            if let Some(seen) = options.visual_duration.filter(|seen| *seen != 0.0) {
                let ratio = ratio_of(options.bounce.unwrap_or(0.0));
                let root = (2.0 * PI) / (seen * 1.2) * overdamped_scale(ratio, 2.0 * PI / 1.2);
                (stiffness, damping) = (root * root, 2.0 * ratio * root);
            } else {
                let found = find(options.duration.map_or(800.0, |s| s * 1000.0), options.bounce.unwrap_or(0.3));
                (stiffness, damping, lasts) = (found.0, found.1, Some(found.2));
            }
            if !(stiffness > 0.0 && stiffness.is_finite() && damping >= 0.0 && damping.is_finite()) {
                (stiffness, damping) = (100.0, 10.0);
            }
        }
        let fine = (to - from).abs() < 5.0;
        let or = |said: Option<f64>, small, large| said.filter(|v| *v != 0.0).unwrap_or(if fine { small } else { large });
        Self {
            to,
            delta: to - from,
            velocity: if lasts.is_some() { 0.0 } else { -velocity / 1000.0 },
            ratio: damping / (2.0 * (stiffness * mass).sqrt()),
            freq: (stiffness / mass).sqrt() / 1000.0,
            rest_speed: or(options.rest_speed, 0.01, 2.0),
            rest_delta: or(options.rest_delta, 0.005, 0.5),
            lasts,
            time_defined,
        }
    }

    /// Where it is and how fast it goes (per second), before it is taken as at rest.
    fn state(&self, t: f64) -> (f64, f64) {
        let Self { to, delta, velocity, ratio, freq, .. } = *self;
        let decay = ratio * freq;
        let (at, speed) = if ratio < 1.0 {
            let angular = freq * (1.0 - ratio * ratio).sqrt();
            let a = (velocity + decay * delta) / angular;
            let (sin_part, cos_part) = (decay * a + delta * angular, decay * delta - a * angular);
            let (env, (sin, cos)) = ((-decay * t).exp(), (angular * t).sin_cos());
            (to - env * (a * sin + delta * cos), env * (sin_part * sin + cos_part * cos))
        } else if ratio == 1.0 {
            let c = velocity + freq * delta;
            let env = (-freq * t).exp();
            (to - env * (delta + c * t), env * (freq * c * t - velocity))
        } else {
            let damped = freq * (ratio * ratio - 1.0).sqrt();
            let (slow, fast) = (decay - damped, decay + damped);
            let limit = if damped < 1.0 || self.time_defined { f64::INFINITY } else { 300.0 / damped };
            let decay_at =
                |rate: f64| if t > limit { ((decay - rate) * limit - decay * t).exp() } else { (-rate * t).exp() };
            let p = (velocity + decay * delta) / damped;
            let (s, f) = ((delta + p) / 2.0, (delta - p) / 2.0);
            (to - s * decay_at(slow) - f * decay_at(fast), slow * s * decay_at(slow) + fast * f * decay_at(fast))
        };
        (at, speed * 1000.0)
    }

    /// The value, and whether it is there.
    pub(crate) fn at(&self, t: f64) -> (f64, bool) {
        let (at, speed) = self.state(t);
        let done = match self.lasts {
            Some(lasts) => t >= lasts,
            None => speed.abs() <= self.rest_speed && (self.to - at).abs() <= self.rest_delta,
        };
        (if done { self.to } else { at }, done)
    }

    pub(crate) fn duration(&self) -> f64 {
        self.lasts.unwrap_or_else(|| self.steps())
    }
    fn steps(&self) -> f64 {
        let mut t = 0.0;
        while !self.at(t).1 {
            t += 50.0;
            if t >= 20000.0 {
                return f64::INFINITY;
            }
        }
        t
    }
}

// ---- one way from start to end ----

pub(crate) enum Curve {
    /// The spring goes over these numbers; `Mix` makes the value of them.
    Spring { spring: Spring, span: Option<f64> },
    Frames { times: Vec<f64>, eases: Vec<Ease> },
}

/// A movement through its keyframes, with its repeats.
pub(crate) struct Way {
    curve: Curve,
    mixes: Vec<Mix>,
    /// Once through, in ms.
    pub once: f64,
    /// Once through and the pause after it.
    pub cycle: f64,
    pub total: f64,
    repeat: f64,
    kind: Repeat,
    pause: f64,
}

impl Way {
    pub(crate) fn frames(frames: &[super::Val], times: Option<&[f64]>, eases: &[Ease], duration: f64, options: &Parts) -> Self {
        let steps = frames.len().saturating_sub(1);
        let offsets: Vec<f64> = match times.filter(|times| times.len() == frames.len()) {
            Some(times) => times.iter().map(|time| time * duration).collect(),
            None => (0..frames.len()).map(|step| step as f64 / steps.max(1) as f64 * duration).collect(),
        };
        // One ease for all of them, or one each; a missing one is linear.
        let eases = match eases {
            [] => vec![Ease::EaseInOut; steps],
            [one] => vec![*one; steps],
            many => (0..steps).map(|step| many.get(step).copied().unwrap_or(Ease::Linear)).collect(),
        };
        let mixes = frames.windows(2).map(|pair| Mix::new(&pair[0], &pair[1])).collect();
        Self::whole(Curve::Frames { times: offsets, eases }, mixes, duration, options)
    }

    /// `span`: the size of the numbers it is worked out with, when it is not the values themselves.
    pub(crate) fn spring(from: &super::Val, to: &super::Val, velocity: f64, span: Option<f64>, options: &Parts) -> Self {
        // With a span it is made into an ease first, which knows only steps of 50 ms.
        let by_ease = span.is_some();
        let (spring, span) = match (from, to, span) {
            (super::Val::Num(from), super::Val::Num(to), None) => (Spring::new(options, *from, *to, velocity), None),
            (_, _, None) => (Spring::new(options, 0.0, 100.0, velocity), Some(100.0)),
            (_, _, Some(span)) => (Spring::new(options, 0.0, span, velocity), Some(span)),
        };
        let once = if by_ease { spring.steps().min(20000.0) } else { spring.duration() };
        Self::whole(Curve::Spring { spring, span }, vec![Mix::new(from, to)], once, options)
    }

    fn whole(curve: Curve, mixes: Vec<Mix>, once: f64, options: &Parts) -> Self {
        let pause = options.repeat_delay * 1000.0;
        let cycle = once + pause;
        Self {
            curve,
            mixes,
            once,
            cycle,
            total: if options.repeat == 0.0 { once } else { cycle * (options.repeat + 1.0) - pause },
            repeat: options.repeat,
            kind: options.repeat_type.unwrap_or(Repeat::Loop),
            pause,
        }
    }

    pub(crate) fn as_spring(&self) -> Option<&Spring> {
        match &self.curve {
            Curve::Spring { spring, .. } => Some(spring),
            Curve::Frames { .. } => None,
        }
    }
    pub(crate) fn as_frames(&self) -> Option<(&[f64], &[Ease])> {
        match &self.curve {
            Curve::Frames { times, eases } => Some((times, eases)),
            Curve::Spring { .. } => None,
        }
    }

    /// How much of the way a spring that was given a span has gone.
    pub(crate) fn spring_part(&self, t: f64) -> f64 {
        match &self.curve {
            Curve::Spring { spring, span } => spring.at(t).0 / span.unwrap_or(1.0),
            Curve::Frames { .. } => 1.0,
        }
    }

    pub(crate) fn at(&self, t: f64) -> super::Val {
        let mut t = t.max(0.0);
        let mut mirrored = false;
        if self.repeat != 0.0 && self.cycle > 0.0 {
            let progress = t.min(self.total) / self.cycle;
            let mut turn = progress.floor();
            let mut part = progress % 1.0;
            if part == 0.0 && progress >= 1.0 {
                part = 1.0;
                turn -= 1.0;
            }
            if turn % 2.0 == 1.0 {
                match self.kind {
                    Repeat::Reverse => part = 1.0 - part - self.pause / self.cycle,
                    Repeat::Mirror => mirrored = true,
                    Repeat::Loop => {}
                }
            }
            t = part.clamp(0.0, 1.0) * self.cycle;
        }
        self.once_at(t, mirrored)
    }

    fn once_at(&self, t: f64, mirrored: bool) -> super::Val {
        match &self.curve {
            Curve::Spring { spring, span } => {
                let Some(mix) = self.mixes.first() else { return super::Val::Num(0.0) };
                let value = spring.at(t).0;
                match span {
                    Some(span) => mix.at(if mirrored { 1.0 - value / span } else { value / span }),
                    None if mirrored => super::Val::Num(2.0 * spring.to - spring.delta - value),
                    None => super::Val::Num(value),
                }
            }
            Curve::Frames { times, eases } => {
                let end = times.last().copied().unwrap_or(0.0);
                let t = t.clamp(0.0, end.max(0.0));
                let last = self.mixes.len().saturating_sub(1);
                // Backwards through the same frames, but with the ease the right way round.
                let place = |t: f64| (0..last).find(|step| times.get(step + 1).is_some_and(|end| t < *end)).unwrap_or(last);
                let (step, part) = if mirrored {
                    let step = place(end - t);
                    (step, self.part(times, step, end - t))
                } else {
                    let step = place(t);
                    (step, self.part(times, step, t))
                };
                let ease = eases.get(step).copied().unwrap_or(Ease::Linear);
                let part = if mirrored { 1.0 - ease.at(1.0 - part) } else { ease.at(part) };
                self.mixes.get(step).map_or(super::Val::Num(0.0), |mix| mix.at(part))
            }
        }
    }

    fn part(&self, times: &[f64], step: usize, t: f64) -> f64 {
        match (times.get(step), times.get(step + 1)) {
            (Some(a), Some(b)) if a != b => (t - a) / (b - a),
            _ => 1.0,
        }
    }
}

/// Never changes: for what cannot be blended.
pub(crate) fn still(value: &super::Val, options: &Parts) -> Way {
    let plain = Parts { repeat: 0.0, repeat_delay: 0.0, ..options.clone() };
    Way::frames(&[value.clone(), value.clone()], None, &[], 0.0, &plain)
}

pub(crate) fn eases_of(options: &Parts) -> Rc<[Ease]> {
    options.ease.clone().unwrap_or_else(|| Rc::new([Ease::EaseOut]))
}
