// SPDX-License-Identifier: AGPL-3.0-or-later
// Messages of gallery/texts/messages.json in the real stores; crates/gallery/src/messages.rs shows the same.
import RuntimeConfig from '@app/features/app/state/RuntimeConfig';
import {BlockedMessageGroups} from '@app/features/channel/components/BlockedMessageGroups';
import {Message as ChannelMessage} from '@app/features/channel/components/ChannelMessage';
import {MessageGroup} from '@app/features/channel/components/MessageGroup';
import Channels from '@app/features/channel/state/Channels';
import Guilds from '@app/features/guild/state/Guilds';
import GuildMembers from '@app/features/member/state/GuildMembers';
import MessageEdit from '@app/features/messaging/state/MessageEdit';
import MessageReferences from '@app/features/messaging/state/MessageReferences';
import {Message} from '@app/features/messaging/models/MessagingMessage';
import {createChannelStream, isNewMessageGroup} from '@app/features/messaging/utils/MessageGroupingUtils';
import SessionManager from '@app/features/platform/state/AuthSession';
import Relationships from '@app/features/relationship/state/Relationships';
import {SVGMasks} from '@app/features/ui/components/SVGMasks';
import KeyboardMode from '@app/features/ui/state/KeyboardMode';
import UserSettings from '@app/features/user/state/UserSettings';
import Users from '@app/features/user/state/Users';
import {runInAction} from 'mobx';
import {useEffect, useState} from 'react';
import data from '../../texts/messages.json';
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
// Stays: what is computed from it is still watched while a scene goes.
const signedIn = answers([
	[SessionManager, 'userId', all.me.id],
	[SessionManager, 'currentAccountKey', 'me'],
	[Users, 'currentUserId', all.me.id],
]);
let ready = false;
/** The stores as after signing in. */
const useStores = () => {
	own.put();
	signedIn.put();
	useEffect(() => own.takeBack, []);
	if (ready) return;
	ready = true;
	runInAction(() => {
		Users.handleGatewayReady('me', all.me, {keepRestoredUsers: false});
		Users.cacheUsers(all.users);
		Guilds.handleGatewayReady({guilds: [all.guild]} as any);
		Channels.handleGatewayReady({channels: [...all.guild.channels, all.group]} as any);
		GuildMembers.handleGatewayReady([all.guild], {keepRestoredMembers: false});
		Relationships.loadRelationships(all.relationships);
		MessageReferences.handleMessagesFetchSuccess(Object.values(all.messages).flat() as any);
	});
};
const messages = (name: string): Array<Message> => all.messages[name].map((message: any) => new Message(message));
const channelOf = (message: Message) => Channels.getChannel(message.channelId)!;

const Rows = ({name, compact}: {name: string; compact?: boolean}) => {
	const groups: Array<Array<Message>> = [];
	let last: Message | undefined;
	for (const message of messages(name)) {
		if (isNewMessageGroup(undefined, last, message)) groups.push([]);
		groups.at(-1)!.push(message);
		last = message;
	}
	return (
		<>
			<SVGMasks />
			{groups.map((group) => <MessageGroup key={group[0].id} messages={group} channel={channelOf(group[0])} messageDisplayCompact={compact ?? false} />)}
		</>
	);
};
const row = (name: string, list: string, compact?: boolean) =>
	scene(name, () => {
		useStores();
		return <Rows name={list} compact={compact} />;
	});
