// SPDX-License-Identifier: AGPL-3.0-or-later

//! `ComponentBus` with `FOCUS_TEXTAREA`: asks the text field of a channel to take the focus.

use base::Id;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FocusTextarea {
    /// None: the one that is shown.
    pub channel_id: Option<Id>,
    pub enter_keyboard_mode: bool,
}

type Listener = Rc<dyn Fn(FocusTextarea)>;
thread_local! {
    static LISTENERS: RefCell<Vec<(u64, Listener)>> = const { RefCell::new(Vec::new()) };
    static LAST: Cell<u64> = const { Cell::new(0) };
}

#[must_use = "it stops listening when this is dropped"]
pub struct FocusTextareaListener(u64);

impl Drop for FocusTextareaListener {
    fn drop(&mut self) {
        let gone = LISTENERS.with_borrow_mut(|all| {
            let at = all.iter().position(|(number, _)| *number == self.0)?;
            Some(all.remove(at))
        });
        drop(gone);
    }
}

pub fn on_focus_textarea(listener: impl Fn(FocusTextarea) + 'static) -> FocusTextareaListener {
    let number = LAST.get() + 1;
    LAST.set(number);
    LISTENERS.with_borrow_mut(|all| all.push((number, Rc::new(listener))));
    FocusTextareaListener(number)
}

pub fn focus_textarea(asked: FocusTextarea) {
    let all: Vec<Listener> = LISTENERS.with_borrow(|all| all.iter().map(|(_, listener)| listener.clone()).collect());
    all.iter().for_each(|listener| listener(asked));
}
