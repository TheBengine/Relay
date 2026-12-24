// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/utils/PushToTalkModeReconcile.ts

use crate::input::input_keybind::input_keybind;

pub fn react_to_push_to_talk_mode_changes(on_change: impl Fn() + 'static) -> rx::Disposer {
    let mode = || (input_keybind().is_push_to_talk_effective(), input_keybind().is_push_to_mute_effective());
    rx::reaction(mode, move |_, _| on_change())
}
