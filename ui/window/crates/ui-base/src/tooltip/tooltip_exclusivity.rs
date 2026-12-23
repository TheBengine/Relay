// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/tooltip/TooltipExclusivity.ts

use std::cell::{Cell, RefCell};
use view::prelude::*;

thread_local! {
    static NEXT: Cell<u32> = const { Cell::new(0) };
    static ACTIVE: Cell<Option<u32>> = const { Cell::new(None) };
    static HIDE: RefCell<Vec<(u32, Callback)>> = const { RefCell::new(Vec::new()) };
}

fn deactivate(id: u32) {
    if ACTIVE.get() == Some(id) {
        ACTIVE.set(None);
    }
}

/// Only one tooltip at a time: opening another one hides this one.
pub fn use_exclusive_tooltip(is_open: bool, hide: Callback) {
    let id = use_memo((), || {
        NEXT.set(NEXT.get() + 1);
        NEXT.get()
    });
    use_layout_effect((hide.clone(), is_open), move || {
        HIDE.with_borrow_mut(|all| all.push((id, hide)));
        if is_open {
            let before = ACTIVE.replace(Some(id)).filter(|before| *before != id);
            let hide = HIDE.with_borrow(|all| all.iter().find(|(known, _)| Some(*known) == before).map(|(_, hide)| hide.clone()));
            if let Some(hide) = hide {
                hide.run();
            }
        } else {
            deactivate(id);
        }
        move || {
            HIDE.with_borrow_mut(|all| all.retain(|(known, _)| *known != id));
            deactivate(id);
        }
    });
}
