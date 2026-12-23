// SPDX-License-Identifier: AGPL-3.0-or-later
// After motion-dom/src/projection and framer-motion/src/motion/features/layout

//! `layout`: when an element stands elsewhere after rendering it is shown where it was and glides
//! to its new place. Sizes are changed by scale; what is inside is stretched with it.

use super::css;
use super::element::{Layout, Motion};
use super::frame::{self, now};
use super::presence::Registered;
use super::solve::{eases_of, Way};
use super::transition::{Ease, Kind, Parts, Transition};
use super::visual::Moving;
use super::Val;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use view::prelude::*;

/// From, to.
type Side = (f64, f64);
type Sides = [Side; 2];

#[derive(Default)]
pub(crate) struct Projection {
    /// It has rendered since the last look at the page.
    rendered: Cell<bool>,
    is_known: Cell<bool>,
    /// Where it was seen before the page changed, and how fast its four edges went.
    before: Cell<Option<(Sides, Option<[f64; 4]>)>>,
    /// Where it goes now.
    goal: Cell<Option<Sides>>,
    place: Cell<Option<Sides>>,
    glide: RefCell<Option<Rc<Glide>>>,
    /// How it differs now from where it stands: distance and size, sideways and down.
    shift: Cell<Option<[Shift; 2]>>,
    registered: RefCell<Option<Registered>>,
}

#[derive(Clone, Copy, PartialEq)]
struct Shift {
    by: f64,
    scale: f64,
}
const NONE: Shift = Shift { by: 0.0, scale: 1.0 };
impl Shift {
    fn between(place: Side, shown: Side) -> Self {
        let near = |value: f64, still: f64, off: f64| if value.is_nan() || (value - still).abs() <= off { still } else { value };
        Self {
            by: near((shown.0 + shown.1 - place.0 - place.1) / 2.0, 0.0, 0.01),
            scale: near((shown.1 - shown.0) / (place.1 - place.0), 1.0, 0.0001),
        }
    }
    fn edges(self, place: Side) -> [f64; 2] {
        let middle = (place.0 + place.1) / 2.0;
        [place.0, place.1].map(|edge| (edge - middle) * (self.scale - 1.0) + self.by)
    }
}

struct Glide {
    start: f64,
    delay: f64,
    way: Way,
    from: [Shift; 2],
    edges: [f64; 4],
    /// When it was moving already each edge goes on at its own speed.
    springs: Option<Vec<Way>>,
}
impl Glide {
    /// 0 to 1, and whether it is there.
    fn part(&self, time: f64) -> (f64, bool) {
        let at = |way: &Way| {
            let done = way.as_spring().map_or(time >= way.total, |spring| spring.at(time.max(0.0)).1);
            (way.at(time).number(), done)
        };
        let (value, done) = at(&self.way);
        (value / 1000.0, done && self.springs.iter().flatten().all(|spring| at(spring).1))
    }
    fn edges(&self, time: f64) -> [f64; 4] {
        let mut edges = self.edges;
        let part = self.part(time).0;
        for (n, edge) in edges.iter_mut().enumerate() {
            *edge = match self.springs.as_ref().and_then(|springs| springs.get(n)) {
                Some(spring) => spring.at(time).number(),
                None => *edge * (1.0 - part),
            };
        }
        edges
    }
    fn shift(&self, time: f64, place: Sides) -> [Shift; 2] {
        if self.springs.is_none() {
            let part = self.part(time).0;
            return self.from.map(|from| Shift { by: from.by * (1.0 - part), scale: from.scale + (1.0 - from.scale) * part });
        }
        let [a, b, c, d] = self.edges(time);
        let one = |(from, to): Side, low: f64, high: f64| {
            let (length, middle) = (to - from, (from + to) / 2.0);
            let scale = if length == 0.0 { 1.0 } else { ((length + high - low) / length).max(0.0) };
            Shift { by: from + low - (middle + (from - middle) * scale), scale }
        };
        [one(place[0], a, b), one(place[1], c, d)]
    }
    fn speeds(&self, time: f64) -> Option<[f64; 4]> {
        const STEP: f64 = 1.0;
        if time < STEP {
            return None;
        }
        let (now, then) = (self.edges(time), self.edges(time - STEP));
        let mut speeds = now;
        speeds.iter_mut().zip(then).for_each(|(speed, then)| *speed = (*speed - then) / STEP * 1000.0);
        speeds.iter().any(|speed| *speed != 0.0).then_some(speeds)
    }
}

