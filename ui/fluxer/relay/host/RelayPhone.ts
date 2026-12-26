// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Relay on a phone (android/). The app shows this same interface; what only
// fits a PC is left out or said differently there. Nothing in this file has
// any effect in the window on a PC. Fluxer's files import it early, so it
// imports nothing.

/** The app gives its page this channel before any script runs (android/, page.js). */
export const onPhone: boolean = 'relayHost' in globalThis;

// Styles that are only for the phone ask for this mark.
if (onPhone) document.documentElement.dataset.relayPhone = '';

/** `en-GB`, as the window on a PC (web_shell.rs): English everywhere, with a 24-hour clock. */
export const PHONE_LOCALE = 'en-GB';

const COMMUNITY_SETTINGS_OF_A_HOST: ReadonlySet<string> = new Set(['relay_hosting', 'relay_hosts', 'relay_discord']);
/** Opens a table as wide as a PC; on a phone members are under a channel's name. */
const COMMUNITY_SETTINGS_OF_A_PC: ReadonlySet<string> = new Set(['members']);
const USER_SETTINGS_OF_A_PC: ReadonlySet<string> = new Set([
	'relay_storage', // Android decides where an app keeps its files.
	'keybinds',
	'relay_updates', // The app has no updates of its own yet (android/README.md).
]);

/** Settings that need a PC: hosting a server, folders, a keyboard, a wide window. */
export function phoneHidesTab(tab: string): boolean {
	return (
		onPhone &&
		[COMMUNITY_SETTINGS_OF_A_HOST, COMMUNITY_SETTINGS_OF_A_PC, USER_SETTINGS_OF_A_PC].some((tabs) => tabs.has(tab))
	);
}

type BackStep = () => boolean;
const steps: Array<BackStep> = [];

/** The phone's back button asks the newest step first; one that did something answers true. */
export function onPhoneBack(step: BackStep): () => void {
	steps.push(step);
	return () => {
		const at = steps.indexOf(step);
		if (at >= 0) steps.splice(at, 1);
	};
}

/** Called by the app (MainActivity.kt). False: nothing to go back from, so Relay leaves the screen. */
export function phoneBack(): boolean {
	return [...steps].reverse().some((step) => step());
}

if (onPhone) (globalThis as unknown as {__relayBack?: () => boolean}).__relayBack = phoneBack;
