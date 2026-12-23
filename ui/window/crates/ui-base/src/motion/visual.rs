// SPDX-License-Identifier: AGPL-3.0-or-later
// After motion-dom/src/render/VisualElement and animation/interfaces/visual-element-target

//! A moving element as it stands on the page: its values and what they write.

use super::css;
use super::element::Motion;
use super::frame;
use super::gestures::Gestures;
use super::group::Group;
use super::presence::{Presence, Registered};
use super::projection::Projection;
use super::state::{Kind, State};
use super::target::{Animate, Initial, MotionStyle, Target};
use super::track::{start, Clock, Start};
use super::value::{Following, MotionValue};
use super::Val;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use view::prelude::*;

pub(crate) struct Entry {
    pub name: Str,
    pub value: MotionValue,
    /// `Some(false)`: a state moves it; `Some(true)`: the style may set it again.
    pub live: Cell<Option<bool>>,
    animated: Cell<bool>,
    _following: Option<Following>,
}

/// How far an element is on its way out.
#[derive(Default, Clone)]
enum Leaving {
    #[default]
    No,
    /// Compared by identity: an exit that was called off is not reported.
    Now(Rc<()>),
    Gone,
}

pub(crate) struct Moving {
    me: Weak<Moving>,
    pub element: RefCell<Option<HtmlElement>>,
    pub motion: RefCell<Motion>,
    pub presence: RefCell<Option<Presence>>,
    entries: RefCell<Vec<Rc<Entry>>>,
    /// Values at the start: where one goes back to that no state names any more.
    first: Vec<(Str, Val)>,
    /// The same for those that were found on the page.
    read: RefCell<Vec<(Str, Val)>>,
    has_initial: bool,
    pub state: State,
    pub group: Group,
    pub gestures: Gestures,
    pub projection: Projection,
    leaving: RefCell<Leaving>,
    registered: RefCell<Option<Rc<Registered>>>,
    changed: RefCell<Vec<Str>>,
}

impl Moving {
    pub(crate) fn new(motion: &Motion, presence: Option<Presence>) -> Rc<Self> {
        let still = presence.as_ref().is_some_and(Presence::starts_at_rest) || motion.initial == Some(Initial::AtRest);
        let mut values: Vec<(Str, Val)> = Vec::new();
        for (name, part) in motion.style.values() {
            values.push((name, part.val()));
        }
        let own_opacity = values.iter().any(|(name, _)| name == "opacity");
        let from = match (&motion.initial, still) {
            (_, true) => motion.animate.as_ref(),
            (Some(Initial::From(from)), false) => Some(from),
            _ => None,
        };
        let target = from.and_then(|from| motion.resolve(from, motion.custom)).unwrap_or_default();
        for (name, value) in target.values.iter() {
            let value = match value {
                Val::Frames(frames) => {
                    let Some(one) = (if still { frames.last() } else { frames.first() }).cloned().flatten() else { continue };
                    one
                }
                one => one.clone(),
            };
            // The source starts a little above nothing, so that the browser paints the element once.
            let hidden = name == "opacity" && value == Val::Num(0.0) && !still && !own_opacity;
            values.retain(|(known, _)| known != name);
            values.push((name.clone(), if hidden { Val::Num(0.001) } else { value }));
        }
        let made = Rc::new_cyclic(|me| Self {
            me: me.clone(),
            element: RefCell::default(),
            motion: RefCell::new(motion.clone()),
            state: State::new(presence.as_ref().is_some_and(Presence::starts_at_rest)),
            presence: RefCell::new(presence),
            entries: RefCell::default(),
            first: values.clone(),
            read: RefCell::default(),
            has_initial: motion.initial.as_ref().is_some_and(|initial| *initial != Initial::AtRest),
            group: Group::default(),
            gestures: Gestures::default(),
            projection: Projection::default(),
            leaving: RefCell::default(),
            registered: RefCell::default(),
            changed: RefCell::default(),
        });
        for (name, value) in values {
            let given = motion.style.moving.iter().find(|(known, _)| *known == name).map(|(_, value)| value.clone());
            if let Some(given) = &given {
                given.set(value.clone());
            }
            made.add(&name, given.unwrap_or_else(|| MotionValue::make(Some(value), true)));
        }
        made
    }

    fn add(self: &Rc<Self>, name: &Str, value: MotionValue) -> Rc<Entry> {
        let (weak, told) = (Rc::downgrade(self), name.clone());
        let following = value.on_change(move |_| {
            if let Some(moving) = weak.upgrade() {
                moving.has_changed(&told);
            }
        });
        let entry = Rc::new(Entry {
            name: name.clone(),
            value,
            live: Cell::new(None),
            animated: Cell::new(false),
            _following: Some(following),
        });
        let old = {
            let mut entries = self.entries.borrow_mut();
            match entries.iter_mut().find(|entry| entry.name == *name) {
                Some(known) => Some(std::mem::replace(known, entry.clone())),
                None => {
                    entries.push(entry.clone());
                    None
                }
            }
        };
        drop(old);
        entry
    }

