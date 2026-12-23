// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/motion/AnimeElement.tsx (AnimePresence)

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use view::prelude::*;

pub(super) static PRESENCE: Context<Option<Presence>> = Context::new(|| None);

/// What an element below an `AnimePresence` knows of it.
#[derive(Clone)]
pub(super) struct Presence {
    pub enter_on_mount: bool,
    pub is_present: bool,
    key: Str,
    exits: Rc<Exits>,
}
impl PartialEq for Presence {
    fn eq(&self, other: &Self) -> bool {
        self.enter_on_mount == other.enter_on_mount
            && self.is_present == other.is_present
            && self.key == other.key
            && Rc::ptr_eq(&self.exits, &other.exits)
    }
}
impl Presence {
    /// The child stays until all that registered have ended.
    pub(super) fn register(&self) -> Leaving {
        let pending = self.exits.pending(&self.key);
        pending.set(pending.get() + 1);
        Leaving { exits: Rc::downgrade(&self.exits), key: self.key.clone(), pending, is_done: Cell::new(false) }
    }
}

type Pending = Rc<Cell<u32>>;
struct Exits {
    all: RefCell<Vec<(Str, Pending)>>,
    gone: Callback<Str>,
}
impl Exits {
    fn pending(&self, key: &Str) -> Pending {
        let mut all = self.all.borrow_mut();
        if let Some((_, known)) = all.iter().find(|(known, _)| known == key) {
            return known.clone();
        }
        let pending = Pending::default();
        all.push((key.clone(), pending.clone()));
        pending
    }
    fn is(&self, key: &Str, pending: &Pending) -> bool {
        self.all.borrow().iter().any(|(known, own)| known == key && Rc::ptr_eq(own, pending))
    }
    /// Lets the child go if nothing waits when all that runs now is over.
    fn check(self: &Rc<Self>, key: Str, pending: Pending) {
        if pending.get() != 0 {
            return;
        }
        let exits = Rc::downgrade(self);
        view::queue_microtask(move || {
            let Some(exits) = exits.upgrade() else { return };
            if pending.get() != 0 || !exits.is(&key, &pending) {
                return;
            }
            exits.all.borrow_mut().retain(|(known, _)| *known != key);
            batch(|| exits.gone.call(key));
        });
    }
}

/// One that is on its way out.
pub(super) struct Leaving {
    exits: Weak<Exits>,
    key: Str,
    pending: Pending,
    is_done: Cell<bool>,
}
impl Leaving {
    pub(super) fn done(&self) {
        let Some(exits) = self.exits.upgrade().filter(|_| !self.is_done.replace(true)) else { return };
        if exits.is(&self.key, &self.pending) {
            self.pending.set(self.pending.get().saturating_sub(1));
            exits.check(self.key.clone(), self.pending.clone());
        }
    }
}

type Item = (Str, Node);
#[derive(Default)]
struct Shown {
    present: Vec<Item>,
    leaving: Vec<Item>,
}

/// Keeps children that are no longer given until the `leave` of all `Anime...` elements in them has ended,
/// behind those that are there. `enterOnMount={false}`: those of the first render are there at once.
#[component]
pub fn AnimePresence(#[default(true)] enter_on_mount: bool, children: Node, #[rest] rest: Attrs) -> Node {
    let _ = &rest;
    let again = use_state(|| 0u32);
    let _ = again.get();
    let shown = use_ref(Shown::default);
    let has_mounted = use_ref(|| false);
    let exits = use_memo((), || {
        let gone = Callback::new(move |key: Str| {
            let is_out = shown.update(|shown| {
                let count = shown.leaving.len();
                shown.leaving.retain(|(known, _)| *known != key);
                shown.leaving.len() != count
            });
            if is_out {
                again.update(|again| *again += 1);
            }
        });
        Rc::new(Exits { all: RefCell::default(), gone })
    });

    let children = children.to_vec();
    let elements = children.into_iter().filter(|child| !matches!(child, Node::Text(_))).enumerate();
    let present: Vec<Item> = elements.map(|(n, child)| (child.key().cloned().unwrap_or_else(|| format!("__index_{n}").into()), child)).collect();
    let leaving = shown.update(|shown| {
        let is_in = |list: &[Item], key: &Str| list.iter().any(|(known, _)| known == key);
        shown.leaving.retain(|(key, _)| !is_in(&present, key));
        for (key, child) in std::mem::replace(&mut shown.present, present.clone()) {
            if !is_in(&present, &key) && !is_in(&shown.leaving, &key) {
                shown.leaving.push((key, child));
            }
        }
        shown.leaving.clone()
    });

    let keys = |items: &[Item]| items.iter().map(|(key, _)| key.clone()).collect::<Vec<_>>();
    let (here, going) = (keys(&present), keys(&leaving));
    use_layout_effect((here.clone(), going.clone()), with!((exits) move || {
        exits.all.borrow_mut().retain(|(key, _)| !here.contains(key));
        for key in going {
            let pending = exits.pending(&key);
            exits.check(key, pending);
        }
    }));
    use_layout_effect((), move || has_mounted.set(true));
    let enter_on_mount = enter_on_mount || has_mounted.get();
    let item = |is_present: bool| {
        let exits = exits.clone();
        move |(key, child): Item| {
            let presence = Presence { enter_on_mount, is_present, key: key.clone(), exits: exits.clone() };
            Node::keyed_fragment(Some(key), vec![PRESENCE.provide(Some(presence), child)])
        }
    };
    Node::fragment(present.into_iter().map(item(true)).chain(leaving.into_iter().map(item(false))).collect())
}
