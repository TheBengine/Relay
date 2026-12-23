# Fluxer bridge: where each thread adds its part

Status 11 Dec 2026: the shared crate and the id map exist. The window, the REST router and the gateway session are being built on branch `claude/project-thread-wqjr3a` (thread "Switch Relay's UI to Fluxer's client"). Shapes below are fixed unless this file changes; ask that thread before you need a different shape.

Read first: `gateway-protocol.md` and `host-and-rest.md` in this folder. They replace three assumptions in the stage 1 plan (see "How the client runs").

## How the client runs

- Fluxer's client runs as a plain browser page. `window.electron` is not defined, because defining it switches the client to its desktop sign-in path and about 150 host members.
- One origin serves everything: the files, `/.well-known/fluxer` and the API under `/api/v1`. The client only sends its token to an API on its own origin.
- The gateway: the window's init script replaces `window.WebSocket` with a class that forwards frames over the window's IPC. The bridge answers in plain JSON text frames. The client sends zstd stream frames; the bridge decodes them.
- Relay-only functions do not go through Fluxer's gateway or REST. They use one IPC operation, `relay.invoke` (see below).
- In tests on Linux the same bridge is served from a loopback HTTP and WebSocket server (test builds only).

## Two layers

| Layer | Where | What goes there | Tests run on |
| --- | --- | --- | --- |
| Pure | `crates/relay-fluxer-bridge/src/<area>/` | Route matching, Relay JSON and types to Fluxer JSON, state diffs, permission bits. Depends only on `relay-protocol`, `serde`, `serde_json` | Linux and Windows |
| Wiring | `crates/relay-client/src/fluxer_bridge/<area>.rs` | Turns the pure layer's plans into `network::Command`, and `network::Update` into dispatches | Windows CI |

One pure crate for everyone: `relay-fluxer-bridge`. Do not add a second crate. Area module names: `messaging`, `voice`, `people`, `guild_admin`, `relay_host` (Relay-only calls). The foundation owns `ids`, `discovery`, `gateway`, `rest`, `world` and `lib.rs`.

Keep your area in its own files. The only shared files you touch are `lib.rs` (your one `pub mod` line) and the `AREAS` list in the wiring, one line each.

## Shared types (in `relay-fluxer-bridge`)

