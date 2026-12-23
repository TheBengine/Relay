// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/SettingsContextMenu.tsx

//! The menu of the cogwheel: every tab of the settings, and the parts of each.

use super::user_settings_modal_commands::push;
use icons::{Icon, Weight};
use state::slots::MenuFor;
use state::user::settings_utils::settings_constants::{get_settings_tabs, group_settings_tabs, SettingsTab};
use state::user::settings_utils::settings_section_registry::get_sections_for_tab;
use ui::action_menu::{MenuGroup, MenuItem, SubMenu};
use ui_base::theme::rem_from_px;
use view::prelude::*;

fn item(tab: SettingsTab, on_close: Callback) -> Node {
    let open = |section: Option<Str>| {
        with!((on_close) move || {
            push(Some(tab.kind), section.clone());
            on_close.run();
        })
    };
    let sections = get_sections_for_tab(tab.kind);
    if sections.is_empty() {
        let icon = jsx! {
            <Icon icon={tab.icon} size={rem_from_px(16.0)} weight={tab.icon_weight.unwrap_or(Weight::Fill)}
                data-flx="ui.action-menu.settings-context-menu.render-settings-menu-item.icon-component" />
        };
        return jsx! { <MenuItem key={tab.kind} icon={icon} onClick={open(None)}>{tab.label}</MenuItem> };
    }
    let parts: Vec<Node> = sections.iter().map(|section| jsx! {
        <MenuItem key={section.id} onClick={open(Some(section.id.into()))}>{section.label}</MenuItem>
    }).collect();
    let open_tab = open(None);
    jsx! {
        <SubMenu key={tab.kind} label={tab.label} onTriggerSelect={move || open_tab()}>{parts}</SubMenu>
    }
}

pub fn settings_context_menu(menu: MenuFor<()>) -> Node {
    let groups: Vec<Node> = group_settings_tabs(get_settings_tabs()).into_iter().enumerate().map(|(index, (_, tabs))| jsx! {
        <MenuGroup key={index}>{tabs.into_iter().map(|tab| item(tab, menu.on_close.clone())).collect::<Vec<_>>()}</MenuGroup>
    }).collect();
    groups.into_node()
}
