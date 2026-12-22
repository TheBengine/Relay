// SPDX-License-Identifier: AGPL-3.0-or-later
//
// The mark beside a message's time when Relay did not protect it the usual
// way: an older message stored without end-to-end encryption, one in a
// community that runs without it, one recovered from the encrypted backup,
// or one this device cannot decrypt. Encrypted messages, the normal case,
// show nothing, as in the classic window.

import type {Message} from '@app/features/messaging/models/MessagingMessage';
import {Tooltip} from '@app/features/ui/tooltip/Tooltip';
import {msg} from '@lingui/core/macro';
import {useLingui} from '@lingui/react/macro';
import {ClockCounterClockwiseIcon, LockSimpleOpenIcon, WarningCircleIcon} from '@phosphor-icons/react';
import {observer} from 'mobx-react-lite';
import styles from './RelayMessaging.module.css';
import {type RelayMessageMark, RelayMessaging} from './RelayMessaging';

const OPEN_DESCRIPTOR = msg({
	message: 'Not end-to-end encrypted. This community runs without end-to-end encryption. The server host can read this message.',
	comment: 'Tooltip on the open-lock mark beside a message in a community without end-to-end encryption.',
});
const LEGACY_DESCRIPTOR = msg({
	message: 'Legacy message · Not end-to-end encrypted. This older message was stored without end-to-end encryption. The server could read its content.',
	comment: 'Tooltip on the open-lock mark beside an older message stored before end-to-end encryption.',
});
const RECOVERED_DESCRIPTOR = msg({
	message: 'Recovered from your encrypted backup.',
	comment: 'Tooltip on the mark beside a message this device read with a key from the encrypted backup.',
});
const UNAVAILABLE_DESCRIPTOR = msg({
	message: 'Cannot decrypt this message: {reason}',
	comment: 'Tooltip on the warning mark beside a message this device cannot decrypt. Preserve {reason}; Relay inserts it.',
});

export const RelayProtectionMark = observer(function RelayProtectionMark({message}: {message: Message}) {
	const {i18n} = useLingui();
	const mark = (message as Message & {relay?: RelayMessageMark}).relay;
	if (!mark || mark.protection === 'protected') return null;
	let text: string;
	let icon: React.ReactElement;
	switch (mark.protection) {
		case 'legacy': {
			const open = message.guildId != null && RelayMessaging.protections.get(message.guildId)?.level === 'open';
			text = i18n._(open ? OPEN_DESCRIPTOR : LEGACY_DESCRIPTOR);
			icon = <LockSimpleOpenIcon weight="bold" className={styles.markIcon} aria-hidden="true" />;
			break;
		}
		case 'recovered':
			text = i18n._(RECOVERED_DESCRIPTOR);
			icon = <ClockCounterClockwiseIcon weight="bold" className={styles.markIcon} aria-hidden="true" />;
			break;
		default:
			text = i18n._(UNAVAILABLE_DESCRIPTOR, {reason: mark.reason ?? ''});
			icon = <WarningCircleIcon weight="bold" className={styles.markDanger} aria-hidden="true" />;
	}
	return (
		<Tooltip text={text} maxWidth="xl">
			<span className={styles.mark} role="img" aria-label={text} data-flx="relay.messaging.protection-mark">
				{icon}
			</span>
		</Tooltip>
	);
});

export const RelayUnavailableBody = observer(function RelayUnavailableBody({
	message,
	inline = false,
}: {
	message: Message;
	inline?: boolean;
}) {
	const {i18n} = useLingui();
	const mark = (message as Message & {relay?: RelayMessageMark}).relay;
	if (mark?.protection !== 'unavailable' || message.content.length > 0) return null;
	const text = i18n._(UNAVAILABLE_DESCRIPTOR, {reason: mark.reason ?? ''});
	const Tag = inline ? 'span' : 'div';
	return (
		<Tag className={styles.unavailableBody} data-flx="relay.messaging.unavailable-body">
			{text}
		</Tag>
	);
});
