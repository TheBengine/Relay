// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/keybinds_tab/{CustomKeybindRow,ActionDropdown}.tsx

use super::actions::{assignable_action_options, UNASSIGNED};
use crate::said;
use base::tr;
use css::KeybindsTab as styles;
use icons::{TrashIcon, WarningIcon, Weight};
use shared::keybind_recorder::KeybindRecorder;
use state::input::input_keybind::{input_keybind, CustomKeybindEntry};
use state::input::keybind_commands::KeybindCommand;
use ui::action_menu::context_menu_icons::MoreOptionsVerticalIcon;
use ui::action_menu::{CheckboxItem, MenuGroup, MenuItem};
use ui::combobox::{Combobox, ComboboxDensity};
use ui::commands::context_menu_commands;
use ui::components::form::Switch;
use ui::keybind_hint::KeyCombo;
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[component]
pub fn CustomKeybindRow(entry: CustomKeybindEntry, conflict_label: Option<Str>) -> Node {
    let keybinds = input_keybind();
    let CustomKeybindEntry { id, combo, enabled, .. } = entry.clone();
    let action = entry.command();
    let choose = with!((id) move |next: Option<Str>| {
        let action = next.filter(|next| &**next != UNASSIGNED).and_then(|next| KeybindCommand::parse(&next));
        keybinds.set_custom_keybind_action(&id, action);
    });
    let record = with!((id, combo) move |next: KeyCombo| {
        let global = Some(next.global.or(combo.global).unwrap_or(true));
        keybinds.update_custom_keybind_combo(&id, KeyCombo { global, ..next });
    });
    let clear = with!((id, combo) move || {
        let empty = KeyCombo { code: Some(Str::default()), global: combo.global, enabled: Some(true), ..KeyCombo::default() };
        keybinds.update_custom_keybind_combo(&id, empty);
    });
    let enable = with!((id) move |on: bool| keybinds.set_custom_keybind_enabled(&id, on));
    let open_menu = with!((id, combo) move |event: MouseEvent| {
        let can_be_global = action.is_some_and(|action| keybinds.is_action_global_capable(action));
        let render = with!((id, combo) move |on_close: Callback| {
            let set_global = with!((id, combo) move |global: bool| {
                keybinds.update_custom_keybind_combo(&id, KeyCombo { global: Some(global), ..combo.clone() });
            });
            let remove = with!((id) move || {
                on_close.run();
                keybinds.remove_custom_keybind(&id);
            });
            jsx! {
                <>
                    {can_be_global.then(|| jsx! {
                        <MenuGroup>
                            <CheckboxItem checked={combo.global == Some(true)} onCheckedChange={set_global} closeOnChange
                                data-flx="user.keybinds-tab.open-row-menu.checkbox-item.global">{said("Global keybind")}</CheckboxItem>
                        </MenuGroup>
                    })}
                    <MenuGroup>
                        <MenuItem icon={jsx! { <TrashIcon size={rem_from_px(16.0)} data-flx="user.keybinds-tab.open-row-menu.trash-icon" /> }}
                            danger onClick={remove} data-flx="user.keybinds-tab.open-row-menu.menu-item.close--2">{tr!("Delete keybind")}</MenuItem>
                    </MenuGroup>
                </>
            }
        });
        context_menu_commands::open_from_event(&event, render, Default::default());
    });
    let flx = |part: &str| format!("user.keybinds-tab.custom-keybind-row.{part}");
    jsx! {
        <div className={cx![styles::customRow, (!enabled, styles::customRowDisabled)]} data-keybind-id={id} data-flx={flx("custom-row")}>
            <div className={styles::customRowMain} data-flx={flx("custom-row-main")}>
                <div className={styles::customField} data-flx={flx("custom-field")}>
                    <div className={styles::customFieldLabel} data-flx={flx("custom-field-label")}>{said("Action")}</div>
                    <Combobox value={Str::from(action.map_or(UNASSIGNED, KeybindCommand::as_str))} options={assignable_action_options(action)}
                        onChange={choose} isSearchable={false} density={ComboboxDensity::Compact} menuMinWidth={300.0}
                        placeholder={tr!("Custom keybind action")} data-flx="user.keybinds-tab.action-dropdown.select.change" />
                </div>
                <KeybindRecorder label={said("Keybind")} value={combo} onChange={record} onClear={clear} dataFlx={flx("keybind-recorder.combo")} />
                <div className={styles::customControls} data-flx={flx("custom-controls")}>
                    <Switch value={enabled} onChange={enable} compact ariaLabel={if enabled { tr!("Disable keybind") } else { tr!("Enable keybind") }}
                        data-flx={flx("switch.handle-enabled")} />
                    <button type="button" className={styles::dotsButton} onClick={open_menu} aria-label={tr!("Custom keybind options")}
                        data-flx={flx("dots-button.open-row-menu")}>
                        <MoreOptionsVerticalIcon size={18} data-flx={flx("more-options-vertical-icon")} />
                    </button>
                </div>
            </div>
            {action.is_none().then(|| jsx! {
                <div className={styles::customHint} data-flx={flx("custom-hint")}>{said("Choose an action.")}</div>
            })}
            {conflict_label.map(|other| jsx! {
                <div className={styles::conflictWarning} role="alert" data-flx={flx("conflict-warning")}>
                    <WarningIcon size={rem_from_px(14.0)} weight={Weight::Fill} className={styles::conflictIcon} aria-hidden="true"
                        data-flx={flx("conflict-icon")} />
                    <span data-flx={flx("span")}>{said(tr!("Conflicts with {conflictLabel}", conflictLabel = other))}</span>
                </div>
            })}
        </div>
    }
}
