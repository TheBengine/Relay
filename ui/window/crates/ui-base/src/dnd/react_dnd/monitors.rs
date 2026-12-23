// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd 16: internals/{DragSourceMonitorImpl,DropTargetMonitorImpl}.ts

use crate::dnd::dnd_core::{DragDropManager, DragDropMonitor, HandlerId};
use std::cell::Cell;
use std::ops::Deref;
use std::rc::Rc;
use std::thread::LocalKey;

thread_local! {
    static CALLING_CAN_DRAG: Cell<bool> = const { Cell::new(false) };
    static CALLING_IS_DRAGGING: Cell<bool> = const { Cell::new(false) };
    static CALLING_CAN_DROP: Cell<bool> = const { Cell::new(false) };
}

/// A spec that asks its own question would never come to an end.
fn once(calling: &'static LocalKey<Cell<bool>>, name: &str, ask: impl FnOnce() -> bool) -> bool {
    if calling.replace(true) {
        view::web::console::error_1(&format!("dnd: monitor.{name}() was called inside the spec's own {name}").into());
        return false;
    }
    let answer = ask();
    calling.set(false);
    answer
}

macro_rules! monitor {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone)]
        pub struct $name {
            monitor: DragDropMonitor,
            id: Rc<Cell<Option<HandlerId>>>,
        }
        impl $name {
            pub(super) fn new(manager: &DragDropManager) -> Self {
                Self { monitor: manager.get_monitor().clone(), id: Rc::default() }
            }
            pub(super) fn receive_handler_id(&self, id: HandlerId) {
                self.id.set(Some(id));
            }
            pub fn get_handler_id(&self) -> Option<HandlerId> {
                self.id.get()
            }
        }
        /// Everything about the drag as such: `get_item`, `get_client_offset`, `did_drop`...
        impl Deref for $name {
            type Target = DragDropMonitor;
            fn deref(&self) -> &DragDropMonitor {
                &self.monitor
            }
        }
    };
}
monitor!(
    /// What a `use_drag` knows: its own part here, the rest through [`DragDropMonitor`].
    DragSourceMonitor
);
monitor!(
    /// What a `use_drop` knows: its own part here, the rest through [`DragDropMonitor`].
    DropTargetMonitor
);

impl DragSourceMonitor {
    pub fn can_drag(&self) -> bool {
        once(&CALLING_CAN_DRAG, "can_drag", || self.monitor.can_drag_source(self.id.get()))
    }
    /// Whether this source is the one that is dragged (or what its spec's `is_dragging` says).
    pub fn is_dragging(&self) -> bool {
        self.id.get().is_some()
            && once(&CALLING_IS_DRAGGING, "is_dragging", || self.monitor.is_dragging_source(self.id.get()))
    }
}

impl DropTargetMonitor {
    pub fn can_drop(&self) -> bool {
        self.id.get().is_some()
            && once(&CALLING_CAN_DROP, "can_drop", || self.monitor.can_drop_on_target(self.id.get()))
    }
    pub fn is_over(&self) -> bool {
        self.monitor.is_over_target(self.id.get(), false)
    }
    /// `isOver({shallow: true})`: over this target, not over one inside it.
    pub fn is_over_shallow(&self) -> bool {
        self.monitor.is_over_target(self.id.get(), true)
    }
}
