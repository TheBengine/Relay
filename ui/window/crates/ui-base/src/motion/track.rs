// SPDX-License-Identifier: AGPL-3.0-or-later
// After motion-dom/src/animation: animate/multi-value, MultiValueAnimation, keyframes/DOMKeyframesResolver

//! One value on its way.

use super::css;
use super::frame::{self, now};
use super::mix::{can_move, nothing_like, with_unit};
use super::native::Native;
use super::solve::{eases_of, still, Way};
use super::transition::{Kind, Parts, Repeat, Transition};
use super::value::MotionValue;
use super::visual::Moving;
use super::Val;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use view::Str;

/// The time all values of one call start from.
pub(crate) struct Clock {
    start: Cell<f64>,
    fresh: Cell<bool>,
}
impl Clock {
    pub(crate) fn new() -> Rc<Self> {
        Rc::new(Self { start: Cell::new(now()), fresh: Cell::new(true) })
    }
    /// A start that was kept waiting for more than 40 ms counts from now.
    pub(crate) fn anchor(&self, now: f64) -> f64 {
        if self.fresh.replace(false) && now - self.start.get() > 40.0 {
            self.start.set(now);
        }
        self.start.get()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Phase {
    /// Its keyframes are not known yet.
    Waiting,
    Frames,
    /// An animation of the browser of its own.
    Native,
    /// Part of the element's transform, which the browser moves.
    Group,
    Over,
}

type Told = Rc<dyn Fn(&Val)>;

pub(crate) struct Track {
    pub name: Str,
    pub options: Rc<Parts>,
    pub delay: f64,
    pub clock: Rc<Clock>,
    velocity: f64,
    value: MotionValue,
    owner: Option<Weak<Moving>>,
    pub phase: Cell<Phase>,
    pub frames: RefCell<Vec<Option<Val>>>,
    /// What stands there in the end when it is not the last keyframe: `auto`.
    last: RefCell<Option<Val>>,
    pub way: RefCell<Option<Rc<Way>>>,
    native: RefCell<Option<Native>>,
    done: Cell<Option<Box<dyn FnOnce()>>>,
    pub on_update: RefCell<Option<Told>>,
}

/// What is not said is chosen by the value.
fn plan(name: &str, given: &Transition, frames: &[Option<Val>]) -> Parts {
    let mut parts = (*given.0).clone();
    if !given.is_defined() {
        let spring = |stiffness, damping| {
            let mut parts = parts.clone();
            parts.kind = Some(Kind::Spring);
            (parts.stiffness, parts.damping, parts.rest_speed) = (Some(stiffness), Some(damping), Some(10.0));
            parts
        };
        parts = if frames.len() > 2 {
            Parts { duration: Some(0.8), ..parts }
        } else if css::is_transform(name) {
            if name.starts_with("scale") {
                let to_nothing = matches!(frames.get(1), Some(Some(Val::Num(0.0))));
                spring(550.0, if to_nothing { 2.0 * 550f64.sqrt() } else { 30.0 })
            } else {
                spring(500.0, 25.0)
            }
        } else {
            let ease = super::Ease::Bezier(0.25, 0.1, 0.35, 1.0);
            Parts { duration: Some(0.3), ease: Some(Rc::new([ease])), ..parts }
        };
    }
    parts
}

fn last_of(frames: &[Option<Val>], options: &Parts, last: Option<Val>) -> Option<Val> {
    let mut known = frames.iter().flatten();
    let back = options.repeat != 0.0 && matches!(options.repeat_type, Some(Repeat::Reverse | Repeat::Mirror)) && options.repeat % 2.0 == 1.0;
    if back || known.clone().count() == 1 { known.next().cloned() } else { last.or_else(|| known.next_back().cloned()) }
}

/// Everything one value needs to start; `done` is called when it arrives, never when it is interrupted.
pub(crate) struct Start<'a> {
    pub clock: &'a Rc<Clock>,
    pub name: &'a Str,
    pub value: &'a MotionValue,
    pub to: &'a Val,
    pub transition: &'a Transition,
    pub delay: f64,
    pub owner: Option<&'a Rc<Moving>>,
    pub on_update: Option<Told>,
    pub done: Box<dyn FnOnce()>,
}

pub(crate) fn start(Start { clock, name, value, to, transition, delay, owner, on_update, done }: Start) {
    value.stop();
    let mut frames = match to {
        Val::Frames(frames) => frames.to_vec(),
        one => vec![None, Some(one.clone())],
    };
    let options = Rc::new(plan(name, transition, &frames));
    let delay = if options.delay != 0.0 { options.delay } else { delay } * 1000.0;
    if options.duration == Some(0.0) && options.repeat_delay == 0.0 && delay == 0.0 && value.current().is_some() {
        if let Some(end) = last_of(&frames, &options, None) {
            let value = value.clone();
            frame::update(move || {
                value.set(end.clone());
                if let Some(told) = &on_update {
                    told(&end);
                }
                done();
            });
            return;
        }
    }
    if frames.len() == 1 {
        frames.insert(0, None);
    }
    let track = Rc::new(Track {
        name: name.clone(),
        delay,
        clock: clock.clone(),
        velocity: options.velocity.unwrap_or_else(|| value.velocity()),
        options,
        value: value.clone(),
        owner: owner.map(Rc::downgrade),
        phase: Cell::new(Phase::Waiting),
        frames: RefCell::new(frames),
        last: RefCell::default(),
        way: RefCell::default(),
        native: RefCell::default(),
        done: Cell::new(Some(done)),
        on_update: RefCell::new(on_update),
    });
    value.set_track(Some(track.clone()));
    if track.can_read_now() {
        if track.read() {
            frame::measure(track);
        } else {
            track.begin();
        }
    } else {
        frame::measure(track);
    }
}

/// The three steps for all that start in this frame, so that the page is laid out twice at most.
pub(crate) fn measure_all(tracks: Vec<Rc<Track>>) {
    let waiting = |track: &&Rc<Track>| track.phase.get() == Phase::Waiting;
    let sized: Vec<&Rc<Track>> = tracks.iter().filter(waiting).filter(|track| track.read()).collect();
    let mut from = Vec::new();
    // What the browser shows of a transform on its way is not what was written.
    let owners = sized.iter().filter(|track| css::is_transform(&track.name)).filter_map(|track| track.moving());
    owners.for_each(|owner| owner.group.pause(&owner));
    for track in &sized {
        let start = track.measured();
        if let Some(Some(first)) = track.frames.borrow_mut().first_mut().map(Some) {
            *first = Some(start.clone());
        }
        from.push(start);
    }
    for track in &sized {
        if let (Some(owner), Some(Some(to))) = (track.moving(), track.frames.borrow().last()) {
            owner.write_as(&track.name, to);
        }
    }
    let ends: Vec<Val> = sized.iter().map(|track| track.measured()).collect();
    for ((track, start), end) in sized.iter().zip(&from).zip(ends) {
        if let Some(owner) = track.moving() {
            owner.write_as(&track.name, start);
        }
        track.value.jump_quietly(start.clone());
        let to = track.frames.borrow_mut().last_mut().and_then(|last| last.replace(end));
        track.last.borrow_mut().get_or_insert_with(|| to.unwrap_or(Val::Num(0.0)));
        track.fill_nothing();
    }
    tracks.iter().filter(waiting).for_each(|track| track.begin());
}

impl Track {
    fn moving(&self) -> Option<Rc<Moving>> {
        self.owner.as_ref()?.upgrade()
    }

