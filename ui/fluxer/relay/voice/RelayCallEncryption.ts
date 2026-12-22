// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Whether the call view may say that a call is end-to-end encrypted. Calls in
// an Open community are not: its server can hear them (SECURITY.md).

import Guilds from '@app/features/guild/state/Guilds';
import VoiceRuntime from '@app/features/voice/engine/VoiceRuntime';
import {ME} from '@fluxer/constants/src/AppConstants';
import {RELAY_FEATURE_OPEN} from '../guild_admin/RelayGuildAdmin';

export function isRelayCallEncrypted(guildId: string | null, channelId: string | null): boolean {
	if (!channelId) return false;
	if (guildId !== null) {
		const guild = Guilds.getGuild(guildId);
		return guild != null && !guild.features.has(RELAY_FEATURE_OPEN);
	}
	// A private call has no community to ask. Rust says it on each person's
	// voice state, and our own does not count until the other person is there.
	const states = Object.values(VoiceRuntime.getAllVoiceStates()[ME]?.[channelId] ?? {});
	return new Set(states.map((state) => state.user_id)).size > 1 && states.every((state) => state.e2ee_capable !== false);
}
