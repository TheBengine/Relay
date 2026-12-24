# Relay calls in Fluxer's client

Design: `docs/fluxer-ui/voice-video-mapping.md`. Edits in Fluxer's files:
`PATCHES.md`.

| File | What it does |
|---|---|
| `RelayVoiceEngine.ts` | `RTCEngine` for livekit-client that never connects; it fills the room from Relay's voice states and Rust events |
| `RelayVoiceRoom.ts` | Makes a livekit `Room` with that engine (`RoomOptions.createEngine`) |
| `RelayMediaPort.ts` | Fluxer's media, subscription and device ports, routed to `relay.invoke` in a Relay room |
| `RelayFrameTracks.ts` | Turns decoded video frames from Rust (WebView2 shared buffers) into video tracks |
| `RelayVoiceAppBinding.ts` | Glue to Fluxer's stores and `RelayHost`; needs the full app to type-check |
| `RelayLocalParticipant.ts` | Makes the room's local participant send every on/off to Rust; the page never captures |
| `RelayCallState.ts` | MobX store of what Rust says about the call (phase, connection line, whisper, priority, share defaults) |
| `RelayCallNotices.ts` | Shows Relay's words about a call that failed or was not answered, from the start of the page |
| `RelayFirstJoin.ts` | "Set up your sound" once, before the first voice join |
| `RelayShareSources.ts` | Screens and windows from Rust for the share picker |
| `components/` | Relay's own call UI: share picker, connection line, voice member menu rows (need the app to type-check) |
| `RelayHostLike.ts` | The two `RelayHost` methods these files use, so tests can fake them |

## Tests

The tests need Fluxer's `livekit-client` fork (`fluxer_app/pkgs/livekit-client`)
and `voice_engine_v2` package on the import path. Until the foundation's app
build is in place, run them in a scratch folder that maps `livekit-client` and
`@fluxer/voice_engine_v2` to those checkouts (`tsconfig` paths and a vitest
alias), with `vitest` and `happy-dom`:

```
npx vitest run voice/
```

All files except `RelayVoiceAppBinding.ts` and `components/` type-check on their own
(`mobx` is the only extra package for `RelayCallState`).
