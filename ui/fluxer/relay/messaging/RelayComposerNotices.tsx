// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Bars above the composer that only Relay has:
//   - why the last message is waiting (Relay holds a send back until
//     encryption is ready for this conversation; the message can be sent
//     again once it is), with a way to Encryption settings;
//   - in a community whose owner turned end-to-end encryption off, the
//     choice to keep encrypting or to accept, and afterwards a reminder.
// Wording is the classic window's (protection_ui.rs, conversation_readiness_ui.rs).

import type {Channel} from '@app/features/channel/models/Channel';
import {Button} from '@app/features/ui/button/Button';
import {RelayScreens} from '@app/relay/screens';
import {msg} from '@lingui/core/macro';
import {useLingui} from '@lingui/react/macro';
import {LockSimpleOpenIcon, ShieldWarningIcon, XIcon} from '@phosphor-icons/react';
import {observer} from 'mobx-react-lite';
import {useEffect} from 'react';
import styles from './RelayMessaging.module.css';
import {RelayMessaging} from './RelayMessaging';

const DECIDE_TITLE = msg({
	message: 'The owner turned off end-to-end encryption',
	comment: 'Heading of the bar above the composer when a community runs without end-to-end encryption and the reader has not decided.',
});
const DECIDE_TEXT = msg({
	message:
		'Your messages stay encrypted until you accept. If you accept, messages, files and calls in this community can be read by whoever runs the server.',
	comment: 'Text of the same bar.',
});
const KEEP = msg({message: 'Keep encryption', comment: 'Button: keep sending encrypted messages in this community.'});
const ACCEPT = msg({message: 'Accept and continue', comment: 'Button: send without end-to-end encryption in this community.'});
const DETAILS = msg({message: 'Details', comment: 'Button: open Encryption settings.'});
const OPEN_TITLE = msg({message: 'Not end-to-end encrypted', comment: 'Short reminder above the composer after the reader accepted.'});
const OPEN_TEXT = msg({
	message: 'Messages, files and calls here can be read by whoever runs the server.',
	comment: 'Text of the same reminder.',
});
const REVIEW = msg({message: 'Review', comment: 'Button: open Encryption settings to change the choice.'});
const ENCRYPTION = msg({message: 'Encryption settings', comment: 'Button on the bar that says why a message is waiting.'});
const DISMISS = msg({message: 'Dismiss', comment: 'Accessible name of the close button on a composer bar.'});

export const RelayComposerNotices = observer(function RelayComposerNotices({channel}: {channel: Channel}) {
	const {i18n} = useLingui();
	// A direct conversation is as open as the community it is in.
	const guildId = channel.guildId ?? RelayMessaging.direct.get(channel.id)?.guildId;
	useEffect(() => {
		if (channel.guildId) RelayMessaging.load(channel.guildId);
		else RelayMessaging.loadDirect(channel.id);
	}, [channel.guildId, channel.id]);
	const wait = RelayMessaging.waits.get(channel.id);
	const protection = guildId ? RelayMessaging.protections.get(guildId) : undefined;
	const openEncryption = () => void RelayScreens.openEncryption();
	const bars: Array<React.ReactElement> = [];
	if (wait) {
		bars.push(
			<div key="wait" className={styles.bar} role="status" data-flx="relay.messaging.send-wait">
				<ShieldWarningIcon weight="bold" className={styles.barIcon} aria-hidden="true" />
				<div className={styles.barBody}>
					<div className={styles.barTitle}>{wait.headline}</div>
					<div className={styles.barText}>{wait.next}</div>
				</div>
				<div className={styles.barActions}>
					<Button small variant="secondary" onClick={openEncryption}>
						{i18n._(ENCRYPTION)}
					</Button>
					<Button
						square
						small
						variant="ghost"
						icon={<XIcon weight="bold" />}
						aria-label={i18n._(DISMISS)}
						onClick={() => RelayMessaging.dismissWait(channel.id)}
					/>
				</div>
			</div>,
		);
	}
	if (guildId && protection?.standing === 'needs_decision' && !RelayMessaging.isKept(guildId, protection.revision)) {
		bars.push(
			<div key="decide" className={styles.bar} data-flx="relay.messaging.consent">
				<LockSimpleOpenIcon weight="bold" className={styles.barIcon} aria-hidden="true" />
				<div className={styles.barBody}>
					<div className={styles.barTitle}>{i18n._(DECIDE_TITLE)}</div>
					<div className={styles.barText}>{i18n._(DECIDE_TEXT)}</div>
				</div>
				<div className={styles.barActions}>
					<Button small onClick={() => RelayMessaging.keep(guildId, protection.revision)}>
						{i18n._(KEEP)}
					</Button>
					<Button
						small
						variant="secondary"
						submitting={RelayMessaging.busy}
						onClick={() => void RelayMessaging.allowPlain(guildId)}
					>
						{i18n._(ACCEPT)}
					</Button>
					<Button small variant="ghost" onClick={openEncryption}>
						{i18n._(DETAILS)}
					</Button>
				</div>
			</div>,
		);
	} else if (guildId && protection?.standing === 'accepted') {
		bars.push(
			<div key="open" className={styles.line} data-flx="relay.messaging.open-reminder">
				<LockSimpleOpenIcon weight="bold" className={styles.lineIcon} aria-hidden="true" />
				<span className={styles.lineTitle}>{i18n._(OPEN_TITLE)}</span>
				<span className={styles.lineText}>{i18n._(OPEN_TEXT)}</span>
				<Button small variant="ghost" onClick={openEncryption}>
					{i18n._(REVIEW)}
				</Button>
			</div>,
		);
	}
	if (bars.length === 0) return null;
	return <div className={styles.notices}>{bars}</div>;
});
