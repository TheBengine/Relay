// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Accept or decline invitations to groups of the Friends service.

import * as Modal from '@app/features/app/components/dialogs/Modal';
import {Button} from '@app/features/ui/button/Button';
import {Trans} from '@lingui/react/macro';
import {observer} from 'mobx-react-lite';
import {FieldError, Note} from '../components/RelayControls';
import styles from '../components/RelaySettings.module.css';
import RelayGroupInvitations, {inviterName} from '../state/RelayGroupInvitations';

export const GroupInvitationsModal = observer(() => {
	const store = RelayGroupInvitations;
	return (
		<Modal.Root size="small" centered data-flx="relay.group-invitations.root">
			<Modal.Header title={<Trans>Group invitations</Trans>} />
			<Modal.Content>
				<Modal.ContentLayout>
					<div className={styles.stack}>
						{store.list.length === 0 && (
							<Note>
								<Trans>No invitations right now.</Trans>
							</Note>
						)}
						{store.list.map((invitation) => {
							const busy = store.answering.has(invitation.channel_id);
							const from = inviterName(invitation.inviter);
							return (
								<div key={invitation.channel_id} className={styles.card} data-flx="relay.group-invitations.item">
									<div className={styles.cardTitle}>{invitation.name}</div>
									<Note>
										<Trans>Invited by {from}</Trans>
									</Note>
									<div className={styles.row}>
										<Button
											small
											variant="primary"
											submitting={busy}
											onClick={() => void store.answer(invitation.channel_id, true)}
										>
											<Trans>Join group</Trans>
										</Button>
										<Button
											small
											variant="secondary"
											disabled={busy}
											onClick={() => void store.answer(invitation.channel_id, false)}
										>
											<Trans>Decline</Trans>
										</Button>
									</div>
								</div>
							);
						})}
						<FieldError error={store.error} />
					</div>
				</Modal.ContentLayout>
			</Modal.Content>
		</Modal.Root>
	);
});
