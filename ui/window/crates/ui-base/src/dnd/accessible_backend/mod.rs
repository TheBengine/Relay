// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd-accessible-backend 2.1: KeyboardBackend.js, util/{isKeyboardDragTrigger,getNodeClientOffset,stopEvent}.js

//! Dragging with the keyboard: Ctrl+D (or Command+D) picks up what has the
//! focus, the arrow keys choose a target, Enter or space drops, Escape calls it off.

mod drag_announcer;
mod drag_previewer;
mod drop_target_navigator;
pub mod live_announcer;

use super::dnd_core::{
    report, Backend, BeginDragOptions, DragDropActions, DragDropManager, DragDropMonitor, DragPreviewOptions,
    DragSourceOptions, HandlerId, Outcome, Unsubscribe, Violation,
};
use super::html5_backend::get_node_client_offset;
use drag_announcer::{announce_cancel, announce_drag, announce_drop};
use drag_previewer::DragPreviewer;
use drop_target_navigator::DropTargetNavigator;
use live_announcer::destroy_announcer;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use view::prelude::*;
use view::web::Element;

pub struct KeyboardBackend(Rc<Inner>);

struct Inner {
    actions: DragDropActions,
    monitor: DragDropMonitor,
    on_dnd_mode_changed: fn(bool),
    source_nodes: RefCell<HashMap<HandlerId, Element>>,
    source_preview_nodes: RefCell<HashMap<HandlerId, Element>>,
    /// In the order in which they were connected.
    target_nodes: RefCell<Vec<(HandlerId, Element)>>,
    navigator: RefCell<Option<Rc<DropTargetNavigator>>>,
    previewer: Option<DragPreviewer>,
    handling_first_event: Cell<bool>,
    escape: RefCell<Option<Listener>>,
}

thread_local! {
    static IS_SET_UP: Cell<bool> = const { Cell::new(false) };
}

/// Some events are called "keydown" and have no key, such as those of autofill.
fn key_of(event: &web::KeyboardEvent) -> String {
    js_sys::Reflect::get(event, &"key".into()).ok().and_then(|key| key.as_string()).unwrap_or_default()
}

/// `isKeyboardDragTrigger`. `with_untrusted`: the copy of the event that brought this backend counts as well.
pub fn is_keyboard_drag_trigger(event: &web::KeyboardEvent, with_untrusted: bool) -> bool {
    (with_untrusted && !event.is_trusted())
        || (key_of(event).to_lowercase() == "d" && (event.meta_key() || event.ctrl_key()) && !event.alt_key())
}

fn stop_event(event: &web::Event) {
    event.prevent_default();
    event.stop_immediate_propagation();
}

impl KeyboardBackend {
    /// `on_dnd_mode_changed` hears whether something is dragged with the keyboard.
    pub fn new(manager: &DragDropManager, on_dnd_mode_changed: fn(bool)) -> Self {
        Self(Rc::new(Inner {
            actions: manager.get_actions(),
            monitor: manager.get_monitor().clone(),
            on_dnd_mode_changed,
            source_nodes: RefCell::default(),
            source_preview_nodes: RefCell::default(),
            target_nodes: RefCell::default(),
            navigator: RefCell::default(),
            previewer: DragPreviewer::new(),
            handling_first_event: Cell::new(false),
            escape: RefCell::default(),
        }))
    }

    fn listen(&self, node: &Element, run: impl Fn(&Rc<Inner>, &web::KeyboardEvent) -> Outcome + 'static) -> Listener {
        let inner = Rc::downgrade(&self.0);
        Listener::new(node, "keydown", move |event: web::KeyboardEvent| {
            if let Some(inner) = inner.upgrade() {
                report(run(&inner, &event));
            }
        })
    }
}

impl Backend for KeyboardBackend {
    fn setup(&self) -> Outcome {
        if IS_SET_UP.replace(true) {
            return Err(Violation("Cannot have two Keyboard backends at the same time."));
        }
        self.0.handling_first_event.set(true);
        let inner = Rc::downgrade(&self.0);
        let escape = Listener::with(&dom::window(), "keydown", Listen::CAPTURE, move |event: web::KeyboardEvent| {
            if let Some(inner) = inner.upgrade() {
                report(inner.handle_global_key_down(&event));
            }
        });
        self.0.escape.replace(Some(escape));
        if let Some(previewer) = &self.0.previewer {
            previewer.attach();
        }
        Ok(())
    }

