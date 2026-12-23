// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/keybinds_tab/CustomKeybindsList.tsx

use super::actions::{combo_matches_query, entry_label, normalize_query};
use super::custom_keybind_row::CustomKeybindRow;
use crate::said;
use base::tr;
use css::KeybindsTab as styles;
use icons::{PlusIcon, Weight};
use shared::confirm_modal::ConfirmModal;
use state::input::input_keybind::{input_keybind, CustomKeybindEntry};
use state::input::keybind_resolution::is_builtin_disable_marker;
use state::input::keyboard_utils::combos_loose_equal;
use state::user::user_message_descriptors as texts;
use ui::action_menu::context_menu_icons::RetryIcon;
use ui::commands::modal_commands;
use ui::components::form::Switch;
use ui::{Button, ButtonVariant};
use ui_base::theme::rem_from_px;
use view::prelude::*;

fn ask_reset_all() {
    modal_commands::push(|| {
        let reset = |_: bool| -> Option<shared::confirm_modal::Work> {
            input_keybind().reset_custom_keybinds();
            input_keybind().set_disable_builtin_keybinds(false);
            None
        };
        jsx! {
            <ConfirmModal title={tr!("Reset all keybinds?")} primaryText={texts::reset_to_defaults_descriptor()} primaryVariant={ButtonVariant::Danger}
                description={tr!("This removes every custom keybind and re-enables all built-in keybinds. This cannot be undone.")}
                onPrimary={reset} />
        }
    });
}

/// The first other shortcut with the same keys.
fn conflict(entry: &CustomKeybindEntry, all: &[&CustomKeybindEntry]) -> Option<Str> {
    let counts = |entry: &CustomKeybindEntry| entry.enabled && !entry.combo.key.is_empty();
    let clashes = |other: &&&CustomKeybindEntry| {
        other.id != entry.id && counts(other) && combos_loose_equal(Some(&entry.combo), Some(&other.combo))
    };
    let other = all.iter().filter(|_| counts(entry)).find(clashes)?;
    Some(entry_label(other.action.as_ref()).unwrap_or_else(|| tr!("(unassigned)")))
}

#[component]
pub fn CustomKeybindsList(search_query: Str) -> Node {
    let keybinds = input_keybind();
    let all = keybinds.get_custom_keybinds();
    let customs: Vec<_> = all.iter().filter(|entry| !is_builtin_disable_marker(entry)).collect();
    let query = normalize_query(&search_query);
    let matches = |entry: &&&CustomKeybindEntry| {
        let label = entry_label(entry.action.as_ref()).unwrap_or_default();
        label.to_lowercase().contains(&query) || combo_matches_query(&entry.combo, &query)
    };
    let shown: Vec<_> = customs.iter().filter(matches).collect();
    let flx = |part: &str| format!("user.keybinds-tab.custom-keybinds-list.{part}");
    let empty = |text: &'static str| jsx! { <div className={styles::emptyState} data-flx={flx("empty-state")}>{said(text)}</div> };
    let list = if customs.is_empty() {
        empty("No custom keybinds yet.")
    } else if shown.is_empty() {
        empty("No custom keybinds match that search.")
    } else {
        let row = |entry: &&&CustomKeybindEntry| jsx! {
            <CustomKeybindRow key={entry.id.clone()} entry={(**entry).clone()} conflictLabel={conflict(entry, &customs)} />
        };
        shown.iter().map(row).collect::<Vec<_>>().into_node()
    };
    let has_overrides = !all.is_empty() || keybinds.get_disable_builtin_keybinds();
    jsx! {
        <div className={styles::customSection} data-flx={flx("custom-section")}>
            <div className={styles::customHeader} data-flx={flx("custom-header")}>
                <div className={styles::customHeaderText} data-flx={flx("custom-header-text")}>
                    <h3 className={styles::customTitle} data-flx={flx("custom-title")}>{texts::custom_shortcuts_descriptor()}</h3>
                    <p className={styles::customSubtitle} data-flx={flx("custom-subtitle")}>{tr!("Keybinds are paused while recording.")}</p>
                </div>
                <div className={styles::customHeaderActions} data-flx={flx("custom-header-actions")}>
                    {has_overrides.then(|| jsx! {
                        <Button variant={ButtonVariant::Secondary} small onClick={ask_reset_all} data-flx={flx("button.reset-all")}
                            leftIcon={jsx! { <RetryIcon size={14} data-flx="user.keybinds-tab.custom-keybinds-list.retry-icon" /> }}>
                            {said("Reset to defaults")}
                        </Button>
                    })}
                    <Button small onClick={|| drop(input_keybind().add_custom_keybind())} data-flx={flx("button.add")}
                        leftIcon={jsx! { <PlusIcon size={rem_from_px(14.0)} weight={Weight::Bold} data-flx="user.keybinds-tab.custom-keybinds-list.plus-icon" /> }}>
                        {said("Add keybind")}
                    </Button>
                </div>
            </div>
            <div className={styles::shortcutOptions} data-flx={flx("shortcut-options")}>
                <Switch className={styles::shortcutOption} label={tr!("Disable built-ins")} value={keybinds.get_disable_builtin_keybinds()}
                    onChange={|on: bool| input_keybind().set_disable_builtin_keybinds(on)} compact data-flx={flx("switch.set-disable-builtin-keybinds")} />
                <Switch className={styles::shortcutOption} label={texts::sync_shortcuts_descriptor()} value={keybinds.get_sync_across_devices()}
                    onChange={|on: bool| input_keybind().set_sync_across_devices(on)} compact data-flx={flx("switch.set-sync-across-devices")} />
            </div>
            <div className={styles::customList} data-flx={flx("custom-list")}>{list}</div>
        </div>
    }
}
