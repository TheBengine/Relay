//! What the people area keeps on this PC because Relay's servers do not
//! store it: Fluxer's user settings and notification settings, notes on
//! people, pinned and closed DMs, friend nicknames and the first time a
//! relationship was seen. One file per account,
//! `fluxer-people.json` beside `fluxer-ids.json`, written atomically.
//!
//! Notification settings are also written through to Relay's own
//! notification policies (see [`Policy`]), so the Rust side keeps deciding
//! which Windows notifications to show from the same values.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

const FILE_NAME: &str = "fluxer-people.json";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Local {
    /// Fluxer user settings the person changed; defaults fill the rest.
    pub settings: Map<String, Value>,
    /// Per-guild notification settings by Fluxer guild id; `"@me"` is DMs.
    pub guild_settings: BTreeMap<String, Value>,
    /// Fluxer user id to note.
    pub notes: BTreeMap<String, String>,
    /// Fluxer channel ids, in the order pinned.
    pub pinned_dms: Vec<String>,
    /// Fluxer user id to the nickname the person gave a friend.
    pub nicknames: BTreeMap<String, String>,
    /// DM keys (`<server id>/<peer user id>`) the person opened, with the time.
    pub opened_dms: BTreeMap<String, u64>,
    /// DM keys the person closed; a new message opens them again.
    pub closed_dms: BTreeSet<String>,
    /// Fluxer user id to the first time a relationship with them was seen (ms).
    pub since: BTreeMap<String, u64>,
    /// Friend requests and friendships the person was told of.
    pub told: super::relationships::Told,
    /// "Reply mention preference" (1 mention, 2 no mention) by Fluxer guild
    /// id; `"@me"` is the account's own. Relay's servers do not store it.
    pub reply_mentions: BTreeMap<String, u8>,
    /// The PC's language as a Fluxer locale (`da`, `en-US`), used until the
    /// person picks one. Set by the wiring; never saved.
    #[serde(skip)]
    pub system_locale: Option<String>,
}

impl Local {
    /// Load `dir/fluxer-people.json`. Missing gives an empty store; a file
    /// that does not parse is renamed aside and an empty store is used, so a
    /// damaged file never stops the window from opening.
    pub fn open(dir: &Path) -> std::io::Result<Local> {
        let path = dir.join(FILE_NAME);
        match std::fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(local) => Ok(local),
                Err(_) => {
                    let aside = path.with_extension(format!(
                        "json.corrupt-{}",
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis())
                            .unwrap_or(0)
                    ));
                    std::fs::rename(&path, aside)?;
                    Ok(Local::default())
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Local::default()),
            Err(error) => Err(error),
        }
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let path: PathBuf = dir.join(FILE_NAME);
        let temp = dir.join(format!("{FILE_NAME}.tmp"));
        let bytes = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        {
            let mut file = std::fs::File::create(&temp)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
        }
        std::fs::rename(temp, path)
    }

    /// The full `UserSettingsResponse`: Fluxer's defaults, then what the person
    /// changed. Status fields come from Relay presence, not from here.
    pub fn user_settings(&self, status: &str, custom_status: Value) -> Value {
        let mut settings = default_user_settings();
        if let Value::Object(target) = &mut settings {
            // Fluxer formats dates and the clock from this locale (time
            // format 0 follows it), so it must match the interface language.
            if let Some(locale) = &self.system_locale {
                target.insert("locale".into(), json!(locale));
            }
            for (key, value) in &self.settings {
                if target.contains_key(key) && !STATUS_KEYS.contains(&key.as_str()) {
                    target.insert(key.clone(), value.clone());
                }
            }
            target.insert("status".into(), json!(status));
            target.insert("custom_status".into(), custom_status);
        }
        settings
    }

    /// Store a `PATCH /users/@me/settings` body. Keys Fluxer does not know
    /// are refused, like Fluxer's server does; status keys are left to the
    /// presence code. Returns the keys that changed.
    pub fn patch_settings(&mut self, body: &Value) -> Result<Vec<String>, String> {
        let Value::Object(body) = body else {
            return Err("Settings must be a JSON object".into());
        };
        let defaults = default_user_settings();
        let known = defaults.as_object().expect("defaults are an object");
        if let Some(unknown) = body
            .keys()
            .find(|k| !known.contains_key(*k) && k.as_str() != SYNCED_BASE_HASH)
        {
            return Err(format!("Unknown setting: {unknown}"));
        }
        // Nothing is stored unless the whole body is valid.
        let mut next = self.settings.clone();
        let mut changed = Vec::new();
        for (key, value) in body {
            if STATUS_KEYS.contains(&key.as_str()) || key == SYNCED_BASE_HASH {
                // Only this PC writes the snapshot, so there is no other
                // version for the base hash to conflict with.
                continue;
            }
            let value = if key == "synced_preferences" {
                match value {
                    Value::Null => json!(""),
                    Value::String(text) if text.len() <= SYNCED_MAX_ENCODED => value.clone(),
                    _ => return Err("synced_preferences must be base64 text up to 512 KiB".into()),
                }
            } else {
                value.clone()
            };
            if next.get(key) != Some(&value) {
                next.insert(key.clone(), value);
                changed.push(key.clone());
            }
        }
        self.settings = next;
        Ok(changed)
    }

    /// Fluxer's `mention_flags` for a guild id, or `"@me"` for the account.
    pub fn reply_mention(&self, guild: &str) -> u8 {
        self.reply_mentions.get(guild).copied().unwrap_or(0)
    }

    pub fn set_reply_mention(&mut self, guild: &str, flags: u8) {
        if flags == 0 {
            self.reply_mentions.remove(guild);
        } else {
            self.reply_mentions.insert(guild.to_owned(), flags);
        }
    }

    /// The full `UserGuildSettingsResponse` for a guild id, or `"@me"` for DMs.
    pub fn guild_settings(&self, guild: &str) -> Value {
        let mut settings = default_guild_settings(guild);
        if let (Value::Object(target), Some(Value::Object(stored))) =
            (&mut settings, self.guild_settings.get(guild))
        {
            for (key, value) in stored {
                target.insert(key.clone(), value.clone());
            }
        }
        settings
    }

    /// Store a `PATCH /users/@me/guilds/{id}/settings` body and return the new
    /// full settings. `channel_overrides` is merged per channel, as Fluxer's
    /// server does, so a patch for one channel keeps the others.
    pub fn patch_guild_settings(&mut self, guild: &str, body: &Value) -> Result<Value, String> {
        let Value::Object(body) = body else {
            return Err("Settings must be a JSON object".into());
        };
        let defaults = default_guild_settings(guild);
        let known = defaults.as_object().expect("defaults are an object");
        if let Some(unknown) = body
            .keys()
            .find(|k| !known.contains_key(*k) || *k == "guild_id")
        {
            return Err(format!("Unknown setting: {unknown}"));
        }
        let stored = self
            .guild_settings
            .entry(guild.to_owned())
            .or_insert_with(|| json!({}));
        let stored = stored.as_object_mut().expect("stored settings are objects");
        for (key, value) in body {
            if key == "channel_overrides" {
                let Value::Object(overrides) = value else {
                    return Err("channel_overrides must be an object".into());
                };
                let target = stored
                    .entry("channel_overrides")
                    .or_insert_with(|| json!({}));
                let target = target.as_object_mut().expect("overrides are objects");
                for (channel, change) in overrides {
                    let mut merged = target
                        .get(channel)
                        .cloned()
                        .unwrap_or_else(default_channel_override);
                    if let (Value::Object(merged), Value::Object(change)) = (&mut merged, change) {
                        merged.extend(change.clone());
                    }
                    target.insert(channel.clone(), merged);
                }
            } else {
                stored.insert(key.clone(), value.clone());
            }
        }
        let version = stored.get("version").and_then(Value::as_i64).unwrap_or(0) + 1;
        stored.insert("version".into(), json!(version));
        Ok(self.guild_settings(guild))
    }
}

