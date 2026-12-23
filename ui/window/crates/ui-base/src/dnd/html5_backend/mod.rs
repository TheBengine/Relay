// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd-html5-backend 16: index.ts, HTML5BackendImpl.ts
//
// The browser's own drags. What the source does only for Firefox, Safari and
// Internet Explorer is left out.

mod enter_leave_counter;
mod native_drag_sources;
mod offset_utils;

pub use native_drag_sources::{NativeItem, NativeTypes};
pub(crate) use offset_utils::get_node_client_offset;
pub use offset_utils::get_empty_image;

use super::dnd_core::{
    report, Backend, BackendFactory, BeginDragOptions, DragDropActions, DragDropManager, DragDropMonitor,
    DragPreviewOptions, DragSourceOptions, HandlerId, HandlerRegistry, ItemType, Outcome, Unsubscribe, Violation,
    XYCoord,
};
use enter_leave_counter::{is_node_in_document, EnterLeaveCounter};
use native_drag_sources::{is_native_type, match_native_item_type, NativeDragSource};
use offset_utils::{get_drag_preview_offset, get_event_client_offset};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use view::prelude::*;
use view::web::{DataTransfer, DragEvent, Element, Event, EventTarget};

/// `HTML5Backend`: `<DndProvider backend={HTML5_BACKEND}>`.
pub const HTML5_BACKEND: BackendFactory =
    BackendFactory { name: "html5", create: |manager| Rc::new(Html5Backend::new(manager)) };

/// How long after the start a moving mouse means that the browser forgot to end the drag.
const MOUSE_MOVE_TIMEOUT: i32 = 1000;

pub(super) struct Html5Backend(Rc<Inner>);

struct Inner {
    actions: DragDropActions,
    monitor: DragDropMonitor,
    registry: HandlerRegistry,
    enter_leave_counter: RefCell<EnterLeaveCounter>,

    source_preview_nodes: RefCell<HashMap<HandlerId, (Element, Option<DragPreviewOptions>)>>,
    source_nodes: RefCell<HashMap<HandlerId, (Element, Option<DragSourceOptions>)>>,

    drag_start_source_ids: RefCell<Vec<HandlerId>>,
    drop_target_ids: RefCell<Vec<HandlerId>>,
    drag_enter_target_ids: RefCell<Vec<HandlerId>>,
    drag_over_target_ids: RefCell<Vec<HandlerId>>,
    current_native_source: RefCell<Option<Rc<NativeDragSource>>>,
    current_native_handle: Cell<Option<HandlerId>>,
    current_drag_source_node: RefCell<Option<EventTarget>>,
    alt_key_pressed: Cell<bool>,
    mouse_move_timeout_timer: RefCell<Option<Timer>>,
    mouse_move: RefCell<Option<Listener>>,
    last_client_offset: Cell<Option<XYCoord>>,
    hover_frame: RefCell<Option<Frame>>,
    listeners: RefCell<Vec<Listener>>,
}

thread_local! {
    static IS_SET_UP: Cell<bool> = const { Cell::new(false) };
}

type Handle<E> = fn(&Rc<Inner>, &E) -> Outcome;

impl Html5Backend {
    pub fn new(manager: &DragDropManager) -> Self {
        Self(Rc::new(Inner {
            actions: manager.get_actions(),
            monitor: manager.get_monitor().clone(),
            registry: manager.get_registry().clone(),
            enter_leave_counter: RefCell::default(),
            source_preview_nodes: RefCell::default(),
            source_nodes: RefCell::default(),
            drag_start_source_ids: RefCell::default(),
            drop_target_ids: RefCell::default(),
            drag_enter_target_ids: RefCell::default(),
            drag_over_target_ids: RefCell::default(),
            current_native_source: RefCell::default(),
            current_native_handle: Cell::default(),
            current_drag_source_node: RefCell::default(),
            alt_key_pressed: Cell::default(),
            mouse_move_timeout_timer: RefCell::default(),
            mouse_move: RefCell::default(),
            last_client_offset: Cell::default(),
            hover_frame: RefCell::default(),
            listeners: RefCell::default(),
        }))
    }
}

impl Backend for Html5Backend {
    fn setup(&self) -> Outcome {
        if IS_SET_UP.replace(true) {
            return Err(Violation("Cannot have two HTML5 backends at the same time."));
        }
        let on = |kind, capture, run: Handle<DragEvent>| self.0.listen(&dom::window(), kind, capture, run);
        let listeners = vec![
            on("dragstart", false, Inner::handle_top_drag_start),
            on("dragstart", true, Inner::handle_top_drag_start_capture),
            on("dragend", true, Inner::handle_top_drag_end_capture),
            on("dragenter", false, Inner::handle_top_drag_enter),
            on("dragenter", true, Inner::handle_top_drag_enter_capture),
            on("dragleave", true, Inner::handle_top_drag_leave_capture),
            on("dragover", false, Inner::handle_top_drag_over),
            on("dragover", true, Inner::handle_top_drag_over_capture),
            on("drop", false, Inner::handle_top_drop),
            on("drop", true, Inner::handle_top_drop_capture),
        ];
        self.0.listeners.replace(listeners);
        Ok(())
    }

