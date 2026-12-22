//! Things the Fluxer client keeps on its server that Relay keeps only on this
//! PC: saved messages (references, never text), dismissed and read mentions,
//! followed threads and when pins were last seen.
//!
//! The wiring loads this from and saves it to a JSON file in the account's
//! folder. Keys are Relay keys (`<server id>/<relay id>`), never snowflakes,
//! so the file stays valid if the id map is rebuilt.
use super::routes::{Conversation, ConversationKind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The most saved messages kept; Fluxer's own cap for paying users is 500.
pub const MAX_SAVED: usize = 500;
/// The most dismissed or read mentions remembered; the oldest go first.
pub const MAX_MENTION_MARKS: usize = 5000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Local {
    /// Newest first.
    pub saved: Vec<SavedMessage>,
    /// Message keys removed from the mention inbox, in the order removed.
    pub dismissed_mentions: Vec<String>,
    /// Message keys marked read in the mention inbox, in the order marked.
    pub read_mentions: Vec<String>,
    /// Thread keys.
    pub followed_threads: BTreeSet<String>,
    /// Thread key -> the notification choice for a followed thread: `flags`,
    /// `muted` and `mute_config`, as the page sent them.
    pub thread_settings: BTreeMap<String, serde_json::Map<String, Value>>,
    /// Channel key -> time the pins were last opened, in ms.
    pub pins_seen: BTreeMap<String, u64>,
    /// Saved-media file -> the Relay attachment it was saved from, so a
    /// message shows its picture as saved.
    pub saved_media: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedMessage {
    pub server_id: String,
    /// `channel` or `direct`.
    pub kind: String,
    /// Channel id or the other person's user id.
    pub conversation_id: String,
    pub message_id: String,
    pub saved_ms: u64,
}

impl SavedMessage {
    pub fn key(&self) -> String {
        format!("{}/{}", self.server_id, self.message_id)
    }

    pub fn conversation(&self, fluxer_id: String) -> Conversation {
        let kind = if self.kind == "direct" {
            ConversationKind::Direct(self.conversation_id.clone())
        } else {
            ConversationKind::Channel(self.conversation_id.clone())
        };
        Conversation {
            server_id: self.server_id.clone(),
            kind,
            fluxer_id,
        }
    }
}

/// Why a save was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveRefused {
    Full,
}

pub fn message_key(server_id: &str, message_id: &str) -> String {
    format!("{server_id}/{message_id}")
}

impl Local {
    pub fn from_json(text: &str) -> Local {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into())
    }

    /// Saving twice keeps one entry and moves it to the top.
    pub fn save(
        &mut self,
        conversation: &Conversation,
        message_id: &str,
        now_ms: u64,
    ) -> Result<(), SaveRefused> {
        let key = message_key(&conversation.server_id, message_id);
        let before = self.saved.len();
        self.saved.retain(|s| s.key() != key);
        if before == self.saved.len() && self.saved.len() >= MAX_SAVED {
            return Err(SaveRefused::Full);
        }
        let (kind, conversation_id) = match &conversation.kind {
            ConversationKind::Channel(id) => ("channel", id),
            ConversationKind::Direct(peer) => ("direct", peer),
        };
        self.saved.insert(
            0,
            SavedMessage {
                server_id: conversation.server_id.clone(),
                kind: kind.into(),
                conversation_id: conversation_id.clone(),
                message_id: message_id.to_owned(),
                saved_ms: now_ms,
            },
        );
        Ok(())
    }

    /// `false` when it was not saved.
    pub fn unsave(&mut self, key: &str) -> bool {
        let before = self.saved.len();
        self.saved.retain(|s| s.key() != key);
        before != self.saved.len()
    }

    /// One page, newest first, of saves made before `before_key`'s save (all
    /// when `None` or unknown).
    pub fn saved_page(&self, before_key: Option<&str>, limit: usize) -> &[SavedMessage] {
        let start = before_key
            .and_then(|key| self.saved.iter().position(|s| s.key() == key))
            .map_or(0, |at| at + 1);
        let end = (start + limit).min(self.saved.len());
        &self.saved[start..end]
    }

    pub fn dismiss_mention(&mut self, key: &str) {
        remember(&mut self.dismissed_mentions, key);
    }

    pub fn read_mention(&mut self, key: &str) {
        remember(&mut self.read_mentions, key);
    }

    pub fn mention_dismissed(&self, key: &str) -> bool {
        self.dismissed_mentions.iter().any(|k| k == key)
    }

    pub fn mention_read(&self, key: &str) -> bool {
        self.read_mentions.iter().any(|k| k == key)
    }

    pub fn follow(&mut self, thread_key: &str, follow: bool) {
        if follow {
            self.followed_threads.insert(thread_key.to_owned());
        } else {
            self.followed_threads.remove(thread_key);
            self.thread_settings.remove(thread_key);
        }
    }

    /// `PATCH .../thread-members/@me/settings`: keeps the fields sent.
    pub fn set_thread_settings(&mut self, thread_key: &str, body: &Value) {
        let kept = self
            .thread_settings
            .entry(thread_key.to_owned())
            .or_default();
        for field in ["flags", "muted", "mute_config"] {
            if let Some(value) = body.get(field) {
                kept.insert(field.to_owned(), value.clone());
            }
        }
    }

    /// The person's membership of a thread as the page keeps it
    /// (`ThreadMemberResponse`), or `None` when they do not follow it.
    /// `joined` is the thread's own time: Relay does not keep when somebody
    /// started to follow it.
    pub fn thread_member(
        &self,
        thread_key: &str,
        thread_id: &str,
        user_id: &str,
        joined: &Value,
    ) -> Option<Value> {
        if !self.followed_threads.contains(thread_key) {
            return None;
        }
        let mut member = json!({
            "id": thread_id,
            "user_id": user_id,
            "join_timestamp": joined,
            "flags": 0,
            "muted": false,
            "mute_config": null,
        });
        for (field, value) in self.thread_settings.get(thread_key).into_iter().flatten() {
            member[field] = value.clone();
        }
        Some(member)
    }

    pub fn pins_opened(&mut self, channel_key: &str, now_ms: u64) {
        self.pins_seen.insert(channel_key.to_owned(), now_ms);
    }
}

