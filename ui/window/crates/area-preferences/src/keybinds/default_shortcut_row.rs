// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/keybinds_tab/{DefaultShortcutRow,DefaultShortcutChipList}.tsx

use super::actions::action_label;
use crate::said;
use base::tr;
use css::KeybindsTab as styles;
use shared::keybind_sections::chips_for_default_entry;
use state::input::input_keybind::{input_keybind, platform, KeybindConfig};
use state::input::keybind_commands::KeybindCommand;
use state::input::keybind_resolution::is_builtin_disable_marker;
use ui::action_menu::context_menu_icons::{EditSimpleIcon, HideIcon, MoreOptionsVerticalIcon, RetryIcon};
use ui::action_menu::{CheckboxItem, MenuGroup, MenuItem};
use ui::commands::context_menu_commands;
use view::prelude::*;

fn chip_list(entry: &KeybindConfig, overridden: bool, disabled: bool) -> Node {
    let flx = |part: &str| format!("user.keybinds-tab.default-shortcut-chip-list.{part}");
    let note = |text: &'static str| jsx! {
        <span className={styles::defaultChipsEmpty} data-flx={flx("default-chips-empty")}>{said(text)}</span>
    };
    let off = (overridden || disabled).then(|| style! { "opacity" => 0.5, "text-decoration" => "line-through" });
    let chips = chips_for_default_entry(entry, platform().mac);
    let shown = chips.iter().enumerate().map(|(index, chip)| jsx! {
        <span key={format!("{index}-{chip}")} className={styles::defaultChip} style={off.clone().unwrap_or_default()} data-flx={flx("default-chip")}>{chip}</span>
    });
    jsx! {
        <div className={styles::defaultChips} data-flx={flx("default-chips")}>
            {if chips.is_empty() { note("Unassigned") } else { shown.collect::<Vec<_>>().into_node() }}
            {overridden.then(|| note("Overridden"))}
            {(!overridden && disabled).then(|| note("Disabled"))}
        </div>
    }
}

/// Closes the menu, then does `act` for each of the row's shortcuts.
fn each(on_close: &Callback, actions: &[KeybindCommand], act: fn(KeybindCommand)) -> Callback {
    let (on_close, actions) = (on_close.clone(), actions.to_vec());
    Callback::new(move |()| {
        on_close.run();
        actions.iter().copied().for_each(act);
    })
}

fn add_custom(action: KeybindCommand) {
    input_keybind().add_custom_keybind_for_action(action);
}
fn remove_customs(action: KeybindCommand) {
    input_keybind().remove_custom_keybinds_for_action(action);
}

