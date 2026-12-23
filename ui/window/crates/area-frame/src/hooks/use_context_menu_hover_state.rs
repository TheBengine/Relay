// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useContextMenuHoverState.ts

use std::cell::{Cell, RefCell};
use ui::state::context_menu::context_menu;
use view::prelude::*;

#[derive(Clone)]
struct Subscriber {
    id: u32,
    element: ElementRef,
    told: Callback<bool>,
}

thread_local! {
    static SUBSCRIBERS: RefCell<Vec<Subscriber>> = const { RefCell::new(Vec::new()) };
    static DISPOSER: RefCell<Option<rx::Disposer>> = const { RefCell::new(None) };
    static NEXT: Cell<u32> = const { Cell::new(0) };
}

/// One look at the menu for all rows together.
fn sync_subscribers() {
    let target = context_menu().current().and_then(|menu| menu.target);
    let subscribers = SUBSCRIBERS.with_borrow(|all| all.clone());
    for Subscriber { element, told, .. } in subscribers {
        let element = element.get();
        let contains = target.as_ref().is_some_and(|target| {
            element.as_ref().is_some_and(|element| element.contains(Some(target)))
        });
        told.call(contains);
    }
}

fn subscribe(element: ElementRef, told: Callback<bool>) -> impl FnOnce() {
    let id = NEXT.replace(NEXT.get().wrapping_add(1));
    SUBSCRIBERS.with_borrow_mut(|all| all.push(Subscriber { id, element, told }));
    if DISPOSER.with_borrow(Option::is_none) {
        let disposer = rx::autorun(sync_subscribers);
        DISPOSER.set(Some(disposer));
    } else {
        untracked(sync_subscribers);
    }
    move || {
        let is_last = SUBSCRIBERS.with_borrow_mut(|all| {
            all.retain(|subscriber| subscriber.id != id);
            all.is_empty()
        });
        if is_last {
            if let Some(disposer) = DISPOSER.take() {
                disposer.dispose();
            }
        }
    }
}

/// Whether the open context menu was asked for on this element or inside it.
pub fn use_context_menu_hover_state(element: impl Into<ElementRef>, enabled: bool) -> bool {
    let element: ElementRef = element.into();
    let context_menu_open = use_state(|| false);
    use_effect((element.clone(), enabled), move || {
        if !enabled {
            context_menu_open.set(false);
            return None;
        }
        let unsubscribe = subscribe(element, Callback::new(move |open| context_menu_open.set(open)));
        Some(move || {
            unsubscribe();
            context_menu_open.set(false);
        })
    });
    context_menu_open.get()
}
