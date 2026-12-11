// SPDX-License-Identifier: AGPL-3.0-or-later
//
// "Verify <name>" (R3): compare security codes with one person, the dialog
// encryption_ui.rs draws as safety_dialog_ui. Closing or Escape only closes
// it; nothing is approved unless the person chooses "They match". The codes
// are public information (fingerprints), never key material.

import * as Modal from '@app/features/app/components/dialogs/Modal';
import {Button} from '@app/features/ui/button/Button';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {Trans} from '@lingui/react/macro';
import {useEffect, useState} from 'react';
import {FieldError, Note} from '../components/RelayControls';
import styles from '../components/RelaySettings.module.css';
import {RelayError, RelayHost} from '../host/RelayHost';

/** Answer of `e2ee.verify.get`. */
export interface VerifyCode {
	name: string;
	/** The device the code belongs to; sent back with the confirmation. */
	device_id: string;
	/** Public fingerprint the rows were made from; sent back so Rust can refuse a code that changed meanwhile. */
	fingerprint: string;
	/** Three rows of digit groups, the same on both PCs. */
	rows: [string, string, string];
	verified: boolean;
}

type State = {kind: 'loading'} | {kind: 'ready'; code: VerifyCode} | {kind: 'mismatch'; code: VerifyCode};

export function VerifySecurityCodeModal({userId, guildId}: {userId: string; guildId?: string}) {
	const [state, setState] = useState<State>({kind: 'loading'});
	const [error, setError] = useState<RelayError | null>(null);
	const [busy, setBusy] = useState(false);

	useEffect(() => {
		let live = true;
		RelayHost.call<VerifyCode>('e2ee.verify.get', {user_id: userId, guild_id: guildId ?? null})
			.then((code) => live && setState({kind: 'ready', code}))
			.catch((e: RelayError) => live && setError(e));
		return () => {
			live = false;
		};
	}, [userId, guildId]);

	const confirm = async (code: VerifyCode) => {
		setBusy(true);
		try {
			await RelayHost.call('e2ee.verify.confirm', {
				user_id: userId,
				guild_id: guildId ?? null,
				device_id: code.device_id,
				fingerprint: code.fingerprint,
			});
			ModalCommands.pop();
		} catch (e) {
			setError(e as RelayError);
		} finally {
			setBusy(false);
		}
	};

	const code = state.kind === 'loading' ? null : state.code;
	return (
		<Modal.Root size="small" centered data-flx="relay.verify.root">
			<Modal.Header
				title={code ? <Trans>Verify {code.name}</Trans> : <Trans>Verify</Trans>}
				data-flx="relay.verify.header"
			/>
			<Modal.Content data-flx="relay.verify.content">
				<Modal.ContentLayout>
					{code && (
						<div className={styles.stack}>
							<Modal.Description>
								<Trans>Read these numbers to {code.name} on a call or in person. If they match, choose They match.</Trans>
							</Modal.Description>
							<div className={styles.card} data-flx="relay.verify.code">
								{code.rows.map((row) => (
									<div key={row} className={styles.mono}>
										{row}
									</div>
								))}
							</div>
							<Note>
								<Trans>
									You both see the same numbers. Compare them on a call or in person, not in a message sent through this
									app or the server.
								</Trans>
							</Note>
							{state.kind === 'mismatch' && (
								<div className={styles.fieldError} role="alert" data-flx="relay.verify.mismatch">
									<Trans>
										Do not approve this device. If it is already approved, close this dialog and remove its
										verification. The numbers should be identical. Ask the person to open Encryption on their PC and
										check that it is the right device, then compare again. If they still differ, someone may be
										impersonating one of you.
									</Trans>
								</div>
							)}
						</div>
					)}
					<FieldError error={error} />
				</Modal.ContentLayout>
			</Modal.Content>
			<Modal.Footer data-flx="relay.verify.footer">
				{state.kind === 'ready' ? (
					<>
						<Button
							variant="secondary"
							onClick={() => setState({kind: 'mismatch', code: state.code})}
							data-flx="relay.verify.differ"
						>
							<Trans>They don't match</Trans>
						</Button>
						<Button onClick={() => void confirm(state.code)} submitting={busy} data-flx="relay.verify.match">
							<Trans>They match</Trans>
						</Button>
					</>
				) : (
					<Button variant="secondary" onClick={() => ModalCommands.pop()} data-flx="relay.verify.close">
						<Trans>Close</Trans>
					</Button>
				)}
			</Modal.Footer>
		</Modal.Root>
	);
}