    fn teardown(&self) -> Outcome {
        IS_SET_UP.set(false);
        let listeners = self.0.listeners.take();
        drop(listeners);
        self.0.clear_current_drag_source_node();
        Ok(())
    }

    fn connect_drag_preview(
        &self,
        id: HandlerId,
        node: &Element,
        options: Option<&DragPreviewOptions>,
    ) -> Unsubscribe {
        self.0.source_preview_nodes.borrow_mut().insert(id, (node.clone(), options.cloned()));
        let inner = self.0.clone();
        Box::new(move || {
            inner.source_preview_nodes.borrow_mut().remove(&id);
        })
    }

    fn connect_drag_source(&self, id: HandlerId, node: &Element, options: Option<&DragSourceOptions>) -> Unsubscribe {
        self.0.source_nodes.borrow_mut().insert(id, (node.clone(), options.cloned()));
        let _ = node.set_attribute("draggable", "true");
        let ids = Rc::downgrade(&self.0);
        let start = Listener::new(node, "dragstart", move |event: DragEvent| {
            if let Some(inner) = ids.upgrade().filter(|_| !event.default_prevented()) {
                inner.drag_start_source_ids.borrow_mut().insert(0, id);
            }
        });
        let (inner, node) = (self.0.clone(), node.clone());
        Box::new(move || {
            inner.source_nodes.borrow_mut().remove(&id);
            drop(start);
            let _ = node.set_attribute("draggable", "false");
        })
    }

    fn connect_drop_target(&self, id: HandlerId, node: &Element) -> Unsubscribe {
        let on = |kind, ids: fn(&Inner) -> &RefCell<Vec<HandlerId>>| {
            let inner = Rc::downgrade(&self.0);
            Listener::new(node, kind, move |_: DragEvent| {
                if let Some(inner) = inner.upgrade() {
                    ids(&inner).borrow_mut().insert(0, id);
                }
            })
        };
        let listeners = [
            on("dragenter", |inner| &inner.drag_enter_target_ids),
            on("dragover", |inner| &inner.drag_over_target_ids),
            on("drop", |inner| &inner.drop_target_ids),
        ];
        Box::new(move || drop(listeners))
    }
}

