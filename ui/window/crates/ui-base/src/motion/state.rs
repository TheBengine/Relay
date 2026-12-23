// SPDX-License-Identifier: AGPL-3.0-or-later
// After motion-dom/src/render/utils/animation-state

//! Which of `animate`, `whileHover`, `whileTap` and `exit` decides each value, and what has to
//! move when one of them changes.

use super::target::{Animate, Initial, Target};
use super::visual::Moving;
use super::Val;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::Str;

/// The later wins over the earlier.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Animate,
    Hover,
    Tap,
    Exit,
}
const FROM_THE_TOP: [Kind; 4] = [Kind::Exit, Kind::Tap, Kind::Hover, Kind::Animate];

#[derive(Default, Clone)]
struct One {
    active: bool,
    /// Decided by a stronger one, or already going there.
    protected: Vec<Str>,
    needs: Vec<Str>,
    prop: Option<Animate>,
    resolved: Vec<(Str, Val)>,
}

#[derive(Default)]
pub(crate) struct State {
    kinds: RefCell<[One; 4]>,
    mounted: Cell<bool>,
    reset: Cell<bool>,
    /// Among the first children of `<AnimatePresence initial={false}>`.
    block_first: Cell<bool>,
}

fn fresh() -> [One; 4] {
    let mut kinds: [One; 4] = Default::default();
    kinds[Kind::Animate as usize].active = true;
    kinds
}
fn has(list: &[Str], name: &Str) -> bool {
    list.contains(name)
}
fn find<'a>(list: &'a [(Str, Val)], name: &Str) -> Option<&'a Val> {
    list.iter().find(|(known, _)| known == name).map(|(_, value)| value)
}

impl State {
    pub(crate) fn new(block_first: bool) -> Self {
        Self { kinds: RefCell::new(fresh()), block_first: Cell::new(block_first), ..Self::default() }
    }

    /// Asked once for each value that is about to move.
    pub(crate) fn is_blocked(&self, kind: Kind, name: &Str) -> bool {
        let mut kinds = self.kinds.borrow_mut();
        let one = &mut kinds[kind as usize];
        let needed = has(&one.needs, name);
        one.needs.retain(|known| known != name);
        has(&one.protected, name) && !needed
    }

    pub(crate) fn set_active(&self, moving: &Rc<Moving>, kind: Kind, active: bool, done: Option<Box<dyn FnOnce()>>) {
        if std::mem::replace(&mut self.kinds.borrow_mut()[kind as usize].active, active) == active {
            if let Some(done) = done {
                view::queue_microtask(done);
            }
            return;
        }
        self.change(moving, Some(kind), done);
        self.kinds.borrow_mut().iter_mut().for_each(|one| one.protected.clear());
    }

    /// Comes back after it was gone completely: from the start.
    pub(crate) fn begin_again(&self, moving: &Rc<Moving>) {
        self.block_first.set(false);
        *self.kinds.borrow_mut() = fresh();
        self.reset.set(true);
        self.change(moving, None, None);
    }

