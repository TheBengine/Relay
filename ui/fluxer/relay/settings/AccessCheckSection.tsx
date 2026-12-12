// SPDX-License-Identifier: AGPL-3.0-or-later
//
// "Check access" (R51): what one member can do in one channel, and why. Shown
// as a section at the end of Fluxer's channel permissions tab (agreed with
// the server admin thread; relay-patch in PATCHES.md). The answer comes from
// the server's own rule check; Rust turns it into the egui page's sentences
// (access_check.rs explain()).
//
// access.check {channel_id} -> {channel, people: [{id, name}], result: null}
// access.check {channel_id, user_id} -> the same with
//   result: {headline, lines: [{label, allowed, why}], notes: [text]}
// Ids are Fluxer's snowflakes; Rust maps them to Relay's.

import {SettingsSection} from '@app/features/app/components/dialogs/shared/SettingsSection';
import {Button} from '@app/features/ui/button/Button';
import {Trans} from '@lingui/react/macro';
import {useCallback, useEffect, useState} from 'react';
import {ChoiceRow, FieldError, Note} from '../components/RelayControls';
import styles from '../components/RelaySettings.module.css';
import {RelayError, RelayHost} from '../host/RelayHost';

interface Check {
	channel: string;
	people: Array<{id: string; name: string}>;
	result: {
		headline: string;
		lines: Array<{label: string; allowed: boolean; why: string}>;
		notes: Array<string>;
	} | null;
}

export function AccessCheckSection({channelId}: {channelId: string}) {
	const [people, setPeople] = useState<Check['people']>([]);
	const [userId, setUserId] = useState<string>('');
	const [answer, setAnswer] = useState<Check['result']>(null);
	const [asking, setAsking] = useState(false);
	const [error, setError] = useState<RelayError | null>(null);

	useEffect(() => {
		RelayHost.call<Check>('access.check', {channel_id: channelId})
			.then((value) => setPeople(value.people))
			.catch(setError);
	}, [channelId]);

	const ask = useCallback(() => {
		setAnswer(null);
		setError(null);
		if (!userId) return;
		setAsking(true);
		RelayHost.call<Check>('access.check', {channel_id: channelId, user_id: userId})
			.then((value) => setAnswer(value.result))
			.catch(setError)
			.finally(() => setAsking(false));
	}, [channelId, userId]);
	useEffect(ask, [ask]);

	return (
		<SettingsSection
			id="relay-access-check"
			title={<Trans>Check access</Trans>}
			description={<Trans>What one person can do in this channel, and why. The server answers with its current rules, so save your changes first.</Trans>}
		>
			<div className={styles.stack} data-flx="relay.access-check">
				<ChoiceRow
					id="access-member"
					label={<Trans>Person</Trans>}
					value={userId}
					options={[{value: '', label: 'Choose a person'}, ...people.map((p) => ({value: p.id, label: p.name}))]}
					onChange={setUserId}
				/>
				{!userId && (
					<Note>
						<Trans>Choose a person to see what they can do here and why.</Trans>
					</Note>
				)}
				{asking && (
					<Note>
						<Trans>Asking the server…</Trans>
					</Note>
				)}
				{answer && (
					<div className={styles.card} data-flx="relay.access-check.answer">
						<strong>{answer.headline}</strong>
						<div className={styles.list}>
							{answer.lines.map((line) => (
								<div key={line.label} className={styles.listRow}>
									<div className={styles.listRowMain}>
										<span className={styles.listRowTitle}>{line.label}</span>
										<span className={styles.listRowMeta}>{line.why}</span>
									</div>
									<span className={line.allowed ? styles.badgeGood : styles.fieldError}>
										{line.allowed ? <Trans>Allowed</Trans> : <Trans>Not allowed</Trans>}
									</span>
								</div>
							))}
						</div>
						{answer.notes.map((note) => (
							<Note key={note}>{note}</Note>
						))}
						<div className={styles.row}>
							<Button small variant="secondary" onClick={ask}>
								<Trans>Check again</Trans>
							</Button>
						</div>
					</div>
				)}
				<FieldError error={error} />
			</div>
		</SettingsSection>
	);
}
