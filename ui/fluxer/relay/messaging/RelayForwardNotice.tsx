// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Shown in the forward window when an end-to-end encrypted message is about
// to be copied to a community that is not: the copy is sent the way that
// community's other messages are, so the people who run it can read it.

import type {ForwardDestination} from '@app/features/app/components/dialogs/shared/ForwardDefaultDestinations';
import type {Channel} from '@app/features/channel/models/Channel';
import Channels from '@app/features/channel/state/Channels';
import Guilds from '@app/features/guild/state/Guilds';
import type {Message} from '@app/features/messaging/models/MessagingMessage';
import {formatFileSize} from '@app/features/messaging/utils/FileUtils';
import {WarningAlert} from '@app/features/ui/warning_alert/WarningAlert';
import {ChannelTypes} from '@fluxer/constants/src/ChannelConstants';
import {observer} from 'mobx-react-lite';
import {useEffect, useState} from 'react';
import {RELAY_FEATURE_OPEN} from '../guild_admin/RelayGuildAdmin';
import {RelayMessaging, type RelayMessageMark} from './RelayMessaging';

function channelOf(destination: ForwardDestination): Channel | undefined {
	if (destination.type === 'channel') return Channels.getChannel(destination.id) ?? undefined;
	return Channels.getPrivateChannels().find(
		(channel) => channel.type === ChannelTypes.DM && channel.recipientIds.includes(destination.id),
	);
}

export const RelayForwardNotice = observer(function RelayForwardNotice({
	message,
	selected,
}: {
	message: Message;
	selected: ReadonlyArray<ForwardDestination>;
}) {
	const channels = selected.map(channelOf).filter((channel): channel is Channel => channel != null);
	const direct = channels.filter((channel) => channel.guildId == null).map((channel) => channel.id);
	const directKey = direct.join();
	useEffect(() => {
		for (const id of directKey ? directKey.split(',') : []) RelayMessaging.loadDirect(id);
	}, [directKey]);
	const protection = (message as Message & {relay?: RelayMessageMark}).relay?.protection;
	if (protection !== 'protected' && protection !== 'recovered') return null;
	const open = channels.some((channel) =>
		channel.guildId != null
			? Guilds.getGuild(channel.guildId)?.features.has(RELAY_FEATURE_OPEN) === true
			: RelayMessaging.directLevel(channel.id) === 'open',
	);
	if (!open) return null;
	return (
		<WarningAlert title="Not end-to-end encrypted there">
			This message is end-to-end encrypted, but at least one place you chose is not. The people who run that community
			can read what you forward to it.
		</WarningAlert>
	);
});

/** A forward that takes a second is worth a word: its files are fetched and sent again, which a slow connection feels. */
const PATIENCE_MS = 1000;

/** While a message is on its way. `attachmentIds`: the files that go along, or all of them. */
export const RelayForwardProgress = observer(function RelayForwardProgress({
	message,
	attachmentIds,
	active,
}: {
	message: Message;
	attachmentIds?: ReadonlyArray<string>;
	active: boolean;
}) {
	const [slow, setSlow] = useState(false);
	useEffect(() => {
		if (!active) return;
		const timer = window.setTimeout(() => setSlow(true), PATIENCE_MS);
		return () => {
			window.clearTimeout(timer);
			setSlow(false);
		};
	}, [active]);
	if (!active || !slow) return null;
	const size = message.attachments
		.filter((file) => attachmentIds == null || attachmentIds.includes(file.id))
		.reduce((sum, file) => sum + file.size, 0);
	return (
		<div role="status" style={{color: 'var(--text-secondary)', fontSize: '0.875rem'}} data-flx="relay.forward-progress">
			{size > 0
				? `Fetching the files and sending them on (${formatFileSize('en', size)}). On a slow connection this takes a while.`
				: 'Sending it on…'}
		</div>
	);
});
