// SPDX-License-Identifier: AGPL-3.0-or-later
//
// After joining, Relay names the new community (and the invitation's
// channel, when it had one) in the join dialog's `done.open`. The community
// reaches the page a moment later over the gateway, so this waits for it
// before going there. A voice channel is only shown: joining the call stays
// the person's own click.

import {Routes} from '@app/app/Routes';
import Channels from '@app/features/channel/state/Channels';
import Guilds from '@app/features/guild/state/Guilds';
import * as RouterUtils from '@app/features/navigation/utils/RouterUtils';

export interface Place {
	guild_id: string;
	channel_id?: string;
}

const WAIT_MS = 15_000;
const STEP_MS = 200;

export function isPlace(value: unknown): value is Place {
	return typeof value === 'object' && value !== null && typeof (value as Place).guild_id === 'string';
}

let pending: number | undefined;

export function openPlace(place: Place): void {
	// A slow invitation must not pull the person back from a newer one.
	window.clearTimeout(pending);
	pending = undefined;
	const started = Date.now();
	const attempt = () => {
		const guild = Guilds.getGuild(place.guild_id);
		const channel = place.channel_id && Channels.getChannel(place.channel_id) ? place.channel_id : undefined;
		const waited = Date.now() - started;
		// Wait for the community, and a little longer for the named channel.
		if (guild && (channel || !place.channel_id || waited >= WAIT_MS / 3)) {
			RouterUtils.transitionTo(Routes.guildChannel(place.guild_id, channel));
			return;
		}
		if (waited < WAIT_MS) pending = window.setTimeout(attempt, STEP_MS);
	};
	attempt();
}
