// SPDX-License-Identifier: AGPL-3.0-or-later
// Relay: video frames decoded in Rust, shown as MediaStreamTracks.
//
// Rust keeps decoding camera and screen share video (the call keys stay in
// Rust). Each stream has a few WebView2 shared buffers ("slots"); Rust posts a
// slot once, then sends a short `frame` event naming the slot for each frame.
// Here the bytes become a VideoFrame on a MediaStreamTrackGenerator, so
// Fluxer's <video> tiles, picture-in-picture and pop-outs work unchanged.
// See docs/fluxer-ui/voice-video-mapping.md, "Video frames into the WebView".

import type {RelayHostLike} from './RelayHostLike';

export interface RelayFrameEvent {
	type: 'frame';
	stream: string;
	slot: number;
	width: number;
	height: number;
	format: 'RGBA';
	timestampUs: number;
	/** Test builds and Linux only: the pixels inline, base64. */
	data?: string;
}

/** What WebView2 hands the page with `PostSharedBufferToScript`. */
export interface SharedBufferEvent {
	additionalData?: {stream?: unknown; slot?: unknown} | null;
	getBuffer(): ArrayBuffer;
}

export interface SharedBufferSource {
	addEventListener(type: 'sharedbufferreceived', listener: (event: SharedBufferEvent) => void): void;
	removeEventListener(type: 'sharedbufferreceived', listener: (event: SharedBufferEvent) => void): void;
}

interface FrameWriter {
	write(frame: VideoFrame): Promise<void>;
	close(): Promise<void>;
}

interface StreamSink {
	track: MediaStreamTrack;
	writer: FrameWriter;
	slots: Map<number, ArrayBuffer>;
	/** A frame is being written; newer frames replace the waiting one. */
	busy: boolean;
}

/** Chromium's track generator (WebView2 is Chromium). */
export type TrackGeneratorFactory = () => {track: MediaStreamTrack; writer: FrameWriter};

export function chromiumTrackGenerator(): {track: MediaStreamTrack; writer: FrameWriter} {
	const Generator = (globalThis as unknown as {MediaStreamTrackGenerator?: new (init: {kind: 'video'}) => MediaStreamTrack & {writable: WritableStream<VideoFrame>}}).MediaStreamTrackGenerator;
	if (!Generator) throw new Error('This window cannot show call video (no MediaStreamTrackGenerator).');
	const generator = new Generator({kind: 'video'});
	return {track: generator, writer: generator.writable.getWriter()};
}

function decodeBase64(text: string): Uint8Array<ArrayBuffer> {
	const binary = atob(text);
	const bytes = new Uint8Array(new ArrayBuffer(binary.length));
	for (let index = 0; index < binary.length; index += 1) bytes[index] = binary.charCodeAt(index);
	return bytes;
}

export class RelayFrameTracks {
	private readonly streams = new Map<string, StreamSink>();
	private readonly pending = new Map<string, Map<number, ArrayBuffer>>();
	private readonly live = new Set<string>();
	private readonly disposers: Array<() => void> = [];

	constructor(
		private readonly host: RelayHostLike,
		buffers: SharedBufferSource | null,
		private readonly makeGenerator: TrackGeneratorFactory = chromiumTrackGenerator,
		private readonly makeFrame: (data: Uint8Array<ArrayBuffer>, init: VideoFrameBufferInit) => VideoFrame = (data, init) =>
			new VideoFrame(data, init),
	) {
		if (buffers) {
			buffers.addEventListener('sharedbufferreceived', this.onSharedBuffer);
			this.disposers.push(() => buffers.removeEventListener('sharedbufferreceived', this.onSharedBuffer));
		}
		this.disposers.push(
			host.subscribe('call', (value) => {
				const event = value as {type?: unknown; stream?: unknown; active?: unknown};
				if (event?.type === 'frame') {
					void this.onFrame(value as RelayFrameEvent);
				} else if (event?.type === 'stream' && typeof event.stream === 'string') {
					if (event.active === true) this.live.add(event.stream);
					else if (event.active === false) this.live.delete(event.stream);
				}
			}),
		);
	}

	/** The track for a stream (`<user>:camera` or `<user>:screen`), made on first use. */
	track(stream: string): MediaStreamTrack {
		return this.sink(stream).track;
	}

	has(stream: string): boolean {
		return this.streams.has(stream);
	}

	/** Streams Rust reported active (`stream {active: true}`), even before the room attached. */
	liveStreams(): ReadonlySet<string> {
		return this.live;
	}

	/** The stream ended: stop its track and forget its slots. */
	end(stream: string): void {
		const sink = this.streams.get(stream);
		this.pending.delete(stream);
		this.live.delete(stream);
		if (!sink) return;
		this.streams.delete(stream);
		void sink.writer.close().catch(() => undefined);
		sink.track.stop();
	}

	dispose(): void {
		for (const dispose of this.disposers.splice(0)) dispose();
		for (const stream of Array.from(this.streams.keys())) this.end(stream);
		this.pending.clear();
		this.live.clear();
	}

	private sink(stream: string): StreamSink {
		let sink = this.streams.get(stream);
		if (!sink) {
			const {track, writer} = this.makeGenerator();
			sink = {track, writer, slots: this.pending.get(stream) ?? new Map(), busy: false};
			this.pending.delete(stream);
			this.streams.set(stream, sink);
		}
		return sink;
	}

	private readonly onSharedBuffer = (event: SharedBufferEvent): void => {
		const stream = event.additionalData?.stream;
		const slot = event.additionalData?.slot;
		if (typeof stream !== 'string' || typeof slot !== 'number') return;
		const buffer = event.getBuffer();
		const sink = this.streams.get(stream);
		if (sink) {
			sink.slots.set(slot, buffer);
			return;
		}
		// The buffer can arrive before anyone asked for the track.
		const slots = this.pending.get(stream) ?? new Map<number, ArrayBuffer>();
		slots.set(slot, buffer);
		this.pending.set(stream, slots);
	};

	private ack(stream: string, slot: number): void {
		void this.host.call('call.frameAck', {stream, slot}).catch(() => undefined);
	}

	private async onFrame(event: RelayFrameEvent): Promise<void> {
		const {stream, slot, width, height} = event;
		const bytes = width * height * 4;
		let data: Uint8Array<ArrayBuffer> | null = null;
		if (event.data !== undefined) {
			data = decodeBase64(event.data);
		} else {
			const buffer = this.streams.get(stream)?.slots.get(slot) ?? this.pending.get(stream)?.get(slot);
			if (buffer && buffer.byteLength >= bytes) data = new Uint8Array(buffer, 0, bytes);
		}
		const sink = this.streams.get(stream);
		if (!data || data.byteLength < bytes || !sink || sink.busy || width <= 0 || height <= 0) {
			// Nobody shows this stream yet, or the last frame is still being written.
			if (event.data === undefined) this.ack(stream, slot);
			return;
		}
		let frame: VideoFrame;
		try {
			// The constructor copies the bytes, so the slot is free right after.
			frame = this.makeFrame(data, {
				format: 'RGBA',
				codedWidth: width,
				codedHeight: height,
				timestamp: event.timestampUs,
			});
		} finally {
			if (event.data === undefined) this.ack(stream, slot);
		}
		sink.busy = true;
		try {
			await sink.writer.write(frame);
		} catch {
			frame.close();
		} finally {
			sink.busy = false;
		}
	}
}
