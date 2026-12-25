// SPDX-License-Identifier: AGPL-3.0-or-later
//
// The line above the person's name that says which way Relay reaches the
// server on screen, for example "Direct connection · 12 ms" or "Through iroh's
// relay · 90 ms". Words and colour come from Rust; hover explains them
// (relay-patch relay_only/017 on UserArea.tsx).

import SelectedGuild from '@app/features/navigation/state/SelectedGuild';
import {Tooltip} from '@app/features/ui/tooltip/Tooltip';
import {observer} from 'mobx-react-lite';
import {useEffect} from 'react';
import RelayRoute from '../state/RelayRoute';
import styles from '../voice/components/RelayConnectionLine.module.css';

export const RelayRouteSign = observer(({className}: {className: string}) => {
	const guildId = SelectedGuild.selectedGuildId;
	useEffect(() => RelayRoute.watch(guildId), [guildId]);
	const line = RelayRoute.line;
	if (!line) return null;
	return (
		<Tooltip text={line.explanation} position="top" maxWidth="xl">
			<div
				className={`${className} ${styles.line} ${styles[line.quality]}`}
				style={{padding: '5px 12px'}}
				data-flx={`relay.route-sign.${line.quality}`}
			>
				{line.headline}
			</div>
		</Tooltip>
	);
});
