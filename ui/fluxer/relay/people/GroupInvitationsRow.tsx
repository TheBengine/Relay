// SPDX-License-Identifier: AGPL-3.0-or-later
//
// "Group invitations" row at the top of the DM list, under Friends, shown only
// while there are invitations. The relay-patch in Fluxer's DirectMessageList
// passes its own row component and styles, so the row looks like Friends.

import {MentionBadge} from '@app/features/ui/components/MentionBadge';
import {Trans} from '@lingui/react/macro';
import {EnvelopeSimpleIcon} from '@phosphor-icons/react';
import {observer} from 'mobx-react-lite';
import type React from 'react';
import {useEffect} from 'react';
import {RelayScreens} from '../screens';
import RelayGroupInvitations from '../state/RelayGroupInvitations';

type RowItem = React.ComponentType<{isSelected?: boolean; onClick: () => void; children: React.ReactNode}>;

export const RelayGroupInvitationsRow = observer(
	({Item, styles}: {Item: RowItem; styles: Record<string, string>}) => {
		useEffect(() => RelayGroupInvitations.start(), []);
		const count = RelayGroupInvitations.list.length;
		if (count === 0) return null;
		return (
			<Item onClick={() => void RelayScreens.openGroupInvitations()}>
				<div className={styles.clickableItemInner} data-flx="relay.group-invitations.row">
					<div className={styles.clickableItemContent}>
						<div className={styles.clickableItemIcon}>
							<EnvelopeSimpleIcon weight="fill" className={styles.iconSize5} />
						</div>
						<span className={styles.clickableItemText}>
							<Trans>Group invitations</Trans>
						</span>
					</div>
					<MentionBadge mentionCount={count} />
				</div>
			</Item>
		);
	},
);
