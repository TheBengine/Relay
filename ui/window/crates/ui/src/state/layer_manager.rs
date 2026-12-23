// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/LayerManager.ts

//! What lies on top of the window, in order: Escape closes the last one.
//!
//! A popout says in `on_close` itself how it closes; `closeAll` belongs to who
//! owns modals and popouts.

use std::cell::{Cell, RefCell};
use view::prelude::*;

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
    document: web::Document,
}

thread_local! {
    static LAYERS: RefCell<Vec<Layer>> = const { RefCell::new(Vec::new()) };
    static STARTED: Cell<bool> = const { Cell::new(false) };
}

/// Once, when the window starts.
pub fn init() {
    if !STARTED.replace(true) {
        observe_document(&dom::document()).forever();
    }
}

/// For the document of a window of its own.
pub fn observe_document(document: &web::Document) -> Listener {
    let of = document.clone();
    Listener::with(document, "keydown", Listen::CAPTURE, move |event: web::KeyboardEvent| escape(&of, &event))
}

fn escape(document: &web::Document, event: &web::KeyboardEvent) {
    if event.key() != "Escape" {
        return;
    }
    let top = LAYERS.with_borrow(|layers| layers.iter().rfind(|layer| layer.document == *document).cloned());
    let Some(Layer { kind, key, on_close: Some(on_close), .. }) = top else { return };
    event.prevent_default();
    event.stop_immediate_propagation();
    on_close.run();
    if kind == LayerType::Popout {
        remove_layer(kind, &key);
    }
}

pub fn add_layer(kind: LayerType, key: &str, on_close: Option<Callback>, document: Option<web::Document>) {
    remove_layer(kind, key);
    let of_host = || ui_base::overlay::portal_host::active_portal_host().and_then(|host| host.owner_document());
    let document = document.or_else(of_host).unwrap_or_else(dom::document);
    LAYERS.with_borrow_mut(|layers| layers.push(Layer { kind, key: key.to_owned().into(), on_close, document }));
}

pub fn remove_layer(kind: LayerType, key: &str) {
    LAYERS.with_borrow_mut(|layers| layers.retain(|layer| layer.kind != kind || &*layer.key != key));
}

pub fn is_top_layer(kind: LayerType, key: &str) -> bool {
    LAYERS.with_borrow(|layers| layers.last().is_some_and(|layer| layer.kind == kind && &*layer.key == key))
}

pub fn has_type(kind: LayerType) -> bool {
    LAYERS.with_borrow(|layers| layers.iter().any(|layer| layer.kind == kind))
}
