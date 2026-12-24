// SPDX-License-Identifier: AGPL-3.0-or-later
import {MessageAttachments} from '@app/features/channel/components/MessageAttachments';
import {MessageViewContextProvider} from '@app/features/channel/components/MessageViewContext';
import {Poll} from '@app/features/channel/components/Poll';
import Channels from '@app/features/channel/state/Channels';
import {MediaViewerModal} from '@app/features/messaging/components/modals/MediaViewerModal';
import {Message} from '@app/features/messaging/models/MessagingMessage';
import {ContextMenu} from '@app/features/ui/action_menu/ContextMenu';
import * as MediaViewerCommands from '@app/features/ui/commands/MediaViewerCommands';
import {useEffect} from 'react';
import {useMarkdownStores} from './markdown';
import texts from '../../texts/media.json';
import {log, scene} from '../scene';

const all = JSON.parse(JSON.stringify(texts).replaceAll('"@/', `"${location.origin}/`));
// What is open is kept outside of the scene.
const Closes = () => {
	useEffect(() => () => MediaViewerCommands.closeMediaViewer(), []);
	return null;
};
for (const [name, more] of Object.entries(all as Record<string, any>)) {
	scene(name, () => {
		// Only this one names where it comes from; the community is as in crates/gallery/src/media.rs.
		if (name === 'media/forwarded') useMarkdownStores();
		const message = new Message({
			id: '9000000000000000001', channel_id: '3000000000000000001', type: 0, flags: 0, content: '',
			timestamp: '2026-01-02T03:04:05.000Z', pinned: false, mention_everyone: false,
			author: {id: '1000000000000000001', username: 'alex', discriminator: '0001', flags: 0}, ...more,
		} as any);
		const value = {channel: Channels.getChannel('3000000000000000001'), message, handleDelete: () => log('delete')} as any;
		return <MessageViewContextProvider value={value}>{message.poll && <Poll message={message} poll={message.poll} />}<MessageAttachments /><MediaViewerModal /><ContextMenu /><Closes /></MessageViewContextProvider>;
	});
}
