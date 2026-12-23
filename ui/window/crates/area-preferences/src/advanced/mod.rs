// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/AdvancedSettingsTab.tsx

mod add_custom_search_engine_modal;
mod advanced_setting_row;
mod configure;
mod controls;
mod search_engines;

use advanced_setting_row::AdvancedSettingRow;
use base::tr;
use css::AdvancedSettingsTab as styles;
use shared::settings_status_badge::SettingsStatusBadge;
use state::user::settings_utils::advanced_settings_categories::{
    advanced_settings_tag_label, get_advanced_settings_category_section_id, group_advanced_items_by_category,
};
use state::user::settings_utils::settings_metadata::is_settings_item_new;
use state::user::settings_utils::settings_search_index::{filter_advanced_setting_items, get_advanced_setting_items, SearchableSettingItem};
use state::user::settings_utils::settings_tab_components::{get_settings_tab_addition, SettingsTabPage};
use state::users;
use ui::dialogs::components::SettingsSearch;
use ui::dialogs::shared::{SettingsTabContainer, SettingsTabContent};
use view::prelude::*;

#[component]
fn AdvancedSettingsList(query: Str) -> Node {
    let user_created_at = users().current_user().map(|user| user.created_at());
    let (new, groups) = use_memo((query.clone(), user_created_at), || {
        let items = filter_advanced_setting_items(&query, &[], &get_advanced_setting_items());
        let now = base::time::now();
        let is_new = |item: &SearchableSettingItem| is_settings_item_new(item.added_at, now, user_created_at);
        let (new, others): (Vec<_>, Vec<_>) = items.into_iter().partition(is_new);
        (new, group_advanced_items_by_category(&others))
    });
    let flx = |part: &str| format!("user.advanced-settings-tab.{part}");
    let rows = |items: &[SearchableSettingItem]| {
        let row = |item: &SearchableSettingItem| jsx! {
            <AdvancedSettingRow key={item.id.clone()} item={item.clone()} userCreatedAt={user_created_at} />
        };
        items.iter().map(row).collect::<Vec<_>>()
    };
    jsx! {
        <>
            {(new.is_empty() && groups.is_empty()).then(|| jsx! {
                <div className={styles::emptyState} data-flx={flx("empty-state")}>{tr!("No advanced settings found")}</div>
            })}
            {(!new.is_empty()).then(|| jsx! {
                <section className={styles::section} data-flx={flx("new-section")}>
                    <div className={styles::sectionHeader} data-flx={flx("section-header")}>
                        <div className={styles::sectionTitleRow} data-flx={flx("section-title-row")}>
                            <h3 className={styles::sectionTitle} data-flx={flx("section-title")}>{tr!("New settings")}</h3>
                            <SettingsStatusBadge isNew />
                        </div>
                        <p className={styles::sectionDescription} data-flx={flx("section-description")}>{tr!("New settings stay here for 30 days.")}</p>
                    </div>
                    <div className={styles::itemList} data-flx={flx("item-list.new")}>{rows(&new)}</div>
                </section>
            })}
            {groups.iter().map(|(tag, items)| jsx! {
                <section key={*tag} id={get_advanced_settings_category_section_id(tag)} className={styles::section} data-flx={flx("section")}>
                    <div className={styles::sectionHeader} data-flx={flx("section-header--2")}>
                        <div className={styles::sectionTitleRow} data-flx={flx("section-title-row--2")}>
                            <h3 className={styles::sectionTitle} data-flx={flx("section-title--2")}>{advanced_settings_tag_label(tag)}</h3>
                        </div>
                    </div>
                    <div className={styles::itemList} data-flx={flx("item-list")}>{rows(items)}</div>
                </section>
            }).collect::<Vec<_>>()}
        </>
    }
}

/// Among the search results of the settings window.
#[component]
pub fn AdvancedSettingsInlineContent(search_query: Str) -> Node {
    jsx! {
        <SettingsTabContainer data-flx="user.advanced-settings-tab.inline-container">
            <SettingsTabContent data-flx="user.advanced-settings-tab.inline-content"><AdvancedSettingsList query={search_query} /></SettingsTabContent>
        </SettingsTabContainer>
    }
}

#[component]
pub fn AdvancedSettingsTab() -> Node {
    let query = use_state(Str::default);
    jsx! {
        <SettingsTabContainer data-flx="user.advanced-settings-tab.container">
            <SettingsTabContent data-flx="user.advanced-settings-tab.content">
                <div className={styles::toolbar} data-flx="user.advanced-settings-tab.toolbar">
                    <SettingsSearch value={query.get()} onChange={move |text: Str| query.set(text)} placeholder={tr!("Search advanced settings")} />
                </div>
                <AdvancedSettingsList query={query.get()} />
                {get_settings_tab_addition(SettingsTabPage { tab: "advanced_settings", ..Default::default() })}
            </SettingsTabContent>
        </SettingsTabContainer>
    }
}
