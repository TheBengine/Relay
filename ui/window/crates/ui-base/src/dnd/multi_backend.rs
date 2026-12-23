// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd-multi-backend 9 (dnd-multi-backend 9: MultiBackendImpl, transitions)

//! Several backends of which one is at work; what the user does tells which.

use super::dnd_core::{
    report, Backend, DragPreviewOptions, DragSourceOptions, HandlerId, Outcome, Unsubscribe, Violation,
};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use view::prelude::*;
use view::web::{Element, Event};

/// `createTransition(event, check)`: this backend takes over at such an event.
#[derive(Clone, Copy)]
pub struct Transition {
    pub event: &'static str,
    pub check: fn(&Event) -> bool,
}

/// `MouseTransition`.
pub const MOUSE_TRANSITION: Transition = Transition {
    event: "mousedown",
    check: |event| {
        let kind = event.type_();
        !kind.contains("touch") && kind.contains("mouse")
    },
};

/// One line of the pipeline: a backend and what brings it to work. The first one begins.
pub struct BackendEntry {
    pub backend: Rc<dyn Backend>,
    pub transition: Option<Transition>,
}

pub struct MultiBackend(Rc<Inner>);

struct Inner {
    backends: Vec<BackendEntry>,
    current: Cell<usize>,
    /// Every connection, in the order it was made, to make it again with another backend.
    nodes: RefCell<BTreeMap<u64, Connected>>,
    next_node: Cell<u64>,
    transitions: RefCell<Vec<Listener>>,
}

type Connect = Rc<dyn Fn(&dyn Backend) -> Unsubscribe>;
struct Connected {
    connect: Connect,
    unsubscribe: Option<Unsubscribe>,
}

thread_local! {
    static IS_SET_UP: Cell<bool> = const { Cell::new(false) };
}

impl MultiBackend {
    pub fn new(backends: Vec<BackendEntry>) -> Self {
        Self(Rc::new(Inner {
            backends,
            current: Cell::new(0),
            nodes: RefCell::default(),
            next_node: Cell::new(0),
            transitions: RefCell::default(),
        }))
    }

    fn connect(&self, connect: impl Fn(&dyn Backend) -> Unsubscribe + 'static) -> Unsubscribe {
        let connect: Connect = Rc::new(connect);
        let unsubscribe = self.0.current().map(|backend| connect(&*backend));
        let id = self.0.next_node.replace(self.0.next_node.get() + 1);
        self.0.nodes.borrow_mut().insert(id, Connected { connect, unsubscribe });
        let inner = self.0.clone();
        Box::new(move || {
            let connected = inner.nodes.borrow_mut().remove(&id);
            if let Some(unsubscribe) = connected.and_then(|connected| connected.unsubscribe) {
                unsubscribe();
            }
        })
    }
}

impl Inner {
    fn current(&self) -> Option<Rc<dyn Backend>> {
        self.backends.get(self.current.get()).map(|entry| entry.backend.clone())
    }

    fn backend_switcher(&self, event: &Event) -> Outcome {
        let old = self.current.get();
        let next = self.backends.iter().enumerate().position(|(place, entry)| {
            place != old && entry.transition.is_some_and(|transition| (transition.check)(event))
        });
        let (Some(next), Some(before)) = (next, self.current()) else { return Ok(()) };
        self.current.set(next);
        before.teardown()?;
        let Some(backend) = self.current() else { return Ok(()) };
        let ids: Vec<u64> = self.nodes.borrow().keys().copied().collect();
        for id in ids {
            let found = self.nodes.borrow_mut().get_mut(&id).map(|node| (node.connect.clone(), node.unsubscribe.take()));
            let Some((connect, unsubscribe)) = found else { continue };
            if let Some(unsubscribe) = unsubscribe {
                unsubscribe();
            }
            let unsubscribe = connect(&*backend);
            if let Some(node) = self.nodes.borrow_mut().get_mut(&id) {
                node.unsubscribe = Some(unsubscribe);
            }
        }
        backend.setup()?;
        // The backend that has just come hears of the event that brought it.
        if let (Some(target), Some(copy)) = (event.target(), copy_of(event)) {
            let _ = target.dispatch_event(&copy);
        }
        Ok(())
    }
}

/// `new event.constructor(event.type, event)`.
fn copy_of(event: &Event) -> Option<Event> {
    let class = js_sys::Reflect::get(event, &"constructor".into()).ok()?;
    let class = class.dyn_into::<js_sys::Function>().ok()?;
    let given = js_sys::Array::of2(&event.type_().into(), event);
    js_sys::Reflect::construct(&class, &given).ok()?.dyn_into().ok()
}

impl Backend for MultiBackend {
    fn setup(&self) -> Outcome {
        if IS_SET_UP.replace(true) {
            return Err(Violation("Cannot have two MultiBackends at the same time."));
        }
        let transitions = self.0.backends.iter().filter_map(|entry| entry.transition);
        let listeners = transitions.map(|transition| {
            let inner = Rc::downgrade(&self.0);
            Listener::new(&dom::window(), transition.event, move |event: Event| {
                if let Some(inner) = inner.upgrade() {
                    report(inner.backend_switcher(&event));
                }
            })
        });
        self.0.transitions.replace(listeners.collect());
        self.0.current().map_or(Ok(()), |backend| backend.setup())
    }

    fn teardown(&self) -> Outcome {
        IS_SET_UP.set(false);
        let listeners = self.0.transitions.take();
        drop(listeners);
        self.0.current().map_or(Ok(()), |backend| backend.teardown())
    }

    fn connect_drag_source(&self, id: HandlerId, node: &Element, options: Option<&DragSourceOptions>) -> Unsubscribe {
        let (node, options) = (node.clone(), options.cloned());
        self.connect(move |backend| backend.connect_drag_source(id, &node, options.as_ref()))
    }
    fn connect_drag_preview(
        &self,
        id: HandlerId,
        node: &Element,
        options: Option<&DragPreviewOptions>,
    ) -> Unsubscribe {
        let (node, options) = (node.clone(), options.cloned());
        self.connect(move |backend| backend.connect_drag_preview(id, &node, options.as_ref()))
    }
    fn connect_drop_target(&self, id: HandlerId, node: &Element) -> Unsubscribe {
        let node = node.clone();
        self.connect(move |backend| backend.connect_drop_target(id, &node))
    }
}
