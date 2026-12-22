// SPDX-License-Identifier: AGPL-3.0-or-later
// Relay: Fluxer's voice engine host ports, pointed at Relay's Rust engine
// while the call is a Relay call.
//
// `packages/voice_engine_v2` keeps driving the call state machine and calls
// these ports. In a Relay room no browser capture starts: microphone, camera,
// screen share, output device and per-person volume go to `relay.invoke`.
// Used from the `relay-patch` in
// `features/voice/engine/v2/VoiceEngineV2AppProductionHostPorts.ts`.

import type {DevicePort, LiveKitMediaPort, SubscriptionPort} from '@fluxer/voice_engine_v2/src/ports';
import type {
	VoiceEngineV2CameraOptions,
	VoiceEngineV2DeviceInventory,
	VoiceEngineV2MicrophoneOptions,
	VoiceEngineV2OutputDeviceOptions,
	VoiceEngineV2ParticipantVolumeOptions,
	VoiceEngineV2RemoteTrackSubscriptionOptions,
	VoiceEngineV2ScreenOptions,
} from '@fluxer/voice_engine_v2/src/protocol/types';
import type {RelayHostLike} from './RelayHostLike';

/** What the user picked in the screen share picker, with Relay's extras. */
export interface RelayScreenChoice {
	sourceId: string;
	/** Share the application's own sound with the screen. */
	applicationAudio: boolean;
	/** One layered VP9 stream so viewers on slow connections get a smaller layer. */
	layered: boolean;
}

let screenChoice: RelayScreenChoice | null = null;

/** Set by the picker (`relay-patch` in the screen share picker modal). */
export function setRelayScreenChoice(choice: RelayScreenChoice | null): void {
	screenChoice = choice;
}

export function relayScreenChoice(): RelayScreenChoice | null {
	return screenChoice;
}

/** `user_<user>_<connection>` to the user snowflake. */
export function userOfIdentity(identity: string): string | null {
	return identity.match(/^user_(\d+)_/)?.[1] ?? null;
}

export function relayMediaPort(inner: LiveKitMediaPort, isRelay: () => boolean, host: RelayHostLike): LiveKitMediaPort {
	const relay = <T>(fallback: () => Promise<T>, own: () => Promise<T>) => (isRelay() ? own() : fallback());
	const call = async (method: string, params?: Record<string, unknown>) => {
		await host.call(method, params);
	};
	return {
		prewarm: () => relay(() => inner.prewarm(), async () => undefined),
		connect: (options) => inner.connect(options),
		disconnect: (reason) => inner.disconnect(reason),
		publishMicrophone: (options: VoiceEngineV2MicrophoneOptions) =>
			relay(
				() => inner.publishMicrophone(options),
				// Relay's capture, noise suppression and voice chain run in Rust and
				// start with the call; "publishing" only means "not muted".
				() => call('call.setMicrophoneEnabled', {enabled: true}),
			),
		unpublishMicrophone: () =>
			relay(
				() => inner.unpublishMicrophone(),
				() => call('call.setMicrophoneEnabled', {enabled: false}),
			),
		setMicrophoneEnabled: (enabled: boolean) =>
			relay(
				() => inner.setMicrophoneEnabled(enabled),
				() => call('call.setMicrophoneEnabled', {enabled}),
			),
		publishCamera: (options: VoiceEngineV2CameraOptions) =>
			relay(
				() => inner.publishCamera(options),
				() => call('call.startCamera', options.deviceId ? {deviceId: options.deviceId} : {}),
			),
		updateCameraEncoding: (options) => relay(() => inner.updateCameraEncoding(options), async () => undefined),
		unpublishCamera: (options?: VoiceEngineV2CameraOptions) =>
			relay(
				() => inner.unpublishCamera(options),
				() => call('call.stopCamera'),
			),
		publishScreen: (options: VoiceEngineV2ScreenOptions) =>
			relay(
				() => inner.publishScreen(options),
				async () => {
					const choice = screenChoice;
					if (!choice) throw new Error('Choose a screen or window to share first.');
					await call('call.startScreen', {...choice});
				},
			),
		updateScreenEncoding: (options) => relay(() => inner.updateScreenEncoding(options), async () => undefined),
		unpublishScreen: () =>
			relay(
				() => inner.unpublishScreen(),
				() => call('call.stopScreen'),
			),
		// Application sound is part of call.startScreen in Relay.
		publishScreenAudio: (options) => relay(() => inner.publishScreenAudio(options), async () => undefined),
		unpublishScreenAudio: () => relay(() => inner.unpublishScreenAudio(), async () => undefined),
		setOutputDevice: (options: VoiceEngineV2OutputDeviceOptions) =>
			relay(
				() => inner.setOutputDevice(options),
				// The media engine may replay its browser default at join. Only
				// the device menu may explicitly clear a pinned output.
				async () => {
					if (options.deviceId && options.deviceId !== 'default') {
						await call('devices.select', {kind: 'output', id: options.deviceId});
					}
				},
			),
		// Relay calls carry no data channel from the page.
		publishData: (options) => relay(() => inner.publishData(options), async () => undefined),
	};
}

export function relaySubscriptionPort(inner: SubscriptionPort, isRelay: () => boolean, host: RelayHostLike): SubscriptionPort {
	return {
		async setParticipantVolume(options: VoiceEngineV2ParticipantVolumeOptions): Promise<void> {
			if (!isRelay()) return inner.setParticipantVolume(options);
			const userId = userOfIdentity(options.participantIdentity);
			if (!userId || !Number.isFinite(options.volume)) return;
			await host.call('call.setUserVolume', {userId, volume: Math.min(2, Math.max(0, options.volume))});
		},
		async setRemoteTrackSubscription(options: VoiceEngineV2RemoteTrackSubscriptionOptions): Promise<void> {
			// Rust decodes what op 4's viewer_stream_keys and the visible call
			// view ask for; the page has nothing to subscribe to.
			if (!isRelay()) return inner.setRemoteTrackSubscription(options);
		},
	};
}

/** Fluxer's device menus list Windows devices as Relay's Rust side sees them. */
export function relayDevicePort(host: RelayHostLike): DevicePort {
	const select = async (kind: 'input' | 'output' | 'camera', id: string | null) => {
		await host.call('devices.select', {kind, id});
	};
	return {
		enumerateDevices: async () => (await host.call('devices.list')) as VoiceEngineV2DeviceInventory,
		selectAudioInput: (deviceId) => select('input', deviceId),
		selectAudioOutput: (deviceId) => select('output', deviceId),
		selectCamera: (deviceId) => select('camera', deviceId),
	};
}
