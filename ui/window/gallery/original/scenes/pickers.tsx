// SPDX-License-Identifier: AGPL-3.0-or-later
import RuntimeConfig from '@app/features/app/state/RuntimeConfig';
import Emoji from '@app/features/emoji/state/Emoji';
import Sticker from '@app/features/emoji/state/EmojiSticker';
import ExpressionPicker from '@app/features/emoji/state/ExpressionPicker';
import {EmojiPickerPopout} from '@app/features/emoji/components/popouts/EmojiPickerPopout';
import {ExpressionPickerPopout} from '@app/features/expressions/components/popouts/ExpressionPickerPopout';
import {Guild} from '@app/features/guild/models/Guild';
import GuildList from '@app/features/guild/state/GuildList';
import Guilds from '@app/features/guild/state/Guilds';
import {ContextMenu} from '@app/features/ui/action_menu/ContextMenu';
import {Popout} from '@app/features/ui/popover/PopoverPopout';
import {Popouts} from '@app/features/ui/popover/PopoverPopouts';
import {ExpressionInfoCard} from '@app/features/expressions/components/ExpressionInfoCard';
import {ExpressionHoverTooltipContent} from '@app/features/expressions/components/ExpressionHoverTooltipContent';
import {ExpressionInfoPopout} from '@app/features/expressions/components/ExpressionInfoPopout';
import {AddGuildStickerModal} from '@app/features/expressions/components/modals/AddGuildStickerModal';
import {AddFavoriteMemeModal} from '@app/features/expressions/components/modals/AddFavoriteMemeModal';
import {EmojiListHeader, EmojiListItem} from '@app/features/emoji/components/emojis/EmojiListItem';
import {StickerGridItem} from '@app/features/emoji/components/stickers/StickerGridItem';
import FavoriteGif from '@app/features/expressions/state/FavoriteGif';
import FavoriteMemes from '@app/features/expressions/state/FavoriteMemes';
import {http} from '@app/features/platform/transport/RestTransport';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {modal} from '@app/features/ui/commands/ModalCommands';
import {type ReactElement, useEffect, useState} from 'react';
import texts from '../../texts/pickers.json';
import picture from '../../texts/sticker.json';
import saved from '../../texts/saved.json';
import {Page as Windows} from './dialogs';
import {answers, log, scene} from '../scene';

const guilds = texts.guilds as Array<any>;
const at = location.origin;
const runtime = {
	staticCdnEndpoint: `${at}/static`, mediaEndpoint: `${at}/media`, webAppEndpoint: at, apiEndpoint: `${at}/api`, apiPublicEndpoint: `${at}/api`,
	inviteEndpoint: `${at}/invite`, giftEndpoint: `${at}/gift`, marketingEndpoint: at, services: {gif_enabled: true}, registration: {}, sso: null, guildBadges: [],
	features: {self_hosted: true, discovery_enabled: true}, community: {singleCommunity: false, directMessagesDisabled: true},
	gifEnabled: true, gifProvider: 'giphy', gifProviderDisplayName: 'GIPHY', gifAttributionRequired: true, appPublic: {branding: {product_name: 'Relay', icon_url: null, symbol_url: null}, legal: {}},
	limits: {version: 2, traitDefinitions: [], rules: [{id: 'relay', limits: {feature_global_expressions: 1}}]},
};
const own = answers([
	[RuntimeConfig, 'getSnapshotOrNull', () => runtime],
	[RuntimeConfig, 'readableSnapshot', () => runtime],
	[RuntimeConfig, 'gifEnabled', true],
	[RuntimeConfig, 'localInstanceDomain', 'here'],
]);
const known = new Map<string, Guild>();
const others = Guilds.getGuild.bind(Guilds);
const places = answers([
	[Guilds, 'getGuild', (id: string) => known.get(id) ?? others(id)],
	[Guilds, 'getGuilds', () => [...known.values()]],
]);
const fill = () => {
	own.put();
	useEffect(() => () => (places.takeBack(), own.takeBack()), []);
	if (known.size === 0) for (const guild of guilds) known.set(guild.id, new Guild({...guild, ...guild.properties}));
	places.put();
	useState(() => {
		GuildList.guilds = [...known.values()];
		Emoji.handleGatewayReady({guilds});
		Sticker.handleGatewayReady(guilds);
		http.configure({baseUrl: `${at}/api`, apiVersion: 1});
	});
};
const refill = () => {
	const all = JSON.parse(JSON.stringify(saved).replaceAll('"@/', `"${location.origin}/`));
	FavoriteMemes.loadFavoriteMemes(all.memes);
	FavoriteGif.replaceAll(all.favoriteGifs);
};

