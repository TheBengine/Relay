// SPDX-License-Identifier: AGPL-3.0-or-later

//! What tooltips and popouts must know of menus and windows, whose stores
//! belong to crate `ui`. It says how to ask them, once, when the window starts.

use std::cell::RefCell;
use std::rc::Rc;
use view::web::Document;

type Ask = Option<Rc<dyn Fn(&Document) -> bool>>;
thread_local! {
    static CONTEXT_MENU: RefCell<Ask> = const { RefCell::new(None) };
}

/// `ContextMenu.getContextMenu(document) != null`. Read in renders, so it must read observable values.
pub fn set_context_menu_open(ask: impl Fn(&Document) -> bool + 'static) {
    CONTEXT_MENU.set(Some(Rc::new(ask)));
}
pub fn is_context_menu_open(document: &Document) -> bool {
    let ask = CONTEXT_MENU.with_borrow(Clone::clone);
    ask.is_some_and(|ask| ask(document))
}

thread_local! {
    static CLOSE_MODALS: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
}

/// `ModalCommands.popAll()`, for `layer_manager().close_all()`.
pub fn set_close_all_modals(close: impl Fn() + 'static) {
    CLOSE_MODALS.set(Some(Rc::new(close)));
}
pub(crate) fn close_all_modals() {
    if let Some(close) = CLOSE_MODALS.with_borrow(Clone::clone) {
        close();
    }
}
