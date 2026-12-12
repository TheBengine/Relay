// SPDX-License-Identifier: AGPL-3.0-or-later
// Relay: the part of `ui/fluxer/relay/host/RelayHost.ts` (owned by the
// Relay-only features work) that voice uses. Kept as an interface so the
// voice code can be tested without a window.

export interface RelayHostLike {
	/** `relay.invoke`: resolves with the value, rejects with Relay's message. */
	call(method: string, params?: Record<string, unknown>): Promise<unknown>;
	/** Pushes `{"kind":"event","topic":..,"value":..}`; returns an unsubscribe. */
	subscribe(topic: string, handler: (value: unknown) => void): () => void;
}
