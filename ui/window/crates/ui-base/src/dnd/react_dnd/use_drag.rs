// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd 16: hooks/useDrag/*.ts

use super::collector::use_collector;
use super::source_connector::{use_connect_drag_preview, use_connect_drag_source, SourceConnector};
use super::{use_drag_drop_manager, ConnectDragPreview, ConnectNode, DragSourceMonitor, Same};
use crate::dnd::dnd_core::{
    report, DragDropMonitor, DragPreviewOptions, DragSource, DragSourceOptions, HandlerId, Item, ItemType,
};
use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;

/// What `use_drag` is told. `T` is what is dragged, `C` what `collect` answers.
pub struct DragSpec<T = (), C = ()> {
    item_type: ItemType,
    item: Rc<dyn Fn(&DragSourceMonitor) -> Rc<T>>,
    can_drag: Rc<dyn Fn(&DragSourceMonitor) -> bool>,
    is_dragging: Option<Rc<dyn Fn(&DragSourceMonitor) -> bool>>,
    end: Option<Rc<dyn Fn(Rc<T>, &DragSourceMonitor)>>,
    collect: Rc<dyn Fn(&DragSourceMonitor) -> C>,
    options: Option<DragSourceOptions>,
    preview_options: Option<DragPreviewOptions>,
}

impl DragSpec {
    pub fn new(item_type: ItemType) -> Self {
        Self {
            item_type,
            item: Rc::new(|_| Rc::new(())),
            can_drag: Rc::new(|_| true),
            is_dragging: None,
            end: None,
            collect: Rc::new(|_| ()),
            options: None,
            preview_options: None,
        }
    }
}

impl<T: 'static, C: 'static> DragSpec<T, C> {
    /// What is dragged: the same object in every drag of this spec.
    pub fn item<U: 'static>(self, item: impl Into<Rc<U>>) -> DragSpec<U, C> {
        let item = item.into();
        self.item_with(move |_| item.clone())
    }
    /// `item: () => ...`: asked when a drag begins. Before `end`, which gets it.
    pub fn item_with<U: 'static>(self, item: impl Fn(&DragSourceMonitor) -> Rc<U> + 'static) -> DragSpec<U, C> {
        debug_assert!(self.end.is_none(), "say the item before `end`");
        DragSpec {
            item_type: self.item_type,
            item: Rc::new(item),
            can_drag: self.can_drag,
            is_dragging: self.is_dragging,
            end: None,
            collect: self.collect,
            options: self.options,
            preview_options: self.preview_options,
        }
    }
    pub fn can_drag(self, can: bool) -> Self {
        self.can_drag_with(move |_| can)
    }
    pub fn can_drag_with(mut self, can: impl Fn(&DragSourceMonitor) -> bool + 'static) -> Self {
        self.can_drag = Rc::new(can);
        self
    }
    /// For an item whose component is made anew during the drag: whether it is still this one.
    pub fn is_dragging(mut self, is: impl Fn(&DragSourceMonitor) -> bool + 'static) -> Self {
        self.is_dragging = Some(Rc::new(is));
        self
    }
    /// The drag is over, dropped (`monitor.did_drop()`) or not.
    pub fn end(mut self, end: impl Fn(Rc<T>, &DragSourceMonitor) + 'static) -> Self {
        self.end = Some(Rc::new(end));
        self
    }
    /// What the component shows of it; it renders again only when the answer is another one.
    pub fn collect<D: 'static>(self, collect: impl Fn(&DragSourceMonitor) -> D + 'static) -> DragSpec<T, D> {
        DragSpec {
            item_type: self.item_type,
            item: self.item,
            can_drag: self.can_drag,
            is_dragging: self.is_dragging,
            end: self.end,
            collect: Rc::new(collect),
            options: self.options,
            preview_options: self.preview_options,
        }
    }
    pub fn options(mut self, options: DragSourceOptions) -> Self {
        self.options = Some(options);
        self
    }
    pub fn preview_options(mut self, options: DragPreviewOptions) -> Self {
        self.preview_options = Some(options);
        self
    }
}

