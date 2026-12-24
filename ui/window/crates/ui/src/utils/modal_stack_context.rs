// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/utils/ModalStackContext.ts

use view::prelude::*;

#[derive(Clone, PartialEq)]
pub struct ModalStackPlacement {
    /// Drawn by the stack, not by itself.
    pub is_stacked: bool,
    pub stack_index: usize,
    pub is_visible: bool,
    pub needs_backdrop: bool,
    pub is_topmost: bool,
    pub restore_focus_on_close: bool,
}

pub static MODAL_STACK_CONTEXT: Context<ModalStackPlacement> = Context::new(|| ModalStackPlacement {
    is_stacked: false,
    stack_index: 0,
    is_visible: true,
    needs_backdrop: true,
    is_topmost: true,
    restore_focus_on_close: true,
});
