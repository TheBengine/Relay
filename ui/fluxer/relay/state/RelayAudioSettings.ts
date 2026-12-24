// SPDX-License-Identifier: AGPL-3.0-or-later
//
// The Voice & video settings page's view of Relay's voice settings. All
// audio runs in Rust; this store only mirrors the saved profile, the draft
// being edited and the live readings, and sends changes.

import {makeAutoObservable, runInAction} from 'mobx';
import {RelayError, RelayHost} from '../host/RelayHost';
import type {AudioCatalog, AudioLiveEvent, AudioPatch, AudioSnapshot} from './AudioTypes';

class RelayAudioSettings {
	snapshot: AudioSnapshot | null = null;
	catalog: AudioCatalog | null = null;
	meter: AudioLiveEvent['meter'] = undefined;
	chainMeters: Record<string, number> = {};
	listening = false;
	route: AudioLiveEvent['route'] = null;
	/** The last refusal, shown under the control that caused it. */
	error: RelayError | null = null;
	busy = false;
	private stopListening: (() => void) | null = null;

	constructor() {
		makeAutoObservable(this, {}, {autoBind: true});
	}

	get draft() {
		return this.snapshot?.draft ?? null;
	}

	get dirty(): boolean {
		return this.snapshot?.dirty ?? false;
	}

	/** Called when the settings page opens. Safe to call again. */
	async open(): Promise<void> {
		if (!this.stopListening) {
			this.stopListening = RelayHost.subscribe('audio', (value) => this.onEvent(value as AudioLiveEvent | null));
		}
		const [snapshot, catalog] = await Promise.all([
			RelayHost.call<AudioSnapshot>('audio.settings.get'),
			this.catalog ? Promise.resolve(this.catalog) : RelayHost.call<AudioCatalog>('audio.catalog'),
		]);
		runInAction(() => {
			this.snapshot = snapshot;
			this.catalog = catalog;
		});
	}

	/** Called when the settings page closes: unsaved edits are dropped, as in the egui page. */
	async close(): Promise<void> {
		if (this.listening) await this.stopListen();
		if (this.dirty) await this.run('audio.settings.discard');
		this.stopListening?.();
		this.stopListening = null;
	}

	patch(change: AudioPatch): Promise<void> {
		return this.run('audio.settings.patch', change as Record<string, unknown>);
	}

	save(): Promise<void> {
		return this.run('audio.settings.save');
	}

	discard(): Promise<void> {
		return this.run('audio.settings.discard');
	}

	reset(): Promise<void> {
		return this.run('audio.settings.reset');
	}

	choosePreset(preset: string): Promise<void> {
		return this.run('audio.chain.preset', {preset});
	}

	async startListen(): Promise<void> {
		await this.run('audio.listen.start', {}, false);
		runInAction(() => {
			this.listening = true;
		});
	}

	async stopListen(): Promise<void> {
		await this.run('audio.listen.stop', {}, false);
		runInAction(() => {
			this.listening = false;
		});
	}

	private async run(
		method: 'audio.settings.get' | 'audio.settings.patch' | 'audio.settings.save' | 'audio.settings.discard' | 'audio.settings.reset' | 'audio.chain.preset' | 'audio.listen.start' | 'audio.listen.stop',
		params: Record<string, unknown> = {},
		expectSnapshot = true,
	): Promise<void> {
		this.busy = true;
		try {
			const result = await RelayHost.call<AudioSnapshot>(method, params);
			runInAction(() => {
				if (expectSnapshot && result) this.snapshot = result;
				this.error = null;
			});
		} catch (error) {
			runInAction(() => {
				this.error = error instanceof RelayError ? error : new RelayError('failed', String(error));
			});
		} finally {
			runInAction(() => {
				this.busy = false;
			});
		}
	}

	private onEvent(event: AudioLiveEvent | null): void {
		if (!event) {
			// Something outside this page changed the settings: read them again.
			void this.run('audio.settings.get');
			return;
		}
		if (event.snapshot) this.snapshot = event.snapshot;
		if (event.meter !== undefined) this.meter = event.meter;
		if (event.chain_meters) this.chainMeters = event.chain_meters;
		if (event.listening !== undefined) this.listening = event.listening;
		if (event.route !== undefined) this.route = event.route;
	}
}

export default new RelayAudioSettings();
