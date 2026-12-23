// SPDX-License-Identifier: AGPL-3.0-or-later
// From dnd-core 16: classes/DragDropMonitorImpl.ts, utils/{coords,matchesType}.ts

use super::registry::HandlerRegistry;
use super::store::{State, Store};
use super::{DropResult, HandlerId, Item, ItemType, XYCoord};
use std::cell::Cell;
use std::rc::Rc;

/// Answers questions about the drag that goes on.
#[derive(Clone)]
pub struct DragDropMonitor {
    pub(super) store: Rc<Store>,
    pub(super) registry: HandlerRegistry,
}

/// Dropping it ends the subscription; an effect can answer it.
#[must_use = "the subscription ends when this is dropped"]
pub struct Subscription {
    store: Rc<Store>,
    id: u64,
}
impl Drop for Subscription {
    fn drop(&mut self) {
        self.store.unsubscribe(self.id);
    }
}
impl view::IntoCleanup for Subscription {
    fn into_cleanup(self) -> view::Cleanup {
        view::Cleanup::new(move || drop(self))
    }
}

fn missing(what: &str, id: HandlerId) {
    view::web::console::error_1(&format!("dnd: Expected to find a valid {what}: {id}").into());
}

impl DragDropMonitor {
    fn state<R>(&self, read: impl FnOnce(&State) -> R) -> R {
        self.store.with(read)
    }

    /// `listener` runs when something changed that concerns `handler_ids` (`None`: when anything did).
    pub fn subscribe_to_state_change(
        &self,
        listener: impl Fn() + 'static,
        handler_ids: Option<Vec<HandlerId>>,
    ) -> Subscription {
        let previous = Cell::new(self.state(|state| state.state_id));
        let store = Rc::downgrade(&self.store);
        let changed = move || {
            let Some(store) = store.upgrade() else { return };
            let (now, dirty) = store.with(|state| (state.state_id, state.dirty.any_of(handler_ids.as_deref())));
            let before = previous.get();
            if now != before && (now != before + 1 || dirty) {
                listener();
            }
            previous.set(now);
        };
        Subscription { id: self.store.subscribe(Rc::new(changed)), store: self.store.clone() }
    }

    pub fn subscribe_to_offset_change(&self, listener: impl Fn() + 'static) -> Subscription {
        let previous = Cell::new(self.state(|state| state.offset.identity));
        let store = Rc::downgrade(&self.store);
        let changed = move || {
            let Some(store) = store.upgrade() else { return };
            let now = store.with(|state| state.offset.identity);
            if previous.replace(now) != now {
                listener();
            }
        };
        Subscription { id: self.store.subscribe(Rc::new(changed)), store: self.store.clone() }
    }

    pub fn can_drag_source(&self, source_id: Option<HandlerId>) -> bool {
        let Some(id) = source_id else { return false };
        let Some(source) = self.registry.get_source(id, false) else {
            missing("source", id);
            return false;
        };
        !self.is_dragging() && source.can_drag(self, id)
    }

    pub fn can_drop_on_target(&self, target_id: Option<HandlerId>) -> bool {
        let Some(id) = target_id else { return false };
        let Some(target) = self.registry.get_target(id) else {
            missing("target", id);
            return false;
        };
        if !self.is_dragging() || self.did_drop() {
            return false;
        }
        self.registry.target_accepts(id, self.get_item_type()) && target.can_drop(self, id)
    }

    pub fn is_dragging(&self) -> bool {
        self.get_item_type().is_some()
    }

    pub fn is_dragging_source(&self, source_id: Option<HandlerId>) -> bool {
        let Some(id) = source_id else { return false };
        let Some(source) = self.registry.get_source(id, true) else {
            missing("source", id);
            return false;
        };
        if !self.is_dragging() || !self.is_source_public() {
            return false;
        }
        self.registry.get_source_type(id) == self.get_item_type() && source.is_dragging(self, id)
    }

    /// `shallow`: over it, and not over a target inside it.
    pub fn is_over_target(&self, target_id: Option<HandlerId>, shallow: bool) -> bool {
        let Some(id) = target_id else { return false };
        if !self.is_dragging() || !self.registry.target_accepts(id, self.get_item_type()) {
            return false;
        }
        self.state(|state| {
            let targets = &state.operation.target_ids;
            if shallow { targets.last() == Some(&id) } else { targets.contains(&id) }
        })
    }

    pub fn get_item_type(&self) -> Option<ItemType> {
        self.state(|state| state.operation.item_type)
    }
    pub fn get_item(&self) -> Option<Item> {
        self.state(|state| state.operation.item.clone())
    }
    /// What is dragged, if it is a `T`.
    pub fn get_item_as<T: 'static>(&self) -> Option<Rc<T>> {
        self.get_item()?.downcast().ok()
    }
    pub fn get_source_id(&self) -> Option<HandlerId> {
        self.state(|state| state.operation.source_id)
    }
    /// The targets the pointer is over, outermost first.
    pub fn get_target_ids(&self) -> Vec<HandlerId> {
        self.state(|state| state.operation.target_ids.clone())
    }
    pub fn get_drop_result(&self) -> Option<DropResult> {
        self.state(|state| state.operation.drop_result.clone())
    }
    pub fn did_drop(&self) -> bool {
        self.state(|state| state.operation.did_drop)
    }
    pub fn is_source_public(&self) -> bool {
        self.state(|state| state.operation.is_source_public)
    }
    /// Where the pointer was when the drag began.
    pub fn get_initial_client_offset(&self) -> Option<XYCoord> {
        self.state(|state| state.offset.initial_client_offset)
    }
    /// Where the source stood when the drag began.
    pub fn get_initial_source_client_offset(&self) -> Option<XYCoord> {
        self.state(|state| state.offset.initial_source_client_offset)
    }
    /// Where the pointer is.
    pub fn get_client_offset(&self) -> Option<XYCoord> {
        self.state(|state| state.offset.client_offset)
    }
    /// Where the source would stand if it moved with the pointer.
    pub fn get_source_client_offset(&self) -> Option<XYCoord> {
        let offset = self.state(|state| state.offset);
        let (now, start, source) =
            (offset.client_offset?, offset.initial_client_offset?, offset.initial_source_client_offset?);
        Some(XYCoord { x: now.x + source.x - start.x, y: now.y + source.y - start.y })
    }
    pub fn get_difference_from_initial_offset(&self) -> Option<XYCoord> {
        let offset = self.state(|state| state.offset);
        let (now, start) = (offset.client_offset?, offset.initial_client_offset?);
        Some(XYCoord { x: now.x - start.x, y: now.y - start.y })
    }
}