// ---- all of them ----

#[derive(Default)]
struct All {
    nodes: RefCell<Vec<Weak<Moving>>>,
    asked: Cell<bool>,
    has_begun: Cell<bool>,
    /// The window has just become wider or narrower: nothing glides until this time.
    blocked: Cell<f64>,
    has_moved: Cell<bool>,
    width: Cell<f64>,
}
thread_local! {
    static ALL: All = All::default();
}

fn nodes() -> Vec<Rc<Moving>> {
    ALL.with(|all| {
        if all.nodes.borrow().is_empty() {
            return Vec::new();
        }
        all.nodes.borrow_mut().retain(|node| node.upgrade().is_some_and(|moving| moving.element.borrow().is_some()));
        all.nodes.borrow().iter().filter_map(Weak::upgrade).collect()
    })
}
fn width() -> f64 {
    dom::window().inner_width().ok().and_then(|width| width.as_f64()).unwrap_or(0.0)
}

fn begin() {
    if ALL.with(|all| all.has_begun.replace(true)) {
        return;
    }
    ALL.with(|all| all.width.set(width()));
    view::before_changes(|| {
        if ALL.with(|all| all.nodes.borrow().is_empty() || now() < all.blocked.get()) {
            return;
        }
        for moving in nodes() {
            if !moving.projection.rendered.get() {
                let seen = moving.projection.seen(&moving);
                moving.projection.before.set(seen);
            }
        }
    });
    Listener::new(&dom::window(), "resize", |_: web::Event| {
        let width = width();
        let was_moved = ALL.with(|all| {
            if all.width.replace(width) == width {
                return false;
            }
            all.blocked.set(now() + 250.0);
            all.has_moved.replace(false)
        });
        if was_moved {
            nodes().iter().for_each(|moving| moving.arrive());
        }
    })
    .forever();
}

/// After the page has changed and all layout effects have run.
fn look() {
    let is_blocked = ALL.with(|all| {
        all.asked.set(false);
        now() < all.blocked.replace(0.0)
    });
    let rendered: Vec<Rc<Moving>> = nodes().into_iter().filter(|moving| moving.projection.rendered.replace(false)).collect();
    // First all are written, then all are read: one layout for all of them.
    let written: Vec<Option<String>> = rendered.iter().map(|moving| moving.without_transform()).collect();
    let boxes: Vec<Option<Sides>> = rendered.iter().map(|moving| moving.sides()).collect();
    for (moving, was) in rendered.iter().zip(written) {
        if let Some(was) = was {
            moving.set_property("transform", &was);
        }
    }
    for (moving, place) in rendered.iter().zip(boxes) {
        let before = moving.projection.before.take();
        moving.projection.place.set(place);
        match (place, before) {
            _ if is_blocked => moving.arrive(),
            (Some(place), Some(before)) => moving.moved(place, before),
            _ => {}
        }
        moving.projection.let_go();
    }
}

impl Projection {
    /// It is shown elsewhere than where it stands: the transform is written here.
    pub(crate) fn is_projecting(&self) -> bool {
        self.shift.get().is_some()
    }
    pub(crate) fn end(&self) {
        self.shift.set(None);
        let (glide, registered) = (self.glide.take(), self.registered.take());
        drop((glide, registered));
    }
    /// It may leave the page as far as this is concerned.
    fn let_go(&self) {
        if self.glide.borrow().is_none() {
            let registered = self.registered.borrow();
            if let Some(registered) = registered.as_ref() {
                registered.done();
            }
        }
    }

    /// Where it is seen now, without the part of the transform that is its own.
    fn seen(&self, moving: &Moving) -> Option<(Sides, Option<[f64; 4]>)> {
        let mut sides = moving.sides()?;
        for (side, axis) in sides.iter_mut().zip(["X", "Y"]) {
            let (by, scale) = moving.own(axis);
            let (middle, half) = ((side.0 + side.1) / 2.0 - by, (side.1 - side.0) / 2.0 / scale);
            *side = (middle - half, middle + half);
        }
        if sides.iter().any(|(from, to)| !from.is_finite() || !to.is_finite()) {
            return None;
        }
        let glide = self.glide.borrow().clone();
        Some((sides, glide.and_then(|glide| glide.speeds(now() - glide.start - glide.delay))))
    }