    pub(crate) fn element(&self) -> Option<HtmlElement> {
        self.element.borrow().clone()
    }
    pub(crate) fn entry(&self, name: &str) -> Option<Rc<Entry>> {
        self.entries.borrow().iter().find(|entry| entry.name == *name).cloned()
    }
    pub(crate) fn entries(&self) -> Vec<Rc<Entry>> {
        self.entries.borrow().clone()
    }
    pub(crate) fn current(&self, name: &str) -> Option<Val> {
        self.entry(name)?.value.current()
    }

    // ---- from the component ----

    /// The style of the first render. It stays the same in all later ones, so that rendering
    /// again never touches what moves.
    pub(crate) fn first_style(&self) -> Vec<(Str, Str)> {
        let mut style = Vec::new();
        let entries = self.entries();
        for entry in &entries {
            if let Some(value) = entry.value.current().filter(|_| !css::is_transform(&entry.name) && !is_origin(&entry.name)) {
                style.push((css::kebab(&entry.name), css::text(&entry.name, &value)));
            }
        }
        if entries.iter().any(|entry| css::is_transform(&entry.name)) {
            style.push(("transform".into(), css::transform(|name| self.current(name)).into()));
        }
        if entries.iter().any(|entry| is_origin(&entry.name)) {
            style.push(("transform-origin".into(), self.origin().into()));
        }
        style
    }

    pub(crate) fn update(self: &Rc<Self>, motion: &Motion, presence: Option<Presence>) {
        let old = self.motion.replace(motion.clone());
        *self.presence.borrow_mut() = presence;
        if old.style != motion.style {
            self.update_style(&old.style, &motion.style);
        }
    }
    fn update_style(self: &Rc<Self>, old: &MotionStyle, new: &MotionStyle) {
        let (before, after) = (old.values(), new.values());
        for (name, part) in &after {
            let known = before.iter().find(|(known, _)| known == name).map(|(_, part)| part);
            if known.is_some_and(|known| known.is_same(part)) {
                continue;
            }
            match (part.moving(), known.and_then(|known| known.moving())) {
                (Some(value), _) => {
                    self.add(name, value.clone());
                    self.has_changed(name);
                }
                (None, Some(_)) => {
                    self.add(name, MotionValue::make(Some(part.val()), true));
                    self.has_changed(name);
                }
                (None, None) => match self.entry(name) {
                    Some(entry) if entry.live.get() == Some(true) => entry.value.jump(part.val()),
                    Some(entry) if !entry.animated.get() => entry.value.set(part.val()),
                    Some(_) => {}
                    None => {
                        self.add(name, MotionValue::make(Some(part.val()), true));
                        self.has_changed(name);
                    }
                },
            }
        }
        for (name, _) in before.iter().filter(|(name, _)| !after.iter().any(|(known, _)| known == name)) {
            let gone = {
                let mut entries = self.entries.borrow_mut();
                let place = entries.iter().position(|entry| entry.name == *name);
                place.map(|place| entries.remove(place))
            };
            drop(gone);
            self.has_changed(name);
        }
        // A value set by the plain style while a state moves it is written over again.
        for entry in self.entries() {
            if new.plain != old.plain && new.plain.get(&css::kebab(&entry.name)).is_some() {
                self.has_changed(&entry.name);
            }
        }
    }

    pub(crate) fn unmount(&self) {
        for entry in self.entries() {
            if entry.value.is_owned() {
                entry.value.stop();
            }
        }
        let registered = self.registered.take();
        drop(registered);
        self.group.end();
        self.gestures.end();
        self.projection.end();
        *self.element.borrow_mut() = None;
    }

