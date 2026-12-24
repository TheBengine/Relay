// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/KeyboardModeListener.ts

use crate::awaiting::user_area::focus_composer;
use router::use_location;
use ui_base::accessibility::{is_auth_path, use_keyboard_mode_listener};
use view::prelude::*;

/// Keyboard mode with what the window has to say about it: which page it is, and where the message box is.
#[component]
pub fn KeyboardModeListener() -> Node {
    let focus_message_box = use_callback((), |()| focus_composer(true));
    use_keyboard_mode_listener(is_auth_path(&use_location().pathname()), focus_message_box);
    Node::Empty
}
