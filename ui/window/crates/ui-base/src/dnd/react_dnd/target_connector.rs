// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd 16: internals/TargetConnector.ts

use super::{ConnectNode, Same};
use crate::dnd::dnd_core::{Backend, HandlerId, Unsubscribe};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use view::web::Element;

pub(super) struct TargetConnector {
    backend: Option<Rc<dyn Backend>>,
    handler_id: Cell<Option<HandlerId>>,
    last_handler_id: Cell<Option<HandlerId>>,
    node: RefCell<Option<Element>>,
    last_node: RefCell<Option<Element>>,
    unsubscribe: RefCell<Option<Unsubscribe>>,
}

impl TargetConnector {
    pub fn new(backend: Option<Rc<dyn Backend>>) -> Self {
        Self {
            backend,
            handler_id: Cell::default(),
            last_handler_id: Cell::default(),
            node: RefCell::default(),
            last_node: RefCell::default(),
            unsubscribe: RefCell::default(),
        }
    }

    pub fn receive_handler_id(&self, id: HandlerId) {
        if self.handler_id.replace(Some(id)) != Some(id) {
            self.reconnect();
        }
    }

    pub fn reconnect(&self) {
        let id = self.handler_id.get();
        let changed = self.last_handler_id.get() != id || *self.last_node.borrow() != *self.node.borrow();
        if changed {
            self.disconnect_drop_target();
        }
        let Some(id) = id else { return };
        let Some(node) = self.node.borrow().clone() else {
            self.last_node.take();
            return;
        };
        if let (true, Some(backend)) = (changed, &self.backend) {
            self.last_handler_id.set(Some(id));
            self.last_node.replace(Some(node.clone()));
            let unsubscribe = backend.connect_drop_target(id, &node);
            self.unsubscribe.replace(Some(unsubscribe));
        }
    }

    pub fn disconnect_drop_target(&self) {
        let unsubscribe = self.unsubscribe.take();
        if let Some(unsubscribe) = unsubscribe {
            unsubscribe();
        }
    }
}

pub(super) fn use_connect_drop_target(connector: Same<TargetConnector>) -> ConnectNode {
    use_callback(
        connector.clone(),
        with!((connector) move |node| {
            connector.node.replace(node);
            connector.reconnect();
        }),
    )
}
