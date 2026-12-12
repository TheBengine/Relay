// SPDX-License-Identifier: AGPL-3.0-or-later
// Relay: per-person volume. Fluxer's slider writes its own ParticipantVolume
// store, which only reaches livekit tracks the page plays; Relay's sound is
// played by the Rust core, so this module carries the store to Rust
// (`call.setUserVolume`) and starts the slider from the volume Relay saved
// for that person (`call.userVolumes`), the same value the old app uses.

import type {RelayHostLike} from './RelayHostLike';

/** The part of Fluxer's ParticipantVolume store this module uses. */
export interface ParticipantVolumeStore {
	readonly volumes: Readonly<Record<string, number>>;
	readonly localMutes: Readonly<Record<string, boolean>>;
	/** Percent, 0 to 200; 100 = unchanged. */
	setVolume(userId: string, percent: number): void;
	subscribe(listener: () => void): () => void;
}

/** Relay's volume (0 to 2, 1 = unchanged) for a slider percent. */
export function relayVolume(percent: number | undefined, locallyMuted: boolean): number {
	if (locallyMuted) return 0;
	const value = Number.isFinite(percent) ? (percent as number) : 100;
	return Math.min(2, Math.max(0, value / 100));
}

export class RelayParticipantVolumeSync {
	/** What Rust holds for each person this module has asked about. */
	private readonly relay = new Map<string, number>();
	private readonly asked = new Set<string>();
	private applying = false;
	private unsubscribe: (() => void) | null = null;

	constructor(
		private readonly host: RelayHostLike,
		private readonly store: ParticipantVolumeStore,
	) {}

	start(): void {
		if (this.unsubscribe) return;
		this.unsubscribe = this.store.subscribe(() => this.push());
	}

	stop(): void {
		this.unsubscribe?.();
		this.unsubscribe = null;
	}

	/** People in the call now: fetch Relay's saved volume for anyone new. */
	async learn(userIds: ReadonlyArray<string>): Promise<void> {
		const fresh = [...new Set(userIds)].filter((id) => !this.asked.has(id));
		if (fresh.length === 0) return;
		for (const id of fresh) this.asked.add(id);
		let saved: Record<string, unknown> = {};
		try {
			const answer = (await this.host.call('call.userVolumes', {users: fresh})) as {volumes?: Record<string, unknown>};
			saved = answer?.volumes ?? {};
		} catch {
			// Not answered: forget them so the next roster change asks again.
			for (const id of fresh) this.asked.delete(id);
			return;
		}
		this.applying = true;
		try {
			for (const id of fresh) {
				const value = saved[id];
				const volume = typeof value === 'number' && Number.isFinite(value) ? Math.min(2, Math.max(0, value)) : 1;
				this.relay.set(id, volume);
				// The slider shows Relay's value. A local mute stays as Fluxer has it.
				if (Math.round(volume * 100) !== Math.round(this.store.volumes[id] ?? 100)) {
					this.store.setVolume(id, Math.round(volume * 100));
				}
			}
		} finally {
			this.applying = false;
		}
		this.push();
	}

	/** Send Rust every change for the people it knows. */
	private push(): void {
		if (this.applying) return;
		for (const id of this.asked) {
			if (!this.relay.has(id)) continue;
			const want = relayVolume(this.store.volumes[id], this.store.localMutes[id] === true);
			if (Math.abs((this.relay.get(id) ?? 1) - want) < 0.005) continue;
			this.relay.set(id, want);
			this.host.call('call.setUserVolume', {userId: id, volume: want}).catch(() => {
				// Rust refused (person left the server): ask again next time.
				this.relay.delete(id);
				this.asked.delete(id);
			});
		}
	}
}
