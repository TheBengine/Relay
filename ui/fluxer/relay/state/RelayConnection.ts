// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Which of the person's communities Relay cannot reach right now, and why.
// Rust keeps every saved sign-in connected by itself and says on topic
// `connection` when this list has changed.

import * as MessageCommands from '@app/features/messaging/commands/MessageCommands';
import Messages from '@app/features/messaging/state/MessagingMessages';
import SelectedChannel from '@app/features/navigation/state/SelectedChannel';
import {MAX_MESSAGES_PER_CHANNEL} from '@fluxer/constants/src/LimitConstants';
import {makeAutoObservable, runInAction} from 'mobx';
import {RelayHost} from '../host/RelayHost';

export interface ConnectionProblem {
	url: string;
	guild_id: string | null;
	name: string;
	/** The Friends service. */
	friends: boolean;
	guest: boolean;
	state: 'connecting' | 'away' | 'refused' | 'sign_in' | 'signed_out';
	reason: string | null;
}

const keyOf = (problem: ConnectionProblem) => `${problem.state} ${problem.url}`;

class RelayConnection {
	problems: Array<ConnectionProblem> = [];
	/** Notices the person closed; one comes back when the problem does. */
	closed = new Set<string>();
	private started = false;
	private latest = 0;

	constructor() {
		makeAutoObservable(this);
	}

	start(): void {
		if (this.started || !RelayHost.connected) return;
		this.started = true;
		RelayHost.subscribe('connection', () => this.load());
		this.load();
	}

	private load(): void {
		const mine = ++this.latest;
		RelayHost.call('communities.problems')
			.then((value) => {
				// A newer question has a newer answer.
				if (mine === this.latest) this.receive(value);
			})
			.catch(() => undefined);
	}

	private receive(value: unknown): void {
		const list = (value as {problems?: Array<ConnectionProblem>} | null)?.problems;
		if (!Array.isArray(list)) return;
		runInAction(() => {
			this.problems = list;
			const current = new Set(list.map(keyOf));
			for (const key of Array.from(this.closed)) {
				if (!current.has(key)) this.closed.delete(key);
			}
		});
		this.reloadOpenChannel();
	}

	/** The open conversation shows "failed to load" from while its server was
	 * away or the sign-in had ended. Something changed, so it tries again. */
	private reloadOpenChannel(): void {
		const channelId = SelectedChannel.currentChannelId;
		if (!channelId || !Messages.getMessages(channelId).error) return;
		void MessageCommands.fetchMessages(channelId, null, null, MAX_MESSAGES_PER_CHANNEL);
	}

	private open(states: ReadonlyArray<ConnectionProblem['state']>): Array<ConnectionProblem> {
		return this.problems.filter((problem) => states.includes(problem.state) && !this.closed.has(keyOf(problem)));
	}

	/** Why this community shows no channels, if Relay cannot reach it. */
	ofGuild(guildId: string | null | undefined): ConnectionProblem | null {
		return (guildId && this.problems.find((problem) => problem.guild_id === guildId)) || null;
	}

	/** Relay keeps trying these. */
	get away(): Array<ConnectionProblem> {
		return this.open(['away', 'refused']);
	}

	/** Relay needs the person to sign in again. */
	get signedOut(): Array<ConnectionProblem> {
		return this.open(['sign_in']);
	}

	/** Rows above the window: one for all that are away, one per sign-in. */
	get rows(): number {
		return (this.away.length > 0 ? 1 : 0) + this.signedOut.length;
	}

	close(problems: ReadonlyArray<ConnectionProblem>): void {
		for (const problem of problems) this.closed.add(keyOf(problem));
	}
}

export default new RelayConnection();