    pub(crate) fn write(&self, moving: &Moving) {
        let [x, y] = self.shift.get().unwrap_or([NONE; 2]);
        let ((own_x, scale_x), (own_y, scale_y)) = (moving.own("X"), moving.own("Y"));
        let mut parts = Vec::new();
        let (by_x, by_y) = (x.by + own_x, y.by + own_y);
        if by_x != 0.0 || by_y != 0.0 {
            parts.push(format!("translate({by_x}px, {by_y}px)"));
        }
        for name in css::TRANSFORMS {
            let is_ours = matches!(name, "x" | "y" | "translateX" | "translateY" | "scale" | "scaleX" | "scaleY");
            if let Some(value) = moving.current(name).filter(|value| !is_ours && !css::is_at_rest(name, value)) {
                parts.push(css::function(name, &value));
            }
        }
        let (scale_x, scale_y) = (x.scale * scale_x, y.scale * scale_y);
        if scale_x != 1.0 || scale_y != 1.0 {
            parts.push(format!("scale({scale_x}, {scale_y})"));
        }
        let text = if parts.is_empty() { "none".to_owned() } else { parts.join(" ") };
        moving.set_property("will-change", if parts.is_empty() || self.glide.borrow().is_none() { "" } else { "transform" });
        moving.set_property("transform", &text);
    }
}

impl Moving {
    /// Its own movement and scale along one axis.
    fn own(&self, axis: &str) -> (f64, f64) {
        let read = |name: &str, rest: f64| self.current(name).map_or(rest, |value| value.number());
        let (by, scale) = if axis == "X" { ("x", "scaleX") } else { ("y", "scaleY") };
        (read(by, 0.0), read("scale", 1.0) * read(scale, 1.0))
    }

    /// Where the page has it. When something around it is scaled itself, in the measure of that.
    fn sides(&self) -> Option<Sides> {
        let element = self.element()?;
        let rect = element.get_bounding_client_rect();
        let mut sides = [(rect.left(), rect.right()), (rect.top(), rect.bottom())];
        if rect.width() == 0.0 && rect.height() == 0.0 {
            return None;
        }
        let parent = element.parent_element()?.dyn_into::<HtmlElement>().ok()?;
        let mut around = Some(parent.clone());
        let is_scaled = std::iter::from_fn(|| {
            let one = around.take()?;
            around = one.parent_element().and_then(|parent| parent.dyn_into::<HtmlElement>().ok());
            Some(one)
        })
        .any(|one| one.style().get_property_value("transform").is_ok_and(|text| text.contains("scale")));
        if is_scaled {
            let outer = parent.get_bounding_client_rect();
            let real = [f64::from(parent.offset_width()), f64::from(parent.offset_height())];
            let shown = [(outer.left(), outer.width()), (outer.top(), outer.height())];
            for ((side, (from, shown)), real) in sides.iter_mut().zip(shown).zip(real) {
                let scale = if real > 0.0 && shown > 0.0 { shown / real } else { 1.0 };
                *side = ((side.0 - from) / scale, (side.1 - from) / scale);
            }
        }
        Some(sides)
    }

    /// Takes the transform away for a moment, and gives back what was written.
    fn without_transform(self: &Rc<Self>) -> Option<String> {
        let has_own = self.own("X") != (0.0, 1.0) || self.own("Y") != (0.0, 1.0);
        if !has_own && !self.projection.is_projecting() {
            return None;
        }
        self.group.demote(self);
        let was = self.element()?.style().get_property_value("transform").ok()?;
        self.set_property("transform", "none");
        Some(was)
    }

