// SPDX-License-Identifier: AGPL-3.0-or-later

import {describe, expect, it} from 'vitest';
import {RelayCallAudio} from './RelayCallAudio';

const CATALOG = {
	noise: {
		simple: [
			{value: 'enhanced', label: 'Enhanced (recommended)'},
			{value: 'none', label: 'None'},
		],
		models: [
			{value: 'enhanced', label: 'Enhanced'},
			{value: 'gtcrn', label: 'GTCRN'},
		],
	},
};

/** A stand-in for Rust that keeps the saved settings. */
function setup(changes: Record<string, unknown> = {}) {
	let saved: Record<string, unknown> = {
		microphone_gain: 1.3,
		playback_volume: 1,
		noise_suppression: true,
		noise_model: 'enhanced',
		transmission: 'continuous',
		...changes,
	};
	const sent: Array<Record<string, unknown>> = [];
	const audio = new RelayCallAudio(() => ({
		call: async (method, params) => {
			if (method === 'audio.catalog') return CATALOG;
			if (method === 'audio.quick.patch') {
				sent.push(params ?? {});
				saved = {...saved, ...(params?.settings as object)};
				const noise = (params?.choices as {noise?: string} | undefined)?.noise;
				if (noise) saved = {...saved, noise_suppression: noise !== 'none'};
			}
			return {saved};
		},
		subscribe: () => () => undefined,
	}));
	return {audio, sent};
}

describe('RelayCallAudio', () => {
	it('shows what Relay has saved, and sends nothing by itself', async () => {
		const {audio, sent} = setup();
		await audio.setVolume('microphone_gain', 50);
		await audio.refresh();
		await audio.setVolume('microphone_gain', 130);
		expect([audio.percent('microphone_gain'), audio.percent('playback_volume')]).toEqual([130, 100]);
		expect(audio.noiseChoice()).toBe('enhanced');
		expect(audio.pushToTalk()).toBe(false);
		expect(sent).toEqual([]);
	});

	it('sends a dragged slider in few steps and ends at the last one', async () => {
		const {audio, sent} = setup();
		await audio.refresh();
		const first = audio.setVolume('microphone_gain', 120);
		for (let percent = 119; percent >= 80; percent--) void audio.setVolume('microphone_gain', percent);
		expect(audio.percent('microphone_gain')).toBe(80);
		await first;
		expect(sent).toEqual([{settings: {microphone_gain: 1.2}}, {settings: {microphone_gain: 0.8}}]);
		expect(audio.percent('microphone_gain')).toBe(80);
	});

	it('keeps a comparison model in the list and goes back from push-to-talk', async () => {
		const {audio} = setup({noise_model: 'gtcrn'});
		await audio.refresh();
		expect(audio.noiseChoices().map(({value}) => value)).toEqual(['enhanced', 'none', 'gtcrn']);
		await audio.setNoise('none');
		expect(audio.noiseChoice()).toBe('none');
		await audio.setPushToTalk(true);
		expect(audio.pushToTalk()).toBe(true);
		await audio.setPushToTalk(false);
		expect(audio.pushToTalk()).toBe(false);
		await audio.setPushToTalk(true);
	});
});
