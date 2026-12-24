// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/components/AllSettingsRenderer.tsx

//! What a search in the settings finds: each tab with the page of it that holds the matches.

use shared::messaging::css_highlight_search::{clear_highlights, create_ranges_for_search_terms, find_all_text_nodes, set_highlight_ranges};
use shared::settings_status_badge::SettingsItemStatusBadges;
use base::tr;
use css::{AllSettingsRenderer as styles, DirectionalIcons};
use icons::{CaretRightIcon, Icon, Weight};
use state::user::settings_utils::settings_navigation_groups::{
    get_account_section_for_legacy_section, get_account_section_for_nested_tab, ACCOUNT_SETTINGS_TAB,
};
use state::user::settings_utils::settings_search_index::{SearchableSettingItem, SettingsSearchResult};
use state::user::settings_utils::settings_tab_components::{get_inline_settings_tab_component, SettingsTabPage};
use state::user::settings_utils::Tab;
use state::users;
use ui::Trans;
use ui_base::theme::rem_from_px;
use view::prelude::*;

/// The part of "Account" with all the matches, if there is one.
fn account_search_target_section(items: &[SearchableSettingItem]) -> Option<&'static str> {
    let mut sections: Vec<_> = items
        .iter()
        .filter_map(|item| {
            get_account_section_for_nested_tab(Some(item.source_tab))
                .or_else(|| get_account_section_for_legacy_section(item.source_section.or(item.section)))
        })
        .collect();
    sections.dedup();
    match sections[..] {
        [only] => Some(only),
        _ => None,
    }
}

#[component]
fn SettingsSection(result: SettingsSearchResult, search_query: Str, initial_guild_id: Option<base::Id>, is_expanded: bool, on_toggle_expand: Callback) -> Node {
    let SettingsSearchResult { tab, matched_items, .. } = result;
    let match_count = matched_items.len();
    let user_created_at = users().current_user().map(|user| user.created_at());
    let initial_subtab = (tab.kind == ACCOUNT_SETTINGS_TAB).then(|| account_search_target_section(&matched_items)).flatten();
    let page = SettingsTabPage {
        tab: tab.kind,
        initial_subtab: initial_subtab.map(Str::Static),
        initial_guild_id,
        search_query: Some(search_query),
    };
    let Some(page) = get_inline_settings_tab_component(page) else { return Node::Empty };
    jsx! {
        <div className={styles::settingsSection} data-has-matches="true" data-settings-section={tab.kind}
            data-flx="app.all-settings-renderer.settings-section.settings-section">
            <button type="button" className={styles::sectionHeader} onClick={move || on_toggle_expand.run()}
                data-flx="app.all-settings-renderer.settings-section.section-header.toggle-expand.button">
                <div className={styles::sectionTitleRow} data-flx="app.all-settings-renderer.settings-section.section-title-row">
                    <Icon icon={tab.icon} className={styles::sectionIcon} weight={tab.icon_weight.unwrap_or(Weight::Fill)}
                        data-flx="app.all-settings-renderer.settings-section.section-icon" />
                    <h2 className={styles::sectionTitle} data-flx="app.all-settings-renderer.settings-section.section-title">{tab.label}</h2>
                    <span className={styles::matchCount} data-flx="app.all-settings-renderer.settings-section.match-count">
                        {tr!("{count, plural, one {# match} other {# matches}}", count = match_count)}
                    </span>
                    <CaretRightIcon size={rem_from_px(16.0)} weight={Weight::Bold}
                        className={cx![DirectionalIcons::mirrored, styles::expandIcon, (is_expanded, styles::expandIconExpanded)]}
                        data-flx="app.all-settings-renderer.settings-section.expand-icon" />
                </div>
                <div className={styles::matchedItemsPreview} data-flx="app.all-settings-renderer.settings-section.matched-items-preview">
                    {matched_items.iter().take(3).map(|item| jsx! {
                        <span key={item.id.clone()} className={styles::matchPreviewChip}
                            data-flx="app.all-settings-renderer.settings-section.match-preview-chip">
                            <span data-flx="app.all-settings-renderer.settings-section.match-preview-label">{item.label}</span>
                            <SettingsItemStatusBadges added_at={item.added_at} badges={item.badges} user_created_at={user_created_at} />
                        </span>
                    }).collect::<Vec<_>>()}
                    {(match_count > 3).then(|| jsx! {
                        <span className={styles::matchPreviewMore} data-flx="app.all-settings-renderer.settings-section.match-preview-more">
                            "+" {match_count - 3}
                        </span>
                    })}
                </div>
            </button>
            {is_expanded.then(|| jsx! {
                <div className={styles::sectionContent} data-flx="app.all-settings-renderer.settings-section.section-content">{page}</div>
            })}
        </div>
    }
}

