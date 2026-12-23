// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd 16: core/{DndContext.ts,DndProvider.tsx}, hooks/useDragDropManager.ts

use crate::dnd::dnd_core::{
    Backend, BackendFactory, DragDropManager, DragPreviewOptions, DragSourceOptions, HandlerId, Outcome, Unsubscribe,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;

static DND_CONTEXT: Context<Option<DragDropManager>> = Context::new(|| None);

thread_local! {
    static INSTANCE: RefCell<Option<DragDropManager>> = const { RefCell::new(None) };
    static REF_COUNT: Cell<u32> = const { Cell::new(0) };
}

/// Everything that is dragged needs one around it. There is one manager on the
/// page: a provider inside or beside another uses the backend of the first.
#[component]
pub fn DndProvider(backend: BackendFactory, children: Node, #[rest] _rest: Attrs) -> Node {
    let manager = INSTANCE.with_borrow(Clone::clone).unwrap_or_else(|| {
        let manager = DragDropManager::new(backend);
        INSTANCE.set(Some(manager.clone()));
        manager
    });
    use_effect((), || {
        REF_COUNT.set(REF_COUNT.get() + 1);
        || {
            REF_COUNT.set(REF_COUNT.get() - 1);
            if REF_COUNT.get() == 0 {
                let last = INSTANCE.take();
                drop(last);
            }
        }
    });
    DND_CONTEXT.provide(Some(manager), children)
}

/// The manager of the provider around this component, for its monitor and
/// actions: `manager.get_monitor().is_dragging()`.
pub fn use_drag_drop_manager() -> DragDropManager {
    let found = use_context(&DND_CONTEXT);
    let missing = found.is_none();
    let spare = use_memo(missing, move || {
        missing.then(|| {
            web::console::error_1(&"dnd: Expected drag drop context".into());
            DragDropManager::new(NOWHERE)
        })
    });
    found.or(spare).unwrap_or_else(|| DragDropManager::new(NOWHERE))
}

/// Without a provider react-dnd throws; here nothing can be dragged.
const NOWHERE: BackendFactory = BackendFactory { name: "none", create: |_| Rc::new(Nowhere) };
struct Nowhere;
impl Backend for Nowhere {
    fn setup(&self) -> Outcome {
        Ok(())
    }
    fn teardown(&self) -> Outcome {
        Ok(())
    }
    fn connect_drag_source(&self, _: HandlerId, _: &web::Element, _: Option<&DragSourceOptions>) -> Unsubscribe {
        Box::new(|| ())
    }
    fn connect_drag_preview(&self, _: HandlerId, _: &web::Element, _: Option<&DragPreviewOptions>) -> Unsubscribe {
        Box::new(|| ())
    }
    fn connect_drop_target(&self, _: HandlerId, _: &web::Element) -> Unsubscribe {
        Box::new(|| ())
    }
}
