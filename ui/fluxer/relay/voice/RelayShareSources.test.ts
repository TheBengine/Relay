// SPDX-License-Identifier: AGPL-3.0-or-later
import {describe, expect, it} from 'vitest';
import {allowsApplicationAudio, relayShareLists, roomPeers} from './RelayShareSources';

describe('relayShareLists', () => {
	it('splits windows and screens and keeps only local pictures', () => {
		const lists = relayShareLists([
			{id: 'screen:0', name: 'Screen 1', thumbnailDataUrl: 'data:image/png;base64,AA'},
			{id: 'window:42', name: 'Game', thumbnailDataUrl: 'https://example.com/x.png', appIconDataUrl: 'data:image/png;base64,BB'},
			{id: 'camera:1', name: 'not a share source'},
			{id: 7, name: 'bad id'},
			null,
		]);
		expect(lists.screens).toEqual([{id: 'screen:0', name: 'Screen 1', thumbnailDataUrl: 'data:image/png;base64,AA'}]);
		expect(lists.windows).toEqual([{id: 'window:42', name: 'Game', appIconDataUrl: 'data:image/png;base64,BB'}]);
		expect(relayShareLists({error: 'x'})).toEqual({windows: [], screens: []});
	});

	it('offers application sound only for a window', () => {
		expect(allowsApplicationAudio('window:42')).toBe(true);
		expect(allowsApplicationAudio('screen:0')).toBe(false);
		expect(allowsApplicationAudio(null)).toBe(false);
	});

	it('shouts to everyone in the room but me, once each', () => {
		expect(roomPeers(['1', '2', '1', '3'], '2')).toEqual(['1', '3']);
		expect(roomPeers([], null)).toEqual([]);
	});
});