/// A `mention_flags` value the window sent: 0, 1 or 2 (`null` is 0).
pub fn mention_flags(value: &Value) -> Option<u8> {
    match value {
        Value::Null => Some(0),
        value => value
            .as_u64()
            .filter(|flags| *flags <= 2)
            .map(|flags| flags as u8),
    }
}

const STATUS_KEYS: [&str; 4] = [
    "status",
    "status_resets_at",
    "status_resets_to",
    "custom_status",
];

/// Fluxer's own defaults (`fluxer_api/src/api/models/UserSettings.ts`,
/// `getDefaultUserSettings`, adult account), with Relay's choices: locale
/// en-US until the person picks one, dark theme.
/// Sent with `synced_preferences` for Fluxer's server-side conflict check.
const SYNCED_BASE_HASH: &str = "synced_preferences_base_hash";
/// Fluxer's limit: 512 KiB of protobuf as base64
/// (`packages/schema/src/domains/user/SyncedPreferencesCodec.ts`).
const SYNCED_MAX_ENCODED: usize = (512 * 1024_usize).div_ceil(3) * 4;

/// Fluxer asks for a privacy review (a red dot on the settings gear) while
/// `privacy_setup_version` is below its `PRIVACY_SETUP_VERSION` (1 at
/// 506ff4b). Relay's privacy choices are its own, so the review counts as done.
const PRIVACY_SETUP_DONE: &str = "2026-01-01T00:00:00.000Z";

