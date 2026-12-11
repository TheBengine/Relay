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
| 002-relay-room | `src/features/voice/engine/v2/VoiceEngineV2AppConnectionHostAdapter.ts` | `VoiceServerUpdateData.relay`; a Relay update makes the room with `createRelayVoiceRoomForApp` (engine plugged in through `RoomOptions.createEngine`, the door Fluxer's P2P mesh uses). `room.connect` then runs as usual and opens no socket. The region hot-swap path never runs (Relay reports no region change). |
| 003-relay-ports | `src/features/voice/engine/v2/VoiceEngineV2AppProductionHostPorts.ts` | Media and subscription ports go to Rust in a Relay room (Fluxer's own ports otherwise); inside Relay's window the device port always lists Relay's devices. |
| 004-relay-share-picker | `src/features/voice/components/modals/ScreenSharePickerModal.tsx` | In a Relay call, "Share screen" and "Change source" open `RelaySharePicker` (built from Fluxer's Modal, SegmentedTabs, PickerGrid and Switch) instead of falling back to the page's `getDisplayMedia`. |
| 005-relay-encryption-badge | `src/features/voice/components/VoiceE2EEIndicator.tsx` | Inside Relay's window every room shows as encrypted; while Rust reports a pause (sound stopped until the new call key is in) the badge turns to the broken style with Rust's text as its tooltip. |
| 006-relay-first-join | `src/features/voice/engine/MediaEngineFacade.ts` | Before the first join, `relayBeforeFirstJoin` offers "Set up your sound" once (`RelayScreens.openSoundSetup`), same rule as egui. |
| 007-relay-connection-line | `src/features/voice/components/voice_connection_status/VoiceConnectionStatusInner.tsx` | In a Relay call `RelayConnectionLine` replaces Fluxer's latency badge (Fluxer's latency history stays empty). |
| 008-relay-member-menu | `src/features/ui/action_menu/VoiceParticipantContextMenu.tsx` | In a Relay call the member menu gets `RelayVoiceMemberMenuItems` after Fluxer's volume group (Priority speaker, Whisper, Shout to this room, Stop whispering, Squads…). |
| 009-relay-microphone | `src/features/voice/engine/v2/VoiceEngineV2AppMediaExecutionAdapter.tsx` | Inside Relay's window the microphone permission warm-up answers granted without asking the browser, and in a Relay room microphone on/off goes to the room's local participant (Rust) instead of capturing in the page. Found in the first Windows run: WebView2 refused `getUserMedia` and Fluxer showed "Microphone permission required" over a working Relay call. |

Local media needs no patch: `RelayLocalParticipant.ts` replaces the room's
local participant methods (`setMicrophoneEnabled`, `setCameraEnabled`,
`setScreenShareEnabled`, `publishTrack`, the `is…Enabled` getters), so every
path in Fluxer that turns a microphone, camera or share on ends in Rust.

## Checked

With the patches applied to a full Fluxer checkout at 506ff4b, and the
`ui/fluxer/relay` folders of this branch and the Relay-only branch copied to
`fluxer_app/src/relay`, `tsc --noEmit` reports no error in any patched file
or in `src/relay/` other than the `*.test.ts` files (vitest is not installed
in Fluxer's app). The remaining errors are files Fluxer generates during its
own build (translations, SVG masks, wasm bindings).

## Still to do

- Fluxer's noise suppression button next to the call status opens Fluxer's
  own audio processing dialog; in a Relay call it should open Relay's voice
  settings instead.
- Turn off in Relay mode: Fluxer's join/leave/mute sounds (Rust plays Relay's
  cues), its push-to-talk keybinding page and region menu, entrance sounds,
  stage channels, soundboard, camera effects, voice messages.
- Per-person volume: Fluxer's slider keeps its own saved value; Relay keeps one
  per server and person in Rust. Changes already reach Rust through the
  subscription port; the slider still starts from Fluxer's value.

## Not edited

`livekit-client` itself.