- `Request { method, path, query, body, raw }`: one REST call, `/api/v1` already removed. `raw` holds the bytes of a body that is not JSON (uploads). `segments()` and `query_value()` help with matching.
- `Response { status, body }` with `Response::ok`, `no_content`, `error(status, code, message)` and `unsupported(what)` (404 in Fluxer's error shape).
- `Dispatch { event, data }`: one gateway event. The session adds the sequence number.
- `trait Ids { fn snowflake(&mut self, kind, relay_id, created_ms) -> String; fn relay_id(&self, kind, snowflake) -> Option<String>; fn existing(&self, kind, relay_id) -> Option<String> }`. `existing` never creates an id; use it for references to objects that may not be loaded yet.
- `world::Scope { server_id, own_user_id, now_ms }` gives the ids of one server's objects (`user_id`, `guild_id`, `channel_id`, `key`). `world::user`, `member`, `channel`, `guild`, `ready`, `member_list` build the stage 1 objects. `world::message` is a minimal stand-in; the `messaging` module owns the real message object and the `/channels` routes, history included.
- `gateway::Session` hands every client opcode it does not handle itself to the areas (`Out::Op`), for example op 4 voice state and op 14 subscriptions.
- `discovery::Features` holds the switches an area turns on when its part works (voice, direct messages, friends, notes, creating communities, GIFs).
- `ids::Kind`: `Community, Channel, User, Message, Role, DmChannel, GroupDm, Emoji, Sticker, Webhook, Attachment, Invite, Other`. For `Other`, prefix the key with your area name.

## Ids

- Every id the client sees is a snowflake from the id map. Never invent one another way, and never send a Relay id to the client.
- Keys must be unique across all Relay servers the user is connected to. Use `<server id>/<relay id>` for communities, channels, roles, messages and users. `DmChannel` uses `<server id>/<peer user id>`. `GroupDm` uses the Friends service's channel id.
- The signed-in user is one Fluxer user. The foundation maps every per-server id of the user's own account to that one snowflake (`world::own_user`). Other people are one Fluxer user per server for now; merging them through the Relay account comes later and will not change your code, only the key the foundation hands you.
- Pass the object's real creation time as `created_ms`, because the client sorts and shows times from the id.

## Adding a REST route

Pure layer, in your module:

```rust
pub fn route(request: &Request, ids: &mut dyn Ids, world: &World) -> Option<Plan>
```

Return `None` when the path is not yours. `Plan` is your own enum; give it at least "answer now with this `Response`" and one variant per Relay action you need. The pure layer never names `network::Command`.

Wiring layer, `crates/relay-client/src/fluxer_bridge/<area>.rs` (the module exists on the foundation branch; `foundation.rs` is a small worked example):

```rust
pub(super) const AREA: Area = Area { name: "people", rest, on_update, ready, ..Area::NONE };

fn rest(core: &mut Core, request: &Request) -> Option<Outcome>
fn media(core: &mut Core, request: &Request) -> Option<Outcome>
fn on_update(core: &mut Core, update: &network::Update)
fn ready(core: &mut Core, ready: &mut serde_json::Value)
fn guild(core: &mut Core, server_id: &str, guild: &mut serde_json::Value)
fn op(core: &mut Core, op: u8, data: &serde_json::Value) -> bool
fn invoke(core: &mut Core, id: u64, method: &str, params: &serde_json::Value) -> bool
fn tick(core: &mut Core)
fn features(features: &mut discovery::Features)
```

- Register with two lines in `fluxer_bridge/mod.rs`: `mod <area>;` and your `AREA` in the `AREAS` list, before `foundation::AREA`. Give only the hooks you need.
- `Outcome::Now(Response)` answers at once.
- `Outcome::Later(ticket)`: get `ticket` from `core.defer()`, send your `Command` with `core.send(command)` (a refusal comes back as a ready 503 `Response`), remember the ticket by your request id, and call `core.complete(ticket, response)` when the matching `Update` arrives in `on_update`. A ticket that is not completed in 30 s is answered with 504.
- Relay's core holds one active server connection. For a command that belongs to one server use `core.on_server(server_id, command)`: it switches to that server first when needed and sends the command once the server is connected. It answers 503 `RELAY_BUSY` when a switch to another server is already running, and drops a queued command after 30 s. `core.active_server()` names the connected server. Every server in `preferences.json` `communities` is in the rail from the start: the ones without a connection in this run are placeholders (name, no channels), `core.server(id)` is `None` for them and the `guild` hook does not run on them. Selecting one connects to it (`Command::Resume` with the saved sign-in) and its `GUILD_CREATE` fills it in; if that server does not answer within 30 s the core goes back to the one that worked. Live events only arrive from the connected server.
- `tick` runs about every 100 ms on the bridge thread, for timeouts of your own.
- `core.data_dir()` is the folder for small files of your area (the config folder of this install).
- `features` turns on the parts of the client your area serves in the discovery document (`|features| features.gifs = true`). Do not edit the discovery call in `mod.rs`. Limits that differ from the client's defaults go in `features.limits` by Fluxer's limit key (`features.limits.insert("max_guild_emojis", 250)`); they are sent as one rule for everyone.
- A binary answer (media decrypted in Rust): `Outcome::Bytes(Bytes { status, content_type, bytes })` when it is known now, or `Outcome::Later(ticket)` and `core.complete_bytes(ticket, bytes)`. `bytes` is a `Zeroizing<Vec<u8>>`; it is sent from memory with `Cache-Control: no-store` and `nosniff`. There are no Range requests yet.
- `core.quit()` ends Relay cleanly: the bridge finishes its loop turn, saves its state and stops, then the window closes.
- `core.show_window()` brings the window back from the notification area icon and to the front (for a click on a notification). The window shows Relay's icon in the notification area and hides to it on close when `close_to_tray` is on in `preferences.json`.
- `core.take_invitations()` hands over the invitation links that came from outside: the one Relay was started with and those a second start passes on through the single-instance channel (the window comes forward by itself). They wait until somebody takes them, so the area that owns the join screen drains them in its `tick` hook. A link is a capability: never print it.
- The window remembers its size and whether it was maximized in `web-window.json` in the settings folder, shows Relay's icon, and starts hidden with `--start-in-tray`.
- `core.request_id()` gives a `request_id` for a `Command` that no other area uses.
- The bridge runs on one thread. Keep your pending requests in a `thread_local!` map in your file, or ask for a field on `Core`.
- `Core` also has: `servers()` and `server(id)` (last `Bootstrap` per signed-in server), `server_url(id)`, `ids()`, `engine()`, `origin()` (media URLs must be absolute on it), `now_ms()`, `dispatch(Dispatch)`, `deliver(&json)`, `repaint_context()`, `page_token()`.
- Areas are asked in list order; the first `Some` wins. Every area returns `None` outside its own written list of routes. Path prefixes: `guild_admin` has `/guilds`, `/invites`, `/webhooks`, `/reports`; `people` has `/auth`, `/users`, `/relationships`; `messaging` has `/channels` (except the call routes), `/read-states`, `/search/messages`, `/gifs`; `voice` has `/channels/{id}/call*`, `/rtc-regions`, `/streams`, `/guilds/{id}/voice-states`.
- The foundation's stand-ins (`POST /auth/login`, `GET /users/@me`, newest page of `GET /channels/{id}/messages`) are asked last, so claiming the path replaces them.
- Build and try on Linux: `cargo build -p relay-client --no-default-features --features eframe/x11,web-ui-loopback --bin relay-web`, then run it with `--client <web folder from scripts/build-web-ui.sh> --loopback <port>` and `RELAY_TEST_SERVER`, `RELAY_TEST_USERNAME`, `RELAY_TEST_PASSWORD` set for a relay-server you started. Client unit tests still run only on Windows, so keep logic in the pure crate.
- `scripts/test-web-ui.py --client <web folder> --bin target/debug --out <folder>` does all of that by itself and walks through sign-in, a message each way and the settings in a real browser. CI runs it on every pull request.
- `scripts/test-accounts-and-servers.py`, with the same options, does what people do first, in about a minute: a new account and one from before (a Relay account and one on a server), joining a server, making one and inviting a friend to it, writing and voting in a group of friends, and renaming an emoji and connecting again. Name a part, such as `make-a-server`, to run only that. CI runs it too.
- On Linux set `RELAY_CRYPTO_DIR` and `RELAY_CONFIG_DIR` to writable folders for such a run; without the first, the sign-in at start fails without a message.
- `relay.exe` and `relay-web` run the same startup steps in `main.rs` (installation check, single instance for the personal profile, profile paths, chosen data location, updater TLS), so `data_location::managed()` and friends are always initialized before the window opens.
- Pictures of the real window on Windows without showing it: build with the feature `web-ui-proof` and set `RELAY_WEB_PROOF_PORT=<port>`. The window is then cloaked and never takes focus, the page is English, and `python scripts/web-ui-proof.py --port <port> --out <folder> --username .. --password .. --community ..` signs in and takes pictures over the DevTools protocol. The feature is never in a shipped build.
- The loopback run is for development only and is not in the shipped build. It injects the same init script as the window, so gateway frames and `relay.invoke` travel over one host channel (`/__relay/host`) exactly as they travel over IPC in WebView2.
- The client asks for plain text frames (`compress=none`, patch `foundation/004`). With Fluxer's `zstd-stream`, HELLO came before the client's wasm library was ready, so every start dropped its first connection. `preboot-gateway.js` opens the connection before the app has loaded and must ask for the same address as `PooledGatewayConnection.ts`, or the app drops it. The bridge still takes compressed frames.

## Media and files

- Media the client shows (attachments decrypted in Rust, link preview images, GIFs, voice clips) is served on the page's own origin under `/media/...`. The handler may answer later, like a REST route: wiring `media(core, request) -> Option<Outcome>`, owned by `messaging`.
- Upload URLs the bridge hands out point at `/api/v1/...` on the same origin; the bytes arrive in `Request::raw`.
- The WebView denies microphone and camera permission. Recording and saving files run in Rust and are reached through `relay.invoke` (`clips.*` and `files.*` belong to `messaging`).

## Sending a gateway event

- From `on_update`: `core.dispatch(Dispatch { event: "GUILD_ROLE_UPDATE", data })`. It goes to every open gateway session.
- READY: `ready(core, &mut value)` is called once per IDENTIFY, after the foundation has filled the user, guilds, channels and members. Add your fields (`relationships`, `private_channels`, `presences`, `user_settings`, `user_guild_settings`, `notes`, `read_states`), or add to a guild (`voice_states`, `last_message_id` on its channels). The same hook runs for `GUILD_SYNC` and `GUILD_CREATE` through `guild(core, server_id, &mut value)`.
- Every channel object you add to a guild must carry `guild_id`. READY adds it in the client, but `GUILD_CREATE` and `GUILD_SYNC` store channels as sent, and a channel without it gets no permissions: it vanishes from the sidebar and the composer and member list say "you can't". The @everyone role also needs `VIEW_CHANNEL_MEMBERS` (bit 54) for the member sidebar.
- Try your area in a browser without Windows: `cargo run -p relay-fluxer-dev -- <built fluxer_app/dist> 47800` serves Fluxer's client with Relay-shaped demo data (sign in with any name and password).
- Client gateway opcodes the foundation does not handle are offered to areas through `pub(crate) fn op(core: &mut Core, op: u8, data: &Value) -> bool` (optional).

## How Relay's servers appear in the client

- One Fluxer account is the person using this PC.
- Each Relay community is one guild, from every Relay server the user is signed in to.
- The account-wide Friends service is the home of the friends list, direct messages and group conversations (`private_channels`). A direct conversation that lives on a community server is also listed there, keyed as `DmChannel`.
- `World` (pure, foundation-owned) is the bridge's picture of all of this: servers, communities, channels, members, own ids per server. Areas read it and never write it directly; ask for a field if you need one.

## Reaching a Relay-only command from TypeScript

- TypeScript: `ui/fluxer/relay/host/RelayHost.ts` (owned by "Build new UI for Relay-only features") offers `call(method, params)` and `subscribe(topic, handler)`.
- Wire: the page posts `{"op":"relay.invoke","id":n,"method":"<area>.<action>","params":{...}}` over IPC. The bridge answers with `window.__relayHost.deliver({"kind":"result","id":n,"ok":true,"value":...})` or `ok:false` with `error: {code, message}`. Pushes are `{"kind":"event","topic":"<area>","value":...}`.
- Rust: the pure dispatcher is `relay_fluxer_bridge::relay_host`; the wiring is `fluxer_bridge/relay_only.rs` with `handle(core, id, method, params)` and `on_update(core, update)`. `core.deliver(json)` sends to the page.
- Namespaces: the voice thread owns `call.*` and `devices.*`; the Relay-only thread owns the rest.
- Keys, session secrets and decrypted key material never go through this channel.

## Threads and the window

- `Network::new` and the voice engine take an `egui::Context` only for repaints. `relay-web` creates one headless context whose repaint callback wakes the bridge loop; get it from `core.repaint_context()`.
- The WebView lives on the UI thread. `web_shell::with_webview(Box::new(|webview| ...))` (Windows only, callable from any thread, dropped quietly when there is no window) runs a closure there at the next loop turn (for example to post WebView2 shared buffers for video frames).
- There is no `window.electron`. Where Fluxer's code calls it (for example `getDesktopSources`), patch the call site to use `RelayHost` with a `// relay-patch` line.

## Changes inside Fluxer's files

Fluxer's source is not kept in Relay's repository (Benjamin, 11 December 2026). `scripts/build-web-ui.sh --out <dir>` fetches Fluxer at the commit in `ui/fluxer/UPSTREAM.md` (or takes a checkout with `--source`), then:

- applies `ui/fluxer-patches/<area>/NNN-name.patch` in name order. A patch is in `git diff` format with paths from Fluxer's repository root. Keep patches small and mark each changed place with `// relay-patch: <reason>`.
- copies `ui/fluxer/overrides/` over Fluxer's tree (whole-file replacements, used for Relay's own artwork),
- copies `ui/fluxer/relay/` to `fluxer_app/src/relay/`, so our own TypeScript is imported as `@app/relay/...`,
- builds, and writes the web folder without source maps, with `static/emoji`, `NOTICE.md`, `LICENSE` and `FLUXER_COMMIT`. With `--archive <web.zip>` it also packs the folder into the one file a shipped Relay carries beside `relay-web`. `relay-web --client` takes the folder or the archive; without the option it looks for `web.zip`, then `web`, beside the program.

