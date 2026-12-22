// SPDX-License-Identifier: AGPL-3.0-or-later

// Fluxer's shortcuts that have nothing to do in Relay. They are left out of the
// list in Settings > Keybinds, of the choices for an own shortcut and of the
// keys the window listens for (`defaultKeybinds` in InputKeybind.ts).

const NOTHING_TO_DO: ReadonlySet<string> = new Set([
	// The new window has one signed-in person per community and no switcher.
	'system_open_account_switcher',
	'system_switch_account_next',
	'system_switch_account_prev',
	'system_switch_account_recent',
	'system_jump_account_mention',
	'nav_quick_switcher_accounts',
	// No forwarding, no hidden previews, and no page address or number that
	// means anything outside this window.
	'message_forward',
	'message_toggle_embeds',
	'message_copy_link',
	'message_copy_id',
	'chat_copy_channel_link',
	'voice_toggle_soundboard',
	// Relay's own push-to-talk key (Settings > Voice & video) works while the
	// window is in the background; these would never reach the microphone.
	'voice_push_to_talk',
	'voice_push_to_talk_priority',
	'voice_push_to_mute',
	'voice_priority_vad',
	'voice_toggle_vad',
	// Files are saved with Windows' own dialog, there is no list of downloads.
	'system_toggle_downloads',
]);

export function relayHasShortcut(action: string): boolean {
	return !NOTHING_TO_DO.has(action) && !action.startsWith('system_switch_account_slot_');
}
