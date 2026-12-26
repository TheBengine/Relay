# Edits in Fluxer's own files for Relay calls

The edits are real patch files in `ui/fluxer-patches/voice/`, made against
Fluxer commit 506ff4b (see `ui/fluxer/UPSTREAM.md`) and applied by
`scripts/build-web-ui.sh`. Every changed place carries a
`// relay-patch: <reason>` comment. All new code lives in this folder, which
the build copies to `fluxer_app/src/relay/voice` (imported as
`@app/relay/voice/...`); the patches only route into it.

The rule behind every edit: in a Relay call, sound, camera and screen sharing
are run by Relay's Rust core. The page shows the call and sends button presses
to Rust over `relay.invoke`; it never gets audio, keys or the media server.

| Patch | Fluxer file | What it does |
| --- | --- | --- |
| 001-relay-server-update | `src/features/voice/events/VoiceServerUpdate.ts` | Accepts `VOICE_SERVER_UPDATE` with `relay: true` (token `relay`, endpoint `wss://relay.invalid`) and passes the flag on. |
| 002-relay-room | `src/features/voice/engine/v2/VoiceEngineV2AppConnectionHostAdapter.ts` | `VoiceServerUpdateData.relay`; a Relay update makes the room with `createRelayVoiceRoomForApp` (engine plugged in through `RoomOptions.createEngine`, the door Fluxer's P2P mesh uses), and raises the `VOICE_SERVER_UPDATE` timeout to 20s in Relay mode for Iroh + MLS joins. `room.connect` then runs as usual and opens no socket. The region hot-swap path never runs (Relay reports no region change). |
| 003-relay-ports | `src/features/voice/engine/v2/VoiceEngineV2AppProductionHostPorts.ts` | Media and subscription ports go to Rust in a Relay room (Fluxer's own ports otherwise); inside Relay's window the device port always lists Relay's devices. |
| 004-relay-share-picker | `src/features/voice/components/modals/ScreenSharePickerModal.tsx` | In a Relay call, "Share screen" and "Change source" open `RelaySharePicker` (built from Fluxer's Modal, SegmentedTabs, PickerGrid and Switch) instead of falling back to the page's `getDisplayMedia`. |
| 005-relay-encryption-badge | `src/features/voice/components/VoiceE2EEIndicator.tsx` | Inside Relay's window every room shows as encrypted; while Rust reports a pause (sound stopped until the new call key is in) the badge turns to the broken style with Rust's text as its tooltip. |
| 006-relay-first-join | `src/features/voice/engine/MediaEngineFacade.ts` | Before the first join, `relayBeforeFirstJoin` offers "Set up your sound" once (`RelayScreens.openSoundSetup`), same rule as egui. |
| 007-relay-connection-line | `src/features/voice/components/voice_connection_status/VoiceConnectionStatusInner.tsx` | In a Relay call `RelayConnectionLine` replaces Fluxer's latency badge (Fluxer's latency history stays empty). |
| 008-relay-member-menu | `src/features/ui/action_menu/VoiceParticipantContextMenu.tsx` | In a Relay call the member menu gets `RelayVoiceMemberMenuItems` after Fluxer's volume group (Priority speaker, Whisper, Shout to this room, Stop whispering, Squads…). |
| 009-relay-microphone | `src/features/voice/engine/v2/VoiceEngineV2AppMediaExecutionAdapter.tsx` | Inside Relay's window the microphone permission warm-up answers granted without asking the browser, and in a Relay room microphone on/off goes to the room's local participant (Rust) instead of capturing in the page. Found in the first Windows run: WebView2 refused `getUserMedia` and Fluxer showed "Microphone permission required" over a working Relay call. |
| 010-relay-call-sounds | `src/features/notification/utils/SoundUtils.ts` | Inside Relay's window Fluxer does not play the sounds Relay's Rust core already plays through Relay's output device and sound settings: mute, unmute, deafen, undeafen, someone joins, leaves or is moved, call ended. The other page sounds are handled by the Relay-only patch relay_only/007 on `Sound.ts` (messages and the incoming-call ring through Rust, the rest silent); this patch stays as a second guard. |
| 011-relay-voice-settings-button | `src/features/voice/components/voice_connection_status/VoiceConnectionStatusInner.tsx` | In a Relay call the audio processing button shows as on (Relay's noise suppression is always on) and opens Relay's Voice & Video settings instead of Fluxer's audio processing dialog. |
| 012-relay-share-picker-hover | `src/features/voice/components/modals/ScreenSharePickerModal.module.css` | The "Share" button on a picker card sits above the placeholder icon, and the icon fades out on hover, so the button replaces it (Fluxer drew the icon on top of the button). |
| 013-relay-camera-button | `src/features/voice/components/voice_connection_status/LocalParticipantControls.tsx`, `src/features/voice/components/VoiceControlBar.tsx` | Inside Relay's window the camera button turns the camera on straight away (Rust opens the camera chosen in Relay's settings) instead of Fluxer's preview, which asks the browser and finds no camera in WebView2. |
| 014-relay-camera-preview | `src/features/voice/components/modals/CameraPreviewModal.tsx` | Inside Relay's window every other way into Fluxer's camera preview ("Preview camera" in the camera menu, the lobby sheets) opens `RelayCameraPreview` instead: a short dialog that turns Relay's camera on or off. Fluxer's preview asked the browser and always showed "Failed to start camera preview" in WebView2. |
| 015-relay-single-seat | `src/features/voice/engine/VoiceChannelConnector.tsx` | Inside Relay's window `checkMultipleConnections` skips Fluxer's multi-device confirmation modal ("already connected from 1 other device"), because Relay keeps one voice seat per server and replaces any stale seat automatically. |
| 016-relay-reconnecting | `src/features/voice/components/voice_connection_status/VoiceConnectionStatusInner.tsx` | In a Relay call the panel says "Reconnecting..." from the moment Rust reports that the sound is gone until it is back, instead of staying on "In voice chat"; the page's own connection never drops while Rust repairs the call. |
| 017-relay-keep-mute | `src/features/voice/engine/VoiceChannelConnector.tsx` | A join and a sync say "muted" whenever the person's own mute is on. Fluxer reads it from the voice engine, which forgets its audio controls when a call ends, so the next call in the same run started with an open microphone. Unlike the others this one is not limited to Relay's window: the fault is in Fluxer itself. |
| 018-relay-device-menus | `src/features/voice/components/VoiceSettingsMenus.tsx` | The microphone, speaker and camera menus of a call list Relay's devices (`RelayDevices`, from `devices.list`). A microphone or speaker chosen there is sent to Rust (`devices.select`), which switches at once and saves it; a chosen camera now has an id that `call.startCamera` knows. |
| 019-relay-sound-menus | `src/features/voice/components/VoiceSettingsMenus.tsx` | The volumes, push-to-talk and input level in the menus of a call are Relay's own (`RelayCallAudio`, `audio.quick.patch`, `audio.level`) and used at once. Relay's noise filter stands where Fluxer has its input profile, which only sets the browser's filters. |
| 020-relay-phone-screen | `src/features/voice/components/VoiceParticipantTile.tsx` | On a phone that shares its own screen, our own tile says that the preview is paused instead of showing the screen in itself without end. The share button there opens Android's own question instead of `RelaySharePicker`. No effect on a PC. |

Local media needs no patch: `RelayLocalParticipant.ts` replaces the room's
local participant methods (`setMicrophoneEnabled`, `setCameraEnabled`,
`setScreenShareEnabled`, `publishTrack`, the `is…Enabled` getters), so every
path in Fluxer that turns a microphone, camera or share on ends in Rust.

## Checked

With the patches applied to a full Fluxer checkout at 506ff4b, and the
`ui/fluxer/relay` folders of this branch and the Relay-only branch copied to
`fluxer_app/src/relay`, `tsc --noEmit` reports no error in any patched file
or in `src/relay/` (the build script leaves out the `*.test.ts` files; after
a full build, with Fluxer's generated files in place, `tsc` reports no error
at all; checked again with patches 010 and 011).

## Per-person volume

Fluxer's volume slider only writes its own `ParticipantVolume` store, which
sets the volume of livekit tracks the page plays; a Relay call has none.
`RelayParticipantVolume.ts` (started from `RelayVoiceAppBinding`) asks Rust
for the volume Relay saved for each person in the call (`call.userVolumes`,
the same value the old app uses), sets the slider to it, and sends every
slider move or local mute to Rust (`call.setUserVolume`). Rust also applies
the saved volumes to everyone in the call's room on every snapshot, as the
old app does.

## Still to do

- Hide in Relay mode: Fluxer's push-to-talk keybinding page and region menu,
  entrance sounds, stage channels, soundboard, camera effects, voice messages.
- Custom join sounds (the egui app's per-person join sound, which replaces
  the plain join cue) are not played in this window yet.

## Not edited

`livekit-client` itself.
