// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/keybind_hint/KeybindHint.tsx

use super::keybind_utils::{
    format_primary_key_symbol, get_primary_key_for_combo_display, is_primary_key_already_represented_by_modifier,
    is_shift_key_name, letter_or_digit, KeyCombo,
};
use crate::accessibility::accessibility;
use crate::utils::platform_helpers::is_apple_platform;
use css::KeybindHint as styles;
use view::prelude::*;

struct KeyPart {
    label: Str,
    is_symbol: bool,
}

fn format_key_parts(combo: &KeyCombo, mac: bool) -> Vec<KeyPart> {
    let mut parts = Vec::new();
    let mut push = |label: Str, is_symbol| parts.push(KeyPart { label, is_symbol });
    let for_mac = |symbol: &'static str, name: &'static str| (if mac { symbol } else { name }.into(), mac);
    let modifiers = [
        (combo.ctrl, "⌃", "Ctrl"),
        (combo.ctrl_or_meta && !combo.ctrl, "⌘", "Ctrl"),
        (combo.meta, "⌘", "Win"),
        (combo.shift, "⇧", "Shift"),
        (combo.alt, "⌥", "Alt"),
    ];
    for (_, symbol, name) in modifiers.into_iter().filter(|(held, ..)| *held) {
        let (label, is_symbol) = for_mac(symbol, name);
        push(label, is_symbol);
    }
    if is_primary_key_already_represented_by_modifier(combo) {
        return parts;
    }
    let (label, is_symbol) = match get_primary_key_for_combo_display(combo) {
        "" => return parts,
        " " | "Spacebar" | "Space" => ("Space".into(), false),
        "ArrowUp" => ("↑".into(), true),
        "ArrowDown" => ("↓".into(), true),
        "ArrowLeft" => ("←".into(), true),
        "ArrowRight" => ("→".into(), true),
        "Enter" => for_mac("↵", "Enter"),
        "Escape" => ("Esc".into(), false),
        "Tab" => ("Tab".into(), false),
        "Backspace" => for_mac("⌫", "Backspace"),
        "PageUp" => ("PgUp".into(), false),
        "PageDown" => ("PgDn".into(), false),
        key if is_shift_key_name(key) => ("Shift".into(), false),
        key => match letter_or_digit(key) {
            Some(letter) => (letter.to_owned().into(), false),
            None if base::text::utf16_len(key) == 1 => (key.to_uppercase().into(), false),
            None => (format_primary_key_symbol(key, mac), false),
        },
    };
    push(label, is_symbol);
    parts
}

pub fn format_key_hint_text(combo: &KeyCombo) -> String {
    let parts = format_key_parts(combo, is_apple_platform());
    parts.iter().map(|part| part.label.as_str()).collect::<Vec<_>>().join(" ")
}

/// The source can also be given an `action`; whoever has the user's shortcuts looks its combination up.
#[component]
pub fn KeybindHint(combo: Option<KeyCombo>) -> Node {
    let Some(combo) = combo.filter(KeyCombo::has_key) else { return Node::Empty };
    let parts = format_key_parts(&combo, is_apple_platform());
    if parts.is_empty() {
        return Node::Empty;
    }
    let keys = parts.into_iter().map(|part| jsx! {
        <kbd className={if part.is_symbol { styles::keySymbol } else { styles::key }} data-flx="ui.keybind-hint.keybind-hint.key-symbol">
            {part.label}
        </kbd>
    });
    jsx! {
        <span className={styles::keybindHint} data-flx="ui.keybind-hint.keybind-hint.keybind-hint">{keys.collect::<Vec<_>>()}</span>
    }
}

#[component]
pub fn TooltipWithKeybind(label: Str, hint: Option<Str>, combo: Option<KeyCombo>) -> Node {
    let hidden = accessibility().hide_keyboard_hints();
    let combo = combo.filter(|combo| combo.has_key() && !hidden);
    let hint = hint.filter(|hint| !hint.is_empty() && !hidden);
    jsx! {
        <div className={styles::tooltipContent} data-flx="ui.keybind-hint.keybind-hint.tooltip-with-keybind.tooltip-content">
            <span className={styles::label} data-flx="ui.keybind-hint.keybind-hint.tooltip-with-keybind.label">{label}</span>
            {combo.map(|combo| jsx!(<KeybindHint combo={combo} />))}
            {hint.map(|hint| jsx! {
                <span className={styles::hint} data-flx="ui.keybind-hint.keybind-hint.tooltip-with-keybind.hint">{hint}</span>
            })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The gallery shows this on Linux only; expected as `formatKeyParts` has it for Apple.
    #[test]
    fn apple() {
        let shown = |combo: KeyCombo| {
            let parts = format_key_parts(&combo, true);
            parts.iter().map(|part| format!("{}{}", part.label, if part.is_symbol { "*" } else { "" })).collect::<Vec<_>>().join(" ")
        };
        let key = |key: &'static str| KeyCombo { key: key.into(), ..Default::default() };
        assert_eq!(shown(KeyCombo { ctrl_or_meta: true, shift: true, ..key("k") }), "⌘* ⇧* K");
        assert_eq!(shown(KeyCombo { ctrl: true, meta: true, alt: true, ..key("Enter") }), "⌃* ⌘* ⌥* ↵*");
        assert_eq!(shown(KeyCombo { shift: true, ..key("ShiftLeft") }), "⇧*");
        assert_eq!(shown(KeyCombo { code: Some("NumpadEnter".into()), ..key("Enter") }), "Numpad ⏎");
    }
}