    fn can_read_now(&self) -> bool {
        let has_var = |value: &Val| matches!(value, Val::Text(text) if text.contains("var(--"));
        if self.owner.is_none() {
            return true;
        }
        let frames = self.frames.borrow();
        let first = frames.first().cloned().flatten().or_else(|| self.value.current());
        first.is_some_and(|first| !has_var(&first)) && !frames.iter().flatten().any(has_var)
    }

    /// Finds the first keyframe and fills the gaps. True: the page has to be measured.
    fn read(self: &Rc<Self>) -> bool {
        let owner = self.moving();
        let mut frames = self.frames.borrow_mut();
        let end = frames.last().cloned().flatten().unwrap_or(Val::Num(0.0));
        if let Some(first @ None) = frames.first_mut() {
            let known = self.value.current();
            let read = known.clone().or_else(|| owner.as_ref().and_then(|owner| owner.read(&self.name, &end)));
            *first = Some(read.unwrap_or_else(|| end.clone()));
            if known.is_none() {
                self.value.begin_at(first.clone().unwrap_or(end));
            }
        }
        for place in 1..frames.len() {
            if frames[place].is_none() {
                frames[place] = frames[place - 1].clone();
            }
        }
        let Some(owner) = owner else { return false };
        let last_place = frames.len() - 1;
        for (place, value) in frames.iter_mut().enumerate() {
            let Some(Val::Text(text)) = value else { continue };
            if text.trim().starts_with("var(--") {
                if let Some(found) = owner.variable(text.trim()) {
                    if place == last_place {
                        *self.last.borrow_mut() = value.clone();
                    }
                    *value = Some(found);
                }
            }
        }
        drop(frames);
        self.fill_nothing();
        let mut frames = self.frames.borrow_mut();
        let [Some(from), Some(to)] = &mut frames[..] else { return false };
        if !css::is_place(&self.name) {
            return false;
        }
        let kind = |value: &Val| match value {
            Val::Num(_) => Some("px".to_owned()),
            Val::Text(text) if text == "auto" => Some("auto".to_owned()),
            Val::Text(text) => with_unit(text).map(|(_, unit)| unit.to_owned()),
            Val::Frames(_) => None,
        };
        let (a, b) = (kind(from), kind(to));
        if a != b {
            return true;
        }
        if a.as_deref() == Some("px") && !matches!((&*from, &*to), (Val::Num(_), Val::Num(_))) {
            for value in [from, to] {
                *value = Val::Num(value.number());
            }
        }
        false
    }

