// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/hooks/useContextMenuTrigger.ts and features/app/hooks/useContextMenuHoverState.ts

use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;

/// Whether the menu that this component opened is open. `Copy`.
#[derive(Clone, Copy, PartialEq)]
pub struct ContextMenuTrigger {
    open: State<bool>,
    token: Ref<u32>,
}

impl ContextMenuTrigger {
    pub fn is_open(self) -> bool {
        self.open.get()
    }
    /// `withTracking(config).onClose`: call it when the menu opens, and give the answer to the menu as its `on_close`.
    pub fn tracking(self, on_close: Option<Callback>) -> Callback {
        let token = self.token.get().wrapping_add(1);
        self.token.set(token);
        self.open.set(true);
        Callback::new(move |()| {
            if self.token.get() == token {
                self.open.set(false);
            }
            if let Some(on_close) = &on_close {
                on_close.run();
            }
        })
    }
}

pub fn use_context_menu_trigger() -> ContextMenuTrigger {
    ContextMenuTrigger { open: use_state(|| false), token: use_ref(|| 0) }
}

type Ask = Option<Rc<dyn Fn() -> Option<web::Node>>>;
thread_local! {
    static TARGET: RefCell<Ask> = const { RefCell::new(None) };
}

/// The element the open context menu was opened on (`ContextMenu.contextMenu.target.target`).
/// Whoever owns that store says how to ask it, reading observable values.
pub fn set_context_menu_target(ask: impl Fn() -> Option<web::Node> + 'static) {
    TARGET.set(Some(Rc::new(ask)));
}

/// Whether the open context menu was opened on this element or in it: it looks hovered then.
pub fn use_context_menu_hover_state(element: impl Into<ElementRef>, enabled: bool) -> bool {
    let element = element.into();
    let open = use_state(|| false);
    use_effect((element.clone(), enabled), move || {
        if !enabled {
            open.set(false);
            return None;
        }
        let follow = rx::autorun(move || {
            let ask = TARGET.with_borrow(Clone::clone);
            let target = ask.and_then(|ask| ask());
            let is_in = |target: &web::Node| element.get().is_some_and(|element| element.contains(Some(target)));
            open.set(target.as_ref().is_some_and(is_in));
        });
        Some(move || {
            follow.dispose();
            open.set(false);
        })
    });
    open.get()
}
