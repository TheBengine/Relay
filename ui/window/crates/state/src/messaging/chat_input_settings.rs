// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/ChatInputSettings.ts

#[derive(Default)]
pub struct ChatInputSettingsStore {}

rx::store!(pub fn chat_input_settings() -> ChatInputSettingsStore = ChatInputSettingsStore::default(););
