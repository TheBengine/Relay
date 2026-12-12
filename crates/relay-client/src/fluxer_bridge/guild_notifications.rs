//! Per-community notification settings (Fluxer's "Notification settings"
//! window). Relay's server has no store for them, so they live on this PC in
//! `<data dir>/fluxer-guild-notifications.json`, keyed by Relay server id,
//! and go back to the page in READY's `user_guild_settings`.

use super::Core;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const FILE: &str = "fluxer-guild-notifications.json";

fn path(core: &Core) -> PathBuf {
    core.data_dir().join(FILE)
}

/// Settings saved by an earlier run; empty when there are none or the file
/// cannot be read.
pub(super) fn load(dir: &Path) -> HashMap<String, Value> {
    std::fs::read(dir.join(FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Map<String, Value>>(&bytes).ok())
        .map(|map| map.into_iter().filter(|(_, v)| v.is_object()).collect())
        .unwrap_or_default()
}

/// Write all settings; a failed write keeps them for this run only.
pub(super) fn save(core: &Core, all: &HashMap<String, Value>) {
    let file = path(core);
    let Ok(text) = serde_json::to_vec_pretty(&json!(all)) else {
        return;
    };
    let partial = file.with_extension("json.partial");
    if std::fs::write(&partial, text).is_ok() && std::fs::rename(&partial, &file).is_err() {
        let _ = std::fs::remove_file(&partial);
    }
}

/// Merge `changes` into the saved settings of one community.
pub(super) fn merge(saved: &mut Value, changes: &Value) {
    if !saved.is_object() {
        *saved = json!({});
    }
    if let (Some(saved), Some(changes)) = (saved.as_object_mut(), changes.as_object()) {
        for (key, value) in changes {
            if key != "guild_id" {
                saved.insert(key.clone(), value.clone());
            }
        }
    }
}

/// Put each community's settings into READY's `user_guild_settings`,
/// replacing an entry for the same guild.
pub(super) fn fill_ready(ready: &mut Value, entries: Vec<(String, Value)>) {
    if !ready["user_guild_settings"].is_array() {
        ready["user_guild_settings"] = json!([]);
    }
    let Some(list) = ready["user_guild_settings"].as_array_mut() else {
        return;
    };
    for (guild_id, mut settings) in entries {
        settings["guild_id"] = json!(guild_id);
        list.retain(|entry| entry["guild_id"].as_str() != Some(guild_id.as_str()));
        list.push(settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_keeps_old_keys_and_never_stores_the_guild_id() {
        let mut saved = json!({"muted": false, "message_notifications": 1});
        merge(&mut saved, &json!({"muted": true, "guild_id": "123"}));
        assert_eq!(saved, json!({"muted": true, "message_notifications": 1}));
    }

    #[test]
    fn ready_gets_one_entry_per_guild() {
        let mut ready = json!({"user_guild_settings": [{"guild_id": "1", "muted": false}]});
        fill_ready(
            &mut ready,
            vec![
                ("1".into(), json!({"muted": true})),
                ("2".into(), json!({})),
            ],
        );
        let list = ready["user_guild_settings"].as_array().unwrap();
        assert_eq!(list.len(), 2);
        assert!(list
            .iter()
            .any(|e| e["guild_id"] == "1" && e["muted"] == true));
    }

    #[test]
    fn settings_survive_a_restart() {
        let dir = std::env::temp_dir().join(format!("relay-guild-notif-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(FILE), r#"{"srv":{"muted":true},"bad":3}"#).unwrap();
        let loaded = load(&dir);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded["srv"]["muted"], true);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
