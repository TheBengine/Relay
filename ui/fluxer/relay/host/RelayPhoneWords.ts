// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Relay's texts were written for Windows. On a phone they say phone: the
// page's own texts when its language is loaded (app/I18n.ts) and the texts of
// Relay's core when they arrive (RelayHost.ts). What a person wrote or named
// never comes through here.

import {onPhone} from './RelayPhone';

/** In order; the first ones are whole phrases that need more than one word changed. */
const WORDS: ReadonlyArray<[RegExp, string]> = [
	[/the Windows credential vault/g, "your phone's protected storage"],
	[/Windows' protected credential storage/g, "your phone's protected storage"],
	[/protected by Windows for this PC's user account/g, 'protected by your phone'],
	[/Only Windows default follows system changes/g, "Only the phone's own choice follows a change"],
	[/\bWindows default\b/g, "Phone's own choice"],
	[/ ?A server you host runs on this PC, so keep Relay open while friends use it\. ?/g, ''],
	[/ ?Your own server runs on your PC while Relay is open\./g, ''],
	[/^Host a server and invite friends$/g, 'Invite friends'],
	[/^Create a new community or join an existing one\.$/g, 'Join with an invitation from a friend.'],
	[/^You won't receive notifications on desktop$/g, "You won't receive notifications"],
	[/^Enable desktop notifications$/g, 'Enable notifications'],
	[/^Uses the OS notification cent(re|er)\..*$/g, 'To choose for one community or channel, hold it and open its notification settings.'],
	[/\bWindows could not\b/g, 'Your phone could not'],
	[/\bThis is my new PC\b/g, 'This is my new phone'],
	[/\bUsing a new PC\?/g, 'Using a new phone?'],
	[/\bApprove on a PC\b/g, 'Approve on a device'],
	[/\bBoth PCs\b/g, 'Both devices'],
	[/\byour PCs\b/g, 'your devices'],
	[/\b([Tt]his|[Yy]our) PC\b/g, '$1 phone'],
	[/\b(original|new|another|other) PC(s?)\b/g, '$1 device$2'],
	[/\bmembers' PCs\b/g, "members' devices"],
	[/\brestore a PC's\b/g, "restore a device's"],
	[/\bfriend's PC\b/g, "friend's server"],
];

export function phoneWords(text: string): string {
	if (!onPhone) return text;
	return inPhoneWords(text);
}

export function inPhoneWords(text: string): string {
	return WORDS.reduce((now, [from, to]) => now.replace(from, to), text);
}

/** A language as Lingui keeps it: texts, and lists of texts and places for values. */
export function phoneMessages<T>(messages: T): T {
	return onPhone ? (inside(messages, () => true) as T) : messages;
}

/** Fields of Relay's panels and dialogs that are Relay's own words, not what somebody typed. */
const OWN_TEXTS: ReadonlySet<string> = new Set([
	'title', 'text', 'label', 'description', 'placeholder', 'body', 'step', 'error', 'confirm_close', 'message',
	'unavailable_reason',
]);

function inside(value: unknown, own: (key: string) => boolean, key = ''): unknown {
	if (typeof value === 'string') return own(key) ? inPhoneWords(value) : value;
	if (Array.isArray(value)) return value.map((item) => inside(item, own, key));
	if (value === null || typeof value !== 'object') return value;
	return Object.fromEntries(Object.entries(value).map(([name, item]) => [name, inside(item, own, name)]));
}

/** Parts of panels and dialogs that do nothing on a phone. */
const ONLY_ON_A_PC: ReadonlySet<string> = new Set([
	'relay-desktop-window', // the notification area and the taskbar
	'relay-desktop-choice',
	'relay-account-passkeys', // Windows Hello
	'game_activity',
	'relay-game-activity',
	'host',
]);
/** Help topics have no lasting ids. */
const TITLES_ONLY_ON_A_PC: ReadonlySet<string> = new Set(['Keyboard shortcuts']);

interface View {
	sections?: Array<View & {id: string; title?: string}>;
	fields?: Array<{id: string}>;
	actions?: Array<{id: string}>;
}

/** A panel or a dialog's step from Relay's core, as a phone shows it. */
export function phoneView(view: unknown): unknown {
	if (view === null || typeof view !== 'object') return view;
	const kept = inside(view, (key) => OWN_TEXTS.has(key)) as View;
	const fits = (part: {id: string}) => !ONLY_ON_A_PC.has(part.id);
	const cut = <T extends View>(part: T): T => ({
		...part,
		...(part.fields && {fields: part.fields.filter(fits)}),
		...(part.actions && {actions: part.actions.filter(fits)}),
	});
	return {...cut(kept), ...(kept.sections && {sections: kept.sections
			.filter((section) => fits(section) && !TITLES_ONLY_ON_A_PC.has(section.title ?? ''))
			.map(cut)})};
}

/** What the core answered or told, for `RelayHost`. */
export function phoneAnswer(method: string, value: unknown): unknown {
	if (!onPhone || value === null || typeof value !== 'object') return value;
	if (method === 'panel' || method === 'flow' || method.startsWith('flow.')) {
		return 'view' in value ? {...value, view: phoneView(value.view)} : value;
	}
	if (method === 'panel.get') return phoneView(value);
	if (method.startsWith('e2ee') || method.startsWith('audio')) return inside(value, (key) => OWN_TEXTS.has(key));
	return value;
}
