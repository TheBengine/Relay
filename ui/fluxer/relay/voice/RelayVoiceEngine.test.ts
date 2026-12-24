// SPDX-License-Identifier: AGPL-3.0-or-later

import {RoomEvent, Track} from 'livekit-client';
import {beforeAll, describe, expect, it, vi} from 'vitest';
import type {RelayHostLike} from './RelayHostLike';
import {
	RELAY_VOICE_ENDPOINT,
	RELAY_VOICE_TOKEN,
	type RelayRosterEntry,
	relayParticipantIdentity,
	relayTrackSid,
} from './RelayVoiceEngine';
import {createRelayVoiceRoom, isRelayVoiceRoom} from './RelayVoiceRoom';

class FakeTrack {
	readyState = 'live';
	kind = 'video';
	id = Math.random().toString(36);
	enabled = true;
	stopped = false;
	addEventListener() {}
	removeEventListener() {}
	getSettings() {
		return {width: 640, height: 360};
	}
	getConstraints() {
		return {};
	}
	stop() {
		this.stopped = true;
		this.readyState = 'ended';
	}
	clone() {
		return this;
	}
}

beforeAll(() => {
	// happy-dom has no WebRTC; Relay rooms never use it, livekit only checks for it.
	const g = globalThis as Record<string, unknown>;
	g.RTCPeerConnection ??= class {
		addTransceiver() {}
		addTrack() {}
	};
	g.MediaStreamTrack ??= FakeTrack;
	g.MediaStream ??= class {
		constructor(public tracks: Array<unknown> = []) {}
		addEventListener() {}
		removeEventListener() {}
		getTracks() {
			return this.tracks;
		}
		getVideoTracks() {
			return this.tracks;
		}
		getAudioTracks() {
			return [];
		}
	};
});

function fakeHost() {
	const handlers = new Map<string, Set<(value: unknown) => void>>();
	const calls: Array<[string, unknown]> = [];
	const host: RelayHostLike = {
		call: async (method, params) => {
			calls.push([method, params]);
			return null;
		},
		subscribe: (topic, handler) => {
			const set = handlers.get(topic) ?? new Set();
			set.add(handler);
			handlers.set(topic, set);
			return () => set.delete(handler);
		},
	};
	const emit = (topic: string, value: unknown) => {
		for (const handler of handlers.get(topic) ?? []) handler(value);
	};
	return {host, emit, calls, handlers};
}

function setup(entries: Array<RelayRosterEntry>) {
	const {host, emit, handlers} = fakeHost();
	let roster = entries;
	const listeners = new Set<() => void>();
	const tracks = new Map<string, FakeTrack>();
	const ended: Array<string> = [];
	const speaking: Array<[string, boolean]> = [];
	const room = createRelayVoiceRoom(
		{},
		{guildId: '1', channelId: '2', connectionId: 'relay-1', userId: '10'},
		{
			host,
			frames: {
				track: (stream) => {
					const track = tracks.get(stream) ?? new FakeTrack();
					tracks.set(stream, track);
					return track as unknown as MediaStreamTrack;
				},
				end: (stream) => {
					ended.push(stream);
				},
			},
			roster: () => roster,
			subscribeRoster: (listener) => {
				listeners.add(listener);
				return () => listeners.delete(listener);
			},
			setSpeaking: (identity, value) => speaking.push([identity, value]),
		},
	);
	const setRoster = (next: Array<RelayRosterEntry>) => {
		roster = next;
		for (const listener of listeners) listener();
	};
	return {room, emit, setRoster, tracks, ended, speaking, handlers};
}

const alice = (patch: Partial<RelayRosterEntry> = {}): RelayRosterEntry => ({
	connectionId: 'relay-2',
	userId: '20',
	selfMute: false,
	selfVideo: false,
	selfStream: false,
	...patch,
});
const me: RelayRosterEntry = {connectionId: 'relay-1', userId: '10', selfMute: false, selfVideo: false, selfStream: false};

async function connected(entries: Array<RelayRosterEntry>) {
	const s = setup(entries);
	await s.room.connect(RELAY_VOICE_ENDPOINT, RELAY_VOICE_TOKEN, {autoSubscribe: false});
	return s;
}

