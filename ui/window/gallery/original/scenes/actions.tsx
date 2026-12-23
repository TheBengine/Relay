// SPDX-License-Identifier: AGPL-3.0-or-later
// What can be done with the messages of gallery/texts/actions.json; crates/gallery/src/actions.rs shows the same.
import Accessibility from '@app/features/accessibility/state/Accessibility';
import {ModalStack} from '@app/features/app/components/dialogs/ModalStack';
import RuntimeConfig from '@app/features/app/state/RuntimeConfig';
import {Message as ChannelMessage} from '@app/features/channel/components/ChannelMessage';
import {MessageActionBar} from '@app/features/channel/components/MessageActionBar';
import {requestDeleteMessage} from '@app/features/channel/components/MessageActionUtils';
import Channels from '@app/features/channel/state/Channels';
import Guilds from '@app/features/guild/state/Guilds';
import GuildMembers from '@app/features/member/state/GuildMembers';
import {Message} from '@app/features/messaging/models/MessagingMessage';
import MessageEdit from '@app/features/messaging/state/MessageEdit';
import MessageReply from '@app/features/messaging/state/MessageReply';
import Permission from '@app/features/permissions/state/Permission';
import {http} from '@app/features/platform/transport/RestTransport';
import SessionManager from '@app/features/platform/state/AuthSession';
import ThreadGuilds from '@app/features/threads/state/ThreadGuilds';
import {ContextMenu} from '@app/features/ui/action_menu/ContextMenu';
import {MessageContextMenu} from '@app/features/ui/action_menu/MessageContextMenu';
import * as ContextMenuCommands from '@app/features/ui/commands/ContextMenuCommands';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {SVGMasks} from '@app/features/ui/components/SVGMasks';
import {Popouts} from '@app/features/ui/popover/PopoverPopouts';
import {Toasts} from '@app/features/ui/toast/Toasts';
import UserSettings from '@app/features/user/state/UserSettings';
import Users from '@app/features/user/state/Users';
import {i18n} from '@lingui/core';
import {runInAction} from 'mobx';
import {observer} from 'mobx-react-lite';
import {useEffect, useState} from 'react';
import data from '../../texts/actions.json';
import {realBar} from '../stand_ins';
import {answers, log, scene} from '../scene';

const all = data as any;
const at = location.origin;
const runtime = {
	staticCdnEndpoint: `${at}/static`, mediaEndpoint: `${at}/media`, webAppEndpoint: at, apiEndpoint: `${at}/api`, apiPublicEndpoint: `${at}/api`,
	inviteEndpoint: `${at}/invite`, giftEndpoint: `${at}/gift`, marketingEndpoint: at, features: {}, community: {}, services: {}, registration: {}, sso: null, limits: null, guildBadges: [],
	appPublic: {branding: {product_name: 'Relay'}, legal: {}},
};
const own = answers([
	[RuntimeConfig, 'getSnapshotOrNull', () => runtime],
	[RuntimeConfig, 'readableSnapshot', () => runtime],
	[RuntimeConfig, 'productName', 'Relay'],
	[RuntimeConfig, 'localInstanceDomain', 'here'],
]);
const signedIn = answers([
	[SessionManager, 'userId', all.me.id],
	[SessionManager, 'currentAccountKey', 'me'],
	[Users, 'currentUserId', all.me.id],
]);
/** What is asked of the server stands in the page. */
const server = answers([[http, 'dispatch', async (method: string, path: string, options: any = {}) => {
	const {dataset} = document.querySelector('main')!;
	dataset.asked = `${dataset.asked ?? ''}${method} ${path} ${JSON.stringify(options.body) ?? ''}; `;
	return {ok: true, status: 200, headers: {}, body: []};
}]]);
/** The stores as after signing in, made anew for each scene: others have their own. */
const useStores = () => {
	useState(() => {
		own.put();
		signedIn.put();
		server.put();
		delete document.querySelector('main')!.dataset.asked;
		runInAction(() => {
			Users.handleGatewayReady('me', all.me, {keepRestoredUsers: false});
			Users.cacheUsers(all.users);
			Guilds.handleGatewayReady({guilds: all.guilds} as any);
			Channels.handleGatewayReady({channels: [...all.guilds.flatMap((guild: any) => guild.channels), all.group]} as any);
			GuildMembers.handleGatewayReady(all.guilds, {keepRestoredMembers: false});
			ThreadGuilds.handleGatewayReady(all.guilds);
			Permission.handleGatewayReady();
		});
	});
	useEffect(() => () => {
		own.takeBack();
		server.takeBack();
		ModalCommands.popAll();
		ContextMenuCommands.close();
		MessageEdit.stopEditing(messageOf('own').channelId);
	}, []);
};
const messageOf = (name: string) => new Message(all.messages[name]);