fn row_menu(row: &[KeybindConfig], on_close: Callback) -> Node {
    let keybinds = input_keybind();
    let actions: Vec<_> = row.iter().map(|entry| entry.action).collect();
    let customs = keybinds.get_custom_keybinds();
    let has_custom = |action: KeybindCommand| customs.iter().any(|entry| entry.is_for(action) && !is_builtin_disable_marker(entry));
    let is_disabled = |action: &KeybindCommand| keybinds.is_builtin_disabled(*action);
    let any_disabled = actions.iter().any(is_disabled);
    let global = match actions[..] {
        [action] if !any_disabled && keybinds.is_action_global_capable(action) => Some(action),
        _ => None,
    };
    let item = |text: Str, icon: Node, danger: bool, act: Callback| jsx! {
        <MenuItem icon={icon} danger={danger} onClick={act} data-flx="user.keybinds-tab.open-row-menu.menu-item.close">{text}</MenuItem>
    };
    let edit = || jsx! { <EditSimpleIcon size={16} data-flx="user.keybinds-tab.open-row-menu.edit-simple-icon" /> };
    let retry = || jsx! { <RetryIcon size={16} data-flx="user.keybinds-tab.open-row-menu.retry-icon" /> };
    let body = if !actions.iter().any(|action| has_custom(*action)) {
        let hide = jsx! { <HideIcon size={16} data-flx="user.keybinds-tab.open-row-menu.hide-icon" /> };
        let disable = each(&on_close, &actions, |action| input_keybind().disable_builtin_for_action(action));
        jsx! {
            <MenuGroup>
                {item(tr!("Set custom keybind"), edit(), false, each(&on_close, &actions, add_custom))}
                {(!actions.iter().all(is_disabled)).then(|| item(tr!("Disable built-in keybind"), hide, false, disable))}
            </MenuGroup>
        }
    } else if actions.len() == 1 {
        jsx! {
            <MenuGroup>
                {item(tr!("Reset to built-in"), retry(), true, each(&on_close, &actions, remove_customs))}
                {item(tr!("Add another custom keybind"), edit(), false, each(&on_close, &actions, add_custom))}
            </MenuGroup>
        }
    } else {
        let groups = row.iter().map(|entry| {
            let label = action_label(entry.action, Some(&entry.label));
            let only = [entry.action];
            let item = if has_custom(entry.action) {
                item(tr!("Reset \"{label}\" to built-in", label = label), retry(), true, each(&on_close, &only, remove_customs))
            } else {
                item(tr!("Set custom keybind for \"{label}\"", label = label), edit(), false, each(&on_close, &only, add_custom))
            };
            jsx! { <MenuGroup key={entry.action.as_str()}>{item}</MenuGroup> }
        });
        groups.collect::<Vec<_>>().into_node()
    };
    let enable = each(&on_close, &actions, |action| input_keybind().enable_builtin_for_action(action));
    jsx! {
        <>
            {global.map(|action| jsx! {
                <MenuGroup>
                    <CheckboxItem checked={keybinds.is_action_global(action)} closeOnChange
                        onCheckedChange={move |on: bool| input_keybind().set_action_global(action, on)}
                        data-flx="user.keybinds-tab.open-row-menu.checkbox-item.global">{tr!("Global keybind")}</CheckboxItem>
                </MenuGroup>
            })}
            {any_disabled.then(|| jsx! { <MenuGroup>{item(tr!("Re-enable built-in keybind"), retry(), false, enable)}</MenuGroup> })}
            {body}
        </>
    }
}

/// A built-in shortcut, or two that belong together.
#[component]
pub fn DefaultShortcutRow(row: Vec<KeybindConfig>, overridden: Vec<KeybindCommand>, disabled: Vec<KeybindCommand>) -> Node {
    let second = if row.len() == 1 { "--2" } else { "" };
    let flx = |part: &str| format!("user.keybinds-tab.default-shortcut-row.{part}{second}");
    let open_menu = with!((row) move |event: MouseEvent| {
        let render = with!((row) move |on_close: Callback| row_menu(&row, on_close));
        context_menu_commands::open_from_event(&event, render, Default::default());
    });
    let chips = |entry: &KeybindConfig| chip_list(entry, overridden.contains(&entry.action), disabled.contains(&entry.action));
    let shown = match &row[..] {
        [first, second] => jsx! {
            <div className={styles::defaultChipsMerged} data-flx={flx("default-chips-merged")}>{chips(first)}{chips(second)}</div>
        },
        _ => chips(&row[0]),
    };
    jsx! {
        <div className={styles::defaultRow} data-flx={flx("default-row")}>
            <div className={styles::defaultLabel} data-flx={flx("default-label")}>{row[0].label.clone()}</div>
            <div className={styles::defaultRowActions} data-flx={flx("default-row-actions")}>
                {shown}
                <button type="button" className={styles::dotsButton} onClick={open_menu} aria-label={tr!("More keybind options")}
                    data-flx={flx("dots-button.open-row-menu")}>
                    <MoreOptionsVerticalIcon size={18} data-flx={flx("more-options-vertical-icon")} />
                </button>
            </div>
        </div>
    }
}
