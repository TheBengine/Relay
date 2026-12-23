// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/state/SearchHistory.ts

use super::search_query_parser::SearchHints;
use base::Id;
use rx::Obs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const SEARCH_HISTORY_LIMIT: usize = 10;
pub const SEARCH_HISTORY_DISPLAY_LIMIT: usize = 5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SearchHistoryEntry {
    pub query: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hints: Option<SearchHints>,
    pub ts: f64,
}

#[derive(Default)]
pub struct SearchHistoryStore {
    entries_by_channel: Obs<BTreeMap<Id, Vec<SearchHistoryEntry>>>,
}
rx::store!(pub fn search_history() -> SearchHistoryStore = SearchHistoryStore::default(););

pub fn start() {
    host::storage::persist("SearchHistory").field("entriesByChannel", &search_history().entries_by_channel).start();
}

impl SearchHistoryStore {
    pub fn recent(&self, context: Option<Id>) -> Vec<SearchHistoryEntry> {
        self.entries_by_channel.with(|all| context.and_then(|id| all.get(&id)).cloned()).unwrap_or_default()
    }

    pub fn search(&self, term: &str, context: Option<Id>) -> Vec<SearchHistoryEntry> {
        let term = term.trim().to_lowercase();
        let mut entries = self.recent(context);
        entries.retain(|entry| entry.query.to_lowercase().contains(&term));
        entries
    }

    pub fn add(&self, query: &str, context: Option<Id>, hints: Option<SearchHints>) {
        let query = query.trim();
        let Some(context) = context.filter(|_| !query.is_empty()) else { return };
        let entry = SearchHistoryEntry { query: query.to_owned(), hints, ts: base::time::now() };
        self.entries_by_channel.update(|all| {
            let entries = all.entry(context).or_default();
            entries.retain(|one| one.query != entry.query);
            entries.insert(0, entry);
            entries.truncate(SEARCH_HISTORY_LIMIT);
        });
    }

    pub fn clear(&self, context: Option<Id>) {
        if let Some(context) = context {
            self.entries_by_channel.update(|all| {
                all.remove(&context);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_last_ten_and_what_the_present_window_wrote() {
        let store = SearchHistoryStore::default();
        for number in 0..12 {
            store.add(&format!(" query {number} "), Some(Id(1)), None);
        }
        store.add("query 5", Some(Id(1)), None);
        let queries: Vec<_> = store.recent(Some(Id(1))).into_iter().map(|entry| entry.query).collect();
        assert_eq!((queries.len(), queries[0].as_str(), queries[1].as_str()), (10, "query 5", "query 11"));
        assert_eq!(store.search("QUERY 1", Some(Id(1))).len(), 2);
        let old = r#"{"5":[{"query":"from:ada","hints":{"usersByTag":{"ada":"7"},"channelsByName":{}},"ts":1}]}"#;
        let read: BTreeMap<Id, Vec<SearchHistoryEntry>> = serde_json::from_str(old).unwrap();
        assert_eq!(read[&Id(5)][0].hints.as_ref().unwrap().users_by_tag["ada"], Id(7));
        assert_eq!(serde_json::to_string(&read).unwrap(), old.replace(":1}", ":1.0}"));
    }
}
