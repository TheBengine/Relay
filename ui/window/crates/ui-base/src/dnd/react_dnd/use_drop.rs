// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd 16: hooks/useDrop/*.ts

use super::collector::use_collector;
use super::target_connector::{use_connect_drop_target, TargetConnector};
use super::{use_drag_drop_manager, ConnectNode, DropTargetMonitor, Same};
use crate::dnd::dnd_core::{report, DragDropMonitor, DropTarget, HandlerId, ItemType};
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;

/// What `use_drop` is told. `T` is what is dropped, `C` what `collect` answers.
pub struct DropSpec<T, C = ()> {
    accept: Rc<[ItemType]>,
    can_drop: Option<Rc<dyn Fn(Rc<T>, &DropTargetMonitor) -> bool>>,
    hover: Option<Rc<dyn Fn(Rc<T>, &DropTargetMonitor)>>,
    drop: Option<Rc<Drop<T>>>,
    collect: Rc<dyn Fn(&DropTargetMonitor) -> C>,
}
type Drop<T> = dyn Fn(Rc<T>, &DropTargetMonitor) -> Option<Rc<dyn Any>>;

/// What a `drop` answers: nothing, or `Option<your result>`, which targets
/// around it and `end` find in `monitor.get_drop_result()`.
pub trait IntoDropResult {
    fn into_drop_result(self) -> Option<Rc<dyn Any>>;
}
impl IntoDropResult for () {
    fn into_drop_result(self) -> Option<Rc<dyn Any>> {
        None
    }
}
impl<R: 'static> IntoDropResult for Option<R> {
    fn into_drop_result(self) -> Option<Rc<dyn Any>> {
        self.map(|result| Rc::new(result) as Rc<dyn Any>)
    }
}

impl<T: 'static> DropSpec<T> {
    /// All types in `accept` must be dragged with a `T` as their item (an enum, if they differ).
    pub fn new(accept: impl AsRef<[ItemType]>) -> Self {
        Self { accept: accept.as_ref().into(), can_drop: None, hover: None, drop: None, collect: Rc::new(|_| ()) }
    }
}
impl<T: 'static, C: 'static> DropSpec<T, C> {
    pub fn can_drop(mut self, can: impl Fn(Rc<T>, &DropTargetMonitor) -> bool + 'static) -> Self {
        self.can_drop = Some(Rc::new(can));
        self
    }
    /// Called about once in each frame while the pointer is over it, also when it cannot be dropped here.
    pub fn hover(mut self, hover: impl Fn(Rc<T>, &DropTargetMonitor) + 'static) -> Self {
        self.hover = Some(Rc::new(hover));
        self
    }
    pub fn drop<R: IntoDropResult>(mut self, drop: impl Fn(Rc<T>, &DropTargetMonitor) -> R + 'static) -> Self {
        self.drop = Some(Rc::new(move |item, monitor| drop(item, monitor).into_drop_result()));
        self
    }
    /// What the component shows of it; it renders again only when the answer is another one.
    pub fn collect<D: 'static>(self, collect: impl Fn(&DropTargetMonitor) -> D + 'static) -> DropSpec<T, D> {
        DropSpec {
            accept: self.accept,
            can_drop: self.can_drop,
            hover: self.hover,
            drop: self.drop,
            collect: Rc::new(collect),
        }
    }
}

struct DropTargetImpl<T, C> {
    spec: RefCell<Rc<DropSpec<T, C>>>,
    monitor: DropTargetMonitor,
}
impl<T: 'static, C> DropTargetImpl<T, C> {
    fn spec(&self) -> Rc<DropSpec<T, C>> {
        self.spec.borrow().clone()
    }
    fn item(&self, monitor: &DragDropMonitor) -> Option<Rc<T>> {
        let item = monitor.get_item_as::<T>();
        if item.is_none() {
            let (dragged, wanted) = (monitor.get_item_type().unwrap_or("nothing"), std::any::type_name::<T>());
            web::console::error_1(&format!("dnd: {dragged} is not dragged with a {wanted}").into());
        }
        item
    }
}
impl<T: 'static, C> DropTarget for DropTargetImpl<T, C> {
    fn can_drop(&self, monitor: &DragDropMonitor, _: HandlerId) -> bool {
        match &self.spec().can_drop {
            Some(can_drop) => self.item(monitor).is_some_and(|item| can_drop(item, &self.monitor)),
            None => true,
        }
    }
    fn hover(&self, monitor: &DragDropMonitor, _: HandlerId) {
        if let Some(hover) = &self.spec().hover {
            if let Some(item) = self.item(monitor) {
                hover(item, &self.monitor);
            }
        }
    }
    fn dropped(&self, monitor: &DragDropMonitor, _: HandlerId) -> Option<Rc<dyn Any>> {
        let spec = self.spec();
        let drop = spec.drop.as_ref()?;
        drop(self.item(monitor)?, &self.monitor)
    }
}

/// `useDrop(() => spec, deps)`: answers what `collect` said and what to put on
/// the element to drop on. The spec is made again when `deps` change;
/// [`Always`] is `useDrop({...})` without a function.
pub fn use_drop<D, T, C>(deps: D, spec: impl FnOnce() -> DropSpec<T, C>) -> (C, ConnectNode)
where
    D: PartialEq + 'static,
    T: 'static,
    C: Clone + PartialEq + 'static,
{
    let spec = use_memo(deps, || Same(Rc::new(spec())));
    let manager = use_drag_drop_manager();
    let (monitor, connector, handler) = use_memo(manager.clone(), || {
        let monitor = DropTargetMonitor::new(&manager);
        let handler = Rc::new(DropTargetImpl { spec: RefCell::new(spec.0.clone()), monitor: monitor.clone() });
        (monitor, Same(Rc::new(TargetConnector::new(manager.get_backend()))), handler)
    });

    use_layout_effect(
        (),
        with!((connector) move || {
            connector.reconnect();
            move || connector.disconnect_drop_target()
        }),
    );
    use_effect(
        spec.clone(),
        with!((handler, spec) move || {
            let old = handler.spec.replace(spec.0);
            drop(old);
        }),
    );
    let accept = spec.accept.clone();
    use_layout_effect(
        (manager.clone(), accept.clone()),
        with!((monitor, connector) move || {
            let id = manager.get_registry().add_target(accept, handler);
            monitor.receive_handler_id(id);
            connector.receive_handler_id(id);
            move || report(manager.get_registry().remove_target(id))
        }),
    );

    let collect = with!((monitor, spec) move || (spec.collect)(&monitor));
    let reconnect = with!((connector) move || connector.reconnect());
    let (collected, update) = use_collector(Rc::new(collect), Some(Rc::new(reconnect)));
    use_layout_effect(Always, move || {
        let id = monitor.get_handler_id()?;
        Some(monitor.subscribe_to_state_change(move || update(), Some(vec![id])))
    });
    (collected, use_connect_drop_target(connector))
}
