// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Started once the app or the sign-in page is on screen (relay-patch 009 on
// app/AppBootstrap.tsx). Relay can ask the page to open a screen, for
// example the join flow for a relay:// link that started Relay, arrived from
// a second copy (R40), or was found on the clipboard at very first start (G10).
// The request waits in Rust until the page takes it, so a link that came
// before the page was ready is not lost.

import * as ToastCommands from '@app/features/ui/commands/ToastCommands';
import {RelayHost} from './host/RelayHost';
import {startPhoneBack} from './screens/phoneBackSteps';
import {startPhoneHangUp} from './screens/phoneHangUp';
import {startPhoneHold} from './screens/phoneHold';
import {startPhoneSurround} from './screens/phoneSurround';
import {watchRestart} from './settings/RelayRestart';
import type {FlowKind} from './state/FlowTypes';
import RelayConnection from './state/RelayConnection';
import {startCallNotices} from './voice/RelayCallNotices';
import {relayCallState} from './voice/RelayCallState';

interface ScreenRequest {
	kind: FlowKind;
	params: Record<string, unknown>;
}

type StartLoginCompleter = (done: Record<string, unknown>) => Promise<boolean>;

let started = false;
let startLoginCompleter: StartLoginCompleter | null = null;

/** Registered by Relay's start screen while signed out so deep links and
 *  clipboard invitations finish signing into Fluxer when the flow ends. */
export function setStartLoginCompleter(completer: StartLoginCompleter | null): void {
	startLoginCompleter = completer;
}

export function startRelay(): void {
	if (started || !RelayHost.connected) return;
	started = true;
	startPhoneBack();
	startPhoneHangUp();
	startPhoneHold();
	startPhoneSurround();
	watchRestart();
	RelayConnection.start();
	startCallNotices(relayCallState, RelayHost, ToastCommands.error);
	const take = () => {
		RelayHost.call<ScreenRequest | null>('screens.take')
			.then((request) => {
				if (!request) return;
				void import('./screens').then(({RelayScreens}) =>
					RelayScreens.openFlow(request.kind, request.params, (done) => startLoginCompleter?.(done)),
				);
			})
			.catch(() => undefined);
	};
	RelayHost.subscribe('screens', take);
	take();
}
