// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Relay-only state for the message list and the composer: why a message is
// waiting (Relay holds a send back until encryption is ready), and how a
// community protects its messages (the consent bar for sending without
// end-to-end encryption). The Rust side is
// crates/relay-client/src/fluxer_bridge/messaging.rs (`messaging.*` methods,
// `messaging.sendWait` and `messaging.protection` events).

import {RelayHost} from '@app/relay/host/RelayHost';
import {makeAutoObservable, observable, runInAction} from 'mobx';

/** How Relay protected one message; the bridge adds it as `relay`. */
export interface RelayMessageMark {
	protection: 'protected' | 'recovered' | 'legacy' | 'unavailable';
	reason?: string;
}

export interface RelaySendWait {
	wait: string;
	headline: string;
	next: string;
}

export interface RelayProtection {
	level: 'protected' | 'open';
	revision: number;
	standing: 'protected' | 'needs_decision' | 'accepted';
}

// messaging.* belongs to messaging, so it is not in the Relay-only method list.
type MessagingMethod = 'messaging.protection' | 'messaging.allowPlain' | 'messaging.keepEncrypted';
type MessagingTopic = 'messaging.sendWait' | 'messaging.protection';

function call<T>(method: MessagingMethod, params: Record<string, unknown>): Promise<T> {
	const invoke = RelayHost.call as unknown as (method: string, params: Record<string, unknown>) => Promise<T>;
	return invoke.call(RelayHost, method, params);
}

function subscribe(topic: MessagingTopic, listener: (value: unknown) => void): () => void {
	const listen = RelayHost.subscribe as unknown as (topic: string, listener: (value: unknown) => void) => () => void;
	return listen.call(RelayHost, topic, listener);
}

interface WaitEvent extends Partial<RelaySendWait> {
	channel_id: string;
}

interface ProtectionEvent extends Partial<RelayProtection> {
	guild_id: string;
}

class RelayMessagingStore {
	/** Channel id to the wait shown above its composer. */
	readonly waits = observable.map<string, RelaySendWait>();
	/** Guild id to its protection, as Relay last said. */
	readonly protections = observable.map<string, RelayProtection>();
	/** Direct conversation to the community it is in, and what Relay said about it. */
	readonly direct = observable.map<string, {guildId: string | null; level: RelayProtection['level']}>();
	/** `guild:revision` the user chose to keep encrypted this run (bar hidden). */
	readonly kept = observable.set<string>();
	busy = false;

	constructor() {
		makeAutoObservable(this, {waits: false, protections: false, direct: false, kept: false});
		if (!RelayHost.connected) return;
		subscribe('messaging.sendWait', (value) => this.onWait(value as WaitEvent));
		subscribe('messaging.protection', (value) => {
			const event = value as ProtectionEvent;
			// The Encryption tab sends only the guild: ask again.
			if (event.level === undefined) {
				this.load(event.guild_id, true);
				return;
			}
			this.protections.set(event.guild_id, {
				level: event.level,
				revision: event.revision ?? 0,
				standing: event.standing ?? 'protected',
			});
		});
	}

	private onWait(event: WaitEvent): void {
		if (event.wait && event.headline) {
			this.waits.set(event.channel_id, {wait: event.wait, headline: event.headline, next: event.next ?? ''});
		} else {
			this.waits.delete(event.channel_id);
		}
	}

	dismissWait(channelId: string): void {
		this.waits.delete(channelId);
	}

	/** Asks Relay once per guild; events keep it current afterwards. */
	load(guildId: string, force = false): void {
		if (!RelayHost.connected || (!force && this.protections.has(guildId))) return;
		call<RelayProtection>('messaging.protection', {guild_id: guildId})
			.then((protection) => runInAction(() => this.protections.set(guildId, protection)))
			.catch(() => {});
	}

	/** The same for a direct conversation, which follows the server it is on. */
	loadDirect(channelId: string): void {
		if (!RelayHost.connected || this.direct.has(channelId)) return;
		call<RelayProtection & {guild_id: string | null}>('messaging.protection', {channel_id: channelId})
			.then(({guild_id, ...protection}) =>
				runInAction(() => {
					this.direct.set(channelId, {guildId: guild_id, level: protection.level});
					if (guild_id) this.protections.set(guild_id, protection);
				}),
			)
			.catch(() => {});
	}

	/** 'open' or 'protected' for a direct conversation; undefined until Relay has said it. */
	directLevel(channelId: string): RelayProtection['level'] | undefined {
		const direct = this.direct.get(channelId);
		return (direct?.guildId ? this.protections.get(direct.guildId)?.level : undefined) ?? direct?.level;
	}

	private choose(method: MessagingMethod, guildId: string): Promise<void> {
		this.busy = true;
		return call<RelayProtection>(method, {guild_id: guildId})
			.then((protection) => {
				runInAction(() => this.protections.set(guildId, protection));
			})
			.finally(() => runInAction(() => (this.busy = false)));
	}

	/** Accepts the announced revision: messages here are sent without end-to-end encryption. */
	allowPlain(guildId: string): Promise<void> {
		return this.choose('messaging.allowPlain', guildId);
	}

	/** Takes the acceptance back: new messages are encrypted again. */
	keepEncrypted(guildId: string): Promise<void> {
		return this.choose('messaging.keepEncrypted', guildId);
	}

	/** Hides the decision bar for this revision until the next start. */
	keep(guildId: string, revision: number): void {
		this.kept.add(`${guildId}:${revision}`);
	}

	isKept(guildId: string, revision: number): boolean {
		return this.kept.has(`${guildId}:${revision}`);
	}
}

export const RelayMessaging = new RelayMessagingStore();
