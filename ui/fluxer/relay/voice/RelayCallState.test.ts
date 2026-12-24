// SPDX-License-Identifier: AGPL-3.0-or-later
import {describe, expect, it, vi} from 'vitest';
import {startCallNotices} from './RelayCallNotices';
import {RelayCallState} from './RelayCallState';
import {relayBeforeFirstJoin} from './RelayFirstJoin';
import type {RelayHostLike} from './RelayHostLike';

function fakeHost(answers: Record<string, unknown> = {}) {
	const listeners = new Map<string, (value: unknown) => void>();
	const calls: Array<[string, unknown]> = [];
	const host: RelayHostLike = {
		call: vi.fn(async (method: string, params?: unknown) => {
			calls.push([method, params]);
			if (method in answers) {
				const answer = answers[method];
				if (answer instanceof Error) throw answer;
				return answer;
			}
			return null;
		}),
		subscribe: (topic, handler) => {
			listeners.set(topic, handler as (value: unknown) => void);
			return () => listeners.delete(topic);
		},
	};
	return {host, calls, emit: (topic: string, value: unknown) => listeners.get(topic)?.(value), listeners};
}

describe('RelayCallState', () => {
	it('tells of an unanswered call before any call was joined, each time once', () => {
		const {host, emit} = fakeHost();
		const show = vi.fn();
		const stop = startCallNotices(new RelayCallState(), host, show);
		emit('call', {type: 'error', message: 'The call was not answered.'});
		emit('call', {type: 'state', phase: 'idle'});
		expect(show.mock.calls).toEqual([['The call was not answered.']]);
		emit('call', {type: 'error', message: 'The call was not answered.'});
		expect(show).toHaveBeenCalledTimes(2);
		stop();
	});

	it('asks for the state once and follows state events', () => {
		const {host, calls, emit} = fakeHost();
		const state = new RelayCallState();
		state.start(host);
		expect(calls).toEqual([['call.state', undefined]]);
		emit('call', {type: 'state', phase: 'connected', muted: true, deafened: false, camera: true, sharing: false, paused: null});
		expect(state.phase).toBe('connected');
		expect(state.inCall).toBe(true);
		expect(state.muted).toBe(true);
		expect(state.camera).toBe(true);
		expect(state.encryptionPaused).toBeNull();
		emit('call', {type: 'state', phase: 'paused', paused: 'Encryption paused while keys change'});
		expect(state.encryptionPaused).toBe('Encryption paused while keys change');
	});

	it('keeps the connection line as Rust words it and drops it when the call ends', () => {
		const {host, emit} = fakeHost();
		const state = new RelayCallState();
		state.start(host);
		emit('call', {type: 'state', phase: 'connected'});
		emit('call', {type: 'connection', headline: 'Tailscale · direct · 12 ms', quality: 'good', explanation: 'x'});
		expect(state.connection).toEqual({headline: 'Tailscale · direct · 12 ms', quality: 'good', explanation: 'x'});
		emit('call', {type: 'connection', headline: 'h', quality: 'weird'});
		expect(state.connection?.quality).toBe('unknown');
		emit('call', {type: 'state', phase: 'idle'});
		expect(state.connection).toBeNull();
		expect(state.inCall).toBe(false);
	});

	it('says reconnecting until sound is back, and connecting before it first was', () => {
		const {host, emit} = fakeHost();
		const state = new RelayCallState();
		state.start(host);
		const after = (phase: string, paused: string | null = null) => {
			emit('call', {type: 'state', phase, paused});
			return state.sound;
		};
		expect(after('joining')).toBe('connecting');
		expect(after('paused', 'Waiting for call keys')).toBe('connecting');
		expect(after('connected')).toBe('up');
		// The server restarts: a pause, new keys, and only then sound.
		expect(after('paused', 'Reconnecting your call.')).toBe('reconnecting');
		expect(after('connecting')).toBe('reconnecting');
		expect(after('connected')).toBe('up');
		expect(after('idle')).toBe('up');
		expect(after('joining')).toBe('connecting');
	});

	it('reads whisper, priority and share defaults, and sends the menu choices', async () => {
		const {host, calls, emit} = fakeHost();
		const state = new RelayCallState();
		state.start(host);
		emit('call', {
			type: 'extras',
			whisper: {enabled: true, key: 'F8', targets: ['7', 3], ready: true},
			priority: ['9'],
			hardwareScreen: true,
			share: {applicationAudio: true, layered: false},
		});
		expect(state.whisper).toEqual({enabled: true, key: 'F8', targets: ['7'], ready: true});
		expect(state.isWhisperTarget('7')).toBe(true);
		expect(state.isPriority('9')).toBe(true);
		expect(state.share).toEqual({applicationAudio: true, layered: false});
		expect(state.hardwareScreen).toBe(true);
		emit('call', {type: 'extras'});
		expect(state.hardwareScreen).toBe(false);
		await state.setPriority('9', false);
		await state.whisperTo('7');
		await state.shoutToRoom(['7', '8']);
		await state.stopWhisper();
		expect(calls.slice(1)).toEqual([
			['call.setPriority', {userId: '9', on: false}],
			['call.setWhisperTargets', {users: ['7']}],
			['call.setWhisperTargets', {users: ['7', '8']}],
			['call.setWhisperTargets', {users: []}],
		]);
	});

	it('shows an error once and ignores junk', () => {
		const {host, emit} = fakeHost();
		const state = new RelayCallState();
		state.start(host);
		emit('call', null);
		emit('call', {type: 'speaking', users: []});
		emit('call', {type: 'error', message: 'Microphone is in use'});
		expect(state.error).toBe('Microphone is in use');
		state.clearError();
		expect(state.error).toBeNull();
	});

	it('refuses menu choices before it is started', async () => {
		await expect(new RelayCallState().setPriority('1', true)).rejects.toThrow();
	});
});

describe('relayBeforeFirstJoin', () => {
	it('opens the sound setup the first time and waits for it', async () => {
		const {host} = fakeHost({'audio.setup.get': {offered: false}});
		let closed = false;
		const open = vi.fn(async () => {
			await Promise.resolve();
			closed = true;
		});
		await relayBeforeFirstJoin(host, open, {alreadyInCall: false});
		expect(open).toHaveBeenCalledTimes(1);
		expect(closed).toBe(true);
	});

	it('opens it only once for two quick joins', async () => {
		const {host} = fakeHost({'audio.setup.get': {offered: false}});
		const open = vi.fn(async () => undefined);
		await Promise.all([
			relayBeforeFirstJoin(host, open, {alreadyInCall: false}),
			relayBeforeFirstJoin(host, open, {alreadyInCall: false}),
		]);
		expect(open).toHaveBeenCalledTimes(1);
	});

	it('never blocks a join when offered before, in a call, or Rust cannot answer', async () => {
		const open = vi.fn(async () => undefined);
		await relayBeforeFirstJoin(fakeHost({'audio.setup.get': {offered: true}}).host, open, {alreadyInCall: false});
		await relayBeforeFirstJoin(fakeHost({'audio.setup.get': {offered: false}}).host, open, {alreadyInCall: true});
		await relayBeforeFirstJoin(fakeHost({'audio.setup.get': new Error('gone')}).host, open, {alreadyInCall: false});
		expect(open).not.toHaveBeenCalled();
	});
});