    fn teardown(&self) -> Outcome {
        IS_SET_UP.set(false);
        self.0.escape.take();
        self.0.end_drag(None)?;
        if let Some(previewer) = &self.0.previewer {
            previewer.detach();
        }
        destroy_announcer();
        Ok(())
    }

    fn connect_drag_source(&self, id: HandlerId, node: &Element, _: Option<&DragSourceOptions>) -> Unsubscribe {
        self.0.source_nodes.borrow_mut().insert(id, node.clone());
        let keys = self.listen(node, move |inner, event| inner.handle_drag_start(id, event));
        let inner = self.0.clone();
        Box::new(move || {
            inner.source_nodes.borrow_mut().remove(&id);
            drop(keys);
        })
    }

    fn connect_drag_preview(&self, id: HandlerId, node: &Element, _: Option<&DragPreviewOptions>) -> Unsubscribe {
        self.0.source_preview_nodes.borrow_mut().insert(id, node.clone());
        let inner = self.0.clone();
        Box::new(move || {
            inner.source_preview_nodes.borrow_mut().remove(&id);
        })
    }

    fn connect_drop_target(&self, id: HandlerId, node: &Element) -> Unsubscribe {
        self.0.target_nodes.borrow_mut().push((id, node.clone()));
        let keys = self.listen(node, |inner, event| inner.handle_drop(event));
        // So that it can get the focus.
        if let Some(node) = node.dyn_ref::<HtmlElement>() {
            node.set_tab_index(node.tab_index().max(-1));
        }
        let inner = self.0.clone();
        Box::new(move || {
            inner.target_nodes.borrow_mut().retain(|(known, _)| *known != id);
            drop(keys);
        })
    }
}

impl Inner {
    /// The dragged element and its name; `"null"` where there is none, as JavaScript writes it.
    fn source(&self) -> (Option<Element>, String) {
        match self.monitor.get_source_id() {
            Some(id) => (self.source_nodes.borrow().get(&id).cloned(), id.to_string()),
            None => (None, "null".to_owned()),
        }
    }

    fn handle_global_key_down(&self, event: &web::KeyboardEvent) -> Outcome {
        if self.monitor.is_dragging() && key_of(event) == "Escape" {
            self.end_drag(Some(event))?;
            let (node, name) = self.source();
            announce_cancel(node.as_ref(), &name);
        }
        Ok(())
    }

    fn handle_drag_start(self: &Rc<Self>, id: HandlerId, event: &web::KeyboardEvent) -> Outcome {
        if !is_keyboard_drag_trigger(event, self.handling_first_event.get()) {
            return Ok(());
        }
        self.handling_first_event.set(false);
        if !self.monitor.can_drag_source(Some(id)) {
            return Ok(());
        }
        stop_event(event);
        let Some(node) = self.source_nodes.borrow().get(&id).cloned() else { return Ok(()) };
        let navigator = DropTargetNavigator::new(&node, self);
        self.navigator.replace(Some(navigator));
        let preview = self.source_preview_nodes.borrow().get(&id).cloned();
        if let Some(previewer) = &self.previewer {
            previewer.create_drag_preview(preview.as_ref().unwrap_or(&node));
        }
        self.actions.begin_drag(
            &[id],
            BeginDragOptions {
                publish_source: false,
                client_offset: Some(get_node_client_offset(&node)),
                get_source_client_offset: Some(&|_| Some(get_node_client_offset(&node))),
            },
        )?;
        self.actions.publish_drag_source();
        if let Some(previewer) = &self.previewer {
            previewer.render(&self.monitor);
        }
        (self.on_dnd_mode_changed)(true);
        announce_drag(&node, &id.to_string());
        Ok(())
    }

    fn handle_drop(&self, event: &web::KeyboardEvent) -> Outcome {
        if !matches!(key_of(event).as_str(), " " | "Enter") {
            return Ok(());
        }
        let (node, name) = self.source();
        announce_drop(node.as_ref(), &name);
        // Without a drag it ends here with an error and the key does what it always does.
        self.actions.drop(None)?;
        self.end_drag(Some(event))
    }

    fn end_drag(&self, event: Option<&web::KeyboardEvent>) -> Outcome {
        if let Some(event) = event {
            stop_event(event);
        }
        let navigator = self.navigator.borrow().clone();
        if let Some(navigator) = navigator {
            navigator.disconnect();
        }
        if let Some(previewer) = &self.previewer {
            previewer.clear();
        }
        if self.monitor.is_dragging() {
            self.actions.end_drag()?;
        }
        (self.on_dnd_mode_changed)(false);
        Ok(())
    }
}
