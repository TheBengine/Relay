// SPDX-License-Identifier: AGPL-3.0-or-later
//
// The one choke point that keeps the page from capturing anything in a Relay
// call. Fluxer reaches the local participant from many places (control bar,
// keybinds, screen share flow, reconnect restore). In a Relay room each of
// those calls goes to Rust instead, and the "is it on?" getters read Rust's
// state, so Fluxer's buttons light up exactly when Relay is sending.

import {relayScreenChoice} from './RelayMediaPort';
import type {RelayHostLike} from './RelayHostLike';

export interface RelayLocalState {
	microphone: boolean;
	camera: boolean;
	sharing: boolean;
}

/** The few LocalParticipant members Fluxer calls. */
export interface LocalParticipantLike {
	setMicrophoneEnabled(enabled: boolean, ...rest: Array<unknown>): Promise<unknown>;
	setCameraEnabled(enabled: boolean, options?: {deviceId?: unknown}, ...rest: Array<unknown>): Promise<unknown>;
	setScreenShareEnabled(enabled: boolean, ...rest: Array<unknown>): Promise<unknown>;
	publishTrack(...args: Array<unknown>): Promise<unknown>;
	unpublishTrack(...args: Array<unknown>): Promise<unknown>;
}

export const RELAY_NO_PAGE_MEDIA = 'Relay sends sound and video from its own engine, not from this window.';
export const RELAY_PICK_SOURCE_FIRST = 'Choose a screen or window to share first.';

function deviceIdOf(options: {deviceId?: unknown} | undefined): string | null {
	const id = options?.deviceId;
	if (typeof id === 'string') return id;
	// livekit allows ConstrainDOMString objects such as {exact: "..."}.
	if (id && typeof id === 'object' && typeof (id as {exact?: unknown}).exact === 'string') {
		return (id as {exact: string}).exact;
	}
	return null;
}

export function guardRelayLocalParticipant(
	participant: LocalParticipantLike,
	host: RelayHostLike,
	local: () => RelayLocalState,
): void {
	const call = async (method: string, params?: Record<string, unknown>) => {
		await host.call(method, params);
		return undefined;
	};
	const own = participant as unknown as Record<string, unknown>;
	own.setMicrophoneEnabled = (enabled: boolean) => call('call.setMicrophoneEnabled', {enabled});
	own.setCameraEnabled = (enabled: boolean, options?: {deviceId?: unknown}) => {
		if (!enabled) return call('call.stopCamera');
		const deviceId = deviceIdOf(options);
		return call('call.startCamera', deviceId ? {deviceId} : {});
	};
	own.setScreenShareEnabled = (enabled: boolean) => {
		if (!enabled) return call('call.stopScreen');
		const choice = relayScreenChoice();
		if (!choice) return Promise.reject(new Error(RELAY_PICK_SOURCE_FIRST));
		return call('call.startScreen', {
			sourceId: choice.sourceId,
			applicationAudio: choice.applicationAudio,
			layered: choice.layered,
		});
	};
	own.publishTrack = () => Promise.reject(new Error(RELAY_NO_PAGE_MEDIA));
	// Our own tiles follow what Rust sends (RelayVoiceEngine.syncOwn). Fluxer
	// takes the camera's track away before it starts another camera; Rust changes
	// camera under the same tile, so taking it away would leave the tile empty.
	own.unpublishTrack = () => Promise.resolve(undefined);
	const getter = (read: () => boolean) => ({configurable: true, enumerable: false, get: read});
	Object.defineProperties(participant, {
		isMicrophoneEnabled: getter(() => local().microphone),
		isCameraEnabled: getter(() => local().camera),
		isScreenShareEnabled: getter(() => local().sharing),
	});
}