impl Inner {
    fn listen<E: JsCast + 'static>(
        self: &Rc<Self>,
        on: &EventTarget,
        kind: &'static str,
        capture: bool,
        run: Handle<E>,
    ) -> Listener {
        let inner = Rc::downgrade(self);
        Listener::with(on, kind, Listen { capture, ..Listen::default() }, move |event: E| {
            if let Some(inner) = inner.upgrade() {
                report(run(&inner, &event));
            }
        })
    }

    fn get_current_drop_effect(&self) -> &'static str {
        if self.is_dragging_native_item() {
            return "copy";
        }
        let of_source = self.monitor.get_source_id().and_then(|id| {
            self.source_nodes.borrow().get(&id).and_then(|(_, options)| options.as_ref()?.drop_effect)
        });
        of_source.unwrap_or(if self.alt_key_pressed.get() { "copy" } else { "move" })
    }

    fn get_current_source_preview_node_options(&self) -> DragPreviewOptions {
        self.monitor
            .get_source_id()
            .and_then(|id| self.source_preview_nodes.borrow().get(&id).and_then(|(_, options)| options.clone()))
            .unwrap_or_default()
    }

    fn get_source_client_offset(&self, id: HandlerId) -> Option<XYCoord> {
        let node = self.source_nodes.borrow().get(&id).map(|(node, _)| node.clone());
        node.map(|node| get_node_client_offset(&node))
    }

    fn is_dragging_native_item(&self) -> bool {
        is_native_type(self.monitor.get_item_type())
    }

    fn begin_drag_native_item(&self, item_type: ItemType, transfer: Option<DataTransfer>) -> Outcome {
        self.clear_current_drag_source_node();
        let source = Rc::new(NativeDragSource::default());
        source.load_data_transfer(transfer);
        self.current_native_source.replace(Some(source.clone()));
        let handle = self.registry.add_source(item_type, source);
        self.current_native_handle.set(Some(handle));
        self.actions.begin_drag(&[handle], BeginDragOptions::default())
    }

    fn end_drag_native_item(&self) -> Outcome {
        if !self.is_dragging_native_item() {
            return Ok(());
        }
        self.actions.end_drag()?;
        if let Some(handle) = self.current_native_handle.get() {
            self.registry.remove_source(handle)?;
        }
        self.current_native_handle.set(None);
        self.current_native_source.take();
        Ok(())
    }

    fn load_data_transfer(&self, event: &DragEvent) {
        if self.is_dragging_native_item() {
            if let Some(source) = &*self.current_native_source.borrow() {
                source.load_data_transfer(event.data_transfer());
            }
        }
    }

    fn end_drag_if_source_was_removed_from_dom(self: &Rc<Self>, _: &Event) -> Outcome {
        let node = self.current_drag_source_node.borrow().clone();
        if node.is_none_or(|node| is_node_in_document(node.dyn_ref())) {
            return Ok(());
        }
        if self.clear_current_drag_source_node() && self.monitor.is_dragging() {
            self.actions.end_drag()?;
        }
        self.cancel_hover();
        Ok(())
    }

    fn set_current_drag_source_node(self: &Rc<Self>, node: Option<EventTarget>) {
        self.clear_current_drag_source_node();
        self.current_drag_source_node.replace(node);
        // A mouse that moves during a drag means that it is over and its source gone from the page,
        // so that the browser had nobody to tell.
        let inner = Rc::downgrade(self);
        let timer = Timer::after(MOUSE_MOVE_TIMEOUT, move || {
            if let Some(inner) = inner.upgrade() {
                let moved =
                    inner.listen(&dom::window(), "mousemove", true, Inner::end_drag_if_source_was_removed_from_dom);
                inner.mouse_move.replace(Some(moved));
            }
        });
        self.mouse_move_timeout_timer.replace(Some(timer));
    }

    fn clear_current_drag_source_node(&self) -> bool {
        if self.current_drag_source_node.take().is_none() {
            return false;
        }
        self.mouse_move_timeout_timer.take();
        self.mouse_move.take();
        true
    }

    fn schedule_hover(self: &Rc<Self>, target_ids: Vec<HandlerId>) {
        if self.hover_frame.borrow().is_some() {
            return;
        }
        let inner = Rc::downgrade(self);
        let frame = Frame::next(move |_| {
            let Some(inner) = inner.upgrade() else { return };
            if inner.monitor.is_dragging() {
                let outcome = inner.actions.hover(&target_ids, inner.last_client_offset.get());
                if outcome.is_err() {
                    return report(outcome);
                }
            }
            inner.hover_frame.take();
        });
        self.hover_frame.replace(Some(frame));
    }

    fn cancel_hover(&self) {
        self.hover_frame.take();
    }

    // ---- the page's listeners, in the order in which an event meets them ----

    fn handle_top_drag_start_capture(self: &Rc<Self>, _: &DragEvent) -> Outcome {
        self.clear_current_drag_source_node();
        self.drag_start_source_ids.take();
        Ok(())
    }

    fn handle_top_drag_start(self: &Rc<Self>, event: &DragEvent) -> Outcome {
        if event.default_prevented() {
            return Ok(());
        }
        let source_ids = self.drag_start_source_ids.take();
        let client_offset = get_event_client_offset(event);

        // A drop that was missed, or a drag that died.
        if self.monitor.is_dragging() {
            self.actions.end_drag()?;
            self.cancel_hover();
        }

        self.actions.begin_drag(
            &source_ids,
            BeginDragOptions {
                publish_source: false,
                client_offset: Some(client_offset),
                get_source_client_offset: Some(&|id| self.get_source_client_offset(id)),
            },
        )?;

        let transfer = event.data_transfer();
        let native_type = match_native_item_type(transfer.as_ref());
        if self.monitor.is_dragging() {
            if let Some(transfer) = &transfer {
                self.set_drag_image(transfer, client_offset);
                let _ = transfer.set_data("application/json", "[object Object]");
            }
            self.set_current_drag_source_node(event.target());
            if self.get_current_source_preview_node_options().capture_dragging_state {
                self.actions.publish_drag_source();
            } else {
                // In the next turn: the browser takes its picture of the source as it is now.
                let actions = self.actions.clone();
                view::set_timeout(0, move || actions.publish_drag_source());
            }
        } else if let Some(native_type) = native_type {
            // A link or marked text dragged on the page itself.
            self.begin_drag_native_item(native_type, None)?;
        } else {
            event.prevent_default();
        }
        Ok(())
    }

    fn set_drag_image(&self, transfer: &DataTransfer, client_offset: XYCoord) {
        let Some(id) = self.monitor.get_source_id() else { return };
        let source = self.source_nodes.borrow().get(&id).map(|(node, _)| node.clone());
        let preview = self.source_preview_nodes.borrow().get(&id).map(|(node, _)| node.clone());
        let (Some(source), Some(preview)) = (source.clone(), preview.or(source)) else { return };
        let options = self.get_current_source_preview_node_options();
        let offset = get_drag_preview_offset(&source, &preview, client_offset, &options);
        // As JavaScript makes whole numbers: what is none becomes 0.
        let whole = |value: f64| if value.is_finite() { value as i32 } else { 0 };
        transfer.set_drag_image(&preview, whole(offset.x), whole(offset.y));
    }

    fn handle_top_drag_end_capture(self: &Rc<Self>, _: &DragEvent) -> Outcome {
        if self.clear_current_drag_source_node() && self.monitor.is_dragging() {
            self.actions.end_drag()?;
        }
        self.cancel_hover();
        Ok(())
    }

    fn handle_top_drag_enter_capture(self: &Rc<Self>, event: &DragEvent) -> Outcome {
        self.drag_enter_target_ids.take();
        self.load_data_transfer(event);
        let is_first_enter = self.enter_leave_counter.borrow_mut().enter(event.target());
        if !is_first_enter || self.monitor.is_dragging() {
            return Ok(());
        }
        let transfer = event.data_transfer();
        match match_native_item_type(transfer.as_ref()) {
            // A file or link from outside.
            Some(native_type) => self.begin_drag_native_item(native_type, transfer),
            None => Ok(()),
        }
    }

    fn handle_top_drag_enter(self: &Rc<Self>, event: &DragEvent) -> Outcome {
        let target_ids = self.drag_enter_target_ids.take();
        if !self.monitor.is_dragging() {
            return Ok(());
        }
        self.alt_key_pressed.set(event.alt_key());
        // The target may move away because of this; "dragover" would come nevertheless.
        if !target_ids.is_empty() {
            self.actions.hover(&target_ids, Some(get_event_client_offset(event)))?;
        }
        if self.can_drop_on_any(&target_ids) {
            event.prevent_default();
            self.show_drop_effect(event, self.get_current_drop_effect());
        }
        Ok(())
    }

    fn can_drop_on_any(&self, target_ids: &[HandlerId]) -> bool {
        target_ids.iter().any(|id| self.monitor.can_drop_on_target(Some(*id)))
    }
    fn show_drop_effect(&self, event: &DragEvent, effect: &str) {
        if let Some(transfer) = event.data_transfer() {
            transfer.set_drop_effect(effect);
        }
    }

    fn handle_top_drag_over_capture(self: &Rc<Self>, event: &DragEvent) -> Outcome {
        self.drag_over_target_ids.take();
        self.load_data_transfer(event);
        Ok(())
    }

    fn handle_top_drag_over(self: &Rc<Self>, event: &DragEvent) -> Outcome {
        let target_ids = self.drag_over_target_ids.take();
        if !self.monitor.is_dragging() {
            // Something we do not know: dropped, it must not replace the page.
            event.prevent_default();
            self.show_drop_effect(event, "none");
            return Ok(());
        }
        self.alt_key_pressed.set(event.alt_key());
        self.last_client_offset.set(Some(get_event_client_offset(event)));
        self.schedule_hover(target_ids.clone());
        let can_drop = self.can_drop_on_any(&target_ids);
        event.prevent_default();
        if can_drop {
            self.show_drop_effect(event, self.get_current_drop_effect());
        } else if !self.is_dragging_native_item() {
            self.show_drop_effect(event, "none");
        }
        Ok(())
    }

    fn handle_top_drag_leave_capture(self: &Rc<Self>, event: &DragEvent) -> Outcome {
        if self.is_dragging_native_item() {
            event.prevent_default();
        }
        if !self.enter_leave_counter.borrow_mut().leave(event.target()) {
            return Ok(());
        }
        if self.is_dragging_native_item() {
            let inner = self.clone();
            view::set_timeout(0, move || report(inner.end_drag_native_item()));
        }
        self.cancel_hover();
        Ok(())
    }

    fn handle_top_drop_capture(self: &Rc<Self>, event: &DragEvent) -> Outcome {
        self.drop_target_ids.take();
        if self.is_dragging_native_item() {
            event.prevent_default();
            self.load_data_transfer(event);
        } else if match_native_item_type(event.data_transfer().as_ref()).is_some() {
            // Links and pictures behave like native drags also when they are sources of ours.
            event.prevent_default();
        }
        self.enter_leave_counter.borrow_mut().reset();
        Ok(())
    }

    fn handle_top_drop(self: &Rc<Self>, event: &DragEvent) -> Outcome {
        let target_ids = self.drop_target_ids.take();
        self.actions.hover(&target_ids, Some(get_event_client_offset(event)))?;
        self.actions.drop(Some(self.get_current_drop_effect()))?;
        if self.is_dragging_native_item() {
            self.end_drag_native_item()?;
        } else if self.monitor.is_dragging() {
            self.actions.end_drag()?;
        }
        self.cancel_hover();
        Ok(())
    }
}
