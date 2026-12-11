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

## 4. `src/features/voice/components/modals/screen_share_picker_modal/DesktopSourceLoader.ts`

The page runs without `window.electron`, so `getElectronAPI()` is null and the
picker would show nothing. Before that check, in both loaders:

```ts
if (isRelayShell()) {                                // relay-patch: sources come from Rust
	return (await RelayHost.call('devices.screens', {thumbnails: !listOnly})) as Array<DesktopSource>;
}
```

Rust answers with Fluxer's `DesktopSource` shape: `{id, name, thumbnailDataUrl?}`.

## 5. Screen share picker (`WebStreamSetupModal.tsx`)

- On "Go live", call `setRelayScreenChoice({sourceId, applicationAudio, layered})`
  before Fluxer starts the share. `relayMediaPort` refuses to start a share
  without it.
- Add two Relay rows under the source grid (component in this folder):
  "Share application sound" and "Layered video (VP9)", starting from the same
  values Relay's egui share picker uses today.
- Hide Fluxer's per-window audio notice and software-encode notice in Relay
  mode; Relay's Rust side decides both.

## 6. `src/features/voice/components/VoiceE2EEIndicator.tsx`

In a Relay call, read the badge from the `call` host event (`encryption`:
`on`, `paused`) instead of `computeChannelE2EEStatus`. "Paused" shows the
broken style with Relay's own text ("Encryption paused while keys change").

## 7. Things turned off in Relay mode

- Fluxer's join/leave/mute sounds: Rust already plays Relay's cues.
- Push-to-talk keybinding page and region menu: Relay's push-to-talk lives in
  Rust (Voice & video settings, owned by the Relay-only thread); Relay has no
  regions.
- Stage channels, soundboard, entrance sounds, camera effects, voice messages
  (see the mapping doc, "Not in this stage").

## Not edited

`livekit-client` itself. `RelayVoiceEngine` plugs in through
`RoomOptions.createEngine`, the same door Fluxer's own P2P mesh uses.
