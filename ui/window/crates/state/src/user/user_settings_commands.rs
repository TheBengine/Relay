// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/commands/UserSettingsCommands.ts

use super::user_settings::user_settings;
use base::wire;
use host::http::{self, Error};
use std::future::Future;

/// Only the keys to change: `update(UserSettings { status: Field::Is(..), ..Default::default() })`. They show before it is awaited.
pub fn update(settings: wire::UserSettings) -> impl Future<Output = Result<(), Error>> {
    user_settings().save_settings(settings)
}

pub async fn update_voice_activity_sharing_default(value: bool) -> Result<(), Error> {
    http::put("/users/@me/settings/voice-activity-sharing").json(&serde_json::json!({ "share_voice_activity": value })).done().await
}
