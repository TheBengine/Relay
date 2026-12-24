// SPDX-License-Identifier: AGPL-3.0-or-later
//
// "Invite" beside a friend in the invite window. Fluxer sends the window's
// link in a message; a Relay link is a secret the window never holds, and an
// encrypted community's works for one person. So Relay makes one for each
// friend and sends it itself (`POST /guilds/{id}/relay-invite`).

import type {RecipientItem} from '@app/features/app/components/dialogs/shared/RecipientList';
import * as PrivateChannelCommands from '@app/features/channel/commands/PrivateChannelCommands';
import * as MessageCommands from '@app/features/messaging/commands/MessageCommands';
import {http} from '@app/features/platform/transport/RestTransport';
import type {Message as WireMessage} from '@fluxer/schema/src/domains/message/MessageResponseSchemas';
import {useCallback, useState} from 'react';

/** Makes an invitation to `guildId` and sends it to the person. */
export async function relaySendInvite(guildId: string, userId: string, knownChannelId?: string): Promise<void> {
	const channelId = knownChannelId ?? (await PrivateChannelCommands.ensureDMChannel(userId));
	const answer = await http.post<WireMessage>(`/guilds/${guildId}/relay-invite`, {body: {channel_id: channelId}});
	// The conversation is not told about a message this window sent.
	MessageCommands.createOptimistic(channelId, answer.body);
}

export function useRelayInviteSender(guildId: string, onError: (error: unknown) => void) {
	const [sendingTo, setSendingTo] = useState(new Set<string>());
	const [sentTo, setSentTo] = useState(new Map<string, boolean>());
	const send = useCallback(
		async (item: RecipientItem) => {
			const userId = item.user.id;
			setSendingTo((previous) => new Set(previous).add(userId));
			try {
				await relaySendInvite(guildId, userId, item.channelId);
				setSentTo((previous) => new Map(previous).set(userId, true));
			} catch (error) {
				onError(error);
			} finally {
				setSendingTo((previous) => {
					const next = new Set(previous);
					next.delete(userId);
					return next;
				});
			}
		},
		[guildId, onError],
	);
	return {sendingTo, sentTo, send};
}
