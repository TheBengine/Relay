// SPDX-License-Identifier: AGPL-3.0-or-later
import {ScrollFillerSkeleton} from '@app/features/app/components/skeleton/ScrollFillerSkeleton';
import {useMessageListPlaceholderSpecs} from '@app/features/app/components/skeleton/PlaceholderSpecs';
import {resolveBottommostFocusableMessageId, resolveTopmostFocusableMessageId} from '@app/features/channel/components/ChannelMessageFocusTarget';
import {NewMessagesBar} from '@app/features/channel/components/NewMessagesBar';
import {Message} from '@app/features/messaging/models/MessagingMessage';
import {buildMessagePlaintextCopyText} from '@app/features/messaging/utils/MessagePlaintextCopyUtils';
import {buildMessageSelectionCopyTextForRange} from '@app/features/messaging/utils/MessageSelectionCopyUtils';
import {useLingui} from '@lingui/react/macro';
import copying from '../../texts/copying.txt';
import {log, scene} from '../scene';
import {useMarkdownStores} from './markdown';

const made = new Function(copying)();
const told = (value: unknown) => <p>{JSON.stringify(value)}</p>;
const seeds = (part: number, count: number) => Array.from({length: count}, (_, i) => 1 + part * count + i);

for (const part of [0, 1, 2]) {
	scene(`list/copy-selection-${part}`, () => <>{seeds(part, 700).map((seed) => {
		const {root, range, plaintexts} = made.page(seed);
		const getMessagePlaintext = plaintexts ? (id: string) => plaintexts[id] ?? null : undefined;
		return <div key={seed}>{seed}{told(buildMessageSelectionCopyTextForRange({rootElement: root, selectionRange: range, getMessagePlaintext}))}</div>;
	})}</>);
	scene(`list/copy-message-${part}`, () => {
		useMarkdownStores();
		const {i18n} = useLingui();
		return <>{seeds(part, 500).map((seed) => <div key={seed}>{seed}{told(buildMessagePlaintextCopyText(new Message(made.message(seed)), i18n))}</div>)}</>;
	});
}
scene('list/focus-target', () => <>{seeds(0, 800).map((seed) => {
	const {candidates, top, bottom} = made.places(seed);
	return <div key={seed}>{seed}{told([resolveBottommostFocusableMessageId(candidates, top, bottom), resolveTopmostFocusableMessageId(candidates, top, bottom)])}</div>;
})}</>);

const Skeleton = ({id, compact, avatars, spacing}: {id: string; compact: boolean; avatars: boolean; spacing: number}) =>
	<ScrollFillerSkeleton {...useMessageListPlaceholderSpecs({channelId: id, compact, compactAvatarsVisible: avatars, groupSpacing: spacing})} />;
scene('list/skeleton', () => <><Skeleton id="3000000000000000001" compact={false} avatars={false} spacing={16} /><Skeleton id="1467000000000000123" compact={false} avatars={false} spacing={0} /></>);
scene('list/skeleton-compact', () => <><Skeleton id="3000000000000000001" compact avatars={false} spacing={0} /><Skeleton id="42" compact avatars spacing={4} /></>);
const at = Date.UTC(2026, 1, 1, 10, 42);
const bar = (count: number, estimated: boolean) => <NewMessagesBar unreadCount={count} oldestUnreadMessageTimestamp={at} isEstimated={estimated} onJumpToOldestUnread={() => log('oldest')} onJumpToNewMessages={() => log('new')} />;
scene('list/new-messages-bar', () => <>{bar(12, true)}{bar(1234, true)}</>);
