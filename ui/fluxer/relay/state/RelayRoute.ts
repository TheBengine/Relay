// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Which way Relay reaches the server of the community on screen. Rust
// measures it and says on topic `connection.route` when the words change.

import {makeAutoObservable, runInAction} from 'mobx';
import {RelayHost} from '../host/RelayHost';

export interface RouteLine {
	headline: string;
	quality: 'good' | 'fair' | 'poor' | 'unknown';
	explanation: string;
}

interface RouteAnswer {
	guild_id: string | null;
	line: RouteLine | null;
}

class RelayRoute {
	line: RouteLine | null = null;
	private guildId: string | null | undefined = undefined;
	private subscribed = false;

	constructor() {
		makeAutoObservable(this);
	}

	/** `guildId` null: friends and direct messages, which the Friends service carries. */
	watch(guildId: string | null): void {
		if (!RelayHost.connected || this.guildId === guildId) return;
		this.guildId = guildId;
		if (!this.subscribed) {
			this.subscribed = true;
			RelayHost.subscribe('connection.route', (data) => this.receive(data));
		}
		RelayHost.call('connection.route.watch', {guild_id: guildId})
			.then((answer) => this.receive(answer))
			// A Relay from before this sign: there is nothing to show.
			.catch(() => undefined);
	}

	private receive(value: unknown): void {
		const answer = value as RouteAnswer | null;
		// An answer about the community that was on screen before comes too late.
		if (!answer || answer.guild_id !== this.guildId) return;
		runInAction(() => {
			this.line = answer.line;
		});
	}
}

export default new RelayRoute();
