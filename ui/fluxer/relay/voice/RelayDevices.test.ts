// SPDX-License-Identifier: AGPL-3.0-or-later

import {describe, expect, it} from 'vitest';
import {RelayDevices, savedDeviceId} from './RelayDevices';

const LIST = {
	audioInputs: [
		{deviceId: 'wasapi:mic-1', label: 'Desk microphone', isDefault: true},
		{deviceId: 'wasapi:mic-2', label: 'Headset', isDefault: false},
	],
	audioOutputs: [{deviceId: 'wasapi:out-1', label: 'Speakers', isDefault: true}],
	cameras: [{deviceId: 'cam-1', label: 'Webcam'}],
	selectedAudioInputId: null as string | null,
	selectedAudioOutputId: 'wasapi:gone',
};

function setup() {
	const calls: Array<[string, unknown]> = [];
	let push: (value: unknown) => void = () => undefined;
	const devices = new RelayDevices(() => ({
		call: async (method, params) => {
			calls.push([method, params]);
			return method === 'devices.list' ? LIST : null;
		},
		subscribe: (topic, handler) => {
			expect(topic).toBe('devices');
			push = handler;
			return () => undefined;
		},
	}));
	return {devices, calls, push: (value: unknown) => push(value)};
}

const shown = (list: Array<MediaDeviceInfo>) => list.map(({deviceId, label}) => [deviceId, label]);

describe('RelayDevices', () => {
	it('finds a device an old profile saved by its name, unless two have that name', () => {
		const list = [
			{id: 'wasapi:1', label: 'Headset'},
			{id: 'wasapi:2', label: 'Speakers'},
			{id: 'wasapi:3', label: 'Speakers'},
		];
		expect(savedDeviceId(list, 'Headset')).toBe('wasapi:1');
		expect(savedDeviceId(list, 'wasapi:2')).toBe('wasapi:2');
		expect(savedDeviceId(list, 'Speakers')).toBe('Speakers');
		expect(savedDeviceId(list, 'Gone')).toBe('Gone');
	});

	it("lists Relay's devices and its saved choice, not the browser's", async () => {
		const {devices} = setup();
		expect(shown(devices.list('input'))).toEqual([['default', 'Default']]);
		await devices.refresh();
		expect(shown(devices.list('input'))).toEqual([
			['default', 'Desk microphone'],
			['wasapi:mic-1', 'Desk microphone'],
			['wasapi:mic-2', 'Headset'],
		]);
		expect(shown(devices.list('camera'))).toEqual([
			['default', 'Default'],
			['cam-1', 'Webcam'],
		]);
		expect(devices.selected('input')).toBe('default');
		// Not connected, but still what Relay waits for.
		expect(devices.selected('output')).toBe('wasapi:gone');
	});

	it('hands a choice to Relay and shows what Relay answers', async () => {
		const {devices, calls, push} = setup();
		await devices.refresh();
		await devices.select('input', 'wasapi:mic-2');
		await devices.select('output', 'default');
		expect(calls.slice(1)).toEqual([
			['devices.select', {kind: 'input', id: 'wasapi:mic-2'}],
			['devices.select', {kind: 'output', id: null}],
		]);
		push({...LIST, selectedAudioInputId: 'wasapi:mic-2', selectedAudioOutputId: null});
		expect(devices.selected('input')).toBe('wasapi:mic-2');
		expect(devices.selected('output')).toBe('default');
	});
});
