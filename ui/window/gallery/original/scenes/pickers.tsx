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
import {AddFavoriteMemeModal} from '@app/features/expressions/components/modals/AddFavoriteMemeModal';
import FavoriteGif from '@app/features/expressions/state/FavoriteGif';
import FavoriteMemes from '@app/features/expressions/state/FavoriteMemes';
import {http} from '@app/features/platform/transport/RestTransport';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {modal} from '@app/features/ui/commands/ModalCommands';
import {type ReactElement, useState} from 'react';
import './markdown';
import texts from '../../texts/pickers.json';
import discovery from '../../texts/discovery.json';
import saved from '../../texts/saved.json';
import {Page as Windows} from './dialogs';
import {log, scene} from '../scene';

const answer = (store: object, name: string, value: unknown) => Object.defineProperty(store, name, {configurable: true, writable: true, value});
const guilds = texts.guilds as Array<any>;
const known = new Map(guilds.map((guild) => [guild.id, new Guild({...guild, ...guild.properties})]));
const others = Guilds.getGuild.bind(Guilds);
let filled = false;
const fill = () => {
	if (filled) return;
	filled = true;
	answer(Guilds, 'getGuild', (id: string) => known.get(id) ?? others(id));
	answer(Guilds, 'getGuilds', () => [...known.values()]);
	answer(RuntimeConfig, 'gifEnabled', true);
	Object.assign(RuntimeConfig.getSnapshotOrNull() as any, {
		gifEnabled: true, appPublic: {branding: {productName: 'Relay', product_name: 'Relay'}}, features: {self_hosted: true, discovery_enabled: discovery.features.discovery_enabled}, community: {singleCommunity: false, directMessagesDisabled: true},
		gifProvider: 'giphy', gifProviderDisplayName: 'GIPHY', gifAttributionRequired: true,
		limits: {version: 2, traitDefinitions: [], rules: [{id: 'relay', limits: {feature_global_expressions: 1}}]},
	});
	delete (Emoji as any).getEmojiById;
	GuildList.guilds = [...known.values()];
	Emoji.handleGatewayReady({guilds});
	Sticker.handleGatewayReady(guilds);
	http.configure({baseUrl: `${location.origin}/api`, apiVersion: 1});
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