    /// `0` and `none` take the form of a text beside them: `0` to `50%` starts at `0%`.
    fn fill_nothing(&self) {
        let mut frames = self.frames.borrow_mut();
        let Some(like) = frames.iter().flatten().find_map(|frame| match frame {
            Val::Text(text) if !matches!(text.as_str(), "auto" | "none" | "0") && can_move(frame) => Some(text.clone()),
            _ => None,
        }) else {
            return;
        };
        for frame in frames.iter_mut() {
            let nothing = match frame {
                None => true,
                Some(Val::Num(number)) => *number == 0.0,
                Some(Val::Text(text)) => {
                    let unit = text.strip_prefix('0');
                    matches!(text.as_str(), "none" | "0")
                        || unit.is_some_and(|unit| !unit.is_empty() && !unit.contains(['.', ' ']))
                }
                Some(Val::Frames(_)) => false,
            };
            if nothing {
                *frame = Some(Val::Text(nothing_like(&self.name, &like).into()));
            }
        }
    }

    fn measured(&self) -> Val {
        self.moving().map_or(Val::Num(0.0), |owner| Val::Num(owner.measure(&self.name)))
    }

    /// The keyframes are known: works out the way and chooses who moves it.
    fn begin(self: &Rc<Self>) {
        let frames: Vec<Val> = self.frames.borrow().iter().flatten().cloned().collect();
        let (Some(first), Some(end)) = (frames.first(), frames.last()) else { return };
        let options = &*self.options;
        let spring = options.kind == Some(Kind::Spring);
        let shown = matches!(self.name.as_str(), "display" | "visibility");
        let changes = frames.iter().any(|frame| frame != first);
        let moves = shown || (self.name != "zIndex" && can_move(first) && can_move(end) && (changes || (spring && self.velocity != 0.0)));
        let owner = self.moving().filter(|_| self.value.is_owned());
        // The browser moves what it can without laying the page out again.
        let browser = moves
            && owner.is_some()
            && self.on_update.borrow().is_none()
            && options.repeat_type != Some(Repeat::Mirror)
            && options.damping != Some(0.0);
        let transform = css::is_transform(&self.name);
        let native = browser && css::is_composited(&self.name) && options.repeat_delay == 0.0;
        let way = if !moves {
            if self.delay == 0.0 {
                if let Some(end) = last_of(&self.frames.borrow(), options, self.last.borrow().clone()) {
                    self.tell(end);
                }
            }
            still(end, options)
        } else if options.duration == Some(0.0) && !spring {
            still(end, options)
        } else if spring {
            let distance = (end.number() - first.number()).abs();
            let (span, velocity) = if native {
                let delta = end.number() - first.number();
                (Some(100.0), if delta != 0.0 { self.velocity * 100.0 / delta } else { self.velocity })
            } else if browser && transform && self.velocity == 0.0 {
                (Some(if distance > 0.0 { distance } else { 100.0 }), 0.0)
            } else {
                (None, self.velocity)
            };
            Way::spring(first, end, velocity, span, options)
        } else {
            let duration = options.duration.map_or(300.0, |seconds| seconds * 1000.0);
            Way::frames(&frames, options.times.as_deref(), &eases_of(options), duration, options)
        };
        if !moves {
            *self.frames.borrow_mut() = vec![Some(end.clone()), Some(end.clone())];
        }
        let way = Rc::new(way);
        *self.way.borrow_mut() = Some(way.clone());
        match owner {
            Some(owner) if native && way.total > 0.0 && way.once.is_finite() => {
                if let Some(native) = self.start_native(&owner, &way, &frames) {
                    self.phase.set(Phase::Native);
                    *self.native.borrow_mut() = Some(native);
                    return;
                }
                self.by_frames();
            }
            Some(owner) if browser && transform && way.total > 0.0 => {
                self.phase.set(Phase::Group);
                owner.regroup();
            }
            _ => self.by_frames(),
        }
    }

    pub(crate) fn by_frames(self: &Rc<Self>) {
        self.phase.set(Phase::Frames);
        frame::follow(self.clone());
    }

