// SPDX-License-Identifier: AGPL-3.0-or-later
import {afterEach, describe, expect, it} from 'vitest';
import {RELAY_NO_PAGE_MEDIA, RELAY_PICK_SOURCE_FIRST, guardRelayLocalParticipant} from './RelayLocalParticipant';
import {setRelayScreenChoice} from './RelayMediaPort';
import type {RelayHostLike} from './RelayHostLike';

class FakeParticipant {
	captured: Array<string> = [];
	async setMicrophoneEnabled(_enabled: boolean) {
		this.captured.push('mic');
	}
	async setCameraEnabled(_enabled: boolean, _options?: {deviceId?: unknown}) {
		this.captured.push('camera');
	}
	async setScreenShareEnabled(_enabled: boolean) {
		this.captured.push('screen');
	}
	async publishTrack() {
		this.captured.push('publish');
	}
	async unpublishTrack() {
		this.captured.push('unpublish');
	}
	get isMicrophoneEnabled() {
		return false;
	}
	get isCameraEnabled() {
		return false;
	}
	get isScreenShareEnabled() {
		return false;
	}
}

function setup() {
	const calls: Array<[string, unknown]> = [];
	const host: RelayHostLike = {
		call: async (method, params) => {
			calls.push([method, params]);
			return null;
		},
		subscribe: () => () => undefined,
	};
	const state = {microphone: true, camera: false, sharing: false};
	const participant = new FakeParticipant();
	guardRelayLocalParticipant(participant, host, () => state);
	return {calls, state, participant};
}

afterEach(() => setRelayScreenChoice(null));

describe('guardRelayLocalParticipant', () => {
	it('sends microphone and camera to Rust and never captures in the page', async () => {
		const {calls, participant} = setup();
		await participant.setMicrophoneEnabled(false);
		await participant.setCameraEnabled(true, {deviceId: {exact: 'cam-1'}} as never);
		await participant.setCameraEnabled(true);
		await participant.setCameraEnabled(false);
		expect(calls).toEqual([
			['call.setMicrophoneEnabled', {enabled: false}],
			['call.startCamera', {deviceId: 'cam-1'}],
			['call.startCamera', {}],
			['call.stopCamera', undefined],
		]);
		expect(participant.captured).toEqual([]);
	});

	it('starts a screen share only with a picked source, with Relay extras', async () => {
		const {calls, participant} = setup();
		await expect(participant.setScreenShareEnabled(true)).rejects.toThrow(RELAY_PICK_SOURCE_FIRST);
		setRelayScreenChoice({sourceId: 'window:42', applicationAudio: true, layered: true});
		await participant.setScreenShareEnabled(true);
		await participant.setScreenShareEnabled(false);
		expect(calls).toEqual([
			['call.startScreen', {sourceId: 'window:42', applicationAudio: true, layered: true}],
			['call.stopScreen', undefined],
		]);
		expect(participant.captured).toEqual([]);
	});

	it('refuses page tracks and reports what Rust is sending', async () => {
		const {state, participant} = setup();
		await expect(participant.publishTrack()).rejects.toThrow(RELAY_NO_PAGE_MEDIA);
		expect(participant.isMicrophoneEnabled).toBe(true);
		expect(participant.isScreenShareEnabled).toBe(false);
		state.sharing = true;
		state.camera = true;
		expect(participant.isScreenShareEnabled).toBe(true);
		expect(participant.isCameraEnabled).toBe(true);
		expect(participant.captured).toEqual([]);
	});
});