describe('RelayVoiceEngine', () => {
	it('joins without a server and names us like Fluxer does', async () => {
		const {room} = await connected([me]);
		expect(isRelayVoiceRoom(room)).toBe(true);
		expect(room.localParticipant.identity).toBe(relayParticipantIdentity('10', 'relay-1'));
		expect(room.remoteParticipants.size).toBe(0);
		await room.disconnect();
	});

	it('builds participants from the voice states, without our own', async () => {
		const {room, setRoster} = await connected([me, alice({selfMute: true})]);
		const participant = room.remoteParticipants.get(relayParticipantIdentity('20', 'relay-2'));
		expect(participant).toBeDefined();
		const mic = participant!.getTrackPublicationBySid(relayTrackSid('relay-2', 'microphone'));
		expect(mic?.source).toBe(Track.Source.Microphone);
		expect(mic?.isMuted).toBe(true);
		setRoster([me]);
		expect(room.remoteParticipants.size).toBe(0);
		await room.disconnect();
	});

	it('shows a camera once Rust decodes it and removes it when it ends', async () => {
		const {room, emit, tracks, ended} = await connected([me, alice({selfVideo: true})]);
		const participant = room.remoteParticipants.get(relayParticipantIdentity('20', 'relay-2'))!;
		const sid = relayTrackSid('relay-2', 'camera');
		expect(participant.getTrackPublicationBySid(sid)?.source).toBe(Track.Source.Camera);
		expect(participant.getTrackPublicationBySid(sid)?.track).toBeUndefined();

		emit('call', {type: 'stream', stream: '20:camera', userId: '20', source: 'camera', active: true});
		await vi.waitFor(() => expect(participant.getTrackPublicationBySid(sid)?.track).toBeDefined());
		expect(tracks.has('20:camera')).toBe(true);

		emit('call', {type: 'stream', stream: '20:camera', userId: '20', source: 'camera', active: false});
		expect(ended).toContain('20:camera');
		await room.disconnect();
	});

	it('a screen share Rust decodes appears even before the voice state says so', async () => {
		const {room, emit} = await connected([me, alice()]);
		emit('call', {type: 'stream', stream: '20:screen', userId: '20', source: 'screen_share', active: true});
		const participant = room.remoteParticipants.get(relayParticipantIdentity('20', 'relay-2'))!;
		await vi.waitFor(() =>
			expect(participant.getTrackPublicationBySid(relayTrackSid('relay-2', 'screen_share'))?.track).toBeDefined(),
		);
		await room.disconnect();
	});

	it('shows our own screen share as a tile while Rust shares, and keeps it through still frames', async () => {
		const {room, emit, tracks, ended} = await connected([me, alice()]);
		const local = room.localParticipant;
		const published: Array<Track.Source> = [];
		const unpublished: Array<Track.Source> = [];
		room.on(RoomEvent.LocalTrackPublished, (pub) => published.push(pub.source));
		room.on(RoomEvent.LocalTrackUnpublished, (pub) => unpublished.push(pub.source));
		expect(local.getTrackPublication(Track.Source.ScreenShare)).toBeUndefined();

		emit('call', {type: 'state', phase: 'connected', muted: false, deafened: false, camera: false, sharing: true});
		const publication = local.getTrackPublication(Track.Source.ScreenShare);
		expect(publication?.trackSid).toBe(relayTrackSid('relay-1', 'screen_share'));
		expect(publication?.track?.mediaStreamTrack).toBe(tracks.get('10:screen'));
		expect(published).toEqual([Track.Source.ScreenShare]);

		// No new frames for a while (a still screen): the tile stays.
		emit('call', {type: 'stream', stream: '10:screen', userId: '10', source: 'screen_share', active: true});
		emit('call', {type: 'stream', stream: '10:screen', userId: '10', source: 'screen_share', active: false});
		expect(local.getTrackPublication(Track.Source.ScreenShare)).toBeDefined();
		expect(ended).not.toContain('10:screen');

		emit('call', {type: 'state', phase: 'connected', muted: false, deafened: false, camera: false, sharing: false});
		expect(local.getTrackPublication(Track.Source.ScreenShare)).toBeUndefined();
		expect(unpublished).toEqual([Track.Source.ScreenShare]);
		expect(ended).toContain('10:screen');
		await room.disconnect();
	});

	it('shows our own camera too and removes our tiles when the call ends', async () => {
		const {room, emit, ended} = await connected([me]);
		emit('call', {type: 'state', phase: 'connected', camera: true, sharing: true});
		expect(room.localParticipant.getTrackPublication(Track.Source.Camera)).toBeDefined();
		expect(room.localParticipant.getTrackPublication(Track.Source.ScreenShare)).toBeDefined();
		await room.disconnect();
		expect(room.localParticipant.getTrackPublication(Track.Source.Camera)).toBeUndefined();
		expect(ended).toEqual(expect.arrayContaining(['10:camera', '10:screen']));
	});

	it('keeps our own camera tile while Fluxer changes to another camera', async () => {
		const {room, emit, tracks, ended} = await connected([me]);
		const local = room.localParticipant;
		emit('call', {type: 'state', phase: 'connected', camera: true, sharing: false});
		const track = local.getTrackPublication(Track.Source.Camera)?.track;
		if (!track) throw new Error('no camera tile');
		// Fluxer's refreshCameraCapture: take the old camera away, start the new
		// one. Rust says `camera: true` the whole time.
		await local.unpublishTrack(track as never);
		await local.setCameraEnabled(true, {deviceId: 'cam-2'});
		emit('call', {type: 'state', phase: 'connected', camera: true, sharing: false});
		expect(local.getTrackPublication(Track.Source.Camera)?.track).toBe(track);
		expect(tracks.get('10:camera')?.stopped).toBe(false);
		expect(ended).not.toContain('10:camera');

		emit('call', {type: 'state', phase: 'connected', camera: false, sharing: false});
		expect(local.getTrackPublication(Track.Source.Camera)).toBeUndefined();
		await room.disconnect();
	});

	it('reports speaking from Rust for us and for others', async () => {
		const {room, emit, speaking} = await connected([me, alice()]);
		const changes: Array<Array<string>> = [];
		room.on(RoomEvent.ActiveSpeakersChanged, (speakers) => changes.push(speakers.map((p) => p.identity)));
		emit('call', {type: 'speaking', users: ['10', '20']});
		expect(changes.at(-1)?.sort()).toEqual(
			[relayParticipantIdentity('10', 'relay-1'), relayParticipantIdentity('20', 'relay-2')].sort(),
		);
		emit('call', {type: 'speaking', users: []});
		expect(changes.at(-1)).toEqual([]);
		expect(speaking).toContainEqual([relayParticipantIdentity('20', 'relay-2'), true]);
		expect(speaking).toContainEqual([relayParticipantIdentity('20', 'relay-2'), false]);
		await room.disconnect();
	});

	it('attaches a remote screen share already live before the room connected and requests call.state', async () => {
		const {host, calls} = fakeHost();
		const tracks = new Map<string, FakeTrack>();
		const room = createRelayVoiceRoom(
			{},
			{guildId: '1', channelId: '2', connectionId: 'relay-1', userId: '10'},
			{
				host,
				frames: {
					track: (stream) => {
						const track = tracks.get(stream) ?? new FakeTrack();
						tracks.set(stream, track);
						return track as unknown as MediaStreamTrack;
					},
					end: () => undefined,
					liveStreams: () => new Set(['20:screen']),
				},
				roster: () => [me, alice({selfStream: true})],
				subscribeRoster: () => () => undefined,
			},
		);
		await room.connect(RELAY_VOICE_ENDPOINT, RELAY_VOICE_TOKEN, {autoSubscribe: false});
		const participant = room.remoteParticipants.get(relayParticipantIdentity('20', 'relay-2'))!;
		await vi.waitFor(() =>
			expect(participant.getTrackPublicationBySid(relayTrackSid('relay-2', 'screen_share'))?.track).toBeDefined(),
		);
		expect(calls.some(([method]) => method === 'call.state')).toBe(true);
		await room.disconnect();
	});

	it('lets go of every subscription when the call ends', async () => {
		const {room, handlers, speaking, emit} = await connected([me, alice()]);
		emit('call', {type: 'speaking', users: ['20']});
		await room.disconnect();
		expect(handlers.get('call')?.size ?? 0).toBe(0);
		expect(speaking.at(-1)).toEqual([relayParticipantIdentity('20', 'relay-2'), false]);
	});
});