    /// Compares with the last call and starts what has changed.
    pub(crate) fn change(&self, moving: &Rc<Moving>, changed: Option<Kind>, done: Option<Box<dyn FnOnce()>>) {
        let motion = moving.motion.borrow().clone();
        let mut kinds = self.kinds.borrow().clone();
        let mut go: Vec<(Option<Kind>, Option<Target>)> = Vec::new();
        let mut removed: Vec<Str> = Vec::new();
        let mut decided: Vec<Str> = Vec::new();
        let mut weaker_again = false;
        for kind in FROM_THE_TOP {
            let one = &mut kinds[kind as usize];
            let prop = motion.of(kind).cloned();
            let delta = (Some(kind) == changed).then_some(one.active);
            one.protected = decided.clone();
            if (!one.active && delta.is_none()) || (prop.is_none() && one.prop.is_none()) {
                continue;
            }
            if delta == Some(false) {
                weaker_again = true;
            }
            // What leaves keeps to the way it has begun.
            if kind == Kind::Exit && one.active && delta != Some(true) {
                decided.extend(one.resolved.iter().map(|(name, _)| name.clone()));
                continue;
            }
            let is_name = matches!(prop, Some(Animate::Variant(_)));
            let renamed = is_name && one.prop != prop;
            let mut moves = renamed || (is_name && (delta == Some(true) || (weaker_again && delta.is_none())));
            let target = prop.as_ref().and_then(|prop| moving.resolve(prop, Some(kind)));
            let resolved: Vec<(Str, Val)> = match &target {
                Some(target) if delta != Some(false) => target.values.to_vec(),
                _ => Vec::new(),
            };
            let before = std::mem::take(&mut one.resolved);
            let new = resolved.iter().map(|(name, _)| name).filter(|name| find(&before, name).is_none());
            for name in before.iter().map(|(name, _)| name).chain(new) {
                if has(&decided, name) {
                    continue;
                }
                let (next, last) = (find(&resolved, name), find(&before, name));
                let differs = match (next, last) {
                    (Some(a @ Val::Frames(_)), Some(b @ Val::Frames(_))) => a != b || renamed,
                    (a, b) => a != b,
                };
                if differs && next.is_none() {
                    if !has(&removed, name) {
                        removed.push(name.clone());
                    }
                } else if differs || (next.is_some() && has(&removed, name)) {
                    moves = true;
                    removed.retain(|known| known != name);
                    if !has(&one.needs, name) {
                        one.needs.push(name.clone());
                    }
                    if let Some(entry) = moving.entry(name) {
                        entry.live.set(Some(false));
                    }
                } else {
                    one.protected.push(name.clone());
                }
            }
            one.prop = prop;
            if one.active {
                decided.extend(resolved.iter().map(|(name, _)| name.clone()));
            }
            one.resolved = resolved;
            if moves {
                go.push((Some(kind), target));
            }
        }
        if !removed.is_empty() {
            go.push((None, Some(self.back(moving, &removed))));
        }
        *self.kinds.borrow_mut() = kinds;

        let first = !self.mounted.replace(true);
        let mounting = self.reset.replace(false) || first;
        let same = match (&motion.initial, &motion.animate) {
            (Some(Initial::AtRest), _) => true,
            (Some(Initial::From(Animate::Variant(a))), Some(Animate::Variant(b))) => a == b,
            (Some(Initial::From(Animate::To(a))), Some(Animate::To(b))) => Rc::ptr_eq(&a.values, &b.values),
            _ => false,
        };
        if (mounting && self.block_first.get()) || (first && same) {
            go.clear();
        }
        let left = Cell::new(go.len());
        let done = Rc::new((left, Cell::new(done)));
        if go.is_empty() {
            if let Some(done) = done.1.take() {
                view::queue_microtask(done);
            }
            return;
        }
        for (kind, target) in go {
            if let Some(told) = &motion.on_animation_start {
                told.run();
            }
            let (weak, done) = (Rc::downgrade(moving), done.clone());
            let arrived = Box::new(move || {
                if let Some(told) = weak.upgrade().and_then(|moving| moving.motion.borrow().on_animation_complete.clone()) {
                    told.run();
                }
                done.0.set(done.0.get() - 1);
                if done.0.get() == 0 {
                    if let Some(done) = done.1.take() {
                        done();
                    }
                }
            });
            moving.go(&target.unwrap_or_default(), kind, arrived);
        }
    }

    /// Where values go that no state names any more: to `initial`, the style, or where they were first.
    fn back(&self, moving: &Rc<Moving>, removed: &[Str]) -> Target {
        let motion = moving.motion.borrow().clone();
        let initial = match &motion.initial {
            Some(Initial::From(from)) => moving.resolve(from, None),
            _ => None,
        };
        let mut target = Target { transition: initial.as_ref().and_then(|initial| initial.transition.clone()), ..Target::default() };
        for name in removed {
            if let Some(entry) = moving.entry(name) {
                entry.live.set(Some(true));
            }
            let to = initial
                .as_ref()
                .and_then(|initial| initial.get(name).cloned())
                .or_else(|| motion.style.get(name))
                .or_else(|| moving.base(name));
            if let Some(to) = to {
                target = target.with(name.clone(), to);
            }
        }
        target
    }
}
