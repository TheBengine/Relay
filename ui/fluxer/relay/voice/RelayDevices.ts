// SPDX-License-Identifier: AGPL-3.0-or-later
// Relay: the microphones, speakers and cameras in the menus of a call.
//
// Fluxer's menus list what the browser sees and keep the choice in the page.
// Relay's sound and camera run in Rust, which has its own list, its own names
// for the devices and its own saved choice. Used from the `relay-patch` in
// `features/voice/components/VoiceSettingsMenus.tsx`.

import {action, makeObservable, observableRef} from 'mobx';
import type {RelayHostLike} from './RelayHostLike';

export type RelayDeviceKind = 'input' | 'output' | 'camera';

interface Listed {
	deviceId: string;
	label: string;
	isDefault?: boolean;
}

interface Inventory {
	audioInputs?: Array<Listed>;
	audioOutputs?: Array<Listed>;
	cameras?: Array<Listed>;
	selectedAudioInputId?: string | null;
	selectedAudioOutputId?: string | null;
}

export const DEFAULT_DEVICE = 'default';

/** Old profiles saved a device by its name. The id of the one device with that name, else what was saved. */
export function savedDeviceId(devices: ReadonlyArray<{id: string; label: string}>, saved: string): string {
	if (devices.some((device) => device.id === saved)) return saved;
	const named = devices.filter((device) => device.label === saved);
	return named.length === 1 ? named[0]!.id : saved;
}

const MEDIA_KINDS: Record<RelayDeviceKind, MediaDeviceKind> = {
	input: 'audioinput',
	output: 'audiooutput',
	camera: 'videoinput',
};

function asMediaDevice(kind: RelayDeviceKind, deviceId: string, label: string): MediaDeviceInfo {
	const device = {deviceId, label, groupId: '', kind: MEDIA_KINDS[kind]};
	return {...device, toJSON: () => device};
}

export class RelayDevices {
	private inventory: Inventory = {};
	private revision = 0;
	private listening = false;

	constructor(private readonly host: () => RelayHostLike) {
		makeObservable<RelayDevices, 'inventory' | 'accept'>(this, {inventory: observableRef, accept: action});
	}

	/** Asks for the list again; called whenever a menu opens. */
	async refresh(): Promise<void> {
		if (!this.listening) {
			this.listening = true;
			this.host().subscribe('devices', (value) => {
				this.revision += 1;
				this.accept(value);
			});
		}
		this.revision += 1;
		const asked = this.revision;
		const value = await this.host().call('devices.list');
		if (asked === this.revision) this.accept(value);
	}

	private accept(value: unknown): void {
		this.inventory = (value as Inventory | null) ?? {};
	}

	/** The default first, then every device. */
	list(kind: RelayDeviceKind): Array<MediaDeviceInfo> {
		const listed = this.listed(kind);
		const usual = listed.find((device) => device.isDefault)?.label ?? '';
		return [
			// Fluxer writes "Windows default (name)" in the person's language from this.
			Object.assign(asMediaDevice(kind, DEFAULT_DEVICE, usual || 'Default'), {
				fluxerVoiceAudioDevice: {role: 'default', endpointLabel: usual, defaultPlatform: 'windows'},
			}),
			...listed.map((device) => asMediaDevice(kind, device.deviceId, device.label)),
		];
	}

	/** The saved microphone or speaker, also while it is not connected. */
	selected(kind: 'input' | 'output'): string {
		const id = kind === 'input' ? this.inventory.selectedAudioInputId : this.inventory.selectedAudioOutputId;
		if (!id) return DEFAULT_DEVICE;
		return savedDeviceId(
			this.listed(kind).map((device) => ({id: device.deviceId, label: device.label})),
			id,
		);
	}

	/** Used at once, also in a running call, and saved. */
	async select(kind: 'input' | 'output', deviceId: string): Promise<void> {
		await this.host().call('devices.select', {kind, id: deviceId === DEFAULT_DEVICE ? null : deviceId});
	}

	private listed(kind: RelayDeviceKind): Array<Listed> {
		const {audioInputs, audioOutputs, cameras} = this.inventory;
		return {input: audioInputs, output: audioOutputs, camera: cameras}[kind] ?? [];
	}
}
