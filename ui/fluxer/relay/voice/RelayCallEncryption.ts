// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Whether the call view may say that a call is end-to-end encrypted. Calls in
// an Open community are not: its server can hear them (SECURITY.md).

import Guilds from '@app/features/guild/state/Guilds';
import {RELAY_FEATURE_OPEN} from '../guild_admin/RelayGuildAdmin';
import {RelayMessaging} from '../messaging/RelayMessaging';

export function isRelayCallEncrypted(guildId: string | null, channelId: string | null): boolean {
	if (!channelId) return false;
	if (guildId !== null) {
		const guild = Guilds.getGuild(guildId);
		return guild != null && !guild.features.has(RELAY_FEATURE_OPEN);
	}
	// The composer under a private call asks Relay about its server.
	return RelayMessaging.directLevel(channelId) === 'protected';
}
