// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/utils/HookShortcutIds.ts

use crate::input::keybind_commands::KeybindCommand;
use ui::keybind_hint::KeyCombo;

fn combo_modifier_signature(combo: &KeyCombo) -> String {
    let held = [
        (combo.ctrl_or_meta, "mod"),
        (combo.ctrl, "ctrl"),
        (combo.alt, "alt"),
        (combo.shift, "shift"),
        (combo.meta, "meta"),
    ];
    held.iter().filter(|(held, _)| *held).map(|(_, name)| *name).collect::<Vec<_>>().join("+")
}

pub fn hook_shortcut_id_for_action(action: KeybindCommand, combo: &KeyCombo) -> Option<String> {
    let (action, modifiers) = (action.as_str(), combo_modifier_signature(combo));
    if let Some(button) = combo.mouse_button {
        return Some(format!("mouse:{action}:{modifiers}:{button}"));
    }
    let code = combo.code.as_deref().filter(|code| !code.is_empty());
    let trigger = code.unwrap_or(&combo.key);
    (!trigger.is_empty()).then(|| format!("key:{action}:{modifiers}:{trigger}:{}", combo.key))
}
