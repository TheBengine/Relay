// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Saving a file on this PC. Relay's window refuses the browser's downloads,
// so Fluxer's download buttons hand the bytes to Rust (`files.save`), which
// asks where to put them and answers on the `files` topic. The Rust side is
// crates/relay-client/src/fluxer_bridge/messaging_files.rs.

import * as ToastCommands from '@app/features/ui/commands/ToastCommands';
import {msg} from '@lingui/core/macro';
import {i18n} from '@lingui/core';
import {RelayHost} from './RelayHost';

const SAVED = msg({message: 'Saved {name}', comment: 'Shown after a file was saved on this PC. {name} is the file name.'});
const FAILED = msg({
	message: 'Relay could not fetch this file. Try again in a moment.',
	comment: 'Shown when a file could not be read, so it was not saved.',
});

interface SaveEnded {
	saved?: string;
	failed?: string;
}

let listening = false;

function listen(): void {
	if (listening) return;
	listening = true;
	RelayHost.subscribe('files', (value) => {
		const ended = (value ?? {}) as SaveEnded;
		if (ended.saved != null) ToastCommands.success(i18n._(SAVED, {name: ended.saved}));
		else if (ended.failed != null) ToastCommands.error(ended.failed);
	});
}

function base64(blob: Blob): Promise<string> {
	return new Promise((resolve, reject) => {
		const reader = new FileReader();
		reader.onload = () => resolve(String(reader.result).replace(/^[^,]*,/, ''));
		reader.onerror = () => reject(reader.error ?? new Error('The file could not be read.'));
		reader.readAsDataURL(blob);
	});
}

/** A voice message arrives as Ogg Opus, whatever its name in Relay ends with. */
export function savedName(name: string, type: string): string {
	return type.startsWith('audio/ogg') ? `${name.replace(/\.[^.]*$/, '')}.ogg` : name;
}

/** A file Relay itself serves to this window. Its address means nothing anywhere else. */
export function isRelayMediaUrl(src: string | null | undefined): boolean {
	if (!src || !RelayHost.connected) return false;
	try {
		return new URL(src, location.href).origin === location.origin;
	} catch {
		return false;
	}
}

/** The attachment in Relay's own address, so Rust can use its real name. */
export function attachmentOf(src: string): string | undefined {
	return /\/media\/attachments\/(\d+)/.exec(src)?.[1];
}

export const RelayFiles = {
	/** True in the Relay window. */
	get available(): boolean {
		return RelayHost.connected;
	},

	async save(blob: Blob, name: string, attachment?: string): Promise<void> {
		listen();
		try {
			await RelayHost.call('files.save', {
				name: savedName(name, blob.type),
				attachment: attachment ?? null,
				data: await base64(blob),
			});
		} catch (error) {
			ToastCommands.error(error instanceof Error ? error.message : i18n._(FAILED));
		}
	},

	/** Saves what `src` answers. False when `src` is another site's, which the page may not read. */
	async saveFrom(src: string, name: string): Promise<boolean> {
		if (!/^(blob|data):/i.test(src) && !isRelayMediaUrl(src)) return false;
		try {
			const response = await fetch(src, {credentials: 'omit'});
			if (!response.ok) {
				// Relay answers with the reason, in words for the person.
				const reason = isRelayMediaUrl(src) ? await response.text().catch(() => '') : '';
				ToastCommands.error(reason || i18n._(FAILED));
				return true;
			}
			await RelayFiles.save(await response.blob(), name, attachmentOf(src));
		} catch (error) {
			console.error('[relay] could not fetch a file to save', error);
			ToastCommands.error(i18n._(FAILED));
		}
		return true;
	},
};
