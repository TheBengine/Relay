// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Screens and windows for Relay's share picker, as Rust lists them
// (`devices.screens`, Electron-style ids `screen:<n>` / `window:<n>`, the shape
// of Fluxer's `DesktopSource`).

export interface RelayShareSource {
	id: string;
	name: string;
	thumbnailDataUrl?: string;
	appIconDataUrl?: string;
}

export interface RelayShareLists {
	windows: Array<RelayShareSource>;
	screens: Array<RelayShareSource>;
}

export function isWindowSource(id: string): boolean {
	return id.startsWith('window:');
}

/** Application sound can only come with a window (egui: `application_audio &= window`). */
export function allowsApplicationAudio(id: string | null): boolean {
	return id !== null && isWindowSource(id);
}

function dataUrl(value: unknown): string | undefined {
	// Only pictures Rust made; never a remote address.
	return typeof value === 'string' && value.startsWith('data:image/') ? value : undefined;
}

export function relayShareLists(answer: unknown): RelayShareLists {
	const lists: RelayShareLists = {windows: [], screens: []};
	if (!Array.isArray(answer)) return lists;
	for (const entry of answer) {
		if (!entry || typeof entry !== 'object') continue;
		const {id, name, thumbnailDataUrl, appIconDataUrl} = entry as Record<string, unknown>;
		if (typeof id !== 'string' || typeof name !== 'string') continue;
		const source: RelayShareSource = {id, name};
		const thumbnail = dataUrl(thumbnailDataUrl);
		const icon = dataUrl(appIconDataUrl);
		if (thumbnail) source.thumbnailDataUrl = thumbnail;
		if (icon) source.appIconDataUrl = icon;
		if (isWindowSource(id)) lists.windows.push(source);
		else if (id.startsWith('screen:')) lists.screens.push(source);
	}
	return lists;
}

/**
 * Pictures Rust grabbed after the list answered (`call` event
 * `{"type":"thumbnails","items":[{id,thumbnailDataUrl}]}`), put on the cards.
 * Returns the same lists when nothing changed.
 */
export function withThumbnails(lists: RelayShareLists, event: unknown): RelayShareLists {
	const items = (event as {type?: unknown; items?: unknown})?.type === 'thumbnails' ? (event as {items: unknown}).items : null;
	if (!Array.isArray(items)) return lists;
	const pictures = new Map<string, string>();
	for (const item of items) {
		const {id, thumbnailDataUrl} = (item ?? {}) as Record<string, unknown>;
		const url = dataUrl(thumbnailDataUrl);
		if (typeof id === 'string' && url) pictures.set(id, url);
	}
	if (pictures.size === 0) return lists;
	const apply = (sources: Array<RelayShareSource>) =>
		sources.map((source) => {
			const url = pictures.get(source.id);
			return url ? {...source, thumbnailDataUrl: url} : source;
		});
	return {windows: apply(lists.windows), screens: apply(lists.screens)};
}

/** Room members to whisper to with "Shout to this room": everyone but me. */
export function roomPeers(userIds: Iterable<string>, me: string | null): Array<string> {
	return [...new Set(userIds)].filter((id) => id !== me);
}
