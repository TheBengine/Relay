// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Parts of Fluxer's own settings with nothing behind them in Relay's window.
// They are left out of the page, the sidebar and settings search (patches in
// ui/fluxer-patches/window). Whole tabs are in RELAY_HIDDEN_USER_TABS. Fluxer's
// settings registries load this file early, so it imports only RelayPhone,
// which imports nothing.

import {onPhone} from '../host/RelayPhone';

/** `<tab>/<section id>` */
const HIDDEN_SECTIONS: ReadonlySet<string> = new Set([
	// Rules Fluxer's servers enforce. Relay's own privacy settings are "This PC".
	'privacy_safety/profile-privacy',
	'privacy_safety/connections',
	'privacy_safety/communication',
	'privacy_safety/active-now',
	'privacy_safety/sensitive-content',
	'privacy_safety/data-export', // Relay's own export is in the account panel
	'privacy_safety/data-deletion',
	'account_security/danger_zone',
]);

/** Ids of single settings (Fluxer's search index; also the rows of Advanced). */
const HIDDEN_SETTINGS: ReadonlySet<string> = new Set([
	'account-2fa',
	'account-backup-codes',
	'account-passkeys',
	'account-passkey-two-factor',
	'account-recovery-kit',
	'notifications-afk-timeout',
	'themes-sync-custom-css',
	'appearance-show-help-center-button',
	'appearance-show-plutonium-button',
	'appearance-show-download-button',
	'advanced-expression-clone-shortcuts',
]);

/** What needs a mouse, a keyboard or a PC's window: left out on a phone. */
const HIDDEN_SECTIONS_ON_A_PHONE: ReadonlySet<string> = new Set([
	'appearance/messages', // "only available on desktop"
	'appearance/streamer-mode', // looks for OBS and XSplit
	'accessibility/keyboard',
]);
const HIDDEN_SETTINGS_ON_A_PHONE: ReadonlySet<string> = new Set([
	'appearance-show-neko', // follows the mouse
	'appearance-keep-neko-still',
	'appearance-hide-keyboard-hints',
	'accessibility-textarea-focus-ring',
	'accessibility-stay-interactive-unfocused',
]);

/** Relay's own Voice & video tab has its settings; Fluxer's belong to its web calls. */
const HIDDEN_PREFIXES: ReadonlyArray<string> = ['voice-video-'];

export function relayHidesSection(tab: string | null | undefined, section: string | null | undefined): boolean {
	if (tab == null || section == null) return false;
	const id = `${tab}/${section}`;
	return HIDDEN_SECTIONS.has(id) || (onPhone && HIDDEN_SECTIONS_ON_A_PHONE.has(id));
}

export function relayHidesSetting(id: string): boolean {
	if (onPhone && HIDDEN_SETTINGS_ON_A_PHONE.has(id)) return true;
	return HIDDEN_SETTINGS.has(id) || HIDDEN_PREFIXES.some((prefix) => id.startsWith(prefix));
}
