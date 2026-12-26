// SPDX-License-Identifier: AGPL-3.0-or-later
//
// "Hang up" on the phone's own notice of a call (android/, page.js). It ends
// the call as the button in the page does; when only Relay's core left the
// call, the page would take it for a lost connection and join again.

import {onPhone} from '../host/RelayPhone';

export function startPhoneHangUp(): void {
	if (!onPhone) return;
	(globalThis as unknown as {__relayHangUp?: () => void}).__relayHangUp = () => {
		void import('@app/features/voice/engine/MediaEngineFacade').then(({default: MediaEngine}) =>
			MediaEngine.disconnectFromVoiceChannel('user'),
		);
	};
}
