// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useMarkdownKeybinds.ts

//! While a text field has the focus, Ctrl+B and the others that format text do nothing else.

use ui::keybind_hint::KeyCombo;
use state::input::keybind_commands::KeybindCommand;
use state::input_keybind;
use std::cell::RefCell;
use std::collections::BTreeMap;
use view::prelude::*;

/// The key, and whether Shift is held. Ctrl (or Command) always is.
const MARKDOWN_FORMATTING_SHORTCUTS: [(&str, bool); 4] = [("b", false), ("i", false), ("u", false), ("s", true)];

fn is_formatting_combo(combo: &KeyCombo) -> bool {
    let key = if combo.key.is_empty() { combo.code.as_deref().unwrap_or_default() } else { &*combo.key };
    let key = key.to_lowercase();
    let with_ctrl_or_meta = combo.ctrl_or_meta || combo.ctrl || combo.meta;
    with_ctrl_or_meta && !combo.alt && MARKDOWN_FORMATTING_SHORTCUTS.contains(&(key.as_str(), combo.shift))
}

fn get_conflicting_keybind_actions(preserve_editable_focus_actions: bool) -> Vec<KeybindCommand> {
    let keybinds = input_keybind();
    let preserves = |action: KeybindCommand| {
        preserve_editable_focus_actions
            && keybinds.get_default_by_action(action).is_some_and(|default| default.editable_focus_behavior.is_some())
    };
    let defaults = keybinds.get_defaults();
    let defaults = defaults.iter().filter(|entry| is_formatting_combo(&entry.combo)).map(|entry| entry.action);
    let custom = keybinds.get_custom_keybinds();
    let custom = custom.iter().filter(|entry| entry.enabled && is_formatting_combo(&entry.combo)).filter_map(|entry| entry.command());
    let mut actions: Vec<KeybindCommand> = Vec::new();
    for action in defaults.chain(custom) {
        if !preserves(action) && !actions.contains(&action) {
            actions.push(action);
        }
    }
    actions
}

#[derive(Default)]
struct MarkdownKeybindScope {
    muted: Vec<KeybindCommand>,
    /// Whether each keeps the shortcuts that are meant to work in a text field.
    active: BTreeMap<u32, bool>,
    next: u32,
}

thread_local! {
    static SCOPE: RefCell<MarkdownKeybindScope> = RefCell::default();
}

fn refresh_muted_keybinds() {
    rx::untracked(|| {
        let muted = SCOPE.with_borrow_mut(|scope| std::mem::take(&mut scope.muted));
        input_keybind().unmute_actions(muted);
        let preserves = SCOPE.with_borrow(|scope| (!scope.active.is_empty()).then(|| scope.active.values().any(|it| *it)));
        if let Some(preserves) = preserves {
            let actions = get_conflicting_keybind_actions(preserves);
            input_keybind().mute_actions(actions.iter().copied());
            SCOPE.with_borrow_mut(|scope| scope.muted = actions);
        }
    });
}

pub fn use_markdown_keybinds(active: bool, preserve_editable_focus_actions: bool) {
    use_effect((active, preserve_editable_focus_actions), move || {
        active.then(|| {
            let token = SCOPE.with_borrow_mut(|scope| {
                scope.next += 1;
                scope.active.insert(scope.next, preserve_editable_focus_actions);
                scope.next
            });
            refresh_muted_keybinds();
            move || {
                SCOPE.with_borrow_mut(|scope| scope.active.remove(&token));
                refresh_muted_keybinds();
            }
        })
    });
}
