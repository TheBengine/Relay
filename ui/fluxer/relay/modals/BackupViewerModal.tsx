// SPDX-License-Identifier: AGPL-3.0-or-later
//
// "Saved History" (R7): reading an opened history backup. The backup stays in
// Rust; this dialog asks for one page of 50 matches at a time, like the egui
// view. It is separate from live chat and verifies nothing.

import * as Modal from '@app/features/app/components/dialogs/Modal';
import {Button} from '@app/features/ui/button/Button';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {Input} from '@app/features/ui/components/form/FormInput';
import {Trans} from '@lingui/react/macro';
import {useEffect, useState} from 'react';
import {FieldError, Note} from '../components/RelayControls';
import styles from '../components/RelaySettings.module.css';
import {RelayError, RelayHost} from '../host/RelayHost';
import type {BackupEvent, BackupPage} from '../state/E2eeTypes';

const PAGE = 50;

export function BackupViewerModal({opened}: {opened: NonNullable<BackupEvent['opened']>}) {
	const [query, setQuery] = useState('');
	const [page, setPage] = useState(0);
	const [result, setResult] = useState<BackupPage | null>(null);
	const [error, setError] = useState<RelayError | null>(null);

	useEffect(() => {
		let live = true;
		const timer = setTimeout(() => {
			RelayHost.call<BackupPage>('e2ee.backup.messages', {query, page})
				.then((value) => live && setResult(value))
				.catch((e: RelayError) => live && setError(e));
		}, 150);
		return () => {
			live = false;
			clearTimeout(timer);
		};
	}, [query, page]);

	const close = () => {
		void RelayHost.call('e2ee.backup.close').catch(() => undefined);
		ModalCommands.pop();
	};
	const total = result?.total ?? 0;
	const start = page * PAGE;
	const end = Math.min(start + PAGE, total);
	return (
		<Modal.Root size="large" centered data-flx="relay.backup-viewer.root">
			<Modal.Header title={<Trans>Saved History</Trans>} />
			<Modal.Content>
				<Modal.ContentLayout>
					<div className={styles.stack}>
						<Modal.Description>
							<Trans>
								This view comes from the backup you opened. It is separate from live chat and does not verify new
								messages or devices.
							</Trans>
						</Modal.Description>
						<Note>{`Created: ${opened.created_at} · Community ID: ${opened.server_id} · Account ID: ${opened.user_id}`}</Note>
						<Input
							value={query}
							maxLength={256}
							placeholder="Search saved text, conversation or author"
							onChange={(event) => {
								setQuery(event.target.value);
								setPage(0);
							}}
						/>
						{result && result.rows.length === 0 && (
							<Note>
								<Trans>No saved messages match this search.</Trans>
							</Note>
						)}
						<div className={styles.list}>
							{result?.rows.map((row) => (
								<div key={row.sequence} className={styles.card}>
									<span className={styles.listRowMeta}>{`Saved message ${row.sequence}`}</span>
									<span>{row.content}</span>
									{row.attachments.map((name) => (
										<span key={name} className={styles.listRowMeta}>{`Attachment: ${name}`}</span>
									))}
									<span className={styles.listRowMeta}>{`Author ID: ${row.author_id} · Conversation ID: ${row.scope}`}</span>
								</div>
							))}
						</div>
						<FieldError error={error} />
					</div>
				</Modal.ContentLayout>
			</Modal.Content>
			<Modal.Footer>
				<Button variant="secondary" disabled={page === 0} onClick={() => setPage(page - 1)}>
					<Trans>Previous saved messages</Trans>
				</Button>
				<span className={styles.listRowMeta}>{`${total === 0 ? 0 : start + 1}–${end} of ${total}`}</span>
				<Button variant="secondary" disabled={end >= total} onClick={() => setPage(page + 1)}>
					<Trans>Next saved messages</Trans>
				</Button>
				<Button onClick={close}>
					<Trans>Close saved history</Trans>
				</Button>
			</Modal.Footer>
		</Modal.Root>
	);
}
