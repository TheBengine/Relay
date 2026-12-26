// SPDX-License-Identifier: AGPL-3.0-or-later
//
// "Backup and recovery" on the Encryption tab (R7, R8): move history to a new
// PC with a one-time transfer code, and history backups with their own
// passphrase. The passphrase and the transfer code are typed or shown here
// because the person must see them; the page sends them to Rust once and
// keeps no copy (state is cleared after each call). Rust opens the Windows
// save/open dialog for the backup file.

import {phoneWords} from '../../host/RelayPhoneWords';
import {SettingsSection} from '@app/features/app/components/dialogs/shared/SettingsSection';
import {Button} from '@app/features/ui/button/Button';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {modal} from '@app/features/ui/commands/ModalCommands';
import * as TextCopyCommands from '@app/features/ui/commands/TextCopyCommands';
import {Input} from '@app/features/ui/components/form/FormInput';
import {useLingui} from '@lingui/react';
import {Trans} from '@lingui/react/macro';
import {observer} from 'mobx-react-lite';
import {createElement, useState} from 'react';
import {FieldError, Note} from '../../components/RelayControls';
import styles from '../../components/RelaySettings.module.css';
import {BackupViewerModal} from '../../modals/BackupViewerModal';
import RelayE2ee from '../../state/RelayEncryption';

function Result({result}: {result?: {ok: boolean; message: string} | null}) {
	if (!result) return null;
	return <p className={result.ok ? styles.badgeGood : styles.fieldError}>{result.message}</p>;
}

const TransferPart = observer(() => {
	const {i18n} = useLingui();
	const [entered, setEntered] = useState('');
	const transfer = RelayE2ee.transfer;
	if (!transfer) return null;
	const busy = transfer.pending;
	return (
		<div className={styles.stack} data-flx="relay.e2ee.transfer">
			<div className={styles.cardTitle}>
				<Trans>Move history to another PC</Trans>
			</div>
			<Note>
				<Trans>
					Approve on a PC that can already read your messages. Both PCs must be signed in to the same account and
					community. A temporary encrypted copy travels through the server. The transfer code stays on your PCs. The
					server stops serving it after 15 minutes, or on restart. This is not an online backup.
				</Trans>
			</Note>
			{!transfer.available ? (
				<Note>{transfer.unavailable_reason}</Note>
			) : transfer.code ? (
				<>
					<span>
						<Trans>On the original PC, open Encryption → Backup and recovery and enter this code:</Trans>
					</span>
					<div className={styles.mono}>{transfer.code}</div>
					<div className={styles.row}>
						<Button small variant="secondary" onClick={() => void TextCopyCommands.copy(i18n, transfer.code ?? '')}>
							<Trans>Copy transfer code</Trans>
						</Button>
						<Button small disabled={busy} onClick={() => void RelayE2ee.call('e2ee.transfer.receive')}>
							<Trans>Receive history</Trans>
						</Button>
					</div>
					<Note>
						<Trans>
							Choose Receive history after approving the code on your original PC. Keep this window open until the
							transfer finishes.
						</Trans>
					</Note>
				</>
			) : (
				<>
					<div className={styles.row}>
						<Button small variant="secondary" disabled={busy} onClick={() => void RelayE2ee.call('e2ee.transfer.start')}>
							<Trans>This is my new PC</Trans>
						</Button>
					</div>
					<Input
						type="password"
						label={phoneWords('On the original PC: paste the code from your new PC')}
						placeholder={phoneWords('Transfer code from your new PC')}
						value={entered}
						maxLength={128}
						disabled={busy}
						onChange={(event) => setEntered(event.target.value)}
					/>
					<div className={styles.row}>
						<Button
							small
							disabled={busy || entered.trim() === ''}
							onClick={() => {
								const code = entered;
								setEntered('');
								void RelayE2ee.call('e2ee.transfer.approve', {code});
							}}
						>
							<Trans>Approve and send history</Trans>
						</Button>
					</div>
				</>
			)}
			{busy && <Note>{transfer.sending ? 'Encrypting and sending history…' : 'Receiving and checking history…'}</Note>}
			{(transfer.code || busy) && (
				<div className={styles.row}>
					<Button small variant="secondary" onClick={() => void RelayE2ee.call('e2ee.transfer.cancel')}>
						<Trans>Cancel transfer</Trans>
					</Button>
				</div>
			)}
			<Result result={transfer.result} />
			<FieldError error={RelayE2ee.error} field="code" />
		</div>
	);
});

