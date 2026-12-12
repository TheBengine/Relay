# The Relay-only channel (`relay.invoke`)

How the new UI (Fluxer's client in a WebView2 window) reaches functions only
Relay has. The inventory of those functions is
[relay-only-features.md](relay-only-features.md); the foundation's guide for
all areas is [../fluxer-bridge/extension-points.md](../fluxer-bridge/extension-points.md).

## Envelope

Page to Rust, one message on the window's host channel
(`window.ipc.postMessage`, the same channel the gateway uses; in a developer
browser tab the loopback host provides it as a socket):

```json
{"op": "relay.invoke", "id": 7, "method": "e2ee.verify.get", "params": {"user_id": "u1"}}
```

Rust to page, through `window.__relayHost.deliver(...)` (the bridge's
`Core::deliver`; `fluxer_bridge/relay_only.rs` answers the Relay-only methods):

```json
{"kind": "result", "id": 7, "ok": true, "value": {...}}
{"kind": "result", "id": 7, "ok": false, "error": {"code": "bad_request", "message": "...", "field": "typed"}}
{"kind": "event", "topic": "e2ee", "value": {...}}
```

Error codes: `bad_request`, `unknown_method`, `not_available` (catalogued but
not built yet), `confirmation_required` (the server wants "confirm it's
you"), `not_signed_in`, `busy`, `failed`. `field` names the input the error
belongs to, so the page shows it under that control. A message is at most
256 KiB. The page side is `ui/fluxer/relay/host/RelayHost.ts` (30 s timeout
per call, `subscribe(topic)`).

## Names

The catalogue is `crates/relay-fluxer-bridge/src/relay_host/methods.rs`
(`METHODS`, `TOPICS`, `PANELS`). `scripts/update-relay-methods-ts.py`
writes `ui/fluxer/relay/host/methods.ts` from it, and a test fails if the two
differ, so the page cannot call a name Rust does not know. Another test fails
if an inventory row has no method, panel or flow.

Namespaces of other areas: `call.*`, `devices.*` (voice thread), `clips.*`,
`files.*` (messaging thread). Everything else is the Relay-only area.

## Three kinds of screens

1. **Hand-built tabs** where the page needs live interaction: Voice & video
   (`audio.*`, `video.*`, `lan.profile.*`, `sounds.*`, `squads.*`),
   Encryption (`e2ee.*`, `protection.*`), Connections (`connection.*`,
   `communities.*`), Check access (`access.check`).
2. **Panels** (`panel.get/input/action`, topic `panel`): tabs whose content
   depends on many states the egui pages already handle: hosting, hosts,
   backups, Discord sharing, file limits, chat features, storage, Relay
   account, This PC, updates, help, desktop/about. Rust describes sections of
   text blocks, fields, rows and buttons (`relay_web/panel.rs`); one
   component (`settings/RelayPanel.tsx`) draws them with Fluxer's
   SettingsSection, Switch, RadioGroup, Slider, combobox and Button. Buttons
   can ask first (`confirm`, optionally with text to type) or open a flow.
3. **Flows** (`flow.open/input/action/close`, topic `flow`): multi-step
   dialogs that are state machines in Rust: `join` (invitation or address,
   relay:// links, route checks, firewall, Tailscale, local code), `invite`,
   `host_setup` (create a server on this PC), `handover` (move to another
   host), `relay_account` (browser sign-in), `password_reset`, `sign_in` (sign in again to a saved community, params {url}).
   `modals/FlowModal.tsx` draws each step. A finished flow sends
   `{flow_id, view: null}`; `relay_account` adds `done: {login}`, which
   `openFlow`'s third argument receives (the sign-in screen logs in with it).

Panels and flows keep every state, warning and refusal in Rust, worded as in
the egui UI, so the new UI cannot lose one in translation.

## Rust side

Pure adapters in `crates/relay-client/src/relay_web/` take the same state the
egui pages read and return the JSON above, with tests:

| File | Methods | Notes |
|---|---|---|
| `audio.rs` | `audio.*` | Draft heard in Listen to Myself, saved with Fluxer's unsaved-changes banner; clamped by `AudioSettings::normalized`; noise suppression and "keep the beginning of words" get no new off switch |
| `e2ee.rs` | `e2ee.*`, `protection.get` | Reuses `encryption_ui` helpers; refuses a security code that changed while open; typed confirmation for reset and revoke |
| `connections.rs` | `connection.*`, `communities.list` | iroh-only cannot be picked without iroh; no secrets in the list |
| `video.rs` | `video.settings.*` | Same `CaptureOptions`, normalized |
| `panel.rs` | `panel.*`, `flow.*` vocabulary | First panel: This PC |

The wiring (`crates/relay-client/src/fluxer_bridge/relay_only.rs`, after the
foundation's Core exists) registers handlers in a
`relay_host::Dispatcher<Core>`, sends the commands these adapters return, and
pushes topic events from `on_update`.

## Security rules

- Keys, session tokens and decrypted key material never go through the
  channel. Security codes (fingerprints) and safety numbers are public and do.
- Two secrets cross on purpose, because the person must type or see them:
  the history backup passphrase (page to Rust, once) and the one-time history
  transfer code (shown on the new PC, typed on the old one). The page keeps no
  copy after the call; Rust keeps them in `Zeroizing` as the egui page does.
  Flagged for review.
- File choosers (backup files, WAV sounds) are opened by Rust with the
  Windows dialog, so the page never handles a path it could misuse.
- Every confirmation the page asks for (typed text, revision of an owner's
  change, the code shown in a dialog) is checked again in Rust.
