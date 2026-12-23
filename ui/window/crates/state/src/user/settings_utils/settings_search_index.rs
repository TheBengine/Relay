// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/SettingsSearchIndex.ts

use super::settings_constants::SettingsTab;
use super::settings_metadata::{get_settings_audience, Audience};
use super::settings_navigation_groups::{is_account_nested_settings_tab, ACCOUNT_SETTINGS_TAB};
use super::settings_section_registry::{get_all_section_definitions, get_section_definition, is_section_visible};
use super::{search_index, Tab};
use base::Str;
use std::cell::OnceCell;
use std::cmp::Reverse;

/// `SearchableSettingItem`
#[derive(Clone, PartialEq, Debug)]
pub struct SearchableSettingItem {
    pub id: Str,
    pub tab: Tab,
    pub source_tab: Tab,
    pub section: Option<&'static str>,
    pub source_section: Option<&'static str>,
    pub label: &'static str,
    pub description: Option<&'static str>,
    pub keywords: &'static [&'static str],
    pub audience: Audience,
    pub tags: &'static [&'static str],
    pub added_at: Option<&'static str>,
    pub badges: &'static [&'static str],
}

#[derive(Clone, PartialEq)]
pub struct SettingsSearchResult {
    pub tab: SettingsTab,
    pub matched_items: Vec<SearchableSettingItem>,
    pub score: u32,
}

fn create_searchable_items() -> Vec<SearchableSettingItem> {
    let sections = get_all_section_definitions().filter(|section| is_section_visible(section)).map(|section| SearchableSettingItem {
        id: format!("section-{}-{}", section.tab, section.id).into(),
        tab: section.tab,
        source_tab: section.tab,
        section: Some(section.id),
        source_section: Some(section.id),
        label: section.label,
        description: section.description,
        keywords: section.keywords,
        audience: get_settings_audience(section.audience, section.id, section.is_advanced),
        tags: section.tags,
        added_at: section.added_at,
        badges: section.badges,
    });
    let settings = search_index::ALL.iter().copied().flatten().filter(|setting| setting.is_visible.is_none_or(|visible| visible()));
    let settings = settings.map(|setting| {
        let source_tab = setting.source_tab.unwrap_or(setting.tab);
        let section = setting.section.and_then(|id| get_section_definition(id, Some(source_tab)));
        SearchableSettingItem {
            id: setting.id.into(),
            tab: setting.tab,
            source_tab,
            section: setting.section,
            source_section: setting.source_section.or(setting.section),
            label: setting.label,
            description: setting.description,
            keywords: setting.keywords,
            audience: get_settings_audience(setting.audience, setting.id, section.is_some_and(|section| section.is_advanced)),
            tags: setting.tags,
            added_at: setting.added_at,
            badges: setting.badges,
        }
    });
    sections.chain(settings).collect()
}

/// Made once, as in the source.
fn with_searchable_items<R>(f: impl FnOnce(&[SearchableSettingItem]) -> R) -> R {
    thread_local!(static ITEMS: OnceCell<Vec<SearchableSettingItem>> = const { OnceCell::new() });
    ITEMS.with(|items| f(items.get_or_init(create_searchable_items)))
}

fn get_query_words(query: &str) -> Vec<String> {
    query.to_lowercase().split_whitespace().map(Into::into).collect()
}

fn calculate_text_match_score(text: &str, word: &str, exact: u32, prefix: u32, contains: u32) -> u32 {
    match text {
        _ if !text.contains(word) => 0,
        _ if text == word => exact,
        _ if text.starts_with(word) => prefix,
        _ => contains,
    }
}

fn calculate_match_score(item: &SearchableSettingItem, words: &[String]) -> u32 {
    let label = item.label.to_lowercase();
    let description = item.description.unwrap_or_default().to_lowercase();
    let keywords: Vec<String> = item.keywords.iter().chain(item.tags).map(|value| value.to_lowercase()).collect();
    let mut score = 0;
    for word in words {
        let mut word_score = calculate_text_match_score(&label, word, 100, 50, 25);
        word_score += keywords.iter().map(|keyword| calculate_text_match_score(keyword, word, 80, 40, 20)).sum::<u32>();
        if description.contains(word.as_str()) {
            word_score += 10;
        }
        if word_score == 0 {
            return 0;
        }
        score += word_score;
    }
    score
}

pub fn search_settings(query: &str, tabs: &[SettingsTab]) -> Vec<SettingsSearchResult> {
    let words = get_query_words(query);
    let mut results: Vec<SettingsSearchResult> = Vec::new();
    if words.is_empty() {
        return results;
    }
    with_searchable_items(|items| {
        for item in items {
            let shown_in = match item.tab {
                tab if item.audience == Audience::Advanced && tab != "advanced_settings" => "advanced_settings",
                tab if is_account_nested_settings_tab(tab) => ACCOUNT_SETTINGS_TAB,
                tab => tab,
            };
            let Some(tab) = tabs.iter().find(|tab| tab.kind == shown_in) else { continue };
            let score = calculate_match_score(item, &words);
            if score == 0 {
                continue;
            }
            let item = SearchableSettingItem { tab: shown_in, ..item.clone() };
            match results.iter_mut().find(|result| result.tab.kind == shown_in) {
                Some(result) => {
                    result.matched_items.push(item);
                    result.score = result.score.max(score);
                }
                None => results.push(SettingsSearchResult { tab: tab.clone(), matched_items: vec![item], score }),
            }
        }
    });
    results.sort_by_key(|result| Reverse(result.score));
    results
}

pub fn get_advanced_setting_items() -> Vec<SearchableSettingItem> {
    with_searchable_items(|items| items.iter().filter(|item| item.audience == Audience::Advanced).cloned().collect())
}

/// Of `items` those with one of the tags (none: all) that answer the query, the best first.
pub fn filter_advanced_setting_items(query: &str, tags: &[&str], items: &[SearchableSettingItem]) -> Vec<SearchableSettingItem> {
    let words = get_query_words(query);
    let mut found: Vec<(u32, &SearchableSettingItem)> = items
        .iter()
        .filter(|item| tags.is_empty() || item.tags.iter().any(|tag| tags.contains(tag)))
        .map(|item| (if words.is_empty() { 1 } else { calculate_match_score(item, &words) }, item))
        .filter(|(score, _)| *score > 0)
        .collect();
    found.sort_by(|(a, left), (b, right)| b.cmp(a).then_with(|| left.label.to_lowercase().cmp(&right.label.to_lowercase())));
    found.into_iter().map(|(_, item)| item.clone()).collect()
}
