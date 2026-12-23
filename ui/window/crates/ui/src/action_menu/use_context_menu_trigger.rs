// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/hooks/useContextMenuTrigger.ts

use crate::state::context_menu::ContextMenuConfig;
use view::prelude::*;

/// For a button that looks pressed while the menu it opened is there.
#[derive(Clone, Copy, PartialEq)]
pub struct ContextMenuTrigger {
    is_open: State<bool>,
    last: Ref<u32>,
}

pub fn use_context_menu_trigger() -> ContextMenuTrigger {
    ContextMenuTrigger { is_open: use_state(|| false), last: use_ref(|| 0) }
}

impl ContextMenuTrigger {
    pub fn is_open(self) -> bool {
        self.is_open.get()
    }

    /// Give this to the command that opens the menu, at that moment.
    pub fn with_tracking(self, config: ContextMenuConfig) -> ContextMenuConfig {
        let this = self.last.get().wrapping_add(1);
        self.last.set(this);
        self.is_open.set(true);
        let on_close = config.on_close.clone();
        let closed = move || {
            if self.last.get() == this {
                self.is_open.set(false);
            }
            if let Some(on_close) = &on_close {
                on_close.run();
            }
        };
        ContextMenuConfig { on_close: Some(Callback::new(move |()| closed())), ..config }
    }
}
