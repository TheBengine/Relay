// SPDX-License-Identifier: AGPL-3.0-or-later

import {describe, expect, it} from 'vitest';
import type {RelayHostLike} from './RelayHostLike';
import {type ParticipantVolumeStore, RelayParticipantVolumeSync, relayVolume} from './RelayParticipantVolume';

function setup(saved: Record<string, number>) {
	const calls: Array<[string, unknown]> = [];
	const host: RelayHostLike = {
		call: async (method, params) => {
			calls.push([method, params]);
			return method === 'call.userVolumes' ? {volumes: saved} : null;
		},
		subscribe: () => () => undefined,
	};
	const listeners = new Set<() => void>();
	const store: ParticipantVolumeStore & {volumes: Record<string, number>; localMutes: Record<string, boolean>} = {
		volumes: {},
		localMutes: {},
		setVolume(userId, percent) {
			this.volumes = {...this.volumes, [userId]: percent};
			for (const listener of listeners) listener();
		},
		subscribe(listener) {
			listeners.add(listener);
			return () => listeners.delete(listener);
		},
	};
	const sync = new RelayParticipantVolumeSync(host, store);
	sync.start();
	return {calls, store, sync, notify: () => listeners.forEach((l) => l())};
}

describe('RelayParticipantVolume', () => {
	it('maps slider percent and local mute to Relay volume', () => {
		expect(relayVolume(100, false)).toBe(1);
		expect(relayVolume(50, false)).toBe(0.5);
		expect(relayVolume(250, false)).toBe(2);
		expect(relayVolume(undefined, false)).toBe(1);
		expect(relayVolume(150, true)).toBe(0);
	});

	it('starts the slider from Relay saved volume and does not echo it back', async () => {
		const {calls, store, sync} = setup({'11': 0.4});
		store.volumes = {'11': 180, '22': 70};
		await sync.learn(['11', '22']);
		expect(calls[0]).toEqual(['call.userVolumes', {users: ['11', '22']}]);
		expect(store.volumes['11']).toBe(40);
		// No saved value in Relay: the slider goes back to unchanged.
		expect(store.volumes['22']).toBe(100);
		expect(calls.filter(([m]) => m === 'call.setUserVolume')).toEqual([]);
	});

	it('sends slider moves and local mutes to Rust, only for people it asked about', async () => {
		const {calls, store, sync, notify} = setup({});
		await sync.learn(['11']);
		store.setVolume('11', 150);
		store.setVolume('99', 10);
		store.localMutes = {'11': true};
		notify();
		store.localMutes = {};
		notify();
		expect(calls.filter(([m]) => m === 'call.setUserVolume')).toEqual([
			['call.setUserVolume', {userId: '11', volume: 1.5}],
			['call.setUserVolume', {userId: '11', volume: 0}],
			['call.setUserVolume', {userId: '11', volume: 1.5}],
		]);
	});

	it('asks once per person', async () => {
		const {calls, sync} = setup({});
		await sync.learn(['11']);
		await sync.learn(['11', '11']);
		expect(calls.filter(([m]) => m === 'call.userVolumes')).toHaveLength(1);
	});
});