## Branches

- Work on your own branch and draft PR. Base on `main` now; merge `claude/project-thread-wqjr3a` into your branch when you need the crate or the wiring. The crate with `ids` and the shared types is there from the first push.
- Do not edit foundation files. If something is missing, message the foundation thread with the signature you need.

## Translations of Relay's own strings

Relay's own strings are extracted for en-US only. Put translations in `ui/fluxer/relay/locales/<lang>.po` (the client's language codes, for example `da.po`) as plain `msgid`/`msgstr` pairs, with `msgctxt` where the source gives a context. `scripts/build-web-ui.sh` merges each file into the client's catalogue for that language after the extract: an entry that exists gets the translation, a new one is appended. A file for a language the client does not have stops the build.

## How Relay starts

Relay ships only the Fluxer-based WebView2 window. The former egui window was removed after all Relay-only features were brought across (preserved in git tag `ui-egui-final`).

- `relay.exe` always opens the WebView2 window on Windows; there is no `--classic` flag, `RELAY_CLASSIC_UI` environment variable, or fallback window. On startup `web_shell::migrate_from_classic` safely strips any legacy `"classic_ui"` key from protected `preferences.json` and deletes any stale `web-window-failed` marker.
- If the installation is damaged, `web.zip` (or a `web` folder) is missing beside `relay.exe`, or Microsoft Edge WebView2 cannot be started, Relay shows a native Windows dialog with clear repair/download links instead of failing silently.
- `relay-web` stays as the developer entry: it opens the same window and takes `--client`, `--loopback` and the picture mode (`--features web-ui-proof`).
- Packaging: `scripts/build.ps1 -WebUiArchive <web.zip>`, `scripts/assemble-windows-payload.py --web-ui <web.zip>`, and `scripts/build-windows-installer.py` all require `web.zip` and `licenses/NOTICE-fluxer-client.md`. `deploy/windows/Relay.iss` checks for the Microsoft Edge WebView2 Evergreen Runtime and installs it silently if missing.
