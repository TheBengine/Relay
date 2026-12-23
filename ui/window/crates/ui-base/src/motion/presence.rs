// SPDX-License-Identifier: AGPL-3.0-or-later
// After framer-motion/src/components/AnimatePresence

use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PresenceMode {
    /// What comes and what goes are there together.
    #[default]
    Sync,
    /// The new one comes when the old one is gone.
    Wait,
}

#[component]
pub fn AnimatePresence(
    #[default(true)] initial: bool,
    #[default(PresenceMode::Sync)] mode: PresenceMode,
    on_exit_complete: Option<Callback>,
    children: Node,
    #[rest] rest: Attrs,
) -> Node {
    children
}

/// False while the element stays only for its last movement.
pub fn use_is_present() -> bool {
    true
}