    /// Starts `exit` when the element is no longer wanted, and takes it back when it is wanted again.
    pub(crate) fn leave_or_return(self: &Rc<Self>) {
        let Some(presence) = self.presence.borrow().clone() else { return };
        if self.registered.borrow().is_none() {
            let registered = Rc::new(presence.register(Some(self)));
            *self.registered.borrow_mut() = Some(registered);
        }
        let leaving = self.leaving.borrow().clone();
        match (presence.is_present(), leaving) {
            (true, Leaving::No) | (false, Leaving::Now(_) | Leaving::Gone) => {}
            (true, Leaving::Now(_)) => {
                *self.leaving.borrow_mut() = Leaving::No;
                self.state.set_active(self, Kind::Exit, false, None);
            }
            (true, Leaving::Gone) => {
                *self.leaving.borrow_mut() = Leaving::No;
                let motion = self.motion.borrow().clone();
                if let Some(Initial::From(from)) = &motion.initial {
                    for (name, value) in self.resolve(from, None).unwrap_or_default().values.iter() {
                        if let Some(entry) = self.entry(name) {
                            entry.value.jump(value.clone());
                        }
                    }
                }
                self.state.begin_again(self);
            }
            (false, Leaving::No) => {
                let this = Rc::new(());
                *self.leaving.borrow_mut() = Leaving::Now(this.clone());
                let weak = Rc::downgrade(self);
                let done = Box::new(move || {
                    let Some(moving) = weak.upgrade() else { return };
                    if !matches!(&*moving.leaving.borrow(), Leaving::Now(now) if Rc::ptr_eq(now, &this)) {
                        return;
                    }
                    *moving.leaving.borrow_mut() = Leaving::Gone;
                    let registered = moving.registered.borrow().clone();
                    if let Some(registered) = registered {
                        registered.done();
                    }
                });
                self.state.set_active(self, Kind::Exit, true, Some(done));
            }
        }
    }

    // ---- moving ----

    /// Moves to `target`; `done` is called once when all its values are there, and never when one is interrupted.
    pub(crate) fn go(self: &Rc<Self>, target: &Target, kind: Option<Kind>, done: Box<dyn FnOnce()>) {
        let transition = target.transition.clone().or_else(|| self.motion.borrow().transition.clone()).unwrap_or_default();
        let clock = Clock::new();
        let (left, done) = (Rc::new(Cell::new(1usize)), Cell::new(Some(done)));
        let arrived: Rc<dyn Fn()> = Rc::new({
            let left = left.clone();
            move || {
                left.set(left.get() - 1);
                if let Some(done) = (left.get() == 0).then(|| done.take()).flatten() {
                    // As with promises: after what runs now.
                    view::queue_microtask(done);
                }
            }
        });
        for (name, to) in target.values.iter() {
            if kind.is_some_and(|kind| self.state.is_blocked(kind, name)) {
                continue;
            }
            let entry = self.entry(name).unwrap_or_else(|| self.add(name, MotionValue::make(None, true)));
            let own = transition.for_value(name);
            let there = !matches!(to, Val::Frames(_))
                && !entry.value.is_animating()
                && entry.value.current().as_ref() == Some(to)
                && own.0.velocity.unwrap_or(0.0) == 0.0;
            if there {
                continue;
            }
            entry.animated.set(true);
            left.set(left.get() + 1);
            let arrived = arrived.clone();
            start(Start {
                clock: &clock,
                name,
                value: &entry.value,
                to,
                transition: &own,
                delay: 0.0,
                owner: Some(self),
                on_update: None,
                done: Box::new(move || arrived()),
            });
        }
        arrived();
    }

    pub(crate) fn resolve(&self, animate: &Animate, kind: Option<Kind>) -> Option<Target> {
        let of_presence = (kind == Some(Kind::Exit)).then(|| self.presence.borrow().as_ref().and_then(Presence::custom)).flatten();
        let motion = self.motion.borrow().clone();
        motion.resolve(animate, of_presence.or(motion.custom))
    }

    // ---- on the page ----

    fn has_changed(self: &Rc<Self>, name: &Str) {
        if css::is_transform(name) {
            self.group.value_changed(self, name);
        }
        let first = {
            let mut changed = self.changed.borrow_mut();
            if !changed.contains(name) {
                changed.push(name.clone());
            }
            changed.len() == 1
        };
        if first {
            frame::write(Rc::downgrade(self));
        }
    }

    pub(crate) fn write_changed(&self) {
        let changed = self.changed.take();
        let mut transform = false;
        for name in &changed {
            if css::is_transform(name) {
                transform = true;
            } else if is_origin(name) {
                self.set_property("transform-origin", &self.origin());
            } else if let Some(entry) = self.entry(name) {
                // Not what the browser shows meanwhile: that comes when it is done.
                if let Some(value) = entry.value.current() {
                    self.write_as(name, &value);
                }
            }
        }
        if transform {
            self.write_transform();
        }
    }

    pub(crate) fn write_transform(&self) {
        let Some(element) = self.element() else { return };
        if self.projection.is_projecting() {
            self.projection.write(self);
            return;
        }
        let mut text = css::transform(|name| self.current(name));
        if text == "none" {
            // Keeps the layer of an element that is still on its way.
            let old = element.style().get_property_value("transform").unwrap_or_default();
            let moves = self.entries().iter().any(|entry| css::is_transform(&entry.name) && entry.value.is_animating());
            if moves && !old.is_empty() && old != "none" {
                text = "translateX(0px)".into();
                let weak = self.me.clone();
                frame::update(move || {
                    if let Some(moving) = weak.upgrade() {
                        moving.has_changed(&"x".into());
                    }
                });
            }
        }
        self.set_property("transform", &text);
    }