const Row = observer(({name, isActive = true, linkUrl}: {name: string; isActive?: boolean; linkUrl?: string}) => {
	const [message] = useState(() => messageOf(name));
	const channel = Channels.getChannel(message.channelId)!;
	const remove = (bypass?: boolean) => requestDeleteMessage(message, i18n, bypass);
	const open = (event: any) => ContextMenuCommands.openFromEvent(event, ({onClose}: any) => (
		<MessageContextMenu message={message} sourceChannel={channel} onClose={onClose} onDelete={remove} linkUrl={linkUrl} />
	));
	const reply = MessageReply.getReplyingMessage(channel.id);
	return (
		<div role="article" data-flx-action-bar="" data-flx-action-bar-active={isActive ? '' : undefined} id={`row-${name}`} tabIndex={0} data-channel-id={channel.id} data-message-id={message.id} onContextMenu={open} style={{position: 'relative', height: 60, margin: '30px 0'}}>
			<p style={{userSelect: 'text'}}>{message.content}</p>
			<MessageActionBar message={message} sourceChannel={channel} isActive={isActive} handleDelete={remove} onPopoutToggle={(is) => log('popout', is)} />
			<i>{MessageEdit.getEditingMessageId(channel.id) === message.id && 'edited'} {reply?.messageId === message.id && `answered ${reply.mentioning}`}</i>
		</div>
	);
});
const Page = ({children, prepare, undo}: any) => {
	useStores();
	useState(() => runInAction(() => prepare?.()));
	useEffect(() => () => runInAction(() => undo?.()), []);
	return <><SVGMasks />{children}<Popouts /><ContextMenu /><Toasts /><ModalStack /></>;
};
const rows = (name: string, list: Array<string>, more?: any) => scene(`actions/${name}`, () => <Page {...more}>{list.map((one) => <Row key={one} name={one} linkUrl={more?.linkUrl} />)}</Page>);
const set = (name: string, value: unknown) => ({prepare: () => { (Accessibility as any)[name] = value; }, undo: () => { (Accessibility as any)[name] = !value; }});

rows('bar', ['own', 'other', 'pinned', 'files', 'quiet', 'group']);
rows('bar-unsent', ['sending', 'failed']);
rows('bar-shift', ['own', 'other', 'pinned', 'quiet']);
rows('bar-hover', ['own', 'other']);
rows('bar-keys', ['other', 'own']);
rows('bar-more', ['other', 'own']);
rows('bar-only-more', ['own', 'other'], set('showMessageActionBarOnlyMoreButton', true));
rows('bar-no-quick', ['own', 'other'], set('showMessageActionBarQuickReactions', false));
rows('bar-picker', ['other']);
rows('bar-commands', ['own', 'other', 'pinned']);
rows('menu-own', ['own']);
rows('menu-other', ['other']);
rows('menu-quiet', ['quiet', 'group']);
rows('menu-files', ['files', 'link'], {linkUrl: 'https://example.com/a.png'});
rows('menu-unsent', ['failed', 'sending']);
rows('menu-shortcuts', ['other', 'own'], set('showContextMenuShortcuts', true));
rows('menu-developer', ['other', 'own'], {prepare: () => { UserSettings.developerMode = true; }, undo: () => { UserSettings.developerMode = false; }});
rows('menu-reactions', ['other']);
rows('menu-selection', ['own', 'other']);
rows('menu-commands', ['own', 'other']);
rows('delete', ['own', 'long']);
rows('pin', ['pinned', 'files']);
// The real rows, whose menu knows the link under the mouse.
scene('actions/in-list', () => (
	<Page prepare={() => { realBar.isWanted = true; }} undo={() => { realBar.isWanted = false; }}>
		{['own', 'other', 'quiet'].map((name) => {
			const message = messageOf(name);
			return <ChannelMessage key={name} channel={Channels.getChannel(message.channelId)!} message={message} />;
		})}
	</Page>
));
