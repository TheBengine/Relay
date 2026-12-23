// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/LexicalUndoRedoRegistry.ts

//! Whether the field the context menu is opened on has something to undo.

use crate::core::commands::*;
use crate::core::editor::Editor;
use std::cell::Cell;
use std::collections::HashMap;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UndoRedoState {
    pub can_undo: bool,
    pub can_redo: bool,
}

thread_local! {
    static STATES: RefCell<HashMap<u32, Rc<Cell<UndoRedoState>>>> = RefCell::default();
}

pub fn register_context_menu_undo_redo(editor: &Editor) -> Off {
    let state = Rc::new(Cell::new(UndoRedoState::default()));
    let id = editor.id();
    STATES.with_borrow_mut(|states| states.insert(id, state.clone()));
    let for_redo = state.clone();
    off_all([
        editor.on_command(CAN_UNDO, Priority::Low, move |can_undo| {
            state.set(UndoRedoState { can_undo: *can_undo, ..state.get() });
            false
        }),
        editor.on_command(CAN_REDO, Priority::Low, move |can_redo| {
            for_redo.set(UndoRedoState { can_redo: *can_redo, ..for_redo.get() });
            false
        }),
        Box::new(move || {
            STATES.with_borrow_mut(|states| states.remove(&id));
        }),
    ])
}

/// Nothing for a field that did not register.
pub fn context_menu_undo_redo(editor: &Editor) -> Option<UndoRedoState> {
    STATES.with_borrow(|states| states.get(&editor.id()).map(|state| state.get()))
}