/** A button in the corner that opens a popout, as the buttons beside the text field do. */
const Page = ({children}: {children: (onClose: () => void) => ReactElement}) => {
	fill();
	useState(refill);
	return (
		<div style={{width: 1000, height: 760, position: 'relative'}}>
			<Popout position="top-end" animationType="none" offsetCrossAxis={16} disableBackdrop render={({onClose}: any) => children(onClose)}>
				<button id="open" type="button" style={{position: 'absolute', right: 40, bottom: 10}}>Open</button>
			</Popout>
			<Popouts />
			<ContextMenu />
			<Windows all={{}} />
		</div>
	);
};
const picked = (emoji: any, shift?: boolean) => log(`${emoji.name} ${Boolean(shift)}`);
const all = (tab: any) => () => {
	useState(() => {
		ExpressionPicker.open('3000000000000000009', tab);
		ExpressionPicker.close();
	});
	return <Page>
		{(onClose) => <ExpressionPickerPopout channelId="3000000000000000009" onEmojiSelect={picked} onClose={onClose} />}
	</Page>;
};
scene('pickers/emojis', all('emojis'));
scene('pickers/emojis-search', all('emojis'));
scene('pickers/emojis-size', all('emojis'));
scene('pickers/emojis-only', () => <Page>{(onClose) => <EmojiPickerPopout channelId={null} usageHistory="reaction" handleSelect={picked} onClose={onClose} />}</Page>);
scene('pickers/role-icon', () => <Page>{(onClose) => <EmojiPickerPopout channelId={null} roleIconGuildId="5000000000000000001" handleSelect={picked} onClose={onClose} />}</Page>);
for (const tab of ['stickers', 'memes', 'gifs']) for (const more of ['', '-search', '-keys', '-change']) if (tab + more !== 'stickers-change') scene(`pickers/${tab}${more}`, all(tab));
const about = (id: string, card: object, name: string) => {
	const previewUrl = `${location.origin}/media/stickers/7`;
	return (
		<ExpressionInfoPopout key={id}
			renderTooltip={() => <ExpressionHoverTooltipContent displayName={name} previewUrl={previewUrl} />}
			renderCard={({onClose}) => <ExpressionInfoCard {...(card as any)} displayName={name} previewUrl={previewUrl} onClose={onClose} />}
		><button type="button" id={id} style={{marginRight: 20}}>{id}</button></ExpressionInfoPopout>
	);
};
scene('pickers/info', () => {
	fill();
	return <div style={{paddingTop: 100}}>
		{about('plain', {kind: 'default_emoji'}, ':tada:')}
		{about('own', {kind: 'emoji', expressionId: '1600000000000000001', guildId: '5000000000000000001'}, ':blob:')}
		{about('open', {kind: 'sticker', expressionId: '7990000000000000001', guildId: null}, 'Open one')}
		{about('closed', {kind: 'emoji', expressionId: '1990000000000000001', guildId: null}, ':closed:')}
		{about('gone', {kind: 'sticker', expressionId: '7990000000000000009', guildId: null}, 'Gone one')}
		<Popouts />
		<Windows all={{}} />
	</div>;
});
scene('pickers/save-media', () => {
	fill();
	useState(refill);
	return <Windows all={{save: () => ModalCommands.push(modal(() => <AddFavoriteMemeModal channelId="3000000000000000001" messageId="9000000000000000001" attachmentId="8100000000000000001" defaultName="cat" defaultAltText="A cat" />))}} />;
});

const ada = {id: '1000000000000000002', username: 'ada', discriminator: '0001', global_name: 'Ada', avatar: null, avatar_color: null, flags: 0};
const community = (emojis: boolean) => () => {
	fill();
	const guild = guilds[0];
	const added = (all: Array<any>, count: number) => all.slice(0, count).map((one, n) => (n === 1 ? one : {...one, user: ada}));
	const of = (layout: 'list' | 'grid', canModify: boolean, count: number) => added(guild.emojis, count).map((emoji) => (
		<EmojiListItem key={emoji.id} guildId={guild.id} emoji={emoji} layout={layout} canModify={canModify}
			onRename={(id, name) => log(`rename ${id} ${name}`)} onRemove={(id) => log(`remove ${id}`)} />
	));
	const grid = (columns: number) => ({display: 'grid', gridTemplateColumns: `repeat(${columns}, 1fr)`, gap: 8});
	return <div style={{width: 800, padding: 20}}>
		{emojis ? <>
			<EmojiListHeader />
			{of('list', true, 3)}
			{of('list', false, 2)}
			<div style={grid(6)}>{of('grid', true, 3)}{of('grid', false, 2)}</div>
		</> : <div style={grid(4)}>
			{added(guild.stickers, 3).map((sticker, n) => <StickerGridItem key={sticker.id} guildId={guild.id} sticker={sticker} canModify={n < 2} onUpdate={() => log('update')} />)}
		</div>}
		<Popouts />
		<ContextMenu />
		<Windows all={{}} />
	</div>;
};
for (const more of ['', '-rename']) scene(`pickers/community-emojis${more}`, community(true));
for (const more of ['', '-edit']) scene(`pickers/community-stickers${more}`, community(false));
const files = {
	small: () => new File([Uint8Array.from(atob(picture.png), (c) => c.charCodeAt(0))], 'my cat!.png', {type: 'image/png'}),
	large: () => new File([`<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9">${' '.repeat(6_000_000)}</svg>`], 'large.svg', {type: 'image/svg+xml'}),
};
scene('pickers/add-sticker', () => {
	fill();
	const open = (make: () => File) => () => {
		const file = make();
		ModalCommands.push(modal(() => <AddGuildStickerModal guildId="5000000000000000001" file={file} onSuccess={() => log('added')} />));
	};
	return <Windows all={{small: open(files.small), large: open(files.large)}} />;
});
