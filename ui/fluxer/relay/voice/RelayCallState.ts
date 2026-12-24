// SPDX-License-Identifier: AGPL-3.0-or-later
//
// What Relay's Rust core says about the call, for the parts of the call view
// that are Relay's own: the connection line, the encryption badge, whisper,
// priority speaker and the share picker's starting values. Fed by the `call`
// host topic; every word shown comes from Rust.

import {action, makeObservable, observable, observableRef} from 'mobx';
import type {RelayHostLike} from './RelayHostLike';

export type RelayCallPhase = 'idle' | 'ringing' | 'joining' | 'connecting' | 'connected' | 'paused';
/** Whether sound goes through: `reconnecting` after it once did in this call. */
export type RelaySound = 'up' | 'connecting' | 'reconnecting';
export type RelayLineQuality = 'good' | 'fair' | 'poor' | 'unknown';

export interface RelayConnectionLine {
	headline: string;
	quality: RelayLineQuality;
	explanation: string;
}

export interface RelayWhisper {
	enabled: boolean;
	key: string;
	targets: Array<string>;
	ready: boolean;
}

export interface RelayShareDefaults {
	applicationAudio: boolean;
	layered: boolean;
}

const NO_WHISPER: RelayWhisper = {enabled: false, key: '', targets: [], ready: false};
const QUALITIES: ReadonlyArray<RelayLineQuality> = ['good', 'fair', 'poor', 'unknown'];
const PHASES: ReadonlyArray<RelayCallPhase> = ['idle', 'ringing', 'joining', 'connecting', 'connected', 'paused'];

function text(value: unknown): string {
	return typeof value === 'string' ? value : '';
}

function flag(value: unknown): boolean {
	return value === true;
}

function ids(value: unknown): Array<string> {
	return Array.isArray(value) ? value.filter((id): id is string => typeof id === 'string') : [];
}

export class RelayCallState {
	phase: RelayCallPhase = 'idle';
	/** Sound has gone through since this call began. */
	private soundWasUp = false;
	muted = false;
	deafened = false;
	camera = false;
	sharing = false;
	/** Relay's reason text while call encryption is paused (sound stopped), else null. */
	encryptionPaused: string | null = null;
	connection: RelayConnectionLine | null = null;
	whisper: RelayWhisper = NO_WHISPER;
	priority: Array<string> = [];
	hardwareScreen = false;
	share: RelayShareDefaults = {applicationAudio: false, layered: false};
	/** Last error text from Rust, shown once by the call view. */
	error: string | null = null;

	private host: RelayHostLike | null = null;
	private unsubscribe: (() => void) | null = null;
	private readonly phaseListeners = new Set<(phase: RelayCallPhase) => void>();

	constructor() {
		makeObservable<RelayCallState, 'apply' | 'soundWasUp'>(this, {
			phase: observable,
			soundWasUp: observable,
			muted: observable,
			deafened: observable,
			camera: observable,
			sharing: observable,
			encryptionPaused: observable,
			connection: observableRef,
			whisper: observableRef,
			priority: observableRef,
			hardwareScreen: observable,
			share: observableRef,
			error: observable,
			apply: action,
			clearError: action,
		});
	}

	/** Listen to Rust and ask for the current state once (the page may have reloaded mid-call). */
	start(host: RelayHostLike): void {
		if (this.host === host) return;
		this.stop();
		this.host = host;
		this.unsubscribe = host.subscribe('call', (value) => {
			this.apply(value);
			if ((value as {type?: unknown} | null)?.type !== 'state') return;
			for (const listener of this.phaseListeners) listener(this.phase);
		});
		void host.call('call.state').catch(() => undefined);
	}

	stop(): void {
		this.unsubscribe?.();
		this.unsubscribe = null;
		this.host = null;
	}

	/** Every state Relay sends, also when the phase is the same as before. */
	onPhase(listener: (phase: RelayCallPhase) => void): () => void {
		this.phaseListeners.add(listener);
		return () => this.phaseListeners.delete(listener);
	}

	get inCall(): boolean {
		return this.phase !== 'idle' && this.phase !== 'ringing';
	}

	/** What the call panel says. Rust pauses a call it repairs, so a pause is a break in the sound. */
	get sound(): RelaySound {
		if (!this.inCall || this.phase === 'connected') return 'up';
		return this.soundWasUp ? 'reconnecting' : 'connecting';
	}

	isPriority(userId: string): boolean {
		return this.priority.includes(userId);
	}

	isWhisperTarget(userId: string): boolean {
		return this.whisper.targets.includes(userId);
	}

	setPriority(userId: string, on: boolean): Promise<unknown> {
		return this.invoke('call.setPriority', {userId, on});
	}

	/** Whisper to one person while the whisper key is held. */
	whisperTo(userId: string): Promise<unknown> {
		return this.invoke('call.setWhisperTargets', {users: [userId]});
	}

	/** Whisper to everyone else in this room while the key is held. */
	shoutToRoom(userIds: ReadonlyArray<string>): Promise<unknown> {
		return this.invoke('call.setWhisperTargets', {users: [...userIds]});
	}

	stopWhisper(): Promise<unknown> {
		return this.invoke('call.setWhisperTargets', {users: []});
	}

	clearError(): void {
		this.error = null;
	}

	private invoke(method: string, params: Record<string, unknown>): Promise<unknown> {
		if (!this.host) return Promise.reject(new Error('Relay is not connected to this window.'));
		return this.host.call(method, params);
	}

	private apply(value: unknown): void {
		if (value === null || typeof value !== 'object') return;
		const event = value as Record<string, unknown>;
		switch (event.type) {
			case 'state': {
				const phase = text(event.phase) as RelayCallPhase;
				this.phase = PHASES.includes(phase) ? phase : 'idle';
				this.muted = flag(event.muted);
				this.deafened = flag(event.deafened);
				this.camera = flag(event.camera);
				this.sharing = flag(event.sharing);
				this.encryptionPaused = typeof event.paused === 'string' ? event.paused : null;
				if (this.phase === 'connected') this.soundWasUp = true;
				if (!this.inCall) this.soundWasUp = false;
				if (this.phase === 'idle') this.connection = null;
				return;
			}
			case 'connection': {
				const quality = text(event.quality) as RelayLineQuality;
				this.connection = {
					headline: text(event.headline),
					quality: QUALITIES.includes(quality) ? quality : 'unknown',
					explanation: text(event.explanation),
				};
				return;
			}
			case 'extras': {
				const whisper = (event.whisper ?? {}) as Record<string, unknown>;
				this.whisper = {
					enabled: flag(whisper.enabled),
					key: text(whisper.key),
					targets: ids(whisper.targets),
					ready: flag(whisper.ready),
				};
				this.priority = ids(event.priority);
				this.hardwareScreen = flag(event.hardwareScreen);
				const share = (event.share ?? {}) as Record<string, unknown>;
				this.share = {applicationAudio: flag(share.applicationAudio), layered: flag(share.layered)};
				return;
			}
			case 'error':
				this.error = text(event.message) || null;
				return;
		}
	}
}

/** The one store the app uses; tests make their own. */
export const relayCallState = new RelayCallState();
