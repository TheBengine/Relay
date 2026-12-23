// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/host/RelayKeybinds.ts

/// Fluxer's shortcuts for things that Relay does not have, or does itself.
const NOTHING_TO_DO: [&str; 18] = [
    // One signed-in person per community and no switcher.
    "system_open_account_switcher",
    "system_switch_account_next",
    "system_switch_account_prev",
    "system_switch_account_recent",
    "system_jump_account_mention",
    "nav_quick_switcher_accounts",
    // No forwarding, no hidden previews, and no address or number that means anything outside this window.
    "message_forward",
    "message_toggle_embeds",
    "message_copy_link",
    "message_copy_id",
    "chat_copy_channel_link",
    "voice_toggle_soundboard",
    // Relay's own push-to-talk key works while the window is in the background.
    "voice_push_to_talk",
    "voice_push_to_talk_priority",
    "voice_push_to_mute",
    "voice_priority_vad",
    "voice_toggle_vad",
    // Files are saved with Windows' own dialog, there is no list of downloads.
    "system_toggle_downloads",
];

pub fn relay_has_shortcut(action: &str) -> bool {
    !NOTHING_TO_DO.contains(&action) && !action.starts_with("system_switch_account_slot_")
}
