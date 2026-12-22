# Fluxer UI: voice, camera and screen share mapping

Status: design and mapping, 11 Dec 2026. Fluxer commit `506ff4b13bdfb99083528349f93ae8c495844063`.
Owner: thread "Move voice and screen share to new UI" (branch `claude/project-thread-lo9h4h`).
Builds on the stage 1 plan `docs/superpowers/plans/2026-12-11-fluxer-ui-stage-1-proof.md`
(branch `claude/project-thread-wqjr3a`): `relay-web`, `fluxer_bridge`, `relay-app://` scheme, `IdMap`.

## The rule this design follows

Relay's sound never enters the WebView. Capture, RNNoise, "keep the beginning of words",
the voice chain, Opus, the jitter buffer, the short output buffer, the same-network voice
gateway and direct voice all keep running in Rust exactly as in the egui client. The WebView
only shows state and sends intent. Call keys (MLS call epochs, LiveKit frame keys) stay in
Rust too, so draft PR 23's in-place key changes need no second copy in TypeScript.

Consequences:

- No `getUserMedia` for the microphone, no `RTCPeerConnection`, no `livekit-client`
  connection to the SFU from the WebView in a Relay call.
- Voice delay is unchanged by construction: the audio path does not touch the new UI.
- The WebView gets video as decoded frames from Rust (section "Video frames into the WebView").

## Where Fluxer's client is cut

Fluxer already has a precedent for running its call UI without a LiveKit server: peer-to-peer
"mesh" calls. `VoiceServerUpdate.ts` turns a `p2p: true` VOICE_SERVER_UPDATE into
`createVoiceMeshRoom()`, which builds a normal `livekit-client` `Room` whose engine is replaced
through `RoomOptions.createEngine` by `VoiceMeshEngine extends RTCEngine`. That engine fakes the
LiveKit signalling (`JoinResponse`, `ParticipantInfo`, `TrackInfo`, `EngineEvent.ParticipantUpdate`)
and hands real `MediaStreamTrack`s to `participant.addSubscribedMediaTrack()`. Every call view
(`useVoiceCallTracksAndLayout`, `VoiceParticipantTile`, `@livekit/components-react`) keeps working
because it only sees a `Room`.

Relay uses the same cut:

