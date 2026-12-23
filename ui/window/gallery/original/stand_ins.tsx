// SPDX-License-Identifier: AGPL-3.0-or-later
// What other areas draw in a message, as crates/gallery/src/messages.rs fills their slots.
import {MessageActionBar as RealMessageActionBar} from '@app/features/channel/components/MessageActionBar';
import {useMessageViewContext} from '@app/features/channel/components/MessageViewContext';
import {MenuGroup} from '@app/features/ui/action_menu/MenuGroup';
import {MenuItem} from '@app/features/ui/action_menu/MenuItem';
import {log} from './scene';

const yes = (value: unknown) => (value ? 'true' : undefined);
/** `actions/in-list` has the real bar in the real rows. */
export const realBar = {isWanted: false};
export const MessageActionBar = (given: any) => (realBar.isWanted ? <RealMessageActionBar {...given} /> : <ActionBarBox {...given} />);
const ActionBarBox = ({message, isActive, onPopoutToggle, handleDelete}: any) => (
	<button type="button" data-part="action-bar" data-message={message.id} data-active={yes(isActive)} onClick={() => (onPopoutToggle(true), handleDelete === undefined && log('no delete'))}>
		{'\u2026'}
	</button>
);
export const MessageAttachments = () => {
	const {message, isHovering, messageDisplayCompact, previewContext, suppressMessageActions} = useMessageViewContext();
	return (
		<div data-part="attachments" data-count={message.attachments.length} data-preview={yes(previewContext)} data-suppress={yes(suppressMessageActions)} />
	);
};
export const PreloadableUserPopout = ({user, isWebhook, webhookId, guildId, channelId, message, onPopoutOpen, children}: any) => (
	<span data-part="popout" data-user={user.id} data-webhook={isWebhook ? webhookId : undefined} data-guild={guildId} data-channel={channelId} data-message={message?.id} onClick={() => onPopoutOpen?.()} style={{display: 'contents'}}>
		{children}
	</span>
);
export const EditingMessageInput = ({message, onSubmit, onCancel}: any) => (
	<span data-part="editing" data-message={message.id}>
		<button type="button" onClick={() => onSubmit(' changed \n> ')}>submit</button>
		<button type="button" onClick={onCancel}>cancel</button>
	</span>
);
export const MessageReactions = ({message}: any) => <div data-part="reactions" data-message={message.id} />;
export const Poll = ({message}: any) => <div data-part="poll" data-message={message.id} />;
export const CrosspostPublishNudge = () => null;
const about = (what: string) => ({selectionText, onClose}: any) => <MenuGroup><MenuItem onClick={() => (log(what, selectionText), onClose())}>{what}</MenuItem></MenuGroup>;
export const WebSearchMenuItems = about('Search the web');
export const TranslateMenuItems = about('Translate');
export const openCreateThread = (channel: any, messageId?: string) => log('thread', channel.id, messageId);
export const openReportMessageModal = (message: any) => log('report', message.id);
