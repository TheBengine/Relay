// SPDX-License-Identifier: AGPL-3.0-or-later

import type {LiveKitMediaPort, SubscriptionPort} from '@fluxer/voice_engine_v2/src/ports';
import {describe, expect, it} from 'vitest';
import type {RelayHostLike} from './RelayHostLike';
import {
	relayDevicePort,
	relayMediaPort,
	relaySubscriptionPort,
	setRelayScreenChoice,
	userOfIdentity,
} from './RelayMediaPort';

function recorder() {
	const calls: Array<[string, unknown]> = [];
	const host: RelayHostLike = {
		call: async (method, params) => {
			calls.push([method, params]);
			return method === 'devices.list' ? {audioInputs: []} : null;
		},
		subscribe: () => () => undefined,
	};
	const innerCalls: Array<string> = [];
	const inner = new Proxy(
		{},
		{
			get: (_target, name) => async () => {
				innerCalls.push(String(name));
			},
		},
	) as LiveKitMediaPort & SubscriptionPort;
	return {host, calls, inner, innerCalls};
}

describe('relayMediaPort', () => {
	it('leaves a normal Fluxer room alone', async () => {
		const r = recorder();
		const port = relayMediaPort(r.inner, () => false, r.host);
		await port.publishMicrophone({});
		await port.publishCamera({deviceId: 'cam'});
		expect(r.innerCalls).toEqual(['publishMicrophone', 'publishCamera']);
		expect(r.calls).toEqual([]);
	});

	it('never starts browser capture in a Relay room', async () => {
		const r = recorder();
		const port = relayMediaPort(r.inner, () => true, r.host);
		await port.publishMicrophone({deviceId: 'x', noiseSuppression: false});
		await port.setMicrophoneEnabled(false);
		await port.publishCamera({deviceId: 'cam1', width: 1280});
		await port.unpublishCamera();
		await port.setOutputDevice({deviceId: 'out2'});
		await port.setOutputDevice({deviceId: 'default'});
		await port.publishScreenAudio({sampleRate: 48000, numChannels: 2});
		await port.prewarm();
		expect(r.innerCalls).toEqual([]);
		expect(r.calls).toEqual([
			['call.setMicrophoneEnabled', {enabled: true}],
			['call.setMicrophoneEnabled', {enabled: false}],
			['call.startCamera', {deviceId: 'cam1'}],
			['call.stopCamera', undefined],
			['devices.select', {kind: 'output', id: 'out2'}],
		]);
	});

	it('shares the screen the picker chose, with Relay extras', async () => {
		const r = recorder();
		const port = relayMediaPort(r.inner, () => true, r.host);
		setRelayScreenChoice(null);
		await expect(port.publishScreen({captureId: 'c', width: 1, height: 1})).rejects.toThrow('Choose');
		setRelayScreenChoice({sourceId: 'window:42', applicationAudio: true, layered: true});
		await port.publishScreen({captureId: 'c', width: 1, height: 1});
		await port.unpublishScreen();
		expect(r.calls).toEqual([
			['call.startScreen', {sourceId: 'window:42', applicationAudio: true, layered: true}],
			['call.stopScreen', undefined],
		]);
	});
});

describe('relaySubscriptionPort', () => {
	it('sends per-person volume to Rust by user, kept between 0 and 2', async () => {
		const r = recorder();
		const port = relaySubscriptionPort(r.inner, () => true, r.host);
		await port.setParticipantVolume({participantIdentity: 'user_123_relay-4', volume: 3});
		await port.setParticipantVolume({participantIdentity: 'garbage', volume: 1});
		await port.setRemoteTrackSubscription({participantIdentity: 'user_123_relay-4', source: 'camera', subscribed: true});
		expect(r.calls).toEqual([['call.setUserVolume', {userId: '123', volume: 2}]]);
		expect(r.innerCalls).toEqual([]);
	});

	it('parses participant identities', () => {
		expect(userOfIdentity('user_5_relay-1')).toBe('5');
		expect(userOfIdentity('m:5')).toBeNull();
	});
});

describe('relayDevicePort', () => {
	it('lists and selects devices through Rust', async () => {
		const r = recorder();
		const port = relayDevicePort(r.host);
		expect(await port.enumerateDevices()).toEqual({audioInputs: []});
		await port.selectAudioInput(null);
		await port.selectCamera('cam');
		expect(r.calls.slice(1)).toEqual([
			['devices.select', {kind: 'input', id: null}],
			['devices.select', {kind: 'camera', id: 'cam'}],
		]);
	});
});
