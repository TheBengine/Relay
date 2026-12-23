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
import {type ReactElement, useState} from 'react';
import './markdown';
import texts from '../../texts/pickers.json';
import {log, scene} from '../scene';

const answer = (store: object, name: string, value: unknown) => Object.defineProperty(store, name, {configurable: true, writable: true, value});
const guilds = texts.guilds as Array<any>;
const others = Guilds.getGuild.bind(Guilds);
let filled = false;
const fill = () => {
	if (filled) return;
	filled = true;
	const known = new Map(guilds.map((guild) => [guild.id, new Guild({...guild, ...guild.properties})]));
	answer(Guilds, 'getGuild', (id: string) => known.get(id) ?? others(id));
	answer(Guilds, 'getGuilds', () => [...known.values()]);
	answer(RuntimeConfig, 'gifEnabled', true);
	Object.assign(RuntimeConfig.getSnapshotOrNull() as any, {
		gifEnabled: true, appPublic: {branding: {}}, features: {self_hosted: true},
		limits: {version: 2, traitDefinitions: [], rules: [{id: 'relay', limits: {feature_global_expressions: 1}}]},
	});
	delete (Emoji as any).getEmojiById;
	GuildList.guilds = [...known.values()];
	Emoji.handleGatewayReady({guilds});
	Sticker.handleGatewayReady(guilds);
};

/** A button in the corner that opens a popout, as the buttons beside the text field do. */
const Page = ({children}: {children: (onClose: () => void) => ReactElement}) => {
	fill();
	return (
		<div style={{width: 1000, height: 760, position: 'relative'}}>
			<Popout position="top-end" animationType="none" offsetCrossAxis={16} disableBackdrop render={({onClose}: any) => children(onClose)}>
				<button id="open" type="button" style={{position: 'absolute', right: 40, bottom: 10}}>Open</button>
			</Popout>
			<Popouts />
			<ContextMenu />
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