fn remember(list: &mut Vec<String>, key: &str) {
    if list.iter().any(|k| k == key) {
        return;
    }
    list.push(key.to_owned());
    if list.len() > MAX_MENTION_MARKS {
        let extra = list.len() - MAX_MENTION_MARKS;
        list.drain(..extra);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(id: &str) -> Conversation {
        Conversation {
            server_id: "srv".into(),
            kind: ConversationKind::Channel(id.into()),
            fluxer_id: "1".into(),
        }
    }

    #[test]
    fn a_followed_thread_keeps_its_notification_choice_until_it_is_left() {
        let mut local = Local::default();
        let joined = json!("2026-12-22T12:00:00.000Z");
        let member = |local: &Local| local.thread_member("srv/t1", "70", "1", &joined);
        assert_eq!(member(&local), None);
        local.follow("srv/t1", true);
        let first = member(&local).unwrap();
        assert_eq!(first["id"], "70");
        assert_eq!(first["user_id"], "1");
        assert_eq!(first["join_timestamp"], joined);
        assert_eq!(first["muted"], false);
        local.set_thread_settings("srv/t1", &json!({"muted": true, "other": 1}));
        local.set_thread_settings("srv/t1", &json!({"flags": 2}));
        let muted = member(&Local::from_json(&local.to_json())).unwrap();
        assert_eq!(muted["muted"], true);
        assert_eq!(muted["flags"], 2);
        assert_eq!(muted.get("other"), None);
        local.follow("srv/t1", false);
        local.follow("srv/t1", true);
        assert_eq!(member(&local), Some(first));
    }

    #[test]
    fn saving_twice_moves_to_top_and_pages_newest_first() {
        let mut local = Local::default();
        local.save(&channel("c"), "m1", 1).unwrap();
        local.save(&channel("c"), "m2", 2).unwrap();
        local.save(&channel("c"), "m1", 3).unwrap();
        let keys: Vec<_> = local.saved.iter().map(SavedMessage::key).collect();
        assert_eq!(keys, ["srv/m1", "srv/m2"]);
        assert_eq!(local.saved_page(Some("srv/m1"), 10)[0].message_id, "m2");
        assert!(local.saved_page(Some("srv/m2"), 10).is_empty());
        assert_eq!(local.saved_page(None, 1).len(), 1);
        assert!(local.unsave("srv/m1"));
        assert!(!local.unsave("srv/m1"));
    }

    #[test]
    fn saving_stops_at_the_cap_but_resaving_still_works() {
        let mut local = Local::default();
        for n in 0..MAX_SAVED {
            local
                .save(&channel("c"), &format!("m{n}"), n as u64)
                .unwrap();
        }
        assert_eq!(local.save(&channel("c"), "new", 0), Err(SaveRefused::Full));
        assert!(local.save(&channel("c"), "m3", 9).is_ok());
        assert_eq!(local.saved[0].message_id, "m3");
    }

    #[test]
    fn direct_saves_come_back_as_direct_conversations() {
        let mut local = Local::default();
        let direct = Conversation {
            server_id: "srv".into(),
            kind: ConversationKind::Direct("bob".into()),
            fluxer_id: "9".into(),
        };
        local.save(&direct, "m", 1).unwrap();
        let back = local.saved[0].conversation("9".into());
        assert_eq!(back, direct);
    }

    #[test]
    fn mention_marks_are_capped_and_round_trip_through_json() {
        let mut local = Local::default();
        for n in 0..MAX_MENTION_MARKS + 3 {
            local.dismiss_mention(&format!("srv/{n}"));
        }
        local.dismiss_mention("srv/7");
        assert_eq!(local.dismissed_mentions.len(), MAX_MENTION_MARKS);
        assert!(!local.mention_dismissed("srv/0"));
        assert!(local.mention_dismissed("srv/3"));
        local.read_mention("srv/x");
        local.follow("srv/t", true);
        local.pins_opened("srv/c", 5);
        let back = Local::from_json(&local.to_json());
        assert_eq!(back, local);
        assert_eq!(Local::from_json("not json"), Local::default());
        assert_eq!(Local::from_json("{}"), Local::default());
    }
}
