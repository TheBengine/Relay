// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd 16: internals/{SourceConnector,wrapConnectorHooks}.ts

use super::{ConnectNode, Same};
use crate::dnd::dnd_core::{Backend, DragPreviewOptions, DragSourceOptions, HandlerId, Unsubscribe};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use view::web::Element;
use view::{IntoRef, RefTarget};

/// One element that is made known to the backend: the source itself or its preview.
struct Part<O> {
    node: RefCell<Option<Element>>,
    options: RefCell<Option<O>>,
    unsubscribe: RefCell<Option<Unsubscribe>>,
    last_node: RefCell<Option<Element>>,
    last_options: RefCell<Option<O>>,
}
impl<O> Default for Part<O> {
    fn default() -> Self {
        Self {
            node: RefCell::default(),
            options: RefCell::default(),
            unsubscribe: RefCell::default(),
            last_node: RefCell::default(),
            last_options: RefCell::default(),
        }
    }
}
impl<O: PartialEq + Clone> Part<O> {
    fn changed(&self) -> bool {
        *self.last_node.borrow() != *self.node.borrow() || *self.last_options.borrow() != *self.options.borrow()
    }
    fn set(&self, node: Option<Element>, options: Option<O>) {
        self.node.replace(node);
        self.options.replace(options);
    }
    fn disconnect(&self) -> bool {
        let unsubscribe = self.unsubscribe.take();
        let connected = unsubscribe.is_some();
        if let Some(unsubscribe) = unsubscribe {
            unsubscribe();
        }
        connected
    }
    /// Connects again when `changed`. Nothing happens while there is no element or no id yet.
    fn connect(
        &self,
        id: Option<HandlerId>,
        changed: bool,
        connect: impl FnOnce(HandlerId, &Element, Option<&O>) -> Unsubscribe,
    ) -> bool {
        let (Some(id), Some(node)) = (id, self.node.borrow().clone()) else {
            if id.is_some() {
                self.last_node.take();
            }
            return false;
        };
        if changed {
            let options = self.options.borrow().clone();
            self.last_node.replace(Some(node.clone()));
            self.last_options.replace(options.clone());
            let unsubscribe = connect(id, &node, options.as_ref());
            self.unsubscribe.replace(Some(unsubscribe));
        }
        changed
    }
}

pub(super) struct SourceConnector {
    backend: Option<Rc<dyn Backend>>,
    handler_id: Cell<Option<HandlerId>>,
    last_handler_id: Cell<Option<HandlerId>>,
    source: Part<DragSourceOptions>,
    preview: Part<DragPreviewOptions>,
}

impl SourceConnector {
    pub fn new(backend: Option<Rc<dyn Backend>>) -> Self {
        Self {
            backend,
            handler_id: Cell::default(),
            last_handler_id: Cell::default(),
            source: Part::default(),
            preview: Part::default(),
        }
    }

    pub fn receive_handler_id(&self, id: HandlerId) {
        if self.handler_id.replace(Some(id)) != Some(id) {
            self.reconnect();
        }
    }

    pub fn set_source_options(&self, options: Option<DragSourceOptions>) {
        self.source.options.replace(options);
    }
    pub fn set_preview_options(&self, options: Option<DragPreviewOptions>) {
        self.preview.options.replace(options);
    }

    pub fn reconnect(&self) {
        let changed = self.reconnect_drag_source();
        self.reconnect_drag_preview(changed);
    }

    fn reconnect_drag_source(&self) -> bool {
        let Some(backend) = &self.backend else { return false };
        let id = self.handler_id.get();
        let changed = self.last_handler_id.get() != id || self.source.changed();
        if changed {
            self.disconnect_drag_source();
        }
        if self.source.connect(id, changed, |id, node, options| backend.connect_drag_source(id, node, options)) {
            self.last_handler_id.set(id);
        }
        changed
    }

    fn reconnect_drag_preview(&self, force: bool) {
        let Some(backend) = &self.backend else { return };
        let id = self.handler_id.get();
        let changed = force || self.last_handler_id.get() != id || self.preview.changed();
        // Read before: taking the old one off forgets the element as well.
        let node = self.preview.node.borrow().clone();
        if changed {
            self.disconnect_drag_preview();
        }
        let after = self.preview.node.replace(node);
        if self.preview.connect(id, changed, |id, node, options| backend.connect_drag_preview(id, node, options)) {
            self.last_handler_id.set(id);
        }
        self.preview.node.replace(after);
    }

    pub fn disconnect_drag_source(&self) {
        self.source.disconnect();
    }
    pub fn disconnect_drag_preview(&self) {
        if self.preview.disconnect() {
            self.preview.node.take();
        }
    }

    fn connect_drag_source(&self, node: Option<Element>) {
        self.source.set(node, None);
        self.reconnect_drag_source();
    }
    fn connect_drag_preview(&self, node: Option<Element>, options: Option<DragPreviewOptions>) {
        self.preview.set(node, options);
        self.reconnect_drag_preview(false);
    }
}

pub(super) fn use_connect_drag_source(connector: Same<SourceConnector>) -> ConnectNode {
    use_callback(connector.clone(), with!((connector) move |node| connector.connect_drag_source(node)))
}

/// What the browser shows under the pointer; without one the source itself. As a `ref`, or for a
/// drag that draws its own: `preview.connect_with(&get_empty_image(), DragPreviewOptions { .. })` in an effect.
#[derive(Clone, PartialEq)]
pub struct ConnectDragPreview {
    connector: Same<SourceConnector>,
    refer: ConnectNode,
}
impl ConnectDragPreview {
    pub fn call(&self, node: Option<Element>) {
        self.refer.call(node);
    }
    pub fn connect_with(&self, node: &Element, options: DragPreviewOptions) {
        self.connector.connect_drag_preview(Some(node.clone()), Some(options));
    }
}
impl IntoRef<()> for ConnectDragPreview {
    fn into_ref(self) -> Option<RefTarget> {
        self.refer.into_ref()
    }
}

pub(super) fn use_connect_drag_preview(connector: Same<SourceConnector>) -> ConnectDragPreview {
    let refer =
        use_callback(connector.clone(), with!((connector) move |node| connector.connect_drag_preview(node, None)));
    ConnectDragPreview { connector, refer }
}
