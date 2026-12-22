// SPDX-License-Identifier: AGPL-3.0-or-later
// Relay: ties the Relay voice engine to Fluxer's app stores. Everything that
// needs Fluxer's app modules is here, so the engine, frame tracks and ports
// stay testable on their own. Called from the `relay-patch` lines listed in
// PATCHES.md.

import * as ToastCommands from '@app/features/ui/commands/ToastCommands';
import {setVoiceEngineV2ParticipantAudioLevelSpeaking} from '@app/features/voice/engine/VoiceMediaEngineBridge';
import voiceEngineV2AppVoiceStateAdapter from '@app/features/voice/engine/v2/VoiceEngineV2AppVoiceStateAdapter';
import ParticipantVolume from '@app/features/voice/state/ParticipantVolume';
import {ME} from '@fluxer/constants/src/AppConstants';
import type {Room, RoomOptions} from 'livekit-client';
import {reaction} from 'mobx';
import {RelayHost} from '../host/RelayHost';
import {relayCallState} from './RelayCallState';
import {RelayFrameTracks, type SharedBufferSource} from './RelayFrameTracks';
import type {RelayHostLike} from './RelayHostLike';
import {RelayParticipantVolumeSync} from './RelayParticipantVolume';
import type {RelayRosterEntry, RelayVoiceTarget} from './RelayVoiceEngine';
import {createRelayVoiceRoom} from './RelayVoiceRoom';

const host: RelayHostLike = RelayHost;

let frames: RelayFrameTracks | null = null;
let errorReactionStarted = false;

function frameTracks(): RelayFrameTracks {
	if (!frames) {
		// WebView2 delivers shared buffers on window.chrome.webview.
		const webview = (globalThis as unknown as {chrome?: {webview?: SharedBufferSource}}).chrome?.webview ?? null;
		frames = new RelayFrameTracks(host, webview);
	}
	return frames;
}

function ensureCallRuntime(): RelayFrameTracks {
	relayCallState.start(host);
	if (!errorReactionStarted) {
		errorReactionStarted = true;
		reaction(
			() => relayCallState.error,
			(message) => {
				if (!message) return;
				ToastCommands.error(message);
				relayCallState.clearError();
			},
			{fireImmediately: true},
		);
	}
	return frameTracks();
}

let volumes: {sync: RelayParticipantVolumeSync; target: RelayVoiceTarget} | null = null;

/** Per-person volume follows Relay's saved values for everyone in the call. */
function followVolumes(target: RelayVoiceTarget): void {
	const learn = () => {
		if (!volumes) return;
		const {guildId, channelId} = volumes.target;
		const people = Object.values(voiceEngineV2AppVoiceStateAdapter.getAllVoiceStatesInChannel(guildId ?? ME, channelId))
			.map((state) => state.user_id)
			.filter((id) => id !== volumes?.target.userId);
		void volumes.sync.learn(people);
	};
	if (!volumes) {
		volumes = {sync: new RelayParticipantVolumeSync(host, ParticipantVolume), target};
		volumes.sync.start();
		voiceEngineV2AppVoiceStateAdapter.subscribe(learn);
	}
	volumes.target = target;
	learn();
}

export function relayHost(): RelayHostLike {
	return host;
}

export {isRelayShell} from './RelayShell';

/** For the `relay-patch` in VoiceEngineV2AppConnectionHostAdapter. */
export function createRelayVoiceRoomForApp(roomOptions: RoomOptions, target: RelayVoiceTarget): Room {
	const tracks = ensureCallRuntime();
	followVolumes(target);
	return createRelayVoiceRoom(roomOptions, target, {
		host,
		frames: tracks,
		roster: (): ReadonlyArray<RelayRosterEntry> =>
			Object.values(voiceEngineV2AppVoiceStateAdapter.getAllVoiceStatesInChannel(target.guildId ?? ME, target.channelId)).map(
				(state) => ({
					connectionId: state.connection_id,
					userId: state.user_id,
					selfMute: state.self_mute === true,
					selfVideo: state.self_video === true,
					selfStream: state.self_stream === true,
				}),
			),
		subscribeRoster: (listener) => voiceEngineV2AppVoiceStateAdapter.subscribe(listener),
		setSpeaking: (identity, speaking) => {
			setVoiceEngineV2ParticipantAudioLevelSpeaking(identity, speaking);
		},
		local: () => ({
			microphone: !relayCallState.muted,
			camera: relayCallState.camera,
			sharing: relayCallState.sharing,
		}),
	});
}
