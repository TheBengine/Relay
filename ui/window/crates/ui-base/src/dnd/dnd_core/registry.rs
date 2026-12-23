// SPDX-License-Identifier: AGPL-3.0-or-later
// From dnd-core 16: classes/HandlerRegistryImpl.ts

use super::store::{Action, Store};
use super::{DragSource, DropTarget, HandlerId, ItemType, Outcome, Role, Violation};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// Everything on the page that can be dragged or dropped on.
#[derive(Clone)]
pub struct HandlerRegistry(Rc<Inner>);

struct Inner {
    store: Rc<Store>,
    sources: RefCell<HashMap<HandlerId, (ItemType, Rc<dyn DragSource>)>>,
    targets: RefCell<HashMap<HandlerId, (Rc<[ItemType]>, Rc<dyn DropTarget>)>>,
    /// The source of this drag, also when its component is gone meanwhile.
    pinned: RefCell<Option<(HandlerId, Rc<dyn DragSource>)>>,
}

fn next_id(role: Role) -> HandlerId {
    thread_local! {
        static NEXT: Cell<u32> = const { Cell::new(0) };
    }
    HandlerId { role, number: NEXT.with(|next| next.replace(next.get() + 1)) }
}

impl HandlerRegistry {
    pub(super) fn new(store: Rc<Store>) -> Self {
        Self(Rc::new(Inner {
            store,
            sources: RefCell::default(),
            targets: RefCell::default(),
            pinned: RefCell::default(),
        }))
    }

    pub fn add_source(&self, item_type: ItemType, source: Rc<dyn DragSource>) -> HandlerId {
        let id = next_id(Role::Source);
        self.0.sources.borrow_mut().insert(id, (item_type, source));
        self.0.store.dispatch(Action::AddSource);
        id
    }

    pub fn add_target(&self, accept: Rc<[ItemType]>, target: Rc<dyn DropTarget>) -> HandlerId {
        let id = next_id(Role::Target);
        self.0.targets.borrow_mut().insert(id, (accept, target));
        self.0.store.dispatch(Action::AddTarget);
        id
    }

    pub fn get_source(&self, id: HandlerId, include_pinned: bool) -> Option<Rc<dyn DragSource>> {
        if include_pinned {
            if let Some((pinned, source)) = &*self.0.pinned.borrow() {
                if *pinned == id {
                    return Some(source.clone());
                }
            }
        }
        self.0.sources.borrow().get(&id).map(|(_, source)| source.clone())
    }
    pub fn get_target(&self, id: HandlerId) -> Option<Rc<dyn DropTarget>> {
        self.0.targets.borrow().get(&id).map(|(_, target)| target.clone())
    }
    pub fn get_source_type(&self, id: HandlerId) -> Option<ItemType> {
        self.0.sources.borrow().get(&id).map(|(item_type, _)| *item_type)
    }
    /// `matchesType` for this target.
    pub fn target_accepts(&self, id: HandlerId, dragged: Option<ItemType>) -> bool {
        let targets = self.0.targets.borrow();
        matches!((targets.get(&id), dragged), (Some((accept, _)), Some(dragged)) if accept.contains(&dragged))
    }

    pub fn remove_source(&self, id: HandlerId) -> Outcome {
        self.get_source(id, false).ok_or(Violation("Expected an existing source."))?;
        self.0.store.dispatch(Action::RemoveSource);
        let registry = Rc::downgrade(&self.0);
        view::queue_microtask(move || {
            if let Some(registry) = registry.upgrade() {
                let source = registry.sources.borrow_mut().remove(&id);
                drop(source);
            }
        });
        Ok(())
    }

    pub fn remove_target(&self, id: HandlerId) -> Outcome {
        self.get_target(id).ok_or(Violation("Expected an existing target."))?;
        self.0.store.dispatch(Action::RemoveTarget(id));
        let target = self.0.targets.borrow_mut().remove(&id);
        drop(target);
        Ok(())
    }

    pub(super) fn pin_source(&self, id: HandlerId) -> Outcome {
        let source = self.get_source(id, false).ok_or(Violation("Expected an existing source."))?;
        let old = self.0.pinned.replace(Some((id, source)));
        drop(old);
        Ok(())
    }

    pub(super) fn unpin_source(&self) -> Outcome {
        let old = self.0.pinned.take();
        old.map(drop).ok_or(Violation("No source is pinned at the time."))
    }
}
