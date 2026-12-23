// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/QuickCssShortcutsModal.tsx

use base::tr;
use css::QuickCssEditor as styles;
use state::input::input_keybind::{input_keybind, platform};
use state::input::keybind_commands::KeybindCommand;
use state::input::keybind_utils::format_key_combo;
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use ui::keybind_hint::{KeyCombo, KeybindHint};
use view::prelude::*;

/// "Ctrl+Shift+ArrowUp"; "Mod" is Ctrl, or Command on a Mac.
fn combo(keys: &str) -> KeyCombo {
    let mut combo = KeyCombo::default();
    for key in keys.split('+') {
        match key {
            "Mod" => combo.ctrl_or_meta = true,
            "Ctrl" => combo.ctrl = true,
            "Alt" => combo.alt = true,
            "Shift" => combo.shift = true,
            "Space" => combo.key = " ".into(),
            "Click" => combo.mouse_button = Some(0),
            key => combo.key = key.to_owned().into(),
        }
    }
    combo
}

fn rows() -> Vec<(Str, Vec<KeyCombo>)> {
    let row = |label: Str, combos: &[&str]| (label, combos.iter().map(|keys| combo(keys)).collect());
    let mut rows = vec![
        row(tr!("Save the theme or apply changes"), &["Mod+s"]),
        row(tr!("Format the CSS"), &["Mod+Shift+f"]),
        row(tr!("Show problems"), &["Mod+Shift+m"]),
        row(tr!("Show the outline"), &["Mod+Shift+o"]),
        row(tr!("Pick an element in the app"), &["Mod+Shift+c"]),
        row(tr!("Pick the parent element while picking"), &["Alt+ArrowUp"]),
        row(tr!("Pick a child element while picking"), &["Alt+ArrowDown"]),
        row(tr!("Pick the next or previous element while picking"), &["Alt+ArrowRight", "Alt+ArrowLeft"]),
        row(tr!("Show details for the code at the cursor"), &["Mod+i"]),
        row(tr!("Edit the colour at the cursor"), &["Alt+Enter"]),
        row(tr!("Show completions"), &["Ctrl+Space"]),
        row(tr!("Change the number under the cursor by 1"), &["Alt+ArrowUp", "Alt+ArrowDown"]),
        row(tr!("Change the number under the cursor by 10"), &["Alt+Shift+ArrowUp", "Alt+Shift+ArrowDown"]),
        row(tr!("Change the number under the cursor by 0.1"), &["Ctrl+Alt+ArrowUp", "Ctrl+Alt+ArrowDown"]),
        row(tr!("Move the line up or down when the cursor isn't on a number"), &["Alt+ArrowUp", "Alt+ArrowDown"]),
        row(tr!("Find and replace"), &["Mod+f"]),
        row(tr!("Go to a line"), &["Mod+Alt+g"]),
        row(tr!("Select the next match of the selection"), &["Mod+d"]),
        row(tr!("Add a cursor"), &["Mod+Click"]),
        row(tr!("Select a column of text by dragging"), &["Alt+Click"]),
        row(tr!("Turn a comment on or off"), &["Mod+/"]),
        row(tr!("Fold the block"), &["Ctrl+Shift+["]),
        row(tr!("Unfold the block"), &["Ctrl+Shift+]"]),
        row(tr!("Undo"), &["Mod+z"]),
        row(tr!("Redo"), &["Mod+y"]),
    ];
    let mut own = |label: Str, command: KeybindCommand| {
        if let Some(combo) = input_keybind().get_active_combos_for_action(command).first() {
            rows.push((label, vec![combo.clone()]));
        }
    };
    own(tr!("Move between the editor and the app"), KeybindCommand::SystemOpenThemeStudioPopout);
    own(tr!("Turn custom CSS on or off"), KeybindCommand::SystemToggleCustomCss);
    rows
}

fn keys(combo: KeyCombo) -> Node {
    if combo.mouse_button.is_none() {
        return jsx! { <KeybindHint combo={combo} /> };
    }
    jsx! {
        <span className={styles::shortcutText} data-flx="theme-settings.quick-css-shortcuts-modal.mouse">
            {format_key_combo(&combo, platform().mac)}
        </span>
    }
}

#[component]
pub fn QuickCssShortcutsModal() -> Node {
    let rows = rows().into_iter().map(|(label, combos)| {
        let combos = combos.into_iter().enumerate().map(|(index, combo)| jsx! {
            <span key={index} className={styles::shortcutCombo} data-flx="theme-settings.quick-css-shortcuts-modal.combo">
                {(index > 0).then(|| jsx! {
                    <span className={styles::shortcutText} data-flx="theme-settings.quick-css-shortcuts-modal.or">{tr!("or")}</span>
                })}
                {keys(combo)}
            </span>
        });
        jsx! {
            <div key={&label} className={styles::shortcutRow} data-flx="theme-settings.quick-css-shortcuts-modal.row">
                <dt data-flx="theme-settings.quick-css-shortcuts-modal.term">{&label}</dt>
                <dd className={styles::shortcutKeys} data-flx="theme-settings.quick-css-shortcuts-modal.keys">{combos.collect::<Vec<_>>()}</dd>
            </div>
        }
    });
    jsx! {
        <modal::Root size={ModalSize::Small} centered onClose={modal_commands::pop} data-flx="theme-settings.quick-css-shortcuts-modal.root">
            <modal::Header title={tr!("Keybinds")} data-flx="theme-settings.quick-css-shortcuts-modal.header" />
            <modal::Content data-flx="theme-settings.quick-css-shortcuts-modal.content">
                <modal::ContentLayout data-flx="theme-settings.quick-css-shortcuts-modal.layout">
                    <modal::Description data-flx="theme-settings.quick-css-shortcuts-modal.description">
                        {tr!("Tab indents the line. To leave the editor with the keyboard, press Escape and then Tab.")}
                    </modal::Description>
                    <dl className={styles::shortcuts} data-flx="theme-settings.quick-css-shortcuts-modal.list">{rows.collect::<Vec<_>>()}</dl>
                </modal::ContentLayout>
            </modal::Content>
        </modal::Root>
    }
}
