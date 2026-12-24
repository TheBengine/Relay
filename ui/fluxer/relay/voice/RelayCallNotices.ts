// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Shows what Relay's core says went wrong with a call. Started with the page:
// whoever rings before their first call must also learn that nobody answered.

import {reaction} from 'mobx';
import type {RelayCallState} from './RelayCallState';
import type {RelayHostLike} from './RelayHostLike';

export function startCallNotices(state: RelayCallState, host: RelayHostLike, show: (message: string) => void): () => void {
	state.start(host);
	return reaction(
		() => state.error,
		(message) => {
			if (!message) return;
			show(message);
			state.clearError();
		},
		{fireImmediately: true},
	);
}