row('messages/cosy', 'user');
row('messages/compact', 'user', true);
row('messages/system', 'system');
row('messages/group', 'group');
row('messages/unknown', 'unknown');
row('messages/unknown-compact', 'unknown', true);
row('messages/client-system', 'client');
row('messages/states', 'states');
row('messages/states-compact', 'states', true);
row('messages/hover', 'user');
row('messages/keyboard', 'user');
scene('messages/system-compact', () => {
	useStores();
	useState(() => runInAction(() => { UserSettings.messageDisplayCompact = true; }));
	useEffect(() => () => runInAction(() => { UserSettings.messageDisplayCompact = false; }), []);
	return <><Rows name="system" compact /><Rows name="group" compact /></>;
});
scene('messages/marked', () => {
	useStores();
	const [first, second, , , mine] = messages('user');
	const one = (key: string, more: any, message = first) => <ChannelMessage key={key} channel={channelOf(message)} message={message} {...more} />;
	const overrides = {usernameColor: 'rebeccapurple', displayName: 'Somebody', iconRole: null};
	return (
		<>
			<SVGMasks />
			{one('replying', {behaviorOverrides: {isReplying: true}})}
			{one('highlight', {behaviorOverrides: {isHighlight: true}})}
			{one('jump', {isJumpTarget: true, idPrefix: 'mine', removeTopSpacing: true})}
			{one('settings', {previewContext: 'SETTINGS', previewOverrides: overrides})}
			{one('settings-compact', {previewContext: 'SETTINGS', previewOverrides: overrides, compact: true, behaviorOverrides: {messageGroupSpacing: 7}})}
			{one('list', {previewContext: 'LIST_POPOUT', onHeadingActivate: () => log('heading'), suppressMessageActions: true})}
			{one('menu', {behaviorOverrides: {disableContextMenuTracking: true, contextMenuOpen: true}})}
			{one('unknown', {behaviorOverrides: {forceUnknownMessageType: true}}, mine)}
			{one('grouped', {shouldGroup: true, prevMessage: first, isJumpTarget: true}, second)}
		</>
	);
});
scene('messages/editing', () => {
	useStores();
	const list = messages('user');
	const [compact, setCompact] = useState(false);
	useState(() => MessageEdit.startEditing(list[4].channelId, list[4].id, 'x'));
	return (
		<>
			<SVGMasks />
			<ChannelMessage channel={channelOf(list[4])} message={list[4]} compact={compact} onEdit={(node) => log('edit', node.dataset.messageId)} />
			<button type="button" id="compact" onClick={() => setCompact((c) => !c)}>compact</button>
		</>
	);
});
scene('messages/blocked', () => {
	useStores();
	const [shown, setShown] = useState(false);
	const [compact, setCompact] = useState(false);
	const list = messages('blocked');
	const items = list.map((message) => ({type: 'MESSAGE' as const, content: message, groupId: list[0].id}));
	return (
		<>
			<SVGMasks />
			{(['blocked', 'spammer'] as const).map((variant) => (
				<BlockedMessageGroups key={variant} channel={channelOf(list[0])} messageGroups={items} revealed={shown} compact={compact} messageGroupSpacing={16} variant={variant} hasUnread={variant === 'spammer'} onReveal={(id) => { log('reveal', id); setShown(id !== null); }} />
			))}
			<button type="button" id="compact" onClick={() => setCompact((c) => !c)}>compact</button>
		</>
	);
});

// Many made-up lists, the same on both sides, and what the grouping makes of them.
const random = (seed: number) => () => {
	seed = (seed + 0x6d2b79f5) | 0;
	let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
	t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
	return (t ^ (t >>> 14)) >>> 0;
};
const TYPES = [0, 0, 0, 0, 0, 0, 19, 7, 6, 3, 99, 18, 1, 46];
const GAPS = [1, 50, 419, 420, 421, 900, 40000, 90000];
const describe = (item: any, pad = ''): string => {
	const marks = ['groupId', 'key', 'flashKey', 'jumpTarget', 'hasUnread', 'unreadId', 'contentKey', 'showUnreadDividerBefore'].map((k) => (item[k] ? `${k}=${item[k]}` : '')).filter(Boolean).join(' ');
	const own = Array.isArray(item.content) ? `[\n${item.content.map((i: any) => describe(i, pad + '  ')).join('')}${pad}]` : typeof item.content === 'string' ? item.content : item.content.id;
	return `${pad}${item.type} ${own} ${marks}\n`;
};
scene('messages/grouping', () => {
	useStores();
	const lists = [];
	for (let n = 0; n < 400; n++) {
		const next = random(n * 7919 + 1), pick = <T,>(list: Array<T>): T => list[next() % list.length];
		const people = [all.me, ...all.users, {...all.users[0], id: '1000000000000000077', username: 'spam', flags: 64}];
		let time = 1772366400000 + (next() % 86400) * 1000;
		const made: Array<Message> = [];
		let author = pick(people);
		for (let i = 0, count = 1 + (next() % 24); i < count; i++) {
			time += pick(GAPS) * 1000;
			if (next() % 3 === 0) author = pick(people);
			const webhook = next() % 9 === 0;
			made.push(new Message({
				id: String((BigInt(time - 1420070400000) << 22n) + BigInt(i)), channel_id: all.guild.channels[0].id, author: webhook ? {...author, username: pick(['x', 'y'])} : author, type: pick(TYPES),
				flags: next() % 6 === 0 ? 4096 : next() % 15 === 0 ? 2 : 0, webhook_id: webhook ? '7' : undefined, mention_everyone: next() % 8 === 0, mentions: next() % 8 === 0 ? [all.me] : [], content: 'x',
				timestamp: new Date(time).toISOString(), pinned: false, tts: false, mention_roles: [], embeds: [], attachments: [], stickers: [], reactions: [],
			} as any, {skipUserCache: true}));
		}
		const some = () => (next() % 3 === 0 ? pick(made).id : null);
		const list = {forEach: (run: any) => { for (const m of made) if (run(m) === false) break; }, jumpDestinationId: some(), jumpHighlight: next() % 2 === 0, jumpTicket: 1 + (next() % 5)};
		const stream = createChannelStream({channel: channelOf(made[0]), messages: list as any, oldestUnreadMessageId: some(), treatSpam: next() % 2 === 0, hideBlocked: next() % 3 === 0});
		lists.push(<pre key={n}>{`${n}\n${stream.map((item) => describe(item)).join('')}`}</pre>);
	}
	return <div style={{height: 200, overflow: 'hidden'}}>{lists}</div>;
});
