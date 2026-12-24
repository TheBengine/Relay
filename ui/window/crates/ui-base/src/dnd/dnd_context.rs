// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/DndContext.tsx

use super::accessible_backend::{is_keyboard_drag_trigger, KeyboardBackend};
use super::dnd_core::BackendFactory;
use super::html5_backend::Html5Backend;
use super::keyboard_drag_mode::set_keyboard_drag_active;
use super::multi_backend::{BackendEntry, MultiBackend, Transition, MOUSE_TRANSITION};
use super::react_dnd::DndProvider;
use std::rc::Rc;
use view::prelude::*;

const KEYBOARD_TRANSITION: Transition = Transition {
    event: "keydown",
    check: |event| {
        if !is_keyboard_drag_trigger(event.unchecked_ref(), false) {
            return false;
        }
        event.prevent_default();
        true
    },
};

/// With the mouse, or, after Ctrl+D, with the keyboard until the mouse is used again.
const DND_BACKEND: BackendFactory = BackendFactory {
    name: "multi",
    create: |manager| {
        Rc::new(MultiBackend::new(vec![
            BackendEntry { backend: Rc::new(Html5Backend::new(manager)), transition: Some(MOUSE_TRANSITION) },
            BackendEntry {
                backend: Rc::new(KeyboardBackend::new(manager, set_keyboard_drag_active)),
                transition: Some(KEYBOARD_TRANSITION),
            },
        ]))
    },
};

/// Stands around the whole window once.
#[component]
pub fn DndContext(children: Node) -> Node {
    jsx! {
        <DndProvider backend={DND_BACKEND} data-flx="app.dnd-context.dnd-provider">{children}</DndProvider>
    }
}
