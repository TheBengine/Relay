// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Sharing the phone's screen (android/, Screen.kt). Android itself asks what to
// share and does not let an app choose for the person. After a yes Relay's core
// starts the share and tells the page, as it does of every share: the page may
// already stand still then, behind the app that is shared.

export function askPhoneForScreen(): void {
	(globalThis as unknown as {relayHost: {postMessage(message: string): void}}).relayHost.postMessage('screen');
}
