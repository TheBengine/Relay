// SPDX-License-Identifier: AGPL-3.0-or-later
// From dnd-core 16: reducers/*.ts, utils/{dirtiness,equality,js_utils}.ts (and redux's createStore)

use super::{DropResult, HandlerId, Item, ItemType, XYCoord};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

pub(super) enum Action {
    InitCoords { client_offset: Option<XYCoord>, source_client_offset: Option<XYCoord> },
    BeginDrag {
        item_type: ItemType,
        item: Item,
        source_id: HandlerId,
        client_offset: Option<XYCoord>,
        source_client_offset: Option<XYCoord>,
        is_source_public: bool,
    },
    PublishDragSource,
    Hover { target_ids: Vec<HandlerId>, client_offset: Option<XYCoord> },
    Drop { result: DropResult },
    EndDrag,
    AddSource,
    AddTarget,
    RemoveSource,
    RemoveTarget(HandlerId),
}

/// Which handlers may have something new to say about themselves.
#[derive(Clone, Default)]
pub(super) enum Dirty {
    #[default]
    All,
    None,
    Some(Vec<HandlerId>),
}
impl Dirty {
    /// `areDirty`; without `ids` anything counts.
    pub fn any_of(&self, ids: Option<&[HandlerId]>) -> bool {
        match (self, ids) {
            (Dirty::None, _) => false,
            (Dirty::All, _) | (_, None) => true,
            (Dirty::Some(dirty), Some(ids)) => ids.iter().any(|id| dirty.contains(id)),
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct DragOffset {
    pub initial_source_client_offset: Option<XYCoord>,
    pub initial_client_offset: Option<XYCoord>,
    pub client_offset: Option<XYCoord>,
    /// Stands for the identity of the object in JavaScript; 0 is the initial one.
    pub identity: u64,
}

#[derive(Clone, Default)]
pub(super) struct DragOperation {
    pub item_type: Option<ItemType>,
    pub item: Option<Item>,
    pub source_id: Option<HandlerId>,
    pub target_ids: Vec<HandlerId>,
    pub drop_result: Option<DropResult>,
    pub did_drop: bool,
    pub is_source_public: bool,
}

#[derive(Default)]
pub(super) struct State {
    pub dirty: Dirty,
    pub offset: DragOffset,
    pub ref_count: u32,
    pub operation: DragOperation,
    pub state_id: u64,
    next_identity: u64,
}

impl State {
    fn reduce(&mut self, action: Action) {
        self.dirty = self.reduce_dirty(&action);
        self.reduce_offset(&action);
        match action {
            Action::AddSource | Action::AddTarget => self.ref_count += 1,
            Action::RemoveSource | Action::RemoveTarget(_) => self.ref_count = self.ref_count.saturating_sub(1),
            _ => {}
        }
        self.reduce_operation(action);
        self.state_id += 1;
    }

    fn reduce_dirty(&self, action: &Action) -> Dirty {
        let target_ids = match action {
            Action::Hover { target_ids, .. } => target_ids,
            Action::AddSource | Action::AddTarget | Action::RemoveSource | Action::RemoveTarget(_) => {
                return Dirty::None
            }
            _ => return Dirty::All,
        };
        let before = &self.operation.target_ids;
        let only_in = |a: &[HandlerId], b: &[HandlerId]| -> Vec<HandlerId> {
            a.iter().copied().filter(|id| !b.contains(id)).collect()
        };
        let mut result = only_in(target_ids, before);
        result.extend(only_in(before, target_ids));
        if result.is_empty() && target_ids == before {
            return Dirty::None;
        }
        let (was, innermost) = (before.last(), target_ids.last());
        if was != innermost {
            result.extend([was, innermost].into_iter().flatten());
        }
        Dirty::Some(result)
    }

    fn reduce_offset(&mut self, action: &Action) {
        let next = match *action {
            Action::InitCoords { client_offset, source_client_offset }
            | Action::BeginDrag { client_offset, source_client_offset, .. } => DragOffset {
                initial_source_client_offset: source_client_offset,
                initial_client_offset: client_offset,
                client_offset,
                identity: 0,
            },
            Action::Hover { client_offset, .. } if client_offset != self.offset.client_offset => {
                DragOffset { client_offset, ..self.offset }
            }
            Action::EndDrag | Action::Drop { .. } => {
                self.offset = DragOffset::default();
                return;
            }
            _ => return,
        };
        self.next_identity += 1;
        self.offset = DragOffset { identity: self.next_identity, ..next };
    }

    fn reduce_operation(&mut self, action: Action) {
        let operation = &mut self.operation;
        match action {
            Action::BeginDrag { item_type, item, source_id, is_source_public, .. } => {
                operation.item_type = Some(item_type);
                operation.item = Some(item);
                operation.source_id = Some(source_id);
                operation.is_source_public = is_source_public;
                operation.drop_result = None;
                operation.did_drop = false;
            }
            Action::PublishDragSource => operation.is_source_public = true,
            Action::Hover { target_ids, .. } => operation.target_ids = target_ids,
            Action::RemoveTarget(target) => operation.target_ids.retain(|id| *id != target),
            Action::Drop { result } => {
                operation.drop_result = Some(result);
                operation.did_drop = true;
                operation.target_ids.clear();
            }
            Action::EndDrag => *operation = DragOperation::default(),
            _ => {}
        }
    }
}

#[derive(Default)]
pub(super) struct Store {
    state: RefCell<State>,
    listeners: RefCell<BTreeMap<u64, Rc<dyn Fn()>>>,
    next_listener: Cell<u64>,
}

impl Store {
    /// `f` only looks: it must not call out.
    pub fn with<R>(&self, f: impl FnOnce(&State) -> R) -> R {
        f(&self.state.borrow())
    }

    pub fn dispatch(&self, action: Action) {
        // Dropped after the borrow: an item may do anything when it goes.
        let old = self.with(|state| (state.operation.item.clone(), state.operation.drop_result.clone()));
        self.state.borrow_mut().reduce(action);
        drop(old);
        // As in redux: those who leave or come meanwhile change the next round.
        let listeners: Vec<_> = self.listeners.borrow().values().cloned().collect();
        listeners.iter().for_each(|listener| listener());
    }

    pub fn subscribe(&self, listener: Rc<dyn Fn()>) -> u64 {
        let id = self.next_listener.replace(self.next_listener.get() + 1);
        self.listeners.borrow_mut().insert(id, listener);
        id
    }

    pub fn unsubscribe(&self, id: u64) {
        let listener = self.listeners.borrow_mut().remove(&id);
        drop(listener);
    }
}
