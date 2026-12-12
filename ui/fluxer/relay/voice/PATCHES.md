# Edits in Fluxer's own files for Relay calls

Read against Fluxer commit 506ff4b. Every edit is small and carries a
`// relay-patch: <reason>` comment so it can be found and re-applied when
Fluxer moves. All new code lives in this folder; the edits only route into it.

The rule behind every edit: in a Relay call, sound, camera and screen sharing
are run by Relay's Rust core. The page shows the call and sends button presses
to Rust over `relay.invoke`; it never gets audio, keys or the media server.

## 1. `src/features/voice/events/VoiceServerUpdate.ts`

Relay's bridge sends `VOICE_SERVER_UPDATE` with `relay: true`, token `relay`
and endpoint `wss://relay.invalid`. Add a third payload type and pass the flag
on:

```ts
interface VoiceServerUpdateRelayPayload {           // relay-patch: Relay calls
	relay: true;
	p2p?: undefined;
	token: string;
	endpoint: string;
	connection_id: string;
	guild_id?: string;
	channel_id?: string;
}
// ...
if ('relay' in data && data.relay === true) {       // relay-patch: Relay calls
	engine.handleVoiceServerUpdate({...data, e2ee_key: null, relay: true});
	return;
}
```

## 2. `src/features/voice/engine/v2/VoiceEngineV2AppConnectionHostAdapter.ts`

- `VoiceServerUpdateData` gets `relay?: boolean; // relay-patch`.
- Where the room is made (line ~535, `raw.ice_servers ? createVoiceMeshRoom(...) : new LiveKitRoom(...)`):

```ts
const room = raw.relay                               // relay-patch: Relay calls
	? createRelayVoiceRoomForApp(roomOptions, {guildId, channelId: resolvedChannelId})
	: raw.ice_servers ? createVoiceMeshRoom(...) : new LiveKitRoom(roomOptions);
```

`room.connect(endpoint, token)` then runs as usual; `RelayVoiceEngine.join`
answers it without opening any socket. The region hot-swap path (line ~672)
never runs, because Relay's bridge never reports a region change.

## 3. `src/features/voice/engine/v2/VoiceEngineV2AppProductionHostPorts.ts`

In `createVoiceEngineV2AppProductionHostPorts`, wrap three ports:

```ts
const isRelay = () => isRelayVoiceRoom(options.getRoom());   // relay-patch
media: relayMediaPort(media, isRelay, RelayHost),
subscriptions: relaySubscriptionPort(options.subscriptions, isRelay, RelayHost),
devices: relayDevicePort(createVoiceEngineV2AppDevicesAdapter(), isRelay, RelayHost),
```

Outside a Relay room the wrappers hand every call to Fluxer's own port.

## 4. `src/features/voice/components/modals/ScreenSharePickerModal.tsx`

Fluxer's picker reads `window.electron` and its native audio add-ons in many
places, and without them falls back to the browser's `getDisplayMedia`. In a
Relay call neither may run. At the top of `openScreenSharePickerModal` and
`openScreenShareSourceSwitcherModal`:

```ts
if (isRelayVoiceRoom(VoiceRuntime.room)) {           // relay-patch: Relay's own picker
	openRelaySharePicker(relayHost(), 'start');      // 'switch' in the switcher
	return;
}
```

`components/RelaySharePicker.tsx` is built from Fluxer's Modal, SegmentedTabs,
PickerGrid and Switch, so it looks the same. It lists `devices.screens`
(Electron-style ids `screen:<n>` / `window:<n>`, Fluxer's `DesktopSource`
shape) and has Relay's two switches: "Share application sound" (windows only)
and "Layered video (VP9)", starting from Relay's saved screen options (the
`extras` event). "Go Live" calls `call.startScreen` directly.

## 5. Local media: no edit needed

`RelayVoiceRoom` replaces the room's local participant methods
(`setMicrophoneEnabled`, `setCameraEnabled`, `setScreenShareEnabled`,
`publishTrack`) and its `is…Enabled` getters (`RelayLocalParticipant.ts`).
Whatever path in Fluxer turns a microphone, camera or share on or off ends in
Rust, and the page never captures. The media port wrappers in step 3 are the
second line for code that goes through voice_engine_v2 instead.

## 6. `src/features/voice/components/VoiceE2EEIndicator.tsx`

In a Relay call the badge reads `relayCallState.encryptionPaused` instead of
`computeChannelE2EEStatus`: null shows the encrypted style; a text shows the
broken style with that text from Rust (sound is stopped until the new call key
is in). Relay calls are always end-to-end encrypted, so there is no "none".

## 7. `src/features/voice/engine/MediaEngineFacade.ts` (first join)

In `connectToVoiceChannel`, after the preflight checks and before
`checkP2pConsent`:

```ts
if (isRelayShell()) {                                // relay-patch: "Set up your sound" once
	await relayBeforeFirstJoin(relayHost(), () => RelayScreens.openSoundSetup(), {
		alreadyInCall: VoiceRuntime.room !== null,
	});
}
```

Same rule as egui: offered once, before the call takes the devices; the join
goes on when the dialog closes, finished or skipped.

## 8. `src/features/voice/components/voice_connection_status/VoiceConnectionStatusInner.tsx`

In a Relay call render `<RelayConnectionLine />` in place of Fluxer's latency
badge (it reads `MediaEngine.latencyHistory`, which Relay does not fill).

## 9. `src/features/ui/action_menu/VoiceParticipantContextMenu.tsx`

After Fluxer's volume slider group, in a Relay call:
`<RelayVoiceMemberMenuItems userId currentUserId roomUserIds onClose />`
(Priority speaker, Whisper, Shout to this room, Stop whispering, Squads…).
Fluxer's own "entrance sound" submenu is hidden in Relay mode.

Open point: Fluxer's per-person volume slider keeps its own saved value
(`ParticipantVolume`), Relay keeps one per server and person in Rust. The
subscription port sends every change to Rust already; still to do is starting
the slider from Rust's saved value (add volumes to the `extras` event).

## 10. Things turned off in Relay mode

- Fluxer's join/leave/mute sounds: Rust already plays Relay's cues.
- Push-to-talk keybinding page and region menu: Relay's push-to-talk lives in
  Rust (Voice & video settings, owned by the Relay-only thread); Relay has no
  regions.
- Stage channels, soundboard, entrance sounds, camera effects, voice messages
  (see the mapping doc, "Not in this stage").

## Not edited

`livekit-client` itself. `RelayVoiceEngine` plugs in through
`RoomOptions.createEngine`, the same door Fluxer's own P2P mesh uses.