pub fn default_user_settings() -> Value {
    json!({
        "status": "online",
        "status_resets_at": Value::Null,
        "status_resets_to": Value::Null,
        "theme": "dark",
        "locale": "en-US",
        "regional_format": Value::Null,
        "restricted_guilds": [],
        "bot_restricted_guilds": [],
        "default_guilds_restricted": false,
        "bot_default_guilds_restricted": false,
        "inline_attachment_media": true,
        "inline_embed_media": true,
        "gif_auto_play": true,
        "render_embeds": true,
        "render_reactions": true,
        "animate_emoji": true,
        "animate_stickers": 0,
        "render_spoilers": 1,
        "message_display_compact": false,
        "friend_source_flags": 7,
        "incoming_call_flags": 8,
        "group_dm_add_permission_flags": 8,
        "guild_folders": [{"id": -1, "name": Value::Null, "color": Value::Null, "flags": 0, "icon": "folder", "guild_ids": []}],
        "custom_status": Value::Null,
        "afk_timeout": 600,
        "time_format": 0,
        "timestamp_format": 0,
        "developer_mode": false,
        "trusted_domains": [],
        "default_hide_muted_channels": false,
        "sensitive_content_friend_dm_filter": 0,
        "sensitive_content_non_friend_dm_filter": 2,
        "sensitive_content_guild_filter": 1,
        "allow_mature_content_on_ios": false,
        "staff_dm_access_user_ids": [],
        "synced_preferences": "",
        "profile_privacy": 0,
        "default_share_voice_activity": false,
        "privacy_setup_version": 1,
        "privacy_setup_completed_at": PRIVACY_SETUP_DONE,
    })
}

pub fn default_guild_settings(guild: &str) -> Value {
    json!({
        "guild_id": if guild == "@me" { Value::Null } else { json!(guild) },
        "message_notifications": if guild == "@me" { 0 } else { 3 },
        "muted": false,
        "mute_config": Value::Null,
        "mobile_push": false,
        "suppress_everyone": false,
        "suppress_roles": false,
        "hide_muted_channels": false,
        "channel_overrides": {},
        "unread_badges": Value::Null,
        "version": 0,
    })
}

fn default_channel_override() -> Value {
    json!({
        "collapsed": false,
        "message_notifications": 3,
        "muted": false,
        "mute_config": Value::Null,
    })
}

/// Relay's `notifications::NotificationPolicy` in the Windows app, field for
/// field. `mode`: `""` (use the community default), `"all"`, `"mentions"`,
/// `"none"`. `muted_until`: Unix seconds; `u64::MAX` is "until I turn it back on".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Policy {
    pub hide_muted_channels: bool,
    pub mode: String,
    pub muted_until: u64,
}

/// Fluxer's `message_notifications` level and mute fields as Relay's policy.
pub fn policy(settings: &Value) -> Policy {
    let mode = match settings
        .get("message_notifications")
        .and_then(Value::as_i64)
    {
        Some(0) => "all",
        Some(1) => "mentions",
        Some(2) => "none",
        _ => "",
    };
    let muted = settings
        .get("muted")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let muted_until = if !muted {
        0
    } else {
        settings
            .get("mute_config")
            .and_then(|c| c.get("end_time"))
            .and_then(Value::as_str)
            .and_then(super::parse_iso)
            .map(|ms| ms / 1_000)
            .unwrap_or(u64::MAX)
    };
    Policy {
        hide_muted_channels: settings
            .get("hide_muted_channels")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        mode: mode.into(),
        muted_until,
    }
}

/// Which Relay notification scope a Fluxer guild or channel setting belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    /// A whole community (Relay's `<scope>|community` key).
    Community { server_id: String },
    /// One channel of a community.
    Channel {
        server_id: String,
        channel_id: String,
    },
    /// One DM.
    Direct { server_id: String, peer_id: String },
}

/// Every Relay policy implied by one guild's stored settings. The wiring
/// writes them into Relay's preferences. `guild` is a Fluxer guild id or
/// `"@me"`; for `"@me"` only channel overrides on DMs and groups apply.
/// Groups live on the Friends service, so its server id is needed for them.
pub fn policies(
    ids: &dyn crate::Ids,
    local: &Local,
    guild: &str,
    friends_service: Option<&str>,
) -> Vec<(Scope, Policy)> {
    use crate::ids::Kind;
    let settings = local.guild_settings(guild);
    let mut out = Vec::new();
    let server_of = |key: String| {
        key.split_once('/')
            .map(|(s, rest)| (s.to_owned(), rest.to_owned()))
    };
    if guild != "@me" {
        // A guild's key is its server id (`world::Scope::guild_id`).
        if let Some(server_id) = ids.relay_id(Kind::Community, guild) {
            out.push((Scope::Community { server_id }, policy(&settings)));
        }
    }
    if let Some(Value::Object(overrides)) = settings.get("channel_overrides") {
        for (channel, value) in overrides {
            if let Some((server_id, channel_id)) =
                ids.relay_id(Kind::Channel, channel).and_then(server_of)
            {
                out.push((
                    Scope::Channel {
                        server_id,
                        channel_id,
                    },
                    policy(value),
                ));
            } else if let Some((server_id, peer_id)) =
                ids.relay_id(Kind::DmChannel, channel).and_then(server_of)
            {
                out.push((Scope::Direct { server_id, peer_id }, policy(value)));
            } else if let (Some(channel_id), Some(server_id)) =
                (ids.relay_id(Kind::GroupDm, channel), friends_service)
            {
                out.push((
                    Scope::Channel {
                        server_id: server_id.to_owned(),
                        channel_id,
                    },
                    policy(value),
                ));
            }
        }
    }
    out
}
