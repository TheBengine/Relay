// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Started once the app or the sign-in page is on screen (relay-patch 009 on
// app/AppBootstrap.tsx). Relay can ask the page to open a screen, for
// example the join flow for a relay:// link that started Relay or arrived
// from a second copy (R40). The request waits in Rust until the page takes
// it, so a link that came before the page was ready is not lost.

import {RelayHost} from './host/RelayHost';
import type {FlowKind} from './state/FlowTypes';

interface ScreenRequest {
	kind: FlowKind;
	params: Record<string, unknown>;
}

let started = false;

export function startRelay(): void {
	if (started || !RelayHost.connected) return;
	started = true;
	const take = () => {
		RelayHost.call<ScreenRequest | null>('screens.take')
			.then((request) => {
				if (!request) return;
				void import('./screens').then(({RelayScreens}) => RelayScreens.openFlow(request.kind, request.params));
			})
			.catch(() => undefined);
	};
	RelayHost.subscribe('screens', take);
	take();
}
