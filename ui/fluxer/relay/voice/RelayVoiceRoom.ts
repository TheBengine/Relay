// SPDX-License-Identifier: AGPL-3.0-or-later
// Relay: a livekit-client Room whose engine is Relay's (like Fluxer's
// `createVoiceMeshRoom`). Used from the `relay-patch` in
// `features/voice/engine/v2/VoiceEngineV2AppConnectionHostAdapter.ts`.

import {Room, RoomEvent, type RoomOptions} from 'livekit-client';
import {guardRelayLocalParticipant} from './RelayLocalParticipant';
import {RelayVoiceEngine, type RelayVoiceDeps, type RelayVoiceTarget} from './RelayVoiceEngine';

export function createRelayVoiceRoom(roomOptions: RoomOptions, target: RelayVoiceTarget, deps: RelayVoiceDeps): Room {
	const room = new Room({
		...roomOptions,
		// Media keys stay in Rust; nothing in this room is encrypted or sent by the page.
		e2ee: undefined,
		encryption: undefined,
		dynacast: false,
		adaptiveStream: false,
		publishDefaults: {...roomOptions.publishDefaults, simulcast: false, backupCodec: false},
		createEngine: (options) => new RelayVoiceEngine(options, target, deps),
	});
	// No capture in the page: every local media call goes to Rust.
	const local = deps.local ?? (() => ({microphone: false, camera: false, sharing: false}));
	guardRelayLocalParticipant(room.localParticipant as never, deps.host, local);
	room.on(RoomEvent.Connected, () => {
		if (room.engine instanceof RelayVoiceEngine) room.engine.start(room);
	});
	RelayVoiceEngine.markRoom(room);
	return room;
}

export function isRelayVoiceRoom(room: Room | null | undefined): boolean {
	return RelayVoiceEngine.isRelayRoom(room);
}
