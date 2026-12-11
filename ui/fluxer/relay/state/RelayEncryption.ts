// SPDX-License-Identifier: AGPL-3.0-or-later
//
// The Encryption tab's view of Relay's end-to-end encryption state. All
// crypto runs in Rust; this store mirrors what the egui Encryption page shows
// and sends the person's decisions. Rust pushes topic `e2ee` whenever the
// status changes, and the store reloads.

import {makeAutoObservable, runInAction} from 'mobx';
import type {RelayMethod} from '../host/methods';
import {RelayError, RelayHost} from '../host/RelayHost';
import type {
	BackupEvent,
	E2eeOwnDevices,
	E2eePerson,
	E2eeStatus,
	ProtectionState,
	TransferState,
} from './E2eeTypes';

class RelayEncryption {
	status: E2eeStatus | null = null;
	people: Array<E2eePerson> = [];
	devices: E2eeOwnDevices | null = null;
	protection: ProtectionState | null = null;
	backup: BackupEvent = {pending: false};
	transfer: TransferState | null = null;
	/** People whose device list is open ("Verify", "Devices", "Review"). */
	expanded = new Set<string>();
	/** Devices with an action in flight, keyed `user:device`. */
	pending = new Set<string>();
	error: RelayError | null = null;
	private unsubscribe: Array<() => void> = [];

	constructor() {
		makeAutoObservable(this, {}, {autoBind: true});
	}

	async open(): Promise<void> {
		if (this.unsubscribe.length === 0) {
			this.unsubscribe = [
				RelayHost.subscribe('e2ee', () => void this.reload()),
				RelayHost.subscribe('e2ee.backup', (value) => runInAction(() => (this.backup = value as BackupEvent))),
				RelayHost.subscribe('e2ee.transfer', (value) => runInAction(() => (this.transfer = value as TransferState))),
			];
		}
		await this.reload();
	}

	close(): void {
		for (const stop of this.unsubscribe) stop();
		this.unsubscribe = [];
	}

	async reload(): Promise<void> {
		try {
			const status = await RelayHost.call<E2eeStatus>('e2ee.status');
			const [people, devices, protection, transfer] = status.connected
				? await Promise.all([
						RelayHost.call<{people: Array<E2eePerson>}>('e2ee.people'),
						RelayHost.call<E2eeOwnDevices>('e2ee.devices'),
						RelayHost.call<ProtectionState | null>('protection.get'),
						RelayHost.call<TransferState>('e2ee.transfer.get'),
					])
				: [{people: []}, null, null, await RelayHost.call<TransferState>('e2ee.transfer.get')];
			runInAction(() => {
				this.status = status;
				this.people = people.people;
				this.devices = devices;
				this.protection = protection;
				this.transfer = transfer;
				this.pending.clear();
			});
		} catch (error) {
			runInAction(() => (this.error = error as RelayError));
		}
	}

	toggle(userId: string): void {
		if (this.expanded.has(userId)) this.expanded.delete(userId);
		else this.expanded.add(userId);
	}

	/** "Review changes": open everyone whose new code waits for a decision. */
	reviewChanges(): void {
		for (const person of this.people) if (person.needs_review) this.expanded.add(person.user_id);
	}

	isPending(userId: string, deviceId: string): boolean {
		return this.pending.has(`${userId}:${deviceId}`);
	}

	/** Device actions; the next `e2ee` push clears the spinner, as the egui page's 10 s wait does. */
	async deviceAction(
		method: 'e2ee.trust.accept' | 'e2ee.verify.remove' | 'e2ee.verify.confirm',
		params: {user_id: string; device_id: string; fingerprint?: string; pasted?: string},
	): Promise<boolean> {
		const key = `${params.user_id}:${params.device_id}`;
		this.pending.add(key);
		this.error = null;
		try {
			await RelayHost.call(method, params);
			setTimeout(() => runInAction(() => this.pending.delete(key)), 10_000);
			return true;
		} catch (error) {
			runInAction(() => {
				this.pending.delete(key);
				this.error = error as RelayError;
			});
			return false;
		}
	}

	async call(method: RelayMethod, params: Record<string, unknown> = {}): Promise<boolean> {
		this.error = null;
		try {
			await RelayHost.call(method, params);
			return true;
		} catch (error) {
			runInAction(() => (this.error = error as RelayError));
			return false;
		}
	}
}

export default new RelayEncryption();
