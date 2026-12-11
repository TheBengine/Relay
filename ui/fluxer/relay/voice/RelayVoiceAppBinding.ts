// SPDX-License-Identifier: AGPL-3.0-or-later
// Relay: ties the Relay voice engine to Fluxer's app stores. Everything that
// needs Fluxer's app modules is here, so the engine, frame tracks and ports
// stay testable on their own. Called from the `relay-patch` lines listed in
// PATCHES.md.

import {setVoiceEngineV2ParticipantAudioLevelSpeaking} from '@app/features/voice/engine/VoiceMediaEngineBridge';
import voiceEngineV2AppVoiceStateAdapter from '@app/features/voice/engine/v2/VoiceEngineV2AppVoiceStateAdapter';
import {ME} from '@fluxer/constants/src/AppConstants';
import type {Room, RoomOptions} from 'livekit-client';
import {RelayHost} from '../host/RelayHost';
import {relayCallState} from './RelayCallState';
import {RelayFrameTracks, type SharedBufferSource} from './RelayFrameTracks';
import type {RelayHostLike} from './RelayHostLike';
import type {RelayRosterEntry, RelayVoiceTarget} from './RelayVoiceEngine';
import {createRelayVoiceRoom} from './RelayVoiceRoom';

const host: RelayHostLike = RelayHost;

let frames: RelayFrameTracks | null = null;

function frameTracks(): RelayFrameTracks {
	if (!frames) {
		// WebView2 delivers shared buffers on window.chrome.webview.
		const webview = (globalThis as unknown as {chrome?: {webview?: SharedBufferSource}}).chrome?.webview ?? null;
		frames = new RelayFrameTracks(host, webview);
	}
	return frames;
}

export function relayHost(): RelayHostLike {
	return host;
}

/** True inside Relay's window (its init script sets the IPC transport). */
export function isRelayShell(): boolean {
	return Boolean((globalThis as unknown as {__relayTransport?: unknown}).__relayTransport);
}

/** For the `relay-patch` in VoiceEngineV2AppConnectionHostAdapter. */
export function createRelayVoiceRoomForApp(roomOptions: RoomOptions, target: RelayVoiceTarget): Room {
	relayCallState.start(host);
	return createRelayVoiceRoom(roomOptions, target, {
		host,
		frames: frameTracks(),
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
