// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/LayerManager.ts

//! What lies over the page, in order. Escape closes the topmost.

use std::cell::{Cell, RefCell};
use ui_base::overlay::portal_host::active_portal_host;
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
    owner_document: Document,
}

#[derive(Default)]
pub struct LayerManager {
    layers: RefCell<Vec<Layer>>,
    is_initialized: Cell<bool>,
}

impl LayerManager {
    /// Once, when the window starts.
    pub fn init(&'static self) {
        if !self.is_initialized.replace(true) {
            self.observe_document(&dom::document()).forever();
        }
    }

    pub fn observe_document(&'static self, document: &Document) -> Listener {
        let of = document.clone();
        Listener::with(document, "keydown", Listen::CAPTURE, move |event: web::KeyboardEvent| self.escape(&event, &of))
    }

    fn escape(&self, event: &web::KeyboardEvent, document: &Document) {
        if event.key() != "Escape" {
            return;
        }
        let top = self.layers.borrow().iter().rfind(|layer| layer.owner_document == *document).cloned();
        let Some(top) = top.filter(|top| top.kind == LayerType::Popout || top.on_close.is_some()) else { return };
        event.prevent_default();
        event.stop_immediate_propagation();
        if let Some(on_close) = &top.on_close {
            on_close.run();
        }
        if top.kind == LayerType::Popout {
            self.remove_layer(LayerType::Popout, &top.key);
        }
    }

    /// `owner_document`: `None` is the one in use now. A popout's `on_close` closes it.
    pub fn add_layer(&self, kind: LayerType, key: Str, on_close: Option<Callback>, owner_document: Option<Document>) {
        self.remove_layer(kind, &key);
        let active = || active_portal_host().and_then(|host| host.owner_document());
        let owner_document = owner_document.or_else(active).unwrap_or_else(dom::document);
        self.layers.borrow_mut().push(Layer { kind, key, on_close, owner_document });
    }

    pub fn remove_layer(&self, kind: LayerType, key: &str) {
        self.layers.borrow_mut().retain(|layer| layer.kind != kind || layer.key != *key);
    }

    pub fn is_top_layer(&self, kind: LayerType, key: &str) -> bool {
        self.layers.borrow().last().is_some_and(|layer| layer.kind == kind && layer.key == *key)
    }

    pub fn has_type(&self, kind: LayerType) -> bool {
        self.layers.borrow().iter().any(|layer| layer.kind == kind)
    }

    /// `PopoutCommands.closeAllForDocument`
    pub fn close_popouts(&self, of: &Document) {
        let is_open = |layer: &&Layer| layer.kind == LayerType::Popout && layer.owner_document == *of;
        let closing: Vec<_> = self.layers.borrow().iter().filter(is_open).filter_map(|layer| layer.on_close.clone()).collect();
        closing.iter().for_each(|on_close| on_close.run());
    }

    pub fn close_all(&self) {
        super::modals().pop_all();
        let popouts: Vec<_> = self.layers.take().into_iter().filter(|layer| layer.kind == LayerType::Popout).collect();
        popouts.iter().filter_map(|layer| layer.on_close.as_ref()).for_each(|on_close| on_close.run());
    }
}
