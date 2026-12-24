// SPDX-License-Identifier: AGPL-3.0-or-later
// Relay: what the page does with its own "Connecting…" while Relay rings,
// joins, or stops trying. Fluxer only knows a server that answers at once: it
// gives up after a fixed time and never hears that nobody took the call.

import type {RelayCallPhase, RelayCallState} from './RelayCallState';
import type {RelayHostLike} from './RelayHostLike';

export interface RelayCallAttemptActions {
	/** It rings: do not give up. */
	wait(): void;
	/** Somebody took the call: the time for joining starts now. */
	joinTimeStarts(): void;
	/** Declined, not answered or refused. Only sent before the call is up. */
	over(): void;
}

export class RelayCallAttempt {
	/** What Relay said last about this attempt; null before it said anything. */
	private phase: RelayCallPhase | null = null;
	private following = false;

	constructor(
		private readonly state: RelayCallState,
		private readonly host: () => RelayHostLike,
		private readonly actions: RelayCallAttemptActions,
	) {}

	/**
	 * Before each request to join. The end of the call before this one may
	 * still be on its way, so "idle" counts only after this one was seen.
	 */
	begin(): void {
		this.phase = null;
		if (this.following) return;
		this.following = true;
		this.state.start(this.host());
		this.state.onPhase((phase) => this.follow(phase));
	}

	/** Relay rings or joins now, so it can be told about the microphone. */
	get underWay(): boolean {
		return this.phase === 'ringing' || this.phase === 'joining';
	}

	private follow(phase: RelayCallPhase): void {
		const before = this.phase;
		const wasUnderWay = this.underWay;
		if (phase === 'idle' && !wasUnderWay) return;
		this.phase = phase === 'idle' ? null : phase;
		if (phase === 'idle') this.actions.over();
		else if (phase === 'ringing' && before !== 'ringing') this.actions.wait();
		else if (phase !== 'ringing' && before === 'ringing') this.actions.joinTimeStarts();
	}
}
