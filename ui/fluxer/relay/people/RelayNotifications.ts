// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Desktop notifications in the Relay window. Fluxer still decides when to
// notify (the person's notification settings, mutes, mentions, focus); Relay's
// Rust core shows the notification natively on Windows (`people.notify`) and
// reports a click as the `people` event {notification_click: {url}}.
// The patch in ui/fluxer-patches/people/002-native-notifications.patch routes
// Fluxer's NotificationUtils here.

import {RelayHost} from '../host/RelayHost';

interface ClickEvent {
	notification_click?: {url?: string | null};
}

export const RelayNotifications = {
	/** True in the Relay window, where Rust shows the notifications. */
	get available(): boolean {
		return RelayHost.connected;
	},

	/** Shows one notification. Returns its id, or null when Relay could not. */
	async show({title, body, url}: {title: string; body: string; url?: string}): Promise<string | null> {
		try {
			const shown = await RelayHost.call<{id: string}>('people.notify', {title, body, url: url ?? null});
			return shown?.id ?? null;
		} catch {
			return null;
		}
	},

	/** Calls `open` with the page address of each clicked notification. */
	onClick(open: (url: string | null) => void): () => void {
		return RelayHost.subscribe('people', (value) => {
			const click = (value as ClickEvent | null)?.notification_click;
			if (click) open(click.url ?? null);
		});
	},
};