    fn origin(&self) -> String {
        let part = |name: &str, or: &str| match self.current(name) {
            Some(Val::Num(number)) if name != "originZ" => format!("{}%", number * 100.0),
            Some(value) => css::text(name, &value).to_string(),
            None => or.to_owned(),
        };
        format!("{} {} {}", part("originX", "50%"), part("originY", "50%"), part("originZ", "0"))
    }

    pub(crate) fn set_property(&self, name: &str, value: &str) {
        if let Some(element) = self.element() {
            let _ = element.style().set_property(name, value);
        }
    }
    /// Writes one value now.
    pub(crate) fn write_as(&self, name: &str, value: &Val) {
        if css::is_transform(name) {
            let text = css::transform(|other| if other == name { Some(value.clone()) } else { self.current(other) });
            self.set_property("transform", &text);
        } else {
            self.set_property(&css::kebab(name), &css::text(name, value));
        }
    }

    fn computed(&self) -> Option<web::CssStyleDeclaration> {
        dom::window().get_computed_style(&*self.element()?).ok().flatten()
    }

    /// What a value was before any state named it; nothing when `initial` once did and no longer does.
    pub(crate) fn base(&self, name: &str) -> Option<Val> {
        let read = self.read.borrow();
        match self.first.iter().find(|(known, _)| known == name) {
            Some(_) if self.has_initial => None,
            Some((_, value)) => Some(value.clone()),
            None => read.iter().find(|(known, _)| known == name).map(|(_, value)| value.clone()),
        }
    }

    /// The value the page shows, for one that was never given.
    pub(crate) fn read(&self, name: &Str, to: &Val) -> Option<Val> {
        let found = self.find(name, to)?;
        self.read.borrow_mut().push((name.clone(), found.clone()));
        Some(found)
    }
    fn find(&self, name: &str, to: &Val) -> Option<Val> {
        let motion = self.motion.borrow().clone();
        if let Some(own) = motion.style.get(name) {
            return Some(own);
        }
        let computed = self.computed()?;
        if css::is_transform(name) {
            let transform = computed.get_property_value("transform").unwrap_or_default();
            return Some(Val::Num(css::part_of_matrix(&transform, name)));
        }
        let text = computed.get_property_value(&css::kebab(name)).unwrap_or_default();
        let text = text.trim();
        if text.is_empty() {
            return Some(Val::Num(0.0));
        }
        if let Ok(number) = text.parse::<f64>() {
            return Some(Val::Num(number));
        }
        let read = Val::Text(text.to_owned().into());
        match to {
            Val::Text(like) if !super::mix::can_move(&read) && super::mix::can_move(to) => {
                Some(Val::Text(super::mix::nothing_like(name, like).into()))
            }
            _ => Some(read),
        }
    }

    /// `var(--name, other)` as a value.
    pub(crate) fn variable(&self, text: &str) -> Option<Val> {
        let mut text = text;
        for _ in 0..4 {
            let inside = text.strip_prefix("var(")?.strip_suffix(')')?;
            let (name, other) = inside.split_once(',').map_or((inside, None), |(name, other)| (name, Some(other.trim())));
            let found = self.computed()?.get_property_value(name.trim()).unwrap_or_default();
            let found = found.trim();
            if !found.is_empty() {
                return Some(found.parse().map_or_else(|_| Val::Text(found.to_owned().into()), Val::Num));
            }
            match other? {
                deeper if deeper.starts_with("var(--") => text = deeper,
                plain => return Some(Val::Text(plain.to_owned().into())),
            }
        }
        None
    }

    /// The size or place in px of what stands on the page now.
    pub(crate) fn measure(&self, name: &str) -> f64 {
        let Some(computed) = self.computed() else { return 0.0 };
        let read = |name: &str| computed.get_property_value(name).unwrap_or_default();
        if css::is_transform(name) {
            return css::part_of_matrix(&read("transform"), name);
        }
        let shown = read(name);
        if shown.starts_with(|letter: char| letter.is_ascii_digit() || letter == '-' || letter == '.') {
            return super::value::leading_number(&shown);
        }
        // `auto` of something that is not laid out as a box.
        let Some(element) = self.element() else { return 0.0 };
        let (size, sides) = match name {
            "width" => (element.get_bounding_client_rect().width(), ["padding-left", "padding-right"]),
            "height" => (element.get_bounding_client_rect().height(), ["padding-top", "padding-bottom"]),
            _ => return 0.0,
        };
        if read("box-sizing") == "border-box" {
            return size;
        }
        size - sides.iter().map(|side| super::value::leading_number(&read(side))).sum::<f64>()
    }
}

fn is_origin(name: &str) -> bool {
    matches!(name, "originX" | "originY" | "originZ")
}
