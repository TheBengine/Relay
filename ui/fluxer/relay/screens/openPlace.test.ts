// SPDX-License-Identifier: AGPL-3.0-or-later
import {afterEach, beforeEach, describe, expect, it, vi} from 'vitest';
import {openPlace} from './openPlace';

const state = vi.hoisted(() => ({
	guilds: new Set<string>(),
	channels: new Set<string>(),
	visit: vi.fn(),
}));

vi.mock('@app/app/Routes', () => ({
	Routes: {guildChannel: (guild: string, channel?: string) => [guild, channel]},
}));
vi.mock('@app/features/channel/state/Channels', () => ({
	default: {getChannel: (id: string) => state.channels.has(id)},
}));
vi.mock('@app/features/guild/state/Guilds', () => ({
	default: {getGuild: (id: string) => state.guilds.has(id)},
}));
vi.mock('@app/features/navigation/utils/RouterUtils', () => ({transitionTo: state.visit}));

describe('invitation navigation', () => {
	beforeEach(() => {
		vi.useFakeTimers();
		vi.stubGlobal('window', globalThis);
		state.guilds.clear();
		state.channels.clear();
		state.visit.mockClear();
	});
	afterEach(() => {
		vi.clearAllTimers();
		vi.useRealTimers();
		vi.unstubAllGlobals();
	});

	it('ignores a delayed server after the user opens a newer invitation', () => {
		openPlace({guild_id: 'old'});
		state.guilds.add('new');
		openPlace({guild_id: 'new'});
		state.guilds.add('old');
		vi.advanceTimersByTime(16000);
		expect(state.visit.mock.calls).toEqual([[['new', undefined]]]);
	});

	it('allows the selected channel to arrive after its server', () => {
		openPlace({guild_id: 'server', channel_id: 'text'});
		state.guilds.add('server');
		vi.advanceTimersByTime(1000);
		expect(state.visit).not.toHaveBeenCalled();
		state.channels.add('text');
		vi.advanceTimersByTime(200);
		expect(state.visit.mock.calls).toEqual([[['server', 'text']]]);
	});

	it('stops waiting for an unavailable server', () => {
		openPlace({guild_id: 'gone'});
		vi.advanceTimersByTime(16000);
		expect(state.visit).not.toHaveBeenCalled();
		expect(vi.getTimerCount()).toBe(0);
	});
});
