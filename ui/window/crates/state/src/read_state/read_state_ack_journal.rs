// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/read_state/state/read_states/ReadStateAckJournal.ts

//! What was read here in the last day. Only the present window reads it: its picture of the last visit is older than this when
//! somebody goes back to it, and both use the same storage. The Rust window keeps no such picture of read states.

use base::Id;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;

const JOURNAL_STORAGE_KEY: &str = "ReadStates:ackJournal";
const JOURNAL_LIMIT: usize = 200;
const JOURNAL_MAX_AGE_MS: f64 = 24.0 * 60.0 * 60.0 * 1000.0;
const PERSIST_DELAY_MS: i32 = 250;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct JournalEntry {
    ack: Option<Id>,
    #[serde(default)]
    manual: bool,
    at: f64,
}

/// In the order they were written, the oldest first.
type Journal = indexmap::IndexMap<Id, JournalEntry>;

thread_local! {
    static JOURNAL: RefCell<Option<Journal>> = const { RefCell::new(None) };
    static PERSIST_TIMER: RefCell<Option<host::timers::Timer>> = const { RefCell::new(None) };
}

fn load<R>(f: impl FnOnce(&mut Journal) -> R) -> R {
    if JOURNAL.with_borrow(Option::is_none) {
        let now = base::time::now();
        let stored: serde_json::Map<String, serde_json::Value> = host::storage::app().get_json(JOURNAL_STORAGE_KEY).unwrap_or_default();
        let entries = stored.into_iter().filter_map(|(channel, entry)| {
            let entry: JournalEntry = serde_json::from_value(entry).ok()?;
            Some((Id::parse(&channel)?, entry)).filter(|_| now - entry.at <= JOURNAL_MAX_AGE_MS)
        });
        let mut loaded: Journal = entries.collect();
        // An object of JavaScript has no order of its own for ids; the oldest go first.
        loaded.sort_by(|_, a, _, b| a.at.total_cmp(&b.at));
        JOURNAL.set(Some(loaded));
    }
    JOURNAL.with_borrow_mut(|journal| f(journal.get_or_insert_default()))
}

fn persist_soon() {
    if PERSIST_TIMER.with_borrow(Option::is_some) {
        return;
    }
    let timer = host::timers::Timer::after(PERSIST_DELAY_MS, || {
        PERSIST_TIMER.take();
        persist();
    });
    PERSIST_TIMER.set(Some(timer));
}

fn persist() {
    let entry = |(id, entry): (&Id, &JournalEntry)| Some((id.to_string(), serde_json::to_value(entry).ok()?));
    let entries: serde_json::Map<String, serde_json::Value> = load(|journal| journal.iter().filter_map(entry).collect());
    if entries.is_empty() {
        host::storage::app().remove(JOURNAL_STORAGE_KEY);
    } else {
        host::storage::app().set_json(JOURNAL_STORAGE_KEY, &entries);
    }
}

pub fn record_read_state_ack(channel_id: Id, ack: Option<Id>, manual: bool) {
    let at = base::time::now();
    load(|entries| {
        entries.shift_remove(&channel_id);
        entries.insert(channel_id, JournalEntry { ack, manual, at });
        while entries.len() > JOURNAL_LIMIT {
            entries.shift_remove_index(0);
        }
    });
    persist_soon();
}

pub fn start() {
    host::storage::app()
        .on_scope_change(|_| {
            PERSIST_TIMER.take();
            JOURNAL.take();
        })
        .forever();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(id: u64) -> Option<(Option<Id>, bool)> {
        load(|entries| entries.get(&Id(id)).map(|entry| (entry.ack, entry.manual)))
    }

    #[test]
    fn remembers_the_newest() {
        record_read_state_ack(Id(1), Some(Id(50)), false);
        assert_eq!((known(1), known(2)), (Some((Some(Id(50)), false)), None));
        record_read_state_ack(Id(1), Some(Id(20)), true);
        // Read again from the storage.
        host::timers::pass(250.0);
        JOURNAL.take();
        assert_eq!(known(1), Some((Some(Id(20)), true)));
        for id in 100..300 {
            record_read_state_ack(Id(id), Some(Id(1)), false);
        }
        assert!(known(1).is_none() && known(100).is_some(), "the oldest of more than 200 is gone");
    }

    #[test]
    fn forgets_after_a_day() {
        let old = base::time::now() - JOURNAL_MAX_AGE_MS - 1000.0;
        let text = format!(r#"{{"5":{{"ack":"9","manual":false,"at":{old}}},"6":{{"at":"x"}},"7":{{"ack":null,"manual":true,"at":{}}}}}"#, old + 9000.0);
        host::storage::app().set(JOURNAL_STORAGE_KEY, text);
        assert_eq!((known(5), known(6), known(7)), (None, None, Some((None, true))));
    }
}
