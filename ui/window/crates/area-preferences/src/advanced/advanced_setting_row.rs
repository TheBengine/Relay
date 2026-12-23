// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/advanced_settings_tab/{AdvancedSettingRow.tsx,AdvancedSettingsItemUtils.ts}

use super::controls::{advanced_setting_control, Control};
use base::tr;
use css::AdvancedSettingsTab as styles;
use icons::ArrowRightIcon;
use shared::settings_status_badge::SettingsItemStatusBadges;
use state::component_bus::{SettingsTab, USER_SETTINGS_TAB_SELECT};
use state::user::settings_utils::settings_search_index::SearchableSettingItem;
use ui::{Button, ButtonVariant};
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[component]
pub fn AdvancedSettingRow(item: SearchableSettingItem, user_created_at: Option<f64>) -> Node {
    let row = use_ref(|| None::<HtmlElement>);
    let control = advanced_setting_control(&item);
    let is_full_width = matches!(control, Some(Control::FullWidth(_)));
    // The text of a row with one switch presses the switch.
    let toggle = move || {
        let found = row.get().and_then(|row| row.query_selector("button[role=\"switch\"]:not(:disabled)").ok().flatten());
        if let Some(switch) = found.and_then(|switch| switch.dyn_into::<HtmlElement>().ok()) {
            switch.click();
            let _ = switch.focus();
        }
    };
    let text = jsx! {
        <>
            <div className={styles::settingTitleRow} data-flx="user.advanced-settings-tab.setting-title-row">
                <span className={styles::settingTitle} data-flx="user.advanced-settings-tab.setting-title">{item.label}</span>
                <SettingsItemStatusBadges added_at={item.added_at} badges={item.badges} user_created_at={user_created_at} />
            </div>
            {item.description.map(|description| jsx! {
                <p className={styles::settingDescription} data-flx="user.advanced-settings-tab.setting-description">{description}</p>
            })}
        </>
    };
    let main = if matches!(control, Some(Control::Switch(_))) {
        jsx! {
            <button type="button" onClick={toggle} className={cx![styles::settingMain, styles::settingMainInteractive]}
                data-flx="user.advanced-settings-tab.setting-main">{text}</button>
        }
    } else {
        jsx! { <div className={styles::settingMain} data-flx="user.advanced-settings-tab.setting-main">{text}</div> }
    };
    let (tab, section) = (item.source_tab, item.source_section);
    let open = move || USER_SETTINGS_TAB_SELECT.dispatch(SettingsTab { tab: tab.into(), section: section.map(Str::from) });
    let action = match control {
        Some(Control::Switch(node) | Control::Button(node) | Control::FullWidth(node)) => node,
        None if tab != "advanced_settings" => jsx! {
            <Button variant={ButtonVariant::Secondary} onClick={open} data-flx="user.advanced-settings-tab.button.open-source"
                rightIcon={jsx! { <ArrowRightIcon size={rem_from_px(14.0)} data-flx="user.advanced-settings-tab.arrow-right-icon" /> }}>
                {tr!("Open")}
            </Button>
        },
        None => Node::Empty,
    };
    jsx! {
        <div ref={row} id={format!("advanced-setting-{}", item.id)} className={cx![styles::settingRow, (is_full_width, styles::settingRowFullWidth)]}
            data-flx="user.advanced-settings-tab.setting-row">
            {main}
            <div className={cx![styles::settingAction, (is_full_width, styles::settingActionFullWidth)]} data-flx="user.advanced-settings-tab.setting-action">
                {action}
            </div>
        </div>
    }
}