    /// It rendered: `before` is where it was seen last, `place` where it stands.
    fn moved(self: &Rc<Self>, place: Sides, (mut before, speeds): (Sides, Option<[f64; 4]>)) {
        let motion = self.motion.borrow().clone();
        if motion.layout == Layout::Position {
            for (before, place) in before.iter_mut().zip(place) {
                before.1 = before.0 + place.1 - place.0;
            }
        }
        let is_running = self.projection.glide.borrow().is_some();
        let from = [Shift::between(place[0], before[0]), Shift::between(place[1], before[1])];
        if from == [NONE; 2] {
            return self.arrive();
        }
        let near = |a: Side, b: Side| a.0.round() == b.0.round() && a.1.round() == b.1.round();
        let is_same = self.projection.goal.replace(Some(place)).is_some_and(|goal| near(goal[0], place[0]) && near(goal[1], place[1]));
        if is_same && is_running {
            return;
        }
        let options = match &motion.transition {
            Some(transition) => transition.for_value("layout"),
            None => Transition::tween(0.45).ease(Ease::Bezier(0.4, 0.0, 0.1, 1.0)),
        };
        self.glide(place, from, speeds, &options.0);
    }

    fn glide(self: &Rc<Self>, place: Sides, from: [Shift; 2], speeds: Option<[f64; 4]>, options: &Parts) {
        let is_spring = options.kind == Some(Kind::Spring);
        if options.duration == Some(0.0) && !is_spring && options.delay == 0.0 {
            return self.arrive();
        }
        ALL.with(|all| all.has_moved.set(true));
        let ([a, b], [c, d]) = (from[0].edges(place[0]), from[1].edges(place[1]));
        let edges = [a, b, c, d];
        let whole = (Val::Num(0.0), Val::Num(1000.0));
        let way = if is_spring {
            Way::spring(&whole.0, &whole.1, 0.0, None, options)
        } else {
            Way::frames(&[whole.0, whole.1], None, &eases_of(options), options.duration.unwrap_or(0.3) * 1000.0, options)
        };
        let springs = speeds.filter(|_| is_spring).map(|speeds| {
            let spring = |(edge, speed): (&f64, f64)| Way::spring(&Val::Num(*edge), &Val::Num(0.0), speed, None, options);
            edges.iter().zip(speeds).map(spring).collect()
        });
        let glide = Rc::new(Glide { start: now(), delay: options.delay * 1000.0, way, from, edges, springs });
        self.projection.shift.set(Some(from));
        let old = self.projection.glide.replace(Some(glide.clone()));
        drop(old);
        self.group.demote(self);
        self.set_property("transform-origin", "50% 50% 0px");
        self.write_transform();
        self.follow(glide);
    }

    fn follow(self: &Rc<Self>, glide: Rc<Glide>) {
        let weak = Rc::downgrade(self);
        frame::update(move || {
            let Some(moving) = weak.upgrade() else { return };
            let is_current = moving.projection.glide.borrow().as_ref().is_some_and(|known| Rc::ptr_eq(known, &glide));
            let Some(place) = moving.projection.place.get().filter(|_| is_current) else { return };
            let time = now() - glide.start - glide.delay;
            if glide.part(time).1 {
                moving.arrive();
                moving.projection.let_go();
                return;
            }
            moving.projection.shift.set(Some(glide.shift(time, place)));
            moving.write_transform();
            moving.follow(glide);
        });
    }

    /// Stands where it belongs.
    fn arrive(&self) {
        let glide = self.projection.glide.take();
        if self.projection.shift.take().is_some() {
            self.projection.write(self);
        }
        drop(glide);
    }

    // ---- from the component ----

    pub(crate) fn before_render(&self, motion: &Motion) {
        if motion.layout != Layout::No {
            self.projection.rendered.set(true);
        }
    }

    pub(crate) fn after_render(self: &Rc<Self>) {
        let has_layout = self.motion.borrow().layout != Layout::No;
        if !has_layout {
            if self.projection.is_known.replace(false) {
                ALL.with(|all| all.nodes.borrow_mut().retain(|node| !node.ptr_eq(&Rc::downgrade(self))));
                self.arrive();
                self.projection.end();
            }
            return;
        }
        begin();
        if !self.projection.is_known.replace(true) {
            ALL.with(|all| all.nodes.borrow_mut().push(Rc::downgrade(self)));
        }
        let presence = self.presence.borrow().clone();
        if let Some(presence) = presence {
            presence.has_layout();
            if self.projection.registered.borrow().is_none() {
                let registered = presence.register(None);
                self.projection.registered.replace(Some(registered));
            }
        }
        if !ALL.with(|all| all.asked.replace(true)) {
            view::queue_microtask(look);
        }
    }
}