const BackupPart = observer(() => {
	const [password, setPassword] = useState('');
	const [repeat, setRepeat] = useState('');
	const connected = RelayE2ee.status?.connected ?? false;
	const canCreate = connected && Boolean(RelayE2ee.status?.own?.device_id);
	const busy = RelayE2ee.backup.pending;
	// The same rule as crate::recovery::password_valid (at least 12 characters); Rust checks again.
	const valid = [...password].length >= 12;
	const send = (method: 'e2ee.backup.create' | 'e2ee.backup.open') => {
		const passphrase = password;
		setPassword('');
		setRepeat('');
		void RelayE2ee.call(method, {passphrase});
	};
	const opened = RelayE2ee.backup.opened;
	return (
		<div className={styles.stack} data-flx="relay.e2ee.backup">
			<div className={styles.cardTitle}>
				<Trans>History backup</Trans>
			</div>
			<Note>
				<Trans>
					Keep a private copy of messages this PC has already opened. Its separate passphrase lets you read the backup
					on another PC, even while signed out. A backup shows saved messages. It does not confirm a new device or let
					it send messages. Attached files must still be available separately.
				</Trans>
			</Note>
			{!connected && (
				<Note>
					<Trans>You can open an existing backup here. Connect to a community to create a new one.</Trans>
				</Note>
			)}
			<Input
				type="password"
				label="Backup passphrase"
				placeholder="At least 12 characters · use a long, unique passphrase"
				value={password}
				maxLength={1024}
				disabled={busy}
				onChange={(event) => setPassword(event.target.value)}
			/>
			{canCreate && (
				<Input
					type="password"
					label="Repeat passphrase to create a backup"
					placeholder="Type the same passphrase again"
					value={repeat}
					maxLength={1024}
					disabled={busy}
					onChange={(event) => setRepeat(event.target.value)}
				/>
			)}
			<div className={styles.row}>
				<Button
					small
					disabled={busy || !canCreate || !valid || password !== repeat}
					onClick={() => send('e2ee.backup.create')}
				>
					<Trans>Create history backup</Trans>
				</Button>
				<Button small variant="secondary" disabled={busy || !valid} onClick={() => send('e2ee.backup.open')}>
					<Trans>Open history backup</Trans>
				</Button>
			</div>
			{busy && (
				<Note>
					<Trans>Protecting or opening history…</Trans>
				</Note>
			)}
			<Result result={RelayE2ee.backup.result} />
			{opened && (
				<div className={styles.row}>
					<Button
						small
						variant="secondary"
						onClick={() => ModalCommands.push(modal(() => createElement(BackupViewerModal, {opened})))}
					>
						<Trans>Show saved history</Trans>
					</Button>
				</div>
			)}
			<FieldError error={RelayE2ee.error} field="passphrase" />
		</div>
	);
});

export const BackupSection = observer(({defaultExpanded}: {defaultExpanded: boolean}) => (
	<SettingsSection
		id="relay-e2ee-backup"
		title={<Trans>Backup and recovery</Trans>}
		description={
			<Trans>
				Using a new PC? Request message history from your original PC, or read a saved backup.
			</Trans>
		}
		isAdvanced
		defaultExpanded={defaultExpanded}
	>
		<div className={styles.stack}>
			<TransferPart />
			<BackupPart />
		</div>
	</SettingsSection>
));