#[component]
pub fn AllSettingsRenderer(search_query: Str, search_results: Vec<SettingsSearchResult>, initial_guild_id: Option<base::Id>) -> Node {
    let container = use_ref(|| None::<HtmlElement>);
    let expanded_tabs = use_state(Vec::<Tab>::new);
    let found: Vec<Tab> = search_results.iter().map(|result| result.tab.kind).collect();
    use_effect(search_query.clone(), move || expanded_tabs.set(found));
    use_effect((search_query.clone(), expanded_tabs.get()), with!((search_query) move || {
        if search_query.trim().is_empty() || container.get().is_none() {
            clear_highlights();
            return None;
        }
        Some(Timer::after(50, move || {
            let sections = container.get().and_then(|container| container.query_selector_all("[data-settings-section]").ok());
            let Some(sections) = sections else { return };
            let sections = (0..sections.length()).filter_map(|at| sections.get(at)?.dyn_into::<web::Element>().ok());
            let texts: Vec<web::Text> = sections.flat_map(|section| find_all_text_nodes(&section)).collect();
            set_highlight_ranges(create_ranges_for_search_terms(&texts, &[&*search_query]));
        }))
    }));
    if search_query.trim().is_empty() {
        return Node::Empty;
    }
    if search_results.is_empty() {
        return jsx! {
            <div className={styles::emptyState} data-flx="app.all-settings-renderer.empty-state">
                <div className={styles::emptyStateContent} data-flx="app.all-settings-renderer.empty-state-content">
                    <div className={styles::emptyStateTitle} data-flx="app.all-settings-renderer.empty-state-title">
                        <Trans>"No settings found"</Trans>
                    </div>
                    <p className={styles::emptyStateDescription} data-flx="app.all-settings-renderer.empty-state-description">
                        <Trans>"Try searching for something like \"theme\", \"notifications\", or \"privacy\""</Trans>
                    </p>
                </div>
            </div>
        };
    }
    let result_count: usize = search_results.iter().map(|result| result.matched_items.len()).sum();
    let category_count = search_results.len();
    jsx! {
        <div ref={container} className={styles::searchResultsContainer} data-flx="app.all-settings-renderer.search-results-container">
            <div className={styles::resultsHeader} data-flx="app.all-settings-renderer.results-header">
                <Trans>{tr!(
                    "Found {results, plural, one {# result} other {# results}} in {categories, plural, one {# category} other {# categories}}",
                    results = result_count, categories = category_count,
                )}</Trans>
            </div>
            {search_results.into_iter().map(|result| {
                let tab = result.tab.kind;
                let toggle = move || expanded_tabs.update(|tabs| match tabs.iter().position(|open| *open == tab) {
                    Some(open) => { tabs.remove(open); }
                    None => tabs.push(tab),
                });
                jsx! {
                    <SettingsSection key={tab} result={result} searchQuery={search_query.clone()} initialGuildId={initial_guild_id}
                        isExpanded={expanded_tabs.with(|tabs| tabs.contains(&tab))} onToggleExpand={toggle} />
                }
            }).collect::<Vec<_>>()}
        </div>
    }
}
