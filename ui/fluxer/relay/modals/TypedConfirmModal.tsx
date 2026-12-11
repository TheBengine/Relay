// SPDX-License-Identifier: AGPL-3.0-or-later
//
// A destructive step the person confirms by typing an exact text, as the
// egui pages do for "Reset Device" and "Revoke Device". Rust checks the typed
// text again; this dialog only keeps the button off until it matches.

import * as Modal from '@app/features/app/components/dialogs/Modal';
import {Button} from '@app/features/ui/button/Button';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {Input} from '@app/features/ui/components/form/FormInput';
import {Trans} from '@lingui/react/macro';
import {observer} from 'mobx-react-lite';
import {useState} from 'react';
import {FieldError} from '../components/RelayControls';
import styles from '../components/RelaySettings.module.css';
import RelayE2ee from '../state/RelayEncryption';

export interface TypedConfirmProps {
	title: string;
	body: string;
	expected: string;
	prompt: string;
	confirmLabel: string;
	run: (typed: string) => Promise<boolean>;
}

export const TypedConfirmModal = observer(({title, body, expected, prompt, confirmLabel, run}: TypedConfirmProps) => {
	const [typed, setTyped] = useState('');
	const [busy, setBusy] = useState(false);
	const confirm = async () => {
		setBusy(true);
		const ok = await run(typed);
		setBusy(false);
		if (ok) ModalCommands.pop();
	};
	return (
		<Modal.Root size="small" centered data-flx="relay.typed-confirm.root">
			<Modal.Header title={title} />
			<Modal.Content>
				<Modal.ContentLayout>
					<div className={styles.stack}>
						<Modal.Description>{body}</Modal.Description>
						<Input
							label={prompt}
							value={typed}
							maxLength={256}
							autoComplete="off"
							spellCheck={false}
							onChange={(event) => setTyped(event.target.value)}
							data-flx="relay.typed-confirm.input"
						/>
						<FieldError error={RelayE2ee.error} field="typed" />
					</div>
				</Modal.ContentLayout>
			</Modal.Content>
			<Modal.Footer>
				<Button variant="secondary" onClick={() => ModalCommands.pop()}>
					<Trans>Cancel</Trans>
				</Button>
				<Button variant="danger" disabled={typed !== expected} submitting={busy} onClick={() => void confirm()}>
					{confirmLabel}
				</Button>
			</Modal.Footer>
		</Modal.Root>
	);
});