struct DragSourceImpl<T, C> {
    spec: RefCell<Rc<DragSpec<T, C>>>,
    monitor: DragSourceMonitor,
    connector: Rc<SourceConnector>,
}
impl<T, C> DragSourceImpl<T, C> {
    fn spec(&self) -> Rc<DragSpec<T, C>> {
        self.spec.borrow().clone()
    }
}
impl<T: 'static, C> DragSource for DragSourceImpl<T, C> {
    fn begin_drag(&self, _: &DragDropMonitor, _: HandlerId) -> Option<Item> {
        Some((self.spec().item)(&self.monitor))
    }
    fn can_drag(&self, _: &DragDropMonitor, _: HandlerId) -> bool {
        (self.spec().can_drag)(&self.monitor)
    }
    fn is_dragging(&self, monitor: &DragDropMonitor, id: HandlerId) -> bool {
        match &self.spec().is_dragging {
            Some(is_dragging) => is_dragging(&self.monitor),
            None => monitor.get_source_id() == Some(id),
        }
    }
    fn end_drag(&self, monitor: &DragDropMonitor, _: HandlerId) {
        if let (Some(end), Some(item)) = (&self.spec().end, monitor.get_item_as::<T>()) {
            end(item, &self.monitor);
        }
        self.connector.reconnect();
    }
}

/// `useDrag(() => spec, deps)`: answers what `collect` said and what to put on
/// the element to drag and on its preview. The spec is made again when `deps`
/// change; [`Always`] is `useDrag({...})` without a function.
pub fn use_drag<D, T, C>(deps: D, spec: impl FnOnce() -> DragSpec<T, C>) -> (C, ConnectNode, ConnectDragPreview)
where
    D: PartialEq + 'static,
    T: 'static,
    C: Clone + PartialEq + 'static,
{
    let spec = use_memo(deps, || Same(Rc::new(spec())));
    let manager = use_drag_drop_manager();
    let (monitor, connector, handler) = use_memo(manager.clone(), || {
        let monitor = DragSourceMonitor::new(&manager);
        let connector = Rc::new(SourceConnector::new(manager.get_backend()));
        let handler = Rc::new(DragSourceImpl {
            spec: RefCell::new(spec.0.clone()),
            monitor: monitor.clone(),
            connector: connector.clone(),
        });
        (monitor, Same(connector), handler)
    });

    use_layout_effect(
        (connector.clone(), spec.options.clone()),
        with!((connector, spec) move || {
            connector.set_source_options(spec.options.clone());
            connector.reconnect();
            move || connector.disconnect_drag_source()
        }),
    );
    use_layout_effect(
        (connector.clone(), spec.preview_options.clone()),
        with!((connector, spec) move || {
            connector.set_preview_options(spec.preview_options.clone());
            connector.reconnect();
            move || connector.disconnect_drag_preview()
        }),
    );
    use_effect(
        spec.clone(),
        with!((handler, spec) move || {
            let old = handler.spec.replace(spec.0);
            drop(old);
        }),
    );
    let item_type = spec.item_type;
    use_layout_effect(
        (manager.clone(), item_type),
        with!((monitor, connector) move || {
            let id = manager.get_registry().add_source(item_type, handler);
            monitor.receive_handler_id(id);
            connector.receive_handler_id(id);
            move || report(manager.get_registry().remove_source(id))
        }),
    );

    let collect = with!((monitor, spec) move || (spec.collect)(&monitor));
    let reconnect = with!((connector) move || connector.reconnect());
    let (collected, update) = use_collector(Rc::new(collect), Some(Rc::new(reconnect)));
    use_layout_effect(Always, move || {
        let id = monitor.get_handler_id()?;
        Some(monitor.subscribe_to_state_change(move || update(), Some(vec![id])))
    });
    (collected, use_connect_drag_source(connector.clone()), use_connect_drag_preview(connector))
}
