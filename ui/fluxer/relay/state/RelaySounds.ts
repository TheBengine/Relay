// SPDX-License-Identifier: AGPL-3.0-or-later
//
// R36: inside Relay's window the page plays none of Fluxer's own sound files.
// Fluxer's sound store (relay-patch 007 on features/ui/state/Sound.ts) still
// decides when a sound is due, with its own checks (streamer mode, self
// deafened, cooldowns); this module hands the moment to Relay, which plays
// the person's chosen Relay sound natively (`sounds.play`, `sounds.stop`).
// Rust leaves silent the sounds the voice area already plays from call
// events (mute, deafen, joins and leaves in the room, call end).

import {RelayHost} from '../host/RelayHost';

export const RelaySounds = {
	/** True in Relay's window; a plain browser keeps Fluxer's own sounds. */
	active(): boolean {
		return RelayHost.connected;
	},

	play(sound: string, loop = false): boolean {
		void RelayHost.call('sounds.play', {sound, loop}).catch(() => undefined);
		return true;
	},

	/** `null` stops every looping sound (Fluxer's stopAllSounds). */
	stop(sound: string | null): void {
		void RelayHost.call('sounds.stop', {sound}).catch(() => undefined);
	},
};
