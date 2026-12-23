// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/schema/src/domains/user/SyncedPreferencesCodec.ts

use super::proto::Message;
use super::{base64, sha256, SyncedPreferences};

pub const SYNCED_PREFERENCES_MAX_BYTES: usize = 512 * 1024;

pub fn create_empty_synced_preferences() -> SyncedPreferences {
    SyncedPreferences::default()
}

pub fn encode_synced_preferences(preferences: &SyncedPreferences) -> String {
    base64::encode(&preferences.to_binary())
}

pub fn decode_synced_preferences(encoded: Option<&str>) -> Result<SyncedPreferences, String> {
    let bytes = base64::decode(encoded.unwrap_or_default()).ok_or("failed to decode synced_preferences: invalid base64")?;
    SyncedPreferences::from_binary(&bytes).map_err(|error| format!("failed to decode synced_preferences: {error}"))
}

/// Empty when it cannot be read.
pub fn decode_synced_preferences_lenient(encoded: Option<&str>) -> SyncedPreferences {
    decode_synced_preferences(encoded).unwrap_or_default()
}

/// Of `UserSettings.ts`: what a change is based on, so that the server can refuse it when it has something newer.
pub fn synced_preferences_base_hash(encoded: &str) -> Option<String> {
    base64::decode(encoded).map(|bytes| sha256::hex(&bytes))
}
