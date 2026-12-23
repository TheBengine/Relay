// SPDX-License-Identifier: AGPL-3.0-or-later
// From dnd-core 16: createDragDropManager.ts, classes/DragDropManagerImpl.ts

use super::store::Store;
use super::{report, Backend, DragDropActions, DragDropMonitor, HandlerRegistry};
use std::cell::{Cell, OnceCell};
use std::rc::Rc;

/// The heart of one drag and drop area. A clone is the same one.
#[derive(Clone)]
pub struct DragDropManager(Rc<Inner>);

struct Inner {
    monitor: DragDropMonitor,
    backend: OnceCell<Rc<dyn Backend>>,
    is_set_up: Cell<bool>,
}

/// Makes the backend of a new manager: `HTML5_BACKEND`, or your own.
#[derive(Clone, Copy)]
pub struct BackendFactory {
    pub name: &'static str,
    pub create: fn(&DragDropManager) -> Rc<dyn Backend>,
}
impl PartialEq for BackendFactory {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl PartialEq for DragDropManager {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl DragDropManager {
    pub fn new(backend: BackendFactory) -> Self {
        let store: Rc<Store> = Rc::default();
        let monitor = DragDropMonitor { registry: HandlerRegistry::new(store.clone()), store: store.clone() };
        let manager = Self(Rc::new(Inner { monitor, backend: OnceCell::new(), is_set_up: Cell::new(false) }));
        let inner = Rc::downgrade(&manager.0);
        // Never unsubscribed: it goes with the store.
        store.subscribe(Rc::new(move || {
            if let Some(inner) = inner.upgrade() {
                inner.handle_ref_count_change();
            }
        }));
        let _ = manager.0.backend.set((backend.create)(&manager));
        manager
    }

    pub fn get_monitor(&self) -> &DragDropMonitor {
        &self.0.monitor
    }
    pub fn get_registry(&self) -> &HandlerRegistry {
        &self.0.monitor.registry
    }
    pub fn get_actions(&self) -> DragDropActions {
        DragDropActions(self.0.monitor.clone())
    }
    /// `None` only while the backend is being made.
    pub fn get_backend(&self) -> Option<Rc<dyn Backend>> {
        self.0.backend.get().cloned()
    }
}

impl Inner {
    fn handle_ref_count_change(&self) {
        let should_set_up = self.monitor.store.with(|state| state.ref_count > 0);
        let Some(backend) = self.backend.get() else { return };
        if should_set_up == self.is_set_up.get() {
            return;
        }
        let outcome = if should_set_up { backend.setup() } else { backend.teardown() };
        // Where setting up throws, it is tried again at the next change.
        if outcome.is_ok() {
            self.is_set_up.set(should_set_up);
        }
        report(outcome);
    }
}