    fn start_native(self: &Rc<Self>, owner: &Rc<Moving>, way: &Rc<Way>, frames: &[Val]) -> Option<Native> {
        let element = owner.element()?;
        let options = &*self.options;
        let shown: Vec<Str> = frames.iter().map(|frame| css::text(&self.name, frame)).collect();
        let eases: Vec<String> = match way.as_spring() {
            Some(_) => vec![super::solve::linear(|p| way.spring_part(p * way.once), way.once)],
            None => eases_of(options).iter().map(|ease| ease.css(way.once)).collect(),
        };
        let weak = Rc::downgrade(self);
        let times = options.times.as_deref().filter(|times| times.len() == frames.len());
        let native = Native::new(
            &element,
            &[(css::camel(&self.name), shown)],
            times,
            &eases,
            super::native::Timing {
                start: self.clock.anchor(now()),
                delay: self.delay,
                duration: way.once,
                turns: options.repeat + 1.0,
                back: options.repeat_type == Some(Repeat::Reverse),
            },
            move || {
                if let Some(track) = weak.upgrade() {
                    track.finish();
                }
            },
        )?;
        Some(native)
    }

    /// Where it is now: in ms since it began to move, below 0 while it is delayed.
    fn time(&self, now: f64) -> f64 {
        (now - self.clock.anchor(now)).round() - self.delay
    }
    pub(crate) fn starts(&self) -> f64 {
        self.clock.anchor(now()) + self.delay
    }
    pub(crate) fn ends(&self) -> f64 {
        self.starts() + self.way.borrow().as_ref().map_or(0.0, |way| way.total)
    }
    pub(crate) fn at(&self, now: f64) -> Option<Val> {
        let time = self.time(now);
        if time < 0.0 {
            return self.frames.borrow().first().cloned().flatten();
        }
        self.way.borrow().as_ref().map(|way| way.at(time))
    }
    /// The value while the browser moves it; nobody is told of that one.
    pub(crate) fn live(&self) -> Option<Val> {
        matches!(self.phase.get(), Phase::Native | Phase::Group).then(|| self.at(now())).flatten()
    }

    fn tell(&self, value: Val) {
        self.value.set(value.clone());
        let told = self.on_update.borrow().clone();
        if let Some(told) = told {
            told(&value);
        }
    }

    /// One frame; false when there is no other to come.
    pub(crate) fn tick(self: &Rc<Self>, now: f64) -> bool {
        if self.phase.get() != Phase::Frames {
            return false;
        }
        let time = self.time(now);
        let Some(way) = self.way.borrow().clone() else { return false };
        if time < 0.0 {
            // Taken out first: whoever is told may ask for the keyframes.
            let first = self.frames.borrow().first().cloned().flatten();
            if let Some(first) = first {
                self.value.set(first);
            }
            return true;
        }
        if time >= way.total {
            self.finish();
            return false;
        }
        self.tell(way.at(time));
        self.phase.get() == Phase::Frames
    }

    pub(crate) fn finish(self: &Rc<Self>) {
        let phase = self.phase.replace(Phase::Over);
        if phase == Phase::Over {
            return;
        }
        let end = last_of(&self.frames.borrow(), &self.options, self.last.borrow().clone());
        if let Some(end) = end {
            self.tell(end);
        }
        self.leave_browser(phase);
        self.value.forget_track(self);
        if let Some(done) = self.done.take() {
            done();
        }
    }

    /// Interrupted: the value stays where it is and keeps its speed.
    pub(crate) fn stop(self: &Rc<Self>) {
        let phase = self.phase.replace(Phase::Over);
        if phase == Phase::Over {
            return;
        }
        drop(self.done.take());
        let now = now();
        let here = if phase == Phase::Waiting { None } else { self.at(now) };
        match (phase, here) {
            (Phase::Native | Phase::Group, Some(here)) => {
                let before = self.at(now - 10.0).unwrap_or_else(|| here.clone());
                self.value.set_with_speed(before, here, 10.0);
            }
            (Phase::Frames, Some(here)) if self.value.is_older_than(now) => {
                self.value.set_in_same_frame(here);
            }
            _ => {}
        }
        self.leave_browser(phase);
        self.value.forget_track(self);
    }

    /// Writes the value into the style before the browser lets go of it, so that nothing jumps.
    fn leave_browser(&self, phase: Phase) {
        let Some(owner) = self.moving() else { return };
        match phase {
            Phase::Native => {
                if let Some(value) = self.value.current() {
                    owner.write_as(&self.name, &value);
                }
                if let Some(native) = self.native.take() {
                    native.cancel();
                }
            }
            Phase::Group => owner.regroup(),
            _ => {}
        }
    }
}
