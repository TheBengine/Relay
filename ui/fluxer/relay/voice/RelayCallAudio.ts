// SPDX-License-Identifier: AGPL-3.0-or-later
// Relay: the volumes, noise filter, push-to-talk and level in the menus of a
// call.
//
// Fluxer keeps these in the page, for the browser's own sound. Relay's sound
// runs in Rust with its own saved settings, so the menus show those and send
// each change there, where it is used and saved at once. Used from the
// `relay-patch` in `features/voice/components/VoiceSettingsMenus.tsx`.

import {action, makeObservable, observableRef} from 'mobx';
import type {AudioCatalog, AudioPatch, AudioSettings, AudioSnapshot, TransmissionMode} from '../state/AudioTypes';
import type {RelayHostLike} from './RelayHostLike';

export type RelayVolume = 'microphone_gain' | 'playback_volume';

/** The highest percentages, as on the settings page. */
export const MAX_PERCENT: Record<RelayVolume, number> = {microphone_gain: 400, playback_volume: 200};

/** A slider that is being dragged tells Relay this often. */
const DRAG_STEP_MS = 120;

export class RelayCallAudio {
	private saved: AudioSettings | null = null;
	private noise: AudioCatalog['noise'] | null = null;
	private waiting: Partial<Record<RelayVolume, number>> = {};
	private sending = false;
	private withoutPushToTalk: TransmissionMode = 'voice_activation';

	constructor(private readonly host: () => RelayHostLike) {
		makeObservable<RelayCallAudio, 'saved' | 'noise' | 'accept' | 'show'>(this, {
			saved: observableRef,
			noise: observableRef,
			accept: action,
			show: action,
			setVolume: action,
		});
	}

	/** Reads what is saved; called whenever a menu opens. */
	async refresh(): Promise<void> {
		const [snapshot, catalog] = await Promise.all([
			this.host().call('audio.settings.get') as Promise<AudioSnapshot>,
			this.noise ? null : (this.host().call('audio.catalog') as Promise<AudioCatalog>),
		]);
		this.accept(snapshot, catalog);
	}

	private accept(snapshot: AudioSnapshot, catalog: AudioCatalog | null = null): void {
		if (catalog) this.noise = catalog.noise;
		// An older answer must not pull a slider back while it is dragged.
		if (!this.sending) this.show(snapshot.saved);
	}

	private show(saved: AudioSettings): void {
		this.saved = saved;
		if (saved.transmission !== 'push_to_talk') this.withoutPushToTalk = saved.transmission;
	}

	percent(volume: RelayVolume): number {
		return Math.round((this.saved?.[volume] ?? 1) * 100);
	}

	async setVolume(volume: RelayVolume, percent: number): Promise<void> {
		if (!this.saved || percent === this.percent(volume)) return;
		this.saved = {...this.saved, [volume]: percent / 100};
		this.waiting[volume] = percent / 100;
		if (this.sending) return;
		this.sending = true;
		try {
			while (Object.keys(this.waiting).length > 0) {
				const settings = this.waiting;
				this.waiting = {};
				await this.host().call('audio.quick.patch', {settings});
				await new Promise((resolve) => setTimeout(resolve, DRAG_STEP_MS));
			}
		} finally {
			this.waiting = {};
			this.sending = false;
			await this.refresh();
		}
	}

	noiseChoice(): string {
		if (!this.saved) return '';
		return this.saved.noise_suppression ? this.saved.noise_model : 'none';
	}

	/** Enhanced and None, and the comparison model of someone who chose one. */
	noiseChoices(): Array<{value: string; label: string}> {
		const simple = this.noise?.simple ?? [];
		const chosen = this.noiseChoice();
		const other = simple.some(({value}) => value === chosen)
			? undefined
			: this.noise?.models.find(({value}) => value === chosen);
		return [...simple, ...(other ? [other] : [])].map(({value, label}) => ({value, label}));
	}

	setNoise(noise: string): Promise<void> {
		return this.change({choices: {noise}});
	}

	pushToTalk(): boolean {
		return this.saved?.transmission === 'push_to_talk';
	}

	/** Off goes back to what was used before, also "Always on". */
	setPushToTalk(on: boolean): Promise<void> {
		return this.change({settings: {transmission: on ? 'push_to_talk' : this.withoutPushToTalk}});
	}

	/** The microphone's RMS in the call, 0 while muted. */
	async level(): Promise<number> {
		return Number(await this.host().call('audio.level')) || 0;
	}

	private async change(change: AudioPatch): Promise<void> {
		this.accept((await this.host().call('audio.quick.patch', change as Record<string, unknown>)) as AudioSnapshot);
	}
}
