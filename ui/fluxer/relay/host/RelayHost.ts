// SPDX-License-Identifier: AGPL-3.0-or-later
//
// The page side of the Relay-only channel (`relay.invoke`).
//
// Fluxer's client talks to Relay's Rust core through the foundation's bridge
// as if the core were a Fluxer instance. Functions only Relay has go through
// this channel instead: `call(method, params)` posts
// {"op":"relay.invoke","id":n,"method":..,"params":..} over the window's IPC,
// and the core answers through `window.__relayHost.deliver(...)` with a result
// for that id or an event for a topic. The protocol is documented in
// docs/fluxer-ui/relay-channel.md; the method list mirrors
// crates/relay-fluxer-bridge/src/relay_host/methods.rs.
//
// No keys or secrets come through here. Handlers in Rust decide what a result
// contains.

import type {RelayMethod, RelayTopic} from './methods';
import {phoneAnswer, phoneWords} from './RelayPhoneWords';

export type RelayErrorCode =
	| 'bad_request'
	| 'unknown_method'
	| 'not_available'
	| 'confirmation_required'
	| 'not_signed_in'
	| 'busy'
	| 'failed'
	| 'disconnected';

export class RelayError extends Error {
	readonly code: RelayErrorCode;
	readonly field: string | undefined;

	constructor(code: RelayErrorCode, message: string, field?: string) {
		super(message);
		this.name = 'RelayError';
		this.code = code;
		this.field = field;
	}
}

interface ResultMessage {
	kind: 'result';
	id: number;
	ok: boolean;
	value?: unknown;
	error?: {code: RelayErrorCode; message: string; field?: string};
}

interface EventMessage {
	kind: 'event';
	topic: string;
	value: unknown;
}

type Delivered = ResultMessage | EventMessage;

/** How the page reaches the core. The window's init script provides one. */
export interface RelayTransport {
	post(message: string): void;
}

type Listener = (value: unknown) => void;

/** A call that has not been answered after this long is failed locally. */
const CALL_TIMEOUT_MS = 30_000;

export class RelayHostClient {
	private nextId = 1;
	private readonly pending = new Map<
		number,
		{method: string; resolve: (value: unknown) => void; reject: (error: RelayError) => void; timer: ReturnType<typeof setTimeout>}
	>();
	private readonly listeners = new Map<string, Set<Listener>>();

	constructor(private transport: RelayTransport | null) {}

	/** True when a Rust core is attached (always, in the Relay window). */
	get connected(): boolean {
		return this.transport !== null;
	}

	setTransport(transport: RelayTransport | null): void {
		this.transport = transport;
	}

	call<T = unknown>(method: RelayMethod, params: Record<string, unknown> = {}): Promise<T> {
		const transport = this.transport;
		if (!transport) {
			return Promise.reject(new RelayError('disconnected', 'Relay is not connected to this window.'));
		}
		const id = this.nextId;
		this.nextId = this.nextId >= 0xffff_fff0 ? 1 : this.nextId + 1;
		return new Promise<T>((resolve, reject) => {
			const timer = setTimeout(() => {
				this.pending.delete(id);
				reject(new RelayError('failed', 'Relay did not answer in time.'));
			}, CALL_TIMEOUT_MS);
			this.pending.set(id, {method, resolve: resolve as (value: unknown) => void, reject, timer});
			transport.post(JSON.stringify({op: 'relay.invoke', id, method, params}));
		});
	}

	/** Listens to one topic. Returns the function that stops listening. */
	subscribe(topic: RelayTopic, listener: Listener): () => void {
		let set = this.listeners.get(topic);
		if (!set) {
			set = new Set();
			this.listeners.set(topic, set);
		}
		set.add(listener);
		return () => {
			set?.delete(listener);
		};
	}

	/** Called by the core through `window.__relayHost.deliver`. */
	deliver(message: Delivered): void {
		if (message.kind === 'result') {
			const waiting = this.pending.get(message.id);
			if (!waiting) return;
			this.pending.delete(message.id);
			clearTimeout(waiting.timer);
			if (message.ok) {
				waiting.resolve(phoneAnswer(waiting.method, message.value));
			} else {
				const error = message.error ?? {code: 'failed' as const, message: 'Relay could not do this.'};
				waiting.reject(new RelayError(error.code, phoneWords(error.message), error.field));
			}
			return;
		}
		const set = this.listeners.get(message.topic);
		if (!set) return;
		const value = phoneAnswer(message.topic, message.value);
		for (const listener of [...set]) {
			try {
				listener(value);
			} catch (error) {
				console.error('[relay] topic listener failed', message.topic, error);
			}
		}
	}
}

interface RelayHostWindow {
	__relayHost?: RelayHostClient;
	__relayTransport?: RelayTransport;
	/** The window's host channel (wry's IPC, or a socket in a developer browser tab). */
	ipc?: {postMessage(message: string): void};
}

function install(): RelayHostClient {
	const scope = globalThis as unknown as RelayHostWindow;
	if (scope.__relayHost) return scope.__relayHost;
	// The Relay window gives every page `window.ipc` before any page script
	// runs; `relay.invoke` messages on it reach Relay's core. A test may set
	// __relayTransport instead. In a plain browser there is neither.
	const ipc = scope.ipc;
	const transport = scope.__relayTransport ?? (ipc ? {post: (message: string) => ipc.postMessage(message)} : null);
	const client = new RelayHostClient(transport);
	scope.__relayHost = client;
	return client;
}

export const RelayHost = install();
