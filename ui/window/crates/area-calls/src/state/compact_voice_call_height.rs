// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/state/CompactVoiceCallHeight.ts

use base::{Id, Str};
use host::storage::app;
use rx::Obs;
use serde_json::{json, Value};
use std::collections::BTreeMap;

const COMPACT_VOICE_CALL_HEIGHT_STORAGE_KEY: &str = "compact_voice_call_heights";
pub const COMPACT_VOICE_CALL_HEIGHT_MIN: f64 = 320.0;
pub const COMPACT_VOICE_CALL_HEIGHT_MAX: f64 = 1049.0;

fn clamp(height: f64) -> f64 {
    height.round().clamp(COMPACT_VOICE_CALL_HEIGHT_MIN, COMPACT_VOICE_CALL_HEIGHT_MAX)
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Heights {
    default: Option<f64>,
    by_key: BTreeMap<String, f64>,
    expanded: BTreeMap<String, bool>,
}

impl Heights {
    fn stored() -> Self {
        let raw = app().get_json::<Value>(COMPACT_VOICE_CALL_HEIGHT_STORAGE_KEY).unwrap_or_default();
        fn map<T>(raw: &Value, key: &str, read: impl Fn(&Value) -> Option<T>) -> BTreeMap<String, T> {
            let entries = raw.get(key).and_then(Value::as_object);
            entries.into_iter().flatten().filter_map(|(key, value)| Some((key.clone(), read(value)?))).collect()
        }
        Self {
            default: raw.get("defaultHeight").and_then(Value::as_f64).map(clamp),
            by_key: map(&raw, "heightsByKey", |value| value.as_f64().map(clamp)),
            expanded: map(&raw, "expandedByKey", Value::as_bool),
        }
    }
}

pub struct CompactVoiceCallHeight(Obs<Heights>);

impl CompactVoiceCallHeight {
    pub fn get_starting_height(&self, key: &str) -> Option<f64> {
        self.0.with(|heights| heights.by_key.get(key).copied().or(heights.default))
    }
    pub fn get_expanded_for_key(&self, key: &str, otherwise: bool) -> bool {
        self.0.with(|heights| heights.expanded.get(key).copied().unwrap_or(otherwise))
    }
    pub fn set_height_for_key(&self, key: &str, height: f64) -> f64 {
        let height = clamp(height);
        self.0.update(|heights| {
            heights.default = Some(height);
            heights.by_key.insert(key.to_owned(), height);
        });
        self.persist();
        height
    }
    pub fn set_expanded_for_key(&self, key: &str, expanded: bool, persist: bool) {
        self.0.update(|heights| {
            heights.expanded.insert(key.to_owned(), expanded);
        });
        if persist {
            self.persist();
        }
    }
    fn persist(&self) {
        let heights = self.0.get_untracked();
        app().set_json(
            COMPACT_VOICE_CALL_HEIGHT_STORAGE_KEY,
            &json!({ "defaultHeight": heights.default, "heightsByKey": heights.by_key, "expandedByKey": heights.expanded }),
        );
    }
}

pub fn get_guild_voice_call_expansion_key(channel: Id) -> Str {
    format!("guild-voice:{channel}").into()
}
pub fn get_compact_voice_call_expansion_key(channel: Id, call_message: Option<Id>) -> Str {
    match call_message {
        Some(message) => format!("{channel}:{message}").into(),
        None => channel.to_string().into(),
    }
}

rx::store!(pub fn compact_voice_call_height() -> CompactVoiceCallHeight = CompactVoiceCallHeight(Obs::new(Heights::stored())););

pub fn start() {
    app().on_scope_change(|_| compact_voice_call_height().0.set(Heights::stored())).forever();
}
