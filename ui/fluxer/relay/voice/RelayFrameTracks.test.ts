// SPDX-License-Identifier: AGPL-3.0-or-later

import {describe, expect, it} from 'vitest';
import {type RelayFrameEvent, RelayFrameTracks, type SharedBufferEvent} from './RelayFrameTracks';
import type {RelayHostLike} from './RelayHostLike';

function setup() {
	const handlers = new Set<(value: unknown) => void>();
	const acks: Array<unknown> = [];
	const host: RelayHostLike = {
		call: async (method, params) => {
			if (method === 'call.frameAck') acks.push(params);
			return null;
		},
		subscribe: (_topic, handler) => {
			handlers.add(handler);
			return () => handlers.delete(handler);
		},
	};
	let bufferListener: ((event: SharedBufferEvent) => void) | null = null;
	const buffers = {
		addEventListener: (_type: 'sharedbufferreceived', listener: (event: SharedBufferEvent) => void) => {
			bufferListener = listener;
		},
		removeEventListener: () => {
			bufferListener = null;
		},
	};
	const written: Array<{data: Uint8Array; init: VideoFrameBufferInit}> = [];
	const stopped: Array<string> = [];
	let writeGate: Promise<void> | null = null;
	const tracks = new RelayFrameTracks(
		host,
		buffers,
		() => {
			const id = `track${stopped.length}-${Math.random()}`;
			return {
				track: {id, stop: () => stopped.push(id)} as unknown as MediaStreamTrack,
				writer: {
					write: async () => {
						if (writeGate) await writeGate;
					},
					close: async () => undefined,
				},
			};
		},
		(data, init) => {
			written.push({data: new Uint8Array(data), init});
			return {close() {}} as unknown as VideoFrame;
		},
	);
	const post = (stream: string, slot: number, bytes: Uint8Array) =>
		bufferListener?.({additionalData: {stream, slot}, getBuffer: () => bytes.buffer as ArrayBuffer});
	const frame = (event: Partial<RelayFrameEvent>) => {
		for (const handler of handlers) {
			handler({type: 'frame', stream: 's:camera', slot: 0, width: 1, height: 1, format: 'RGBA', timestampUs: 5, ...event});
		}
	};
	const flush = () => new Promise((resolve) => setTimeout(resolve, 0));
	return {
		tracks,
		post,
		frame,
		acks,
		written,
		stopped,
		flush,
		gate: (promise: Promise<void> | null) => {
			writeGate = promise;
		},
		handlers,
		listening: () => bufferListener !== null,
	};
}

describe('RelayFrameTracks', () => {
	it('turns a posted slot and a frame event into a VideoFrame and frees the slot', async () => {
		const s = setup();
		s.tracks.track('s:camera');
		s.post('s:camera', 0, new Uint8Array([1, 2, 3, 4, 9, 9]));
		s.frame({timestampUs: 77});
		await s.flush();
		expect(s.written).toHaveLength(1);
		expect(Array.from(s.written[0]!.data)).toEqual([1, 2, 3, 4]);
		expect(s.written[0]!.init).toMatchObject({format: 'RGBA', codedWidth: 1, codedHeight: 1, timestamp: 77});
		expect(s.acks).toEqual([{stream: 's:camera', slot: 0}]);
	});

	it('keeps a buffer that arrives before the track is asked for', async () => {
		const s = setup();
		s.post('s:camera', 1, new Uint8Array([5, 6, 7, 8]));
		s.tracks.track('s:camera');
		s.frame({slot: 1});
		await s.flush();
		expect(Array.from(s.written[0]!.data)).toEqual([5, 6, 7, 8]);
	});

	it('frees the slot even when nobody shows the stream', async () => {
		const s = setup();
		s.post('s:screen', 0, new Uint8Array(4));
		s.frame({stream: 's:screen'});
		await s.flush();
		expect(s.written).toHaveLength(0);
		expect(s.acks).toEqual([{stream: 's:screen', slot: 0}]);
	});

	it('drops a frame while the previous one is still being written', async () => {
		const s = setup();
		s.tracks.track('s:camera');
		s.post('s:camera', 0, new Uint8Array(4));
		s.post('s:camera', 1, new Uint8Array(4));
		let open: () => void = () => undefined;
		s.gate(new Promise((resolve) => (open = resolve)));
		s.frame({slot: 0});
		s.frame({slot: 1});
		await s.flush();
		expect(s.written).toHaveLength(1);
		expect(s.acks).toHaveLength(2);
		open();
	});

	it('ignores a frame larger than its slot', async () => {
		const s = setup();
		s.tracks.track('s:camera');
		s.post('s:camera', 0, new Uint8Array(4));
		s.frame({width: 2, height: 2});
		await s.flush();
		expect(s.written).toHaveLength(0);
	});

	it('reads inline frames from test builds', async () => {
		const s = setup();
		s.tracks.track('s:camera');
		s.frame({data: btoa(String.fromCharCode(1, 2, 3, 4))});
		await s.flush();
		expect(Array.from(s.written[0]!.data)).toEqual([1, 2, 3, 4]);
		expect(s.acks).toHaveLength(0);
	});

	it('tracks active stream events before any room subscribes', () => {
		const s = setup();
		for (const handler of s.handlers) {
			handler({type: 'stream', stream: '20:screen', userId: '20', source: 'screen_share', active: true});
		}
		expect(s.tracks.liveStreams().has('20:screen')).toBe(true);
		for (const handler of s.handlers) {
			handler({type: 'stream', stream: '20:screen', userId: '20', source: 'screen_share', active: false});
		}
		expect(s.tracks.liveStreams().has('20:screen')).toBe(false);
	});

	it('stops tracks and listeners when disposed', () => {
		const s = setup();
		s.tracks.track('a:camera');
		s.tracks.track('b:screen');
		s.tracks.end('a:camera');
		expect(s.tracks.has('a:camera')).toBe(false);
		s.tracks.dispose();
		expect(s.stopped).toHaveLength(2);
		expect(s.handlers.size).toBe(0);
		expect(s.listening()).toBe(false);
	});
});
