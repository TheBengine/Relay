// SPDX-License-Identifier: AGPL-3.0-or-later
// Relay: tells whether the page runs inside Relay's window. No imports, so
// low-level Fluxer modules (sound utilities) can use it without pulling in
// the voice engine.

/** True inside Relay's window (its init script sets window.__relayWs). */
export function isRelayShell(): boolean {
	return Boolean((globalThis as unknown as {__relayWs?: unknown}).__relayWs);
}
