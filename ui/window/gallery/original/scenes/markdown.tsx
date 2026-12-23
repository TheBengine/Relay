// SPDX-License-Identifier: AGPL-3.0-or-later
import RuntimeConfig from '@app/features/app/state/RuntimeConfig';
import Channels from '@app/features/channel/state/Channels';
import Emoji from '@app/features/emoji/state/Emoji';
import Guilds from '@app/features/guild/state/Guilds';
import {SafeMarkdown} from '@app/features/messaging/components/markdown';
import {initializeEmojiParser} from '@app/features/messaging/utils/markdown/EmojiProviderSetup';
import {loadMarkdownParserWasm} from '@app/features/messaging/utils/markdown/parser/MarkdownParserWasm';
import {SpoilerSyncProvider} from '@app/features/messaging/utils/SpoilerUtils';
import styles from '@app/features/theme/styles/Markup.module.css';
import TrustedDomain from '@app/features/trusted_domain/state/TrustedDomain';
import Users from '@app/features/user/state/Users';
import texts from '../../texts/markdown.json';
import {scene} from '../scene';

await loadMarkdownParserWasm();
initializeEmojiParser();
const sheet = document.createElement('link'); sheet.rel = 'stylesheet'; sheet.href = '/assets/katex/katex.css'; document.head.append(sheet);

// What the Rust side answers in crates/gallery/src/markdown.rs.
const answer = (store: object, name: string, value: (...asked: Array<any>) => unknown) =>
	Object.defineProperty(store, name, {configurable: true, writable: true, value});
const guild = '5000000000000000001';
const channel = (id: string, type: number, name: string) => ({id, type, name, guildId: guild, isPrivate: () => false, isThread: () => false, isThreadOnly: () => false, permissionOverwrites: {}});
const channels: Record<string, unknown> = {'3000000000000000001': channel('3000000000000000001', 0, 'general'), '3000000000000000002': channel('3000000000000000002', 4, 'Rooms')};
const user = {id: '1000000000000000001', username: 'alex', displayName: 'Alex', globalName: 'Alex', bot: false};
const role = (id: string, name: string, color: number) => ({id, name, color});
const roles = {'2000000000000000001': role('2000000000000000001', 'Red', 0xc0392b), '2000000000000000002': role('2000000000000000002', 'Grey', 0)};
const at = location.origin;
const runtime = {
	staticCdnEndpoint: `${at}/static/`, mediaEndpoint: `${at}/media`, webAppEndpoint: at, apiEndpoint: `${at}/api`, apiPublicEndpoint: `${at}/api`,
	inviteEndpoint: `${at}/invite`, giftEndpoint: `${at}/gift`, marketingEndpoint: at, features: {}, community: {}, services: {}, appPublic: {branding: {product_name: 'Fluxer'}}, registration: {}, sso: null, limits: null, guildBadges: [],
};
answer(RuntimeConfig, 'getSnapshotOrNull', () => runtime);
answer(RuntimeConfig, 'readableSnapshot', () => runtime);
answer(TrustedDomain, 'isTrustedDomain', () => false);
answer(Users, 'getUser', (id) => (id === user.id ? user : undefined));
answer(Channels, 'getChannel', (id) => channels[id]);
answer(Guilds, 'getGuild', (id) => (id === guild ? {id, name: 'Home', icon: null, roles} : undefined));
answer(Emoji, 'getEmojiById', (id) => ({'123456789012345678': {id, guildId: guild, name: 'party', animated: false}, '223456789012345678': {id, guildId: guild, name: 'dance', animated: true}})[id as string]);

for (const [name, {context, still, texts: list, ...more}] of Object.entries(texts as Record<string, any>)) {
	scene(name, () => {
		const rows = list.map((text: string, i: number) => (
			<div key={i} className={styles.markup}>
				<SafeMarkdown content={text} options={{context, disableInteractions: still, disableEmojiInfoCard: more.noCard, guildId: guild}} />
			</div>
		));
		return more.sync ? <SpoilerSyncProvider>{rows}</SpoilerSyncProvider> : <>{rows}</>;
	});
}
