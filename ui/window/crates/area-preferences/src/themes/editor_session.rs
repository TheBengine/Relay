// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/EditorSession.ts

use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;

type Capture = Rc<dyn Fn()>;
thread_local! {
    static OPENED_CSS: RefCell<Vec<(Str, Str)>> = const { RefCell::new(Vec::new()) };
    static LIVE_EDITOR_CAPTURE: RefCell<Option<Capture>> = const { RefCell::new(None) };
}

/// The CSS of a file as it was when the editor opened it first.
pub fn read_opened_css(key: &str, current: &str) -> Str {
    OPENED_CSS.with_borrow_mut(|opened| {
        if let Some((_, css)) = opened.iter().find(|(known, _)| **known == *key) {
            return css.clone();
        }
        let css: Str = current.to_owned().into();
        opened.push((key.to_owned().into(), css.clone()));
        css
    })
}
pub fn forget_opened_css() {
    OPENED_CSS.take();
}

pub fn register_live_editor_capture(capture: impl Fn() + 'static) -> Cleanup {
    let capture: Capture = Rc::new(capture);
    LIVE_EDITOR_CAPTURE.set(Some(capture.clone()));
    Cleanup::new(move || {
        LIVE_EDITOR_CAPTURE.with_borrow_mut(|live| {
            if live.as_ref().is_some_and(|live| Rc::ptr_eq(live, &capture)) {
                *live = None;
            }
        });
    })
}
/// Keeps the undo steps of the open editor for the next time.
pub fn flush_editor_history() {
    if let Some(capture) = LIVE_EDITOR_CAPTURE.with_borrow(Clone::clone) {
        capture();
    }
}
