// SPDX-License-Identifier: AGPL-3.0-or-later
// After framer-motion/src/components/AnimatePresence

use super::visual::Moving;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PresenceMode {
    /// What comes and what goes are there together.
    #[default]
    Sync,
    /// The new one comes when the old one is gone.
    Wait,
}

/// Whether the child of an `AnimatePresence` that this stands in is still wanted.
#[derive(Clone)]
pub(crate) struct Presence(Rc<Inner>);
struct Inner {
    child: Rc<Child>,
    at_rest: bool,
    is_present: bool,
    custom: Option<f64>,
}
impl PartialEq for Presence {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Lives as long as the child. It goes when all that registered in it are done.
#[derive(Default)]
struct Child {
    waits_for: RefCell<Vec<(u32, bool)>>,
    next: Cell<u32>,
    top: RefCell<Weak<Moving>>,
    is_present: Cell<bool>,
    gone: RefCell<Option<Callback>>,
    /// One of those inside glides to its place, so all look again when a neighbour comes or goes.
    has_layout: Cell<bool>,
    renders: Cell<u32>,
}
impl Child {
    fn gone(&self) {
        let gone = self.gone.borrow().clone();
        if let Some(gone) = gone.filter(|_| !self.is_present.get()) {
            gone.run();
        }
    }
}

pub(crate) static PRESENCE: Context<Option<Presence>> = Context::new(|| None);

/// Counts for the presence for as long as it is kept.
pub(crate) struct Registered {
    child: Rc<Child>,
    id: u32,
}
impl Registered {
    pub(crate) fn done(&self) {
        let all = {
            let mut list = self.child.waits_for.borrow_mut();
            if let Some((_, done)) = list.iter_mut().find(|(id, _)| *id == self.id) {
                *done = true;
            }
            list.iter().all(|(_, done)| *done)
        };
        if all {
            self.child.gone();
        }
    }
}
impl Drop for Registered {
    fn drop(&mut self) {
        let empty = {
            let mut list = self.child.waits_for.borrow_mut();
            list.retain(|(id, _)| *id != self.id);
            list.is_empty()
        };
        if empty {
            self.child.gone();
        }
    }
}

impl Presence {
    pub(crate) fn is_present(&self) -> bool {
        self.0.is_present
    }
    pub(crate) fn starts_at_rest(&self) -> bool {
        self.0.at_rest
    }
    pub(crate) fn custom(&self) -> Option<f64> {
        self.0.custom
    }
    pub(crate) fn has_layout(&self) {
        self.0.child.has_layout.set(true);
    }
    pub(crate) fn register(&self, moving: Option<&Rc<Moving>>) -> Registered {
        let child = self.0.child.clone();
        let id = child.next.replace(child.next.get() + 1);
        child.waits_for.borrow_mut().push((id, false));
        if let Some(moving) = moving {
            // The outermost one stands for the child.
            let known = child.top.borrow().upgrade().and_then(|top| top.element());
            let inside = known.is_some_and(|known| moving.element().is_some_and(|mine| known != mine && known.contains(Some(&mine))));
            if !inside {
                *child.top.borrow_mut() = Rc::downgrade(moving);
            }
        }
        Registered { child, id }
    }
}

#[component]
fn PresenceChild(is_present: bool, at_rest: bool, custom: Option<f64>, gone: Callback, children: Node) -> Node {
    let child = use_memo((), Rc::<Child>::default);
    let start = use_memo((), || at_rest);
    let first = use_ref(|| true);
    use_memo(is_present, || child.waits_for.borrow_mut().iter_mut().for_each(|(_, done)| *done = false));
    if child.has_layout.get() {
        child.renders.set(child.renders.get() + 1);
    }
    let value = use_memo((is_present, custom, child.renders.get()), {
        let child = child.clone();
        move || {
            // Only the first picture is shown without its movement.
            let at_rest = start && first.replace(false);
            Presence(Rc::new(Inner { child, at_rest, is_present, custom }))
        }
    });
    child.is_present.set(is_present);
    *child.gone.borrow_mut() = Some(gone);
    use_insertion_effect(is_present, {
        let child = child.clone();
        move || {
            let element = child.top.borrow().upgrade().and_then(|top| top.element()).filter(|_| !is_present)?;
            let was = element.has_attribute("inert");
            let _ = element.set_attribute("inert", "");
            (!was).then_some(move || {
                let _ = element.remove_attribute("inert");
            })
        }
    });
    use_effect(is_present, move || {
        if !is_present && child.waits_for.borrow().is_empty() {
            child.gone();
        }
    });
    PRESENCE.provide(Some(value), children)
}

fn key_of(node: &Node) -> Str {
    node.key().cloned().unwrap_or_default()
}
/// The elements among the children; groups without a key are opened, text is left out.
fn elements(node: &Node, into: &mut Vec<Node>) {
    match node {
        Node::Empty | Node::Text(_) => {}
        Node::Fragment(_) if node.key().is_none() => {
            node.to_vec().iter().for_each(|child| if !matches!(child, Node::Text(_)) { into.push(child.clone()) });
        }
        other => into.push(other.clone()),
    }
}

#[derive(Default)]
struct Shown {
    present: Vec<Node>,
    /// What is on the page, those that leave among them.
    rendered: Vec<Node>,
    /// Those that leave, and whether they are done.
    exits: Vec<(Str, bool)>,
    told: Vec<Str>,
    compared: bool,
    pending: bool,
    changes: u32,
}

/// Keeps children that are no longer given until their `exit` has ended. Children need a `key`.
///
/// `initial={false}`: those of the first render are there at once. `custom`: see
/// [`Variants`](super::Variants), for those that leave.
#[component]
pub fn AnimatePresence(
    #[default(true)] initial: bool,
    #[default(PresenceMode::Sync)] mode: PresenceMode,
    custom: Option<f64>,
    on_exit_complete: Option<Callback>,
    children: Node,
    #[rest] rest: Attrs,
) -> Node {
    let _ = &rest;
    let shown = use_ref(Shown::default);
    let again = use_state(|| 0u32);
    let _ = again.get();
    let first = use_ref(|| true);
    let is_first = first.get();

    let mut present = Vec::new();
    elements(&children, &mut present);
    let keys: Vec<Str> = present.iter().map(key_of).collect();
    shown.update(|shown| {
        if shown.compared && shown.present == present {
            return;
        }
        let mut next = present.clone();
        let (mut place, mut leaving) = (0, Vec::new());
        for child in &shown.rendered {
            match keys.iter().position(|key| *key == key_of(child)) {
                None => {
                    next.insert(place.min(next.len()), child.clone());
                    place += 1;
                    leaving.push(child.clone());
                }
                Some(found) => place = found + leaving.len() + 1,
            }
        }
        let is_done = |child: &Node| shown.exits.iter().any(|(key, done)| *done && *key == key_of(child));
        if leaving.iter().all(is_done) {
            next = present.clone();
        } else if mode == PresenceMode::Wait {
            next = leaving;
        }
        shown.rendered = next;
        shown.present = present;
        shown.compared = true;
        shown.changes += 1;
    });

    use_layout_effect(Always, with!((keys) move || {
        first.set(false);
        shown.update(|shown| {
            for child in &shown.rendered {
                let key = key_of(child);
                if keys.contains(&key) {
                    shown.exits.retain(|(known, _)| *known != key);
                    shown.told.retain(|known| *known != key);
                } else if !shown.exits.iter().any(|(known, _)| *known == key) {
                    shown.exits.push((key, false));
                }
            }
        });
    }));
    // Told when those that left are off the page.
    let tell = use_latest(move |()| {
        if shown.update(|shown| std::mem::take(&mut shown.pending)) {
            if let Some(told) = &on_exit_complete {
                told.run();
            }
        }
    });
    use_effect(shown.with(|shown| shown.changes), with!((tell) move || tell.run()));
    use_effect((), move || move || tell.run());

    let gone = use_callback((), move |key: Str| {
        let all = shown.update(|shown| {
            if shown.told.contains(&key) {
                return false;
            }
            let Some((_, done)) = shown.exits.iter_mut().find(|(known, _)| *known == key) else { return false };
            *done = true;
            shown.told.push(key);
            let all = shown.exits.iter().all(|(_, done)| *done);
            if all {
                shown.compared = false;
                shown.pending = true;
            }
            all
        });
        if all {
            again.update(|again| *again += 1);
        }
    });
    let rendered = shown.with(|shown| shown.rendered.clone());
    Node::fragment(
        rendered
            .into_iter()
            .map(|child| {
                let key = key_of(&child);
                let is_present = keys.contains(&key);
                let gone = with!((gone, key) move |()| gone.call(key.clone()));
                jsx! {
                    <PresenceChild key={key} is_present={is_present} at_rest={is_first && !initial} custom={custom} gone={gone}>
                        {child}
                    </PresenceChild>
                }
            })
            .collect(),
    )
}

/// False while the element stays only for its last movement.
pub fn use_is_present() -> bool {
    use_context(&PRESENCE).is_none_or(|presence| presence.is_present())
}

/// For something that leaves in its own way: whether it is still wanted, and what to call when it may go.
pub fn use_presence() -> (bool, Callback) {
    let presence = use_context(&PRESENCE);
    let kept = use_ref(|| None::<Registered>);
    use_effect((), with!((presence) move || {
        kept.set(presence.map(|presence| presence.register(None)));
        move || drop(kept.take())
    }));
    let done = use_callback((), move |()| kept.with(|kept| if let Some(kept) = kept { kept.done() }));
    (presence.is_none_or(|presence| presence.is_present()), done)
}
