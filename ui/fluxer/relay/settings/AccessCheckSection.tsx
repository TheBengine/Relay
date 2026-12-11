// SPDX-License-Identifier: AGPL-3.0-or-later
//
// "Check access" (R51): what one member can do in one channel, and why. Shown
// as a section at the end of Fluxer's channel permissions tab (agreed with
// the server admin thread; relay-patch in PATCHES.md). The answer comes from
// the server's own rule check; Rust turns it into the egui page's sentences
// (access_check.rs explain()).
//
// access.check {channel_id} -> {members: [{user_id, name}]}
// access.check {channel_id, user_id} -> {headline, lines: [{label, allowed, why}], note}

import {SettingsSection} from '@app/features/app/components/dialogs/shared/SettingsSection';
import {Trans} from '@lingui/react/macro';
import {useEffect, useState} from 'react';
import {ChoiceRow, FieldError, Note} from '../components/RelayControls';
import styles from '../components/RelaySettings.module.css';
import {RelayError, RelayHost} from '../host/RelayHost';

interface Members {
	members: Array<{user_id: string; name: string}>;
}

interface Answer {
	headline: string;
	lines: Array<{label: string; allowed: boolean; why: string}>;
	note?: string | null;
}

export function AccessCheckSection({channelId}: {channelId: string}) {
	const [members, setMembers] = useState<Members['members']>([]);
	const [userId, setUserId] = useState<string>('');
	const [answer, setAnswer] = useState<Answer | null>(null);
	const [error, setError] = useState<RelayError | null>(null);

	useEffect(() => {
		RelayHost.call<Members>('access.check', {channel_id: channelId})
			.then((value) => setMembers(value.members))
			.catch(setError);
	}, [channelId]);

	useEffect(() => {
		if (!userId) return;
		setAnswer(null);
		setError(null);
		RelayHost.call<Answer>('access.check', {channel_id: channelId, user_id: userId})
			.then(setAnswer)
			.catch(setError);
	}, [channelId, userId]);

	return (
		<SettingsSection
			id="relay-access-check"
			title={<Trans>Check access</Trans>}
			description={<Trans>What one member can do in this channel, and why.</Trans>}
		>
			<div className={styles.stack}>
				<ChoiceRow
					id="access-member"
					label={<Trans>Member</Trans>}
					value={userId}
					options={[{value: '', label: 'Choose a member'}, ...members.map((m) => ({value: m.user_id, label: m.name}))]}
					onChange={setUserId}
				/>
				{answer && (
					<div className={styles.card} data-flx="relay.access-check.answer">
						<span>{answer.headline}</span>
						<div className={styles.list}>
							{answer.lines.map((line) => (
								<div key={line.label} className={styles.listRowMain}>
									<span className={line.allowed ? styles.badgeGood : styles.fieldError}>
										{line.allowed ? '✓' : '✕'} {line.label}
									</span>
									<span className={styles.listRowMeta}>{line.why}</span>
								</div>
							))}
						</div>
						{answer.note && <Note>{answer.note}</Note>}
					</div>
				)}
				<FieldError error={error} />
			</div>
		</SettingsSection>
	);
}
