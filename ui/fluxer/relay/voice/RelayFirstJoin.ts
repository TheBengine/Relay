// SPDX-License-Identifier: AGPL-3.0-or-later
//
// "Set up your sound" is offered once, the first time someone joins a voice
// room, before the call takes the devices (egui: audio_setup_ui.rs
// offer_audio_setup_before_join). The join waits until the dialog closes,
// finished or skipped. The dialog itself belongs to the Relay-only screens
// (RelayScreens.openSoundSetup); it calls `audio.setup.done`.

import type {RelayHostLike} from './RelayHostLike';

let running: Promise<void> | null = null;

/**
 * Await this before a voice join. Resolves at once when the setup was offered
 * before, when already in a call, or when Rust cannot answer (a join is never
 * blocked by the setup check itself).
 */
export function relayBeforeFirstJoin(
	host: RelayHostLike,
	openSetup: () => Promise<void>,
	options: {alreadyInCall: boolean},
): Promise<void> {
	if (options.alreadyInCall) return Promise.resolve();
	if (running) return running;
	running = (async () => {
		let offered = true;
		try {
			const answer = (await host.call('audio.setup.get')) as {offered?: unknown} | null;
			offered = answer?.offered !== false;
		} catch {
			offered = true;
		}
		if (!offered) await openSetup();
	})().finally(() => {
		running = null;
	});
	return running;
}
