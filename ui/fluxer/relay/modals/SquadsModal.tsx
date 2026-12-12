// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Squads (R35): named whisper groups saved on this PC per community, like the
// egui squads window. The voice thread opens it from a member's voice menu
// (RelayScreens.openSquads({userId})); then the person's add/remove choices
// are shown at the top.

import * as Modal from '@app/features/app/components/dialogs/Modal';
import {Button} from '@app/features/ui/button/Button';
import {Input} from '@app/features/ui/components/form/FormInput';
import {Trans} from '@lingui/react/macro';
import {useCallback, useEffect, useState} from 'react';
import {FieldError, Note} from '../components/RelayControls';
import styles from '../components/RelaySettings.module.css';
import {RelayError, RelayHost} from '../host/RelayHost';
import type {RelayMethod} from '../host/methods';

/** `squads.list` */
export interface SquadList {
	squads: Array<{name: string; members: Array<{user_id: string; name: string}>}>;
	/** Name of the person given to openSquads, if any. */
	person?: {user_id: string; name: string} | null;
	max_squads: number;
	max_members: number;
	max_name: number;
}

export function SquadsModal({userId}: {userId?: string}) {
	const [list, setList] = useState<SquadList | null>(null);
	const [error, setError] = useState<RelayError | null>(null);
	const [newName, setNewName] = useState('');
	const [renaming, setRenaming] = useState<{from: string; draft: string} | null>(null);

	const reload = useCallback(() => {
		RelayHost.call<SquadList>('squads.list', {user_id: userId ?? null})
			.then(setList)
			.catch(setError);
	}, [userId]);
	useEffect(reload, [reload]);

	const run = async (method: RelayMethod, params: Record<string, unknown>): Promise<boolean> => {
		setError(null);
		try {
			await RelayHost.call(method, params);
			reload();
			return true;
		} catch (e) {
			setError(e as RelayError);
			return false;
		}
	};

	return (
		<Modal.Root size="small" centered data-flx="relay.squads.root">
			<Modal.Header title={<Trans>Squads</Trans>} />
			<Modal.Content>
				<Modal.ContentLayout>
					<div className={styles.stack}>
						<Note>
							<Trans>
								Saved on this PC for this community. Add people from their voice menu. A whisper reaches only squad
								members who are in voice.
							</Trans>
						</Note>
						{list?.person && list.squads.length > 0 && (
							<div className={styles.card} data-flx="relay.squads.person">
								<div className={styles.cardTitle}>{list.person.name}</div>
								<div className={styles.row}>
									{list.squads.map((squad) => {
										const member = squad.members.some((m) => m.user_id === list.person?.user_id);
										return (
											<Button
												key={squad.name}
												small
												variant={member ? 'secondary' : 'primary'}
												onClick={() =>
													void run(member ? 'squads.remove' : 'squads.add', {
														name: squad.name,
														user_id: list.person?.user_id,
													})
												}
											>
												{member ? `Remove from ${squad.name}` : `Add to ${squad.name}`}
											</Button>
										);
									})}
								</div>
							</div>
						)}
						<div className={styles.row}>
							<Input
								value={newName}
								maxLength={list?.max_name ?? 32}
								placeholder="New squad name"
								onChange={(event) => setNewName(event.target.value)}
							/>
							<Button
								small
								variant="secondary"
								onClick={() =>
									void run('squads.create', {name: newName, user_id: userId ?? null}).then((ok) => ok && setNewName(''))
								}
							>
								<Trans>Create</Trans>
							</Button>
						</div>
						<FieldError error={error} />
						<div className={styles.list}>
							{list?.squads.map((squad) => (
								<div key={squad.name} className={styles.card} data-flx="relay.squads.squad">
									<div className={styles.cardHeader}>
										{renaming?.from === squad.name ? (
											<>
												<Input
													value={renaming.draft}
													maxLength={list.max_name}
													onChange={(event) => setRenaming({from: squad.name, draft: event.target.value})}
												/>
												<Button
													small
													onClick={() =>
														void run('squads.rename', {from: squad.name, to: renaming.draft}).then(
															(ok) => ok && setRenaming(null),
														)
													}
												>
													<Trans>Save</Trans>
												</Button>
											</>
										) : (
											<>
												<span className={styles.cardTitle}>{squad.name}</span>
												<Button
													small
													variant="secondary"
													onClick={() => setRenaming({from: squad.name, draft: squad.name})}
												>
													<Trans>Rename</Trans>
												</Button>
												<Button small variant="danger" onClick={() => void run('squads.delete', {name: squad.name})}>
													<Trans>Delete</Trans>
												</Button>
											</>
										)}
									</div>
									{squad.members.length === 0 && (
										<Note>
											<Trans>No members yet.</Trans>
										</Note>
									)}
									{squad.members.map((member) => (
										<div key={member.user_id} className={styles.listRow}>
											<span className={styles.listRowMain}>{member.name}</span>
											<Button
												small
												variant="secondary"
												onClick={() => void run('squads.remove', {name: squad.name, user_id: member.user_id})}
											>
												<Trans>Remove</Trans>
											</Button>
										</div>
									))}
								</div>
							))}
						</div>
					</div>
				</Modal.ContentLayout>
			</Modal.Content>
		</Modal.Root>
	);
}