| Piece | File (new or patched) | What it does |
| --- | --- | --- |
| `RelayVoiceEngine extends RTCEngine` | new `ui/fluxer/relay/voice/RelayVoiceEngine.ts` | Fakes LiveKit signalling from Relay's voice members; remote video tracks are `MediaStreamTrackGenerator`s fed with frames from Rust; local publishes go to Rust instead of a peer connection |
| `createRelayVoiceRoom()` | new `ui/fluxer/relay/voice/RelayVoiceRoom.ts` | Same as `createVoiceMeshRoom`, with `createEngine: o => new RelayVoiceEngine(o, target)`, e2ee off in JS |
| VOICE_SERVER_UPDATE branch | patch `features/voice/events/VoiceServerUpdate.ts` (`// relay-patch`) | `relay: true` payload goes to the Relay room, like `p2p: true` goes to the mesh room |
| Room creation branch | patch `engine/v2/VoiceEngineV2AppConnectionHostAdapter.ts` (`// relay-patch`) | `raw.relay ? createRelayVoiceRoom(...) : raw.ice_servers ? createVoiceMeshRoom(...) : new LiveKitRoom(...)` |
| Media port | patch `engine/v2/VoiceEngineV2AppProductionHostPorts.ts` (`// relay-patch`) | When the room is a Relay room, `LiveKitMediaPort` calls (microphone, camera, screen, screen audio, output device) go to `relay.invoke` `call.*` instead of the LiveKit adapters, so no browser capture starts |
| Subscription port | same patch | `setParticipantVolume` goes to `call.setUserVolume`; `setRemoteTrackSubscription` goes to `call.watch` |
| Per-person volume | new `ui/fluxer/relay/voice/RelayParticipantVolume.ts` | Fluxer's slider only writes its `ParticipantVolume` store; in a Relay call this module starts the slider from Relay's saved value (`call.userVolumes`) and sends every move or local mute to `call.setUserVolume` |
| Speaking | `RelayVoiceEngine` calls `setVoiceEngineV2ParticipantAudioLevelSpeaking()` (`engine/VoiceMediaEngineBridge.ts`) and emits `EngineEvent.ActiveSpeakersUpdate` from Rust's `call.speaking` events | The browser analysers in `VoiceEngineV2AppRemoteSpeakingAdapter` see no audio tracks and stay idle |
| Desktop sources | relay-patch at the `getDesktopSources` call site (the page runs without `window.electron`, see the foundation's host-and-rest.md) | Calls `RelayHost.call("devices.screens")`, answered from Rust `capture::enumerate_screen_sources` + `share_thumbnails`, so Fluxer's own picker lists Relay's sources. Exact edits: `ui/fluxer/relay/voice/PATCHES.md` |

Four small patches inside Fluxer's files, the rest is Relay's own TypeScript.
`packages/voice_engine_v2` (reducer, runtime, policies) is used unchanged: it keeps driving
the call state machine and calls the ports, and the ports are where Relay plugs in.

## Gateway: what the client sends and receives (owned here, plugged into the foundation's gateway)

Client to bridge (opcodes from `packages/constants/src/GatewayConstants.ts`):

| Fluxer | Fields used | Relay |
| --- | --- | --- |
| op 4 VOICE_STATE_UPDATE, `channel_id` set, not in a call | `guild_id, channel_id, self_mute, self_deaf` | `network::Command::JoinVoiceRequest { channel_id, request_id }`; mute/deafen applied to `MediaEngine::set_muted/set_deafened` before the voice session starts (as `start_protected_voice_with_gateway` does) |
| op 4, same channel, flags changed | `self_mute, self_deaf, self_video, self_stream` | `MediaEngine::set_muted/set_deafened` at once (no audio round trip through JS), then `Command::VoiceState(VoiceState { muted, deafened, sharing, camera, chosen_* })`. `self_video`/`self_stream` are informative only: camera and screen start through the media port, the server state follows Rust's real capture state |
| op 4, other channel | | leave + join, same as egui `join_voice` (stops media, new request id) |
| op 4, `channel_id: null` | | `Command::LeaveVoice` and stop media |
| op 4 `viewer_stream_keys` | stream keys | `call.watch` set (which screen shares to decode); see "Stream watching" |
| op 4 `connection_id`, `is_mobile`, `latitude/longitude`, `p2p` | | ignored (no region choice, no mesh) |
| VOICE_SIGNAL (mesh) | | not used; never sent because Relay calls are never `p2p` |

Bridge to client:

| Fluxer event | Built from | Notes |
| --- | --- | --- |
| VOICE_STATE_UPDATE | diff of `Bootstrap.voice_members` between consecutive `Update::Bootstrap`/`CommunityBootstrap` | `VoiceMember` maps to `VoiceStateResponse`: `user_id`, `channel_id`, `guild_id` (community), `connection_id` = `"{session_id}"`, `session_id`, `self_mute = muted`, `self_deaf = deafened`, `self_video = camera`, `self_stream = sharing`, `mute/deaf = false` (Relay has no server mute yet), `e2ee_capable = true` (Relay calls are always protected; see E2EE badge), `version` = bootstrap change sequence. A member that disappears gets `channel_id: null` |
| READY / GUILD_CREATE `voice_states` | `Bootstrap.voice_members` | the foundation's READY builder calls `voice::voice_states(&bootstrap)` |
| VOICE_SERVER_UPDATE | `Update::VoiceJoined` | `{relay: true, connection_id, guild_id, channel_id, token: "relay", endpoint: "wss://relay.invalid"}`. No real token or key is in it. Sent after Rust has started the voice session |
| VOICE_STATE_UPDATE for self with `channel_id: null` | `Update::VoiceLeft`, `Update::VoiceJoinFailed`, `Update::VoiceCallFailed` | plus a `call.error` host event with Relay's error text (device not approved, consent, permission) |
| CALL_CREATE / CALL_UPDATE / CALL_DELETE | diff of `Bootstrap.social.calls` (`PrivateCall`) | `ringing` = `[recipient_id]` while `state == "ringing"`; deleted when the call is gone or `expires_at` passed |
| VOICE_JOIN_QUEUED, STAGE_* | Relay `stage_members` | stage: later stage, mapped in "Not in this stage" |
| ENTRANCE_SOUND_PLAY | `Command::FetchJoinSound` / join sounds | Relay plays join sounds in Rust already; the event is not sent, so the browser does not play a second copy |

## REST routes in this area

| Fluxer route | Relay |
| --- | --- |
| `GET /channels/{id}/call` (ring eligibility) | `{ringable: true}` when the DM peer is a friend and the server has `private-calls-v1`, as `start_friend_call` checks |
| `POST /channels/{id}/call/ring` | `Command::Admin` POST `/api/private-calls` `{peer_id}` (egui `start_friend_call`) |
| `POST /channels/{id}/call/stop-ringing` | POST `/api/private-calls/{id}` `{action: "decline"}` for an incoming call, or `"cancel"` for our own |
| accept from the incoming-call card | POST `/api/private-calls/{id}` `{action: "accept"}`, then op 4 join (egui `answer_private_call` + `join_private_call`) |
| `GET /channels/{id}/rtc-regions`, `PATCH /channels/{id}/call` (region) | `[]` and 204: Relay has no regions; the region menu is hidden |
| `PATCH /guilds/{id}/voice-states/@me` (stage, suppress) | later stage |
| `GET/PUT /streams/{key}/preview`, `/preview/upload-url` | 404 in Fluxer's error shape: stream thumbnails come from Rust frames instead (see below); the upload is never made, so no picture of a screen share leaves the call |
| entrance sound routes | 404 for now; Relay's own join-sound setting lives on the settings page (other thread) |

## Host IPC (`relay.invoke`), call and device rows

Envelope agreed with the "Relay-only features" thread: TS posts
`{"op":"relay.invoke","id":n,"method":"<area>.<action>","params":{..}}`, Rust replies
`{"kind":"result","id":n,"ok":..}` and pushes `{"kind":"event","topic":..,"value":..}`.
This thread owns `call.*` and `devices.*`; the settings page (other thread) owns `audio.*`.

| Method | Params | Rust |
| --- | --- | --- |
| `call.setMicrophoneEnabled` | `{enabled}` | `MediaEngine::set_muted(!enabled)` (push-to-talk and voice activity stay in Rust) |
| `call.startCamera` | `{deviceId?, quality?}` | egui `camera_toggle` path: `RtcSession::start_camera(source, options)` with the saved video settings |
| `call.stopCamera` | | `RtcSession::stop_camera` |
| `call.startScreen` | `{sourceId, applicationAudio?, layered?, quality?, fps?}` | `RtcSession::start_screen`; `applicationAudio` and `layered` (VP9 SVC) are Relay extras shown in the picker |
| `call.stopScreen` | | `RtcSession::stop_screen` |
| `call.setUserVolume` | `{userId, volume}` (0 to 2) | `MediaEngine::set_user_volume`, saved per server and person like the egui slider (`peer_volumes`) |
| `call.userVolumes` | `{users: [userId]}` | `{volumes: {userId: volume}}` for the people Relay has a saved volume for |
| `call.watch` | `{streams: [key]}` | which remote video to decode; `RtcSession::set_video_visible` plus a per-stream filter |
| `call.setWhisperTargets`, `call.setPriority` | `{users: [userId]}` (empty = stop), `{userId, on}` | `MediaEngine::select_whisper/select_whisper_group`; priority saved per person in prefs like the egui tick, then `set_priority_users` (Relay only, voice member menu) |
| `call.frameAck` | `{stream, slot}` | frees a shared frame slot |
| `devices.list` | | `media::enumerate_audio_devices`, `capture::enumerate_cameras`. One answer for both readers: Fluxer's inventory fields (`audioInputs`, `audioOutputs`, `cameras`, `selected*`) and the Relay-only settings tab's `inputs`/`outputs` as `{name, bluetooth}` |
| `devices.select` | `{kind: input/output/camera, id}` | saves to `AudioSettings` and reopens devices (egui `configure_audio`) |
| `devices.screens` | `{thumbnails: bool}` | `capture::enumerate_screen_sources` + `share_thumbnails` |

Events (topic `call`, field `type`): `state` (phase idle/ringing/joining/connecting/connected/paused,
muted, deafened, camera, sharing, `paused` = Relay's reason text while encryption is paused),
`connection` (headline, quality good/fair/poor/unknown, explanation: Relay's own words from
`voice_connection::Status`, about once a second in a call), `extras` (whisper enabled/key/targets/ready,
priority users, share picker defaults; only on change), `speaking` (`[userId]`, about 10 per second,
only on change), `frame` (stream, slot, width, height, timestamp), `stream` (added/removed per user and
kind), `error` (Relay text). Topic `devices`: the whole `devices.list` answer again when a device comes or goes.

The page keeps no capture path of its own: `RelayLocalParticipant.ts` replaces the room's local
participant methods so every Fluxer path that turns media on or off ends in these calls.

`DevicePort` (`enumerateDevices`, `selectAudioInput/Output`, `selectCamera`) is implemented with
`devices.list` and `devices.select`, so Fluxer's device menus next to the mute button list Windows
devices as Relay sees them (WASAPI ids), not the browser's.

## Adaptive voice playback

The automatic receive buffer starts at 20 ms per speaker. When the measured
95th percentile of recent arrival variation stays at 2 ms or less, the target
can descend to 5 ms after a stable interval. It rises on uneven arrivals or
late packets, up to 80 ms. A quiet interval or a fresh talkspurt lets the
mixer shorten the queue without discarding spoken words. A 5 ms receive
target excludes microphone processing, network transit and device latency.
Fixed manual targets are unchanged.

Enhanced strength defaults to High. Saved Low and Normal settings remain
in effect. High may attenuate quiet word endings.

## Voice under network pressure

The voice worker monitors incoming packet loss, late arrivals and jitter.
It also uses recent loss reports about our voice from listeners with at least
100 observed packets. Three seconds of problems in either direction or a
fresh WebRTC report of outbound video
bandwidth limitation activates protection. Reports collected before the call
or more than five seconds ago are ignored. Protection clears after ten seconds
with no further pressure or when the voice worker exits.

The camera and screen each step down to at most 720p30, including manual
profiles. Native hardware encoding caps each stream at 1 Mbps and targets
128 kbps below the WebRTC request where the encoder's 100 kbps minimum
allows it. Software encoding uses WebRTC congestion control. No saved user
preferences change. Scheduled replica pulls may wait up to one minute.

While the microphone transmits or protection is active, each attachment
upload reads at most 4 KiB per 32 ms. A continuously transmitting microphone
can therefore slow file transfers even on a fast network. Upload requests
have a five-minute timeout. Two parallel uploads have separate limits.
These local limits cannot reserve bandwidth on other devices or guarantee
voice delivery on a saturated link.

## Windows screen sharing with hardware H.264

Windows Graphics Capture copies the selected rectangle into one of three shared
D3D11 textures. Each frame holds its slot until the RTC pump drops it. A keyed
mutex orders the two devices' GPU commands. The encoder's video processor
scales BGRA to NV12 for AMD AMF or NVIDIA NVENC. Only the visible preview
needs a CPU readback, bounded to 960 by 540 pixels and a target of 30 fps.
The sender still follows the selected and adaptive stream settings. Shared
frames bypass the CPU conversion lock used by remote video.

If sharing or conversion is unavailable, the same capture session resumes
with CPU staging on the next frame. The capture diagnostics report the path.
Software encoding, Media Foundation and camera capture retain their CPU paths.
The receiver uses the WebView buffers below. Frame arrival signals the bridge
directly, with one pending wake shared across streams.

The opt-in Windows test in scripts/test-shared-video.cpp uses generated
textures. It exercises resizing, preview on and off, timestamp preservation,
invalid preview buffer rejection and the selected GPU's H.264 encoder.

## Video frames into the WebView

Options weighed:

1. **Rust decodes, frames go to the WebView through WebView2 shared buffers (chosen).**
   `RtcSession` already decodes every subscribed camera and screen share through libwebrtc and
   converts to RGBA for egui. In `relay-web` the same frames are written into a small ring of
   `ICoreWebView2SharedBuffer`s per stream (`ICoreWebView2Environment12::CreateSharedBuffer`,
   `ICoreWebView2_17::PostSharedBufferToScript`; wry 0.57 exposes `environment()` and `webview()`
   through `WebViewExtWindows`). Each slot is posted once; after that each frame is a short
   `call.frame` event naming the slot. JS wraps the bytes in a `VideoFrame`
   (`format: "RGBX"`), writes it to a `MediaStreamTrackGenerator`, and `RelayVoiceEngine` hands that
   track to LiveKit's `RemoteVideoTrack`, so `<video>` tiles, picture-in-picture and pop-outs work
   unchanged. JS acks the slot when the `VideoFrame` is built; a busy slot makes Rust drop the frame
   (newest wins), so a slow page never delays decoding.
   - Keys: stay in Rust. PR 23's key changes work without TypeScript changes.
   - Delay: one memcpy into the slot and one `VideoFrame` upload, both under 1 ms at 1080p on a
     current CPU, plus Chromium's track-to-`<video>` path (about one display frame, ~16 ms at 60 Hz).
     The egui client also waits for its next repaint, so the difference is expected to be small;
     to be measured on Ben.
   - CPU: decode is the same as today. Extra cost is the copy into the slot
     (1080p30 RGBA = 8.3 MB a frame, about 250 MB/s, a few percent of one core) and the GPU upload.
     Follow-up that halves it: hand I420 planes instead of RGBA (`VideoFrame` format `"I420"`, 3.1 MB a
     frame) and skip the libyuv RGBA conversion. That needs a frame-format switch in `rtc.rs`;
     deferred so this work does not collide with PR 23 in `rtc.rs`.
2. livekit-client in the WebView subscribes to the SFU itself (Chromium hardware decode, lowest CPU).
   Rejected: frame keys and the MLS epoch logic would have to live in JS, and the user would be in
   the room twice (Rust publisher + JS subscriber).
3. Rust draws video into native child windows laid over the page. Lowest copy cost, but every
   tile, scroll, pop-out and overlap has to be mirrored natively. Rejected for now.

Local preview (own camera, own screen share): Rust's capture already makes a preview
(`i420_preview`); it goes through the same slots and is published in the Room as a
`LocalVideoTrack` built on a `MediaStreamTrackGenerator`. `RelayVoiceEngine.createSender()` returns a
sender that sends nothing (Rust already sends), so Fluxer sees a normal local publication.

Off Windows (tests, Linux screenshots) the transport falls back to base64 frames in the event, size-capped.

## Stream watching

Fluxer watches a screen share only when the viewer opens it (`viewer_stream_keys`, stream key
`{guild}:{channel}:{connection}`). Relay subscribes to all video while the call view is visible
(`RtcSession::set_video_visible`). Mapping: connection id = Relay voice `session_id`; `call.watch`
narrows decoding to the watched screen shares plus all cameras on screen. Relay's own
"pin" and "focus" map to Fluxer's pinned tile and focused stream; no new screen needed.

## E2EE badge, connection line, Relay extras in the call

- `e2ee_capable = true` on every Relay voice state makes Fluxer's `VoiceE2EEIndicator` show the
  lock. Its popover text is replaced (`// relay-patch`) with Relay's words: MLS call epoch, safety
  numbers, and "paused" while `Update::VoiceEncryptionPaused` is active; a paused call shows the
  open-lock state and Relay's reason.
- Connection line in the voice panel (`ConnectionPath`, local gateway, direct, TCP fallback):
  new component `RelayVoiceConnectionLine` under Fluxer's voice connection status, fed by the
  `call.state` event.
- Voice member menu additions: whisper target, priority speaker, squads entry (squads page itself
  is the other thread's).
- First join: `offer_audio_setup_before_join` equivalent; the join is held and the settings
  thread's sound setup dialog opens, then the join continues.
- Screen share picker: Fluxer's picker with two Relay rows, "Share application sound" and
  "Layered stream for slow connections (VP9)", passed in `call.startScreen`.

## Not in this stage

Stage channels (Relay has `stage_members`; Fluxer's stage UI is large), soundboard and entrance
sounds, camera background effects (Fluxer's run in the browser on browser capture, which Relay does
not use), voice messages (messaging thread), region selection.

## Relay behaviour that wins over Fluxer's

- Mute/deafen act in Rust at once; Fluxer's local voice state follows the result.
- Push-to-talk key and voice activity are Relay's (Rust hook), not Fluxer's keybinding engine.
  Fluxer's PTT keybinding is hidden in Relay mode.
- Audio cues (mute, unmute, deafen, someone joins or leaves the room, call ended) are played by
  Rust (`MediaEngine::play_tone`, join/leave from `sound_cues::room_change` on each snapshot);
  Fluxer's matching sounds are skipped inside Relay's window (patch 010) so nothing plays twice.
  The incoming-call ring and message sounds are the Relay-only patch relay_only/007.
- The audio processing button next to the call status opens Relay's Voice & Video settings
  (patch 011); Relay's noise suppression stays on.
- Join refused for permission, consent or approval keeps Relay's message text.

## Rust side: where the code is

Pure layer (no window, no devices, tests run on Linux): `crates/relay-fluxer-bridge/src/voice/`.

| File | What |
| --- | --- |
| `mod.rs` | channel mapping: a room is a guild channel; a private call is the direct conversation with the other person (`DmChannel`, key `<server>/<peer>`), no guild |
| `states.rs` | voice members to Fluxer voice states, and the bootstrap-to-bootstrap diff (`Tracker`) |
| `calls.rs` | private calls to CALL_CREATE / CALL_UPDATE / CALL_DELETE |
| `controller.rs` | `CallController`: the call without a UI (below) |
| `host.rs` | `call.*` and `devices.*` methods; device inventory in Fluxer's shape |
| `rest.rs` | call routes (ring, stop ringing, eligibility, regions, stream previews) |
| `frames.rs` | shared-buffer slot bookkeeping for video frames |

In the egui client the call is driven by `App` (`app.rs`: `join_voice`, `start_protected_voice_with_gateway`,
`request_video_connection`, `toggle_mute`, `stop_media`; `private_call_ui.rs`: `start_friend_call`,
`answer_private_call`, `finish_private_call`). `relay-web` has no `App`, so `CallController` takes the same
steps in the same order over a `CallEngine` trait: request ids that make late answers harmless, mute and
deafen applied before voice starts, the end sound only after a connected call, leave-then-join when switching
rooms, paused encryption keeps the room, new keys restart voice in place. Private calls: calling a friend
posts `/api/private-calls`, the call is joined once the server lists it as accepted; hanging up while it rings
cancels (caller) or declines (person called), and hanging up a joined call sends `end`.

Wiring: `crates/relay-client/src/fluxer_bridge/voice.rs`. Its `Engine` implements `CallEngine` over
`MediaEngine` and `RtcSession` with the egui steps (`start_protected_voice_with_gateway`, `stop_media`,
`start_capture`) and is the only owner of the call in `relay-web`. It turns `NetOut` into
`network::Command` and `network::Update` into controller calls; voice states and `CALL_*` come from each
server's bootstrap; speaking, whisper/priority, the connection line and captures that end by themselves are
read on the bridge's `tick`. `fluxer_bridge/media.rs` holds the one `MediaEngine` of `relay-web` (shared with
the Relay-only `audio.*`) and reads/patches single keys of the egui `preferences.json`, so per-person
volumes, priority speakers and share options are the same in both apps. The egui client is not changed.
When draft PR 23 (in-place call key changes) merges, `on_encryption_changed` gets its in-place path instead
of a restart.

Tried on Linux (11 Dec): `relay-web --loopback` against a local relay-server, headless Chromium clicks a
voice room: op 4 reaches the controller, `JoinVoiceRequest` goes to the server, and the server's refusal
on Linux ("Encryption device storage requires an OS-protected key store on this platform.") comes back
as Relay's error text and a left voice state. A full call needs Windows (key store, audio devices,
libwebrtc). Not done yet: posting decoded video frames (waits for the WebView2 window's shared
buffers), thumbnails in the share picker.

`RtcSession` and `Network` take an `egui::Context` only to request repaints; `relay-web` passes the
foundation's headless context (`core.repaint_context()`).
