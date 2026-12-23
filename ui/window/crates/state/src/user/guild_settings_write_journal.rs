// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/GuildSettingsWriteJournal.ts

use base::wire::{ChannelOverrides, Field, UserGuildSettings};
use base::Id;
use host::storage::app;
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use std::cell::RefCell;

const JOURNAL_STORAGE_KEY: &str = "UserGuildSettings:writeJournal";
const JOURNAL_MAX_AGE_MS: f64 = 24.0 * 60.0 * 60.0 * 1000.0;
const JOURNAL_LIMIT: usize = 100;

#[derive(Clone, Debug, PartialEq, Serialize)]
struct JournalEntry {
    updates: UserGuildSettings,
    at: f64,
}

/// By community (`@me` for direct messages), the oldest write first.
#[derive(Clone, Debug, Default, PartialEq)]
struct Journal(Vec<(Id, JournalEntry)>);

impl Serialize for Journal {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_map(self.0.iter().map(|(key, entry)| (key, entry)))
    }
}
impl<'de> Deserialize<'de> for Journal {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> Visitor<'de> for Read {
            type Value = Journal;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a journal")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Journal, A::Error> {
                let mut journal = Journal::default();
                while let Some((key, mut entry)) = map.next_entry::<String, Value>()? {
                    let (Some(key), Some(at)) = (Id::parse(&key), entry["at"].as_f64()) else { continue };
                    if !entry["updates"].is_object() {
                        continue;
                    }
                    if let Ok(updates) = serde_json::from_value(entry["updates"].take()) {
                        journal.0.push((key, JournalEntry { updates, at }));
                    }
                }
                Ok(journal)
            }
        }
        from.deserialize_map(Read)
    }
}

impl Journal {
    fn record(&mut self, key: Id, updates: &UserGuildSettings, now: f64) {
        let previous = self.0.iter().position(|(known, _)| *known == key).map(|at| self.0.remove(at).1.updates);
        let mut applied = updates.clone();
        if applied.channel_overrides == Field::Null {
            applied.channel_overrides = Field::Is(ChannelOverrides::default());
        }
        let updates = merge_guild_settings(&previous.unwrap_or_default(), &applied);
        self.0.push((key, JournalEntry { updates, at: now }));
        let extra = self.0.len().saturating_sub(JOURNAL_LIMIT);
        self.0.drain(..extra);
    }
}

/// `{...first, ...then}`
pub(crate) fn merge_guild_settings(first: &UserGuildSettings, then: &UserGuildSettings) -> UserGuildSettings {
    macro_rules! merge {
        ($($key:ident)*) => {
            UserGuildSettings { $($key: if then.$key.is_present() { then.$key.clone() } else { first.$key.clone() },)* }
        };
    }
    merge!(guild_id suppress_everyone suppress_roles mute_scheduled_events mobile_push muted message_notifications
        channel_overrides mute_config version hide_muted_channels unread_badges)
}

thread_local! {
    static JOURNAL: RefCell<Option<Journal>> = const { RefCell::new(None) };
}

fn load() -> Journal {
    if let Some(journal) = JOURNAL.with_borrow(|journal| journal.clone()) {
        return journal;
    }
    let mut journal = app().get_json::<Journal>(JOURNAL_STORAGE_KEY).unwrap_or_default();
    let now = base::time::now();
    journal.0.retain(|(_, entry)| now - entry.at <= JOURNAL_MAX_AGE_MS);
    JOURNAL.set(Some(journal.clone()));
    journal
}

/// `key`: the community, `@me` for direct messages.
pub fn record_guild_settings_write(key: Id, updates: &UserGuildSettings) {
    let mut journal = load();
    journal.record(key, updates, base::time::now());
    app().set_json(JOURNAL_STORAGE_KEY, &journal);
    JOURNAL.set(Some(journal));
}

pub fn journaled_guild_settings_writes() -> Vec<(Id, UserGuildSettings)> {
    load().0.into_iter().map(|(key, entry)| (key, entry.updates)).collect()
}

pub fn start() {
    app().on_scope_change(|_| JOURNAL.set(None)).forever();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_last_hundred_in_the_order_of_writing() {
        let mut journal = Journal::default();
        let muted = UserGuildSettings { muted: Field::Is(true), ..Default::default() };
        for id in 1..=101 {
            journal.record(Id(id), &muted, id as f64);
        }
        assert_eq!((journal.0.len(), journal.0[0].0), (100, Id(2)));
        let cleared = UserGuildSettings { channel_overrides: Field::Null, ..Default::default() };
        journal.record(Id(2), &cleared, 200.0);
        let (key, last) = journal.0.last().unwrap();
        assert_eq!((*key, last.updates.muted.or(false)), (Id(2), true));
        let text = serde_json::to_string(&journal).unwrap();
        assert!(text.ends_with(r#""2":{"updates":{"muted":true,"channel_overrides":{}},"at":200.0}}"#), "{text}");
        assert_eq!(serde_json::from_str::<Journal>(&text).unwrap(), journal);
    }
}
