// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Parts of Fluxer's own settings with nothing behind them in Relay's window.
// They are left out of the page, the sidebar and settings search (patches in
// ui/fluxer-patches/window). Whole tabs are in RELAY_HIDDEN_USER_TABS. This
// file imports nothing: Fluxer's settings registries load it early.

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

/** Relay's own Voice & video tab has its settings; Fluxer's belong to its web calls. */
const HIDDEN_PREFIXES: ReadonlyArray<string> = ['voice-video-'];

export function relayHidesSection(tab: string | null | undefined, section: string | null | undefined): boolean {
	return tab != null && section != null && HIDDEN_SECTIONS.has(`${tab}/${section}`);
}

export function relayHidesSetting(id: string): boolean {
	return HIDDEN_SETTINGS.has(id) || HIDDEN_PREFIXES.some((prefix) => id.startsWith(prefix));
}
