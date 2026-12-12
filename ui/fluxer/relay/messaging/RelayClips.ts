// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Voice messages recorded by Relay's Rust core.
//
// Relay's window gives the page no microphone, so Fluxer's voice message
// window (patched: ui/fluxer-patches/messaging/0002-voice-messages-in-rust.patch)
// records through these calls instead of getUserMedia. The take comes back as
// Ogg Opus for Fluxer's own review and trim view; sending cuts, encodes and
// encrypts it in Rust as a Relay voice message, the same format the egui
// client sends. The Rust side is crates/relay-fluxer-bridge/src/messaging/clips.rs.

import {RelayHost} from '@app/relay/host/RelayHost';

// clips.* belongs to messaging, so it is not in the Relay-only method list.
type ClipMethod = 'clips.start' | 'clips.stop' | 'clips.send' | 'clips.discard';

function call<T>(method: ClipMethod, params: Record<string, unknown> = {}): Promise<T> {
	const invoke = RelayHost.call as unknown as (method: string, params: Record<string, unknown>) => Promise<T>;
	return invoke.call(RelayHost, method, params);
}

interface Stopped {
	url: string;
	duration_ms: number;
}

let latestLevel = 0;
let stopLevels: (() => void) | null = null;

/**
 * Looks like the part of MediaRecorder that Fluxer's voice message window
 * uses: start, stop, ondataavailable, onstop and onerror.
 */
class RelayClipRecorder {
	state: 'inactive' | 'recording' = 'inactive';
	readonly mimeType = 'audio/ogg; codecs=opus';
	ondataavailable: ((event: {data: Blob}) => void) | null = null;
	onstop: (() => void) | null = null;
	onerror: ((event: unknown) => void) | null = null;

	start(): void {
		this.state = 'recording';
	}

	stop(): void {
		if (this.state === 'inactive') return;
		this.state = 'inactive';
		stopLevels?.();
		stopLevels = null;
		call<Stopped>('clips.stop')
			.then(async (stopped) => {
				const response = await fetch(stopped.url);
				if (!response.ok) throw new Error(`The recording could not be read (${response.status}).`);
				const data = await response.blob();
				this.ondataavailable?.({data});
				this.onstop?.();
			})
			.catch((error: unknown) => this.onerror?.(error));
	}
}

export const RelayClips = {
	/** True in Relay's window, where the core records. */
	available(): boolean {
		return RelayHost.connected;
	},

	/**
	 * Starts recording on the microphone chosen in Relay's sound settings.
	 * Rejects when no microphone can be opened.
	 */
	async startRecorder(): Promise<MediaRecorder> {
		latestLevel = 0;
		stopLevels?.();
		stopLevels = RelayHost.subscribe('clips' as never, (value) => {
			const level = (value as {level?: unknown})?.level;
			if (typeof level === 'number' && Number.isFinite(level)) latestLevel = Math.min(1, Math.max(0, level));
		});
		try {
			await call('clips.start');
		} catch (error) {
			stopLevels?.();
			stopLevels = null;
			throw error;
		}
		return new RelayClipRecorder() as unknown as MediaRecorder;
	},

	/** The input level while recording, 0 to 1. */
	level(): number {
		return latestLevel;
	},

	/** Sends the part from startSeconds to endSeconds of the last take. */
	send(channelId: string, startSeconds: number, endSeconds: number): Promise<void> {
		return call('clips.send', {
			channel_id: channelId,
			start_ms: Math.round(startSeconds * 1000),
			end_ms: Math.round(endSeconds * 1000),
		});
	},

	/** Drops the last take, if any. Never fails. */
	discard(): void {
		stopLevels?.();
		stopLevels = null;
		void call('clips.discard').catch(() => {});
	},
};
