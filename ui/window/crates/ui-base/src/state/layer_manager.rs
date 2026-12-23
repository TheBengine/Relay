// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/LayerManager.ts

use super::{above, popouts};
use crate::overlay::portal_host::active_portal_host;
use std::cell::{Cell, RefCell};
use view::prelude::*;
use view::web::Document;

rx::store!(pub fn layer_manager() -> LayerManager = LayerManager::default(););

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LayerType {
    ContextMenu,
    Modal,
    Popout,
}

#[derive(Clone)]
struct Layer {
    kind: LayerType,
    key: Str,
    on_close: Option<Callback>,
    document: Document,
}

/// What lies above what: Escape closes the topmost.
#[derive(Default)]
pub struct LayerManager {
    layers: RefCell<Vec<Layer>>,
    is_initialized: Cell<bool>,
}

impl LayerManager {
    /// Called once, when the window starts.
    pub fn init(&'static self) {
        if !self.is_initialized.replace(true) {
            self.observe_document(&dom::document()).forever();
        }
    }
    /// For a window of its own, as long as what it answers lives.
    pub fn observe_document(&'static self, document: &Document) -> Listener {
        let owner = document.clone();
        Listener::with(document, "keydown", Listen::CAPTURE, move |event: web::KeyboardEvent| self.escape(&owner, &event))
    }

    fn escape(&self, document: &Document, event: &web::KeyboardEvent) {
        if event.key() != "Escape" {
            return;
        }
        let top = self.layers.borrow().iter().rfind(|layer| layer.document == *document).cloned();
        let Some(top) = top.filter(|top| top.kind == LayerType::Popout || top.on_close.is_some()) else { return };
        event.prevent_default();
        event.stop_immediate_propagation();
        if let Some(close) = &top.on_close {
            close.run();
        }
        if top.kind == LayerType::Popout {
            self.remove_layer(LayerType::Popout, &top.key);
            popouts().request_close(&top.key);
        }
    }

    /// `document`: that of the active portal host if not said.
    pub fn add_layer(&self, kind: LayerType, key: impl Into<Str>, on_close: Option<Callback>, document: Option<Document>) {
        let key = key.into();
        self.remove_layer(kind, &key);
        let document = document
            .or_else(|| untracked(active_portal_host).and_then(|host| host.owner_document()))
            .unwrap_or_else(dom::document);
        self.layers.borrow_mut().push(Layer { kind, key, on_close, document });
    }
    pub fn remove_layer(&self, kind: LayerType, key: &Str) {
        self.layers.borrow_mut().retain(|layer| !(layer.kind == kind && layer.key == *key));
    }
    pub fn is_top_layer(&self, kind: LayerType, key: &Str) -> bool {
        self.layers.borrow().last().is_some_and(|top| top.kind == kind && top.key == *key)
    }
    pub fn has_type(&self, kind: LayerType) -> bool {
        self.layers.borrow().iter().any(|layer| layer.kind == kind)
    }
    pub fn close_all(&self) {
        above::close_all_modals();
        popouts().close_all();
        self.layers.borrow_mut().clear();
    }
}
