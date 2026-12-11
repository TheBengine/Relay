// SPDX-License-Identifier: AGPL-3.0-or-later
//
// A destructive step the person confirms, as the egui pages do: by typing an
// exact text ("Reset Device", "Revoke Device", restoring a backup) or, with no
// `expected`, by pressing the button. Rust checks the typed text again; this
// dialog only keeps the button off until it matches.

import * as Modal from '@app/features/app/components/dialogs/Modal';
import {Button} from '@app/features/ui/button/Button';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {Input} from '@app/features/ui/components/form/FormInput';
import {Trans} from '@lingui/react/macro';
import {observer} from 'mobx-react-lite';
import {useState} from 'react';
import {FieldError} from '../components/RelayControls';
import styles from '../components/RelaySettings.module.css';
import type {RelayError} from '../host/RelayHost';

export interface TypedConfirmProps {
	title: string;
	body: string;
	/** The exact text to type; null asks for a button press only. */
	expected: string | null;
	prompt?: string;
	confirmLabel: string;
	/** Throws a RelayError when refused; the dialog then stays open and shows it. */
	run: (typed: string) => Promise<unknown>;
}

export const TypedConfirmModal = observer(({title, body, expected, prompt, confirmLabel, run}: TypedConfirmProps) => {
	const [typed, setTyped] = useState('');
	const [busy, setBusy] = useState(false);
	const [error, setError] = useState<RelayError | null>(null);
	const confirm = async () => {
		setBusy(true);
		setError(null);
		try {
			await run(typed);
			ModalCommands.pop();
		} catch (e) {
			setError(e as RelayError);
		} finally {
			setBusy(false);
		}
	};
	return (
		<Modal.Root size="small" centered data-flx="relay.typed-confirm.root">
			<Modal.Header title={title} />
			<Modal.Content>
				<Modal.ContentLayout>
					<div className={styles.stack}>
						<Modal.Description>{body}</Modal.Description>
						{expected !== null && (
						<Input
							label={prompt}
							value={typed}
							maxLength={256}
							autoComplete="off"
							spellCheck={false}
							onChange={(event) => setTyped(event.target.value)}
							data-flx="relay.typed-confirm.input"
						/>
						)}
						<FieldError error={error} />
					</div>
				</Modal.ContentLayout>
			</Modal.Content>
			<Modal.Footer>
				<Button variant="secondary" onClick={() => ModalCommands.pop()}>
					<Trans>Cancel</Trans>
				</Button>
				<Button variant="danger" disabled={expected !== null && typed !== expected} submitting={busy} onClick={() => void confirm()}>
					{confirmLabel}
				</Button>
			</Modal.Footer>
		</Modal.Root>
	);
});
