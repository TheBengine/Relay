// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/state/input_keybind/AccountKeybindDefaults.ts

use super::input_keybind::{KeybindConfig, KeybindSection};
use super::keybind_commands::{KeybindCommand, KeybindCommand::*, ACCOUNT_SWITCHER_SLOT_ACTIONS};
use base::{tr, Str};
use ui::keybind_hint::KeyCombo;

const DIGITS: [&str; 9] = ["Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9"];

/// `getAccountKeybindConfigs`
pub fn account_keybind_configs(apple: bool) -> Vec<KeybindConfig> {
    let config = |action: KeybindCommand, label: Str, code: &'static str, shift: bool, alt: bool| KeybindConfig {
        assignable: true,
        allow_global: action == SystemOpenAccountSwitcher,
        ..KeybindConfig::new(
            action,
            label,
            KeybindSection::Accounts,
            KeyCombo { code: Some(code.into()), ctrl_or_meta: true, shift, alt, ..KeyCombo::default() },
        )
    };
    let mut configs = vec![
        config(SystemOpenAccountSwitcher, "Open the account switcher".into(), "KeyO", true, false),
        config(SystemSwitchAccountNext, "Switch to the next account".into(), "BracketRight", true, false),
        config(SystemSwitchAccountPrev, "Switch to the previous account".into(), "BracketLeft", true, false),
        config(SystemSwitchAccountRecent, "Switch back to the last account".into(), "KeyJ", false, false),
        config(SystemJumpAccountMention, "Jump to the newest mention on another account".into(), "KeyJ", true, false),
        config(NavQuickSwitcherAccounts, "Search other accounts".into(), "KeyK", true, false),
    ];
    for (slot, (action, digit)) in (1..).zip(ACCOUNT_SWITCHER_SLOT_ACTIONS.into_iter().zip(DIGITS)) {
        configs.push(config(action, tr!("Switch to account {slot}", slot), digit, !apple, apple));
    }
    configs
}
