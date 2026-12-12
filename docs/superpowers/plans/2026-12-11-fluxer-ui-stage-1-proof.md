# Fluxer UI stage 1 (proof) implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fluxer's TypeScript client, built from Relay's repo, opens in a Relay window, signs in to a real Relay server and shows the server list, channel list, member list and decrypted messages (read only).

**Architecture:** A second binary in `crates/relay-client` (`relay-web`, same module tree as `relay`, like `audio-bench`) opens one WebView2 window through `wry`. The window loads Fluxer's client from a custom scheme, so nothing listens on a network port. A new Rust module tree, `fluxer_bridge`, answers the client as if it were a Fluxer instance: the discovery document, the REST calls and the gateway. It drives the existing `network::Network` with `network::Command` and turns `network::Update` into Fluxer gateway events. Keys and decryption stay in Rust.

**Tech stack:** Rust (workspace toolchain), `wry =0.57.0` (already a dependency), `serde_json`; Fluxer client at commit `506ff4b13bdfb99083528349f93ae8c495844063` (React, MobX, rspack, pnpm 11.27.0, Rust 1.100.1 with `wasm32-unknown-unknown` for its wasm parts).

**Spec:** https://claude.ai/artifact/AAvKg8jTuc446AXw7TdJCD ("Relay: plan for skift til Fluxers TypeScript-UI", sections "Hvordan UI'et taler med Rust-kernen" and "Etaper", stage 1).

## Global constraints

- Benjamin, 11 Dec 2026: nothing is built until he says so. This plan is for his review.
- The egui UI in `crates/relay-client` is not changed, moved or deleted. `relay` keeps building and its CI job stays as it is.
- Relay never opens a console window: `relay-web` is a GUI-subsystem binary and passes `scripts/check-no-console.py`. No helper process is started.
- Fluxer files keep their `SPDX-License-Identifier: AGPL-3.0-or-later` line. `ui/fluxer/NOTICE.md` names the source repo and commit. Fluxer's name, logo and artwork (`fluxer_static`) are not taken; Relay's name and logo are used.
- Changes inside Fluxer's files are kept small and each carries the comment `// relay-patch: <reason>`.
- Keys, session secrets and plaintext caches never enter the WebView. The WebView loads only files from the installation and no code from the network.
- Never run `cargo fmt` on the whole client crate. Some files are CRLF.
- Windows builds and anything with audio run on the PC "Ben" in `D:\Projects\relay-build-targets`. Never use `C:\Windows\System32` or `C:\Important\Projects`.
- Relay ids are strings; Fluxer ids are snowflakes (decimal strings of 64-bit numbers, time in the high bits, sorted numerically).

## Review focus

1. A Relay id that maps to a snowflake must map to the same snowflake after a restart, or the client's stored read states and drafts point at nothing. Expect stable ids across restarts.
2. Two Relay objects created in the same millisecond must not get the same snowflake. Expect distinct ids and the server's order kept.
3. A message that cannot be decrypted must still appear, as a placeholder, in the right place. Expect no gap and no crash.
4. A REST route the bridge does not know must answer with Fluxer's error shape and a 404, and be logged once, so the client degrades instead of hanging on a promise.
5. The server connection dropping while the window is open must close the gateway with a resumable close code, so the client shows its own "reconnecting" state and recovers.

Tests for 1 and 2 are in Task 3, for 3 in Task 6, for 4 in Task 4, for 5 in Task 5.

## File structure

| Path | Responsibility |
| --- | --- |
| `ui/fluxer/` | Fluxer's `fluxer_app`, `packages`, `tools/ci`, the workspace files they need, `NOTICE.md`, `UPSTREAM` (the commit) |
| `ui/fluxer/relay/` | Relay's own TypeScript: `host-shim.ts` (the `window.electron` object the client expects) |
| `scripts/build-fluxer-ui.py` | Runs the client build and copies `dist` to `target/fluxer-ui` |
| `crates/relay-client/src/fluxer_bridge/mod.rs` | Wiring: owns `Network`, routes requests and gateway frames |
| `.../fluxer_bridge/ids.rs` | Relay id to snowflake map, persisted |
| `.../fluxer_bridge/discovery.rs` | The `/.well-known/fluxer` document with Relay's branding |
| `.../fluxer_bridge/rest.rs` | Route table and error shape |
| `.../fluxer_bridge/gateway.rs` | HELLO, IDENTIFY, READY, heartbeat, dispatch, close codes |
| `.../fluxer_bridge/model.rs` | Relay community, channel, member, message to Fluxer guild, channel, member, message JSON |
| `.../fluxer_bridge/tests.rs` | Unit tests for the above |
| `crates/relay-client/src/web_shell.rs` | The `wry` window: custom scheme, IPC, init script |
| `crates/relay-client/tests/fluxer_contract/` | Node script that checks bridge JSON against Fluxer's zod schemas |

---

### Task 1: Bring Fluxer's client into the repo and build it unchanged

**Files:**
- Create: `ui/fluxer/**` (copied from the upstream commit), `ui/fluxer/NOTICE.md`, `ui/fluxer/UPSTREAM`, `scripts/build-fluxer-ui.py`
- Modify: `.gitattributes` (mark `ui/fluxer/**` as vendored), `docs/building.md`

**Interfaces:**
- Produces: `python scripts/build-fluxer-ui.py --out <dir>` writes `index.html` and assets to `<dir>`; exit code 0 on success.

- [ ] Step 1: Copy `fluxer_app`, `packages`, `tools/ci`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `pnpm-workspace.yaml`, `pnpm-lock.yaml`, `package.json`, `tsconfig.json`, `tsconfigs`, `patches`, `LICENSE` from the upstream commit into `ui/fluxer/`. Trim the pnpm and cargo workspace member lists to what `fluxer_app` needs. Write `UPSTREAM` with the commit hash.
- [ ] Step 2: Write `NOTICE.md`: source `https://github.com/fluxerapp/fluxer`, the commit, AGPL-3.0-or-later, and the list of what was left out.
- [ ] Step 3: Write `scripts/build-fluxer-ui.py`: `corepack pnpm@11.27.0 install --frozen-lockfile`, then in `fluxer_app`: `pnpm codegen` and `FLUXER_DESKTOP_RENDERER=true rspack build --mode production`, then copy `dist`. On Windows every child process is started with `CREATE_NO_WINDOW`.
- [ ] Step 4: Run it on Linux. Expected: exit 0 and `<out>/index.html` exists. Known needs: Rust 1.100.1, `wasm32-unknown-unknown`, clang with a wasm backend. (Dependency install was checked on 11 Dec: 983 packages, 22 s.)
- [ ] Step 5: Record the output size and build time in `docs/building.md`. Commit.

### Task 2: A Relay window that shows the built client

**Files:**
- Create: `crates/relay-client/src/web_shell.rs`
- Modify: `crates/relay-client/Cargo.toml` (new `[[bin]] name = "relay-web"`, `path = "src/main.rs"`, `required-features = ["web-ui"]`; new feature `web-ui`), `crates/relay-client/src/main.rs` (entry switch, as for `audio-bench`), `crates/relay-client/build.rs` (embed `target/fluxer-ui`)

**Interfaces:**
- Produces: `web_shell::run(assets: &'static Assets, bridge: fluxer_bridge::Bridge) -> Result<(), String>`; scheme `relay-app://app/` for files and `relay-app://api/` for REST; IPC messages `{"op":"gateway.create"|"gateway.send"|"gateway.close","connectionId":..,"payload":..}`.

- [ ] Step 1: Test `scheme_serves_only_embedded_files`: a request for `relay-app://app/../secret` and for an unknown file returns 404; `relay-app://app/` returns `index.html` with `Content-Security-Policy` that has no remote origin.
- [ ] Step 2: Run it. Expected: fails, function missing.
- [ ] Step 3: Implement `web_shell::serve_asset(path: &str) -> http::Response<Cow<'static, [u8]>>` and the window with `wry::WebViewBuilder::with_asynchronous_custom_protocol`, new windows denied, permissions denied (as `account_webview.rs` does).
- [ ] Step 4: Run the test. Expected: passes.
- [ ] Step 5: Build `relay-web` on Ben and start it. Expected: Fluxer's sign-in screen or its "cannot reach instance" screen, and no console window (`scripts/test-no-console-windows.py`). Commit.

### Task 3: Stable snowflakes for Relay ids

**Files:**
- Create: `crates/relay-client/src/fluxer_bridge/ids.rs`, `.../fluxer_bridge/tests.rs`

**Interfaces:**
- Produces: `ids::IdMap::open(dir: &Path) -> io::Result<IdMap>`, `IdMap::snowflake(&mut self, kind: Kind, relay_id: &str, created_ms: u64) -> u64`, `IdMap::relay_id(&self, snowflake: u64) -> Option<(Kind, &str)>`; `enum Kind { Community, Channel, User, Message, Role }`.

- [ ] Step 1: Tests: `same_id_gives_same_snowflake_after_reopen`; `ids_in_one_millisecond_differ_and_keep_order` (three messages with equal `created_ms` in given order give increasing snowflakes); `snowflake_time_matches_created_ms` (high 42 bits minus Fluxer's epoch from `packages/snowflake`); `unknown_snowflake_gives_none`.
- [ ] Step 2: Run. Expected: fail.
- [ ] Step 3: Implement. Snowflake = `(created_ms - EPOCH) << 22 | sequence`, where sequence is the next free value for that millisecond. The map is stored per account in the profile folder, written atomically.
- [ ] Step 4: Run. Expected: pass. Commit.

### Task 4: Discovery document and REST skeleton

**Files:**
- Create: `.../fluxer_bridge/discovery.rs`, `.../fluxer_bridge/rest.rs`, `crates/relay-client/tests/fluxer_contract/check.mjs`

**Interfaces:**
- Consumes: Task 2's `relay-app://api/` scheme.
- Produces: `rest::handle(&mut Bridge, method: &str, path: &str, body: &[u8]) -> rest::Reply { status: u16, json: serde_json::Value }`; `discovery::document(branding: &Branding) -> serde_json::Value`.

- [ ] Step 1: Tests: `discovery_names_relay_and_points_at_the_bridge` (endpoints `api` = `relay-app://api`, product name "Relay", registration mode `closed`, every Fluxer-only feature flag off); `unknown_route_is_404_in_fluxers_error_shape` (`{"code": ..., "message": ...}` as in `packages/schema`, logged once per route).
- [ ] Step 2: Contract test: `check.mjs` parses `discovery::document` output with `WellKnownFluxerResponse` from `ui/fluxer/packages/schema`. Expected before implementation: fails.
- [ ] Step 3: Implement both. Routes in this task: `GET /.well-known/fluxer`, everything else 404.
- [ ] Step 4: Run unit and contract tests. Expected: pass. Commit.

### Task 5: Gateway session

**Files:**
- Create: `.../fluxer_bridge/gateway.rs`, `ui/fluxer/relay/host-shim.ts`
- Modify: `ui/fluxer/fluxer_app/rspack.config.mjs` (add the shim entry, `// relay-patch`)

**Interfaces:**
- Consumes: Task 2's IPC messages; `network::Update`.
- Produces: `gateway::Session::on_frame(&mut self, text: &str) -> Vec<gateway::Out>`, `gateway::Session::on_update(&mut self, update: &network::Update, model: &mut model::World) -> Vec<gateway::Out>`; `enum Out { Text(String), Close { code: u16, reason: String } }`. `host-shim.ts` sets `window.electron` with `nativeGatewayTransport` (`NativeGatewayTransportAPI` from `packages/desktop_ipc`) and `platform: "win32"`.

- [ ] Step 1: Tests: `hello_then_identify_then_ready` (opcodes and READY fields per `fluxer_app/src/features/gateway/events/GatewayReady.ts`); `heartbeat_is_acknowledged`; `server_drop_closes_with_a_resumable_code` (`Update` that reports the connection lost gives `Out::Close` with the code the client treats as resumable in `GatewaySocket.ts`).
- [ ] Step 2: Run. Expected: fail.
- [ ] Step 3: Implement the session and the shim. The shim only forwards frames; it holds no state.
- [ ] Step 4: Run. Expected: pass. Commit.

### Task 6: Sign-in, lists and reading messages

**Files:**
- Create: `.../fluxer_bridge/model.rs`, `.../fluxer_bridge/mod.rs`
- Modify: `.../fluxer_bridge/rest.rs`, `.../fluxer_bridge/gateway.rs`

**Interfaces:**
- Consumes: `ids::IdMap`, `gateway::Session`, `rest::handle`, `network::Command`, `network::Update`.
- Produces: `fluxer_bridge::Bridge::new(network: network::Network, profile: &Path) -> Bridge`; routes `POST /auth/login`, `GET /users/@me`, `GET /channels/{id}/messages`; READY carrying guilds, channels and members; dispatch `MESSAGE_CREATE`.

- [ ] Step 1: Tests against recorded `Update` sequences from the existing harness server: `login_maps_to_relays_sign_in_and_returns_a_bridge_token` (the token is an opaque handle, never Relay's session secret); `ready_lists_each_community_as_a_guild_with_its_channels`; `members_carry_roles_and_names`; `history_page_is_newest_first_with_snowflake_ids`; `undecryptable_message_is_a_placeholder_in_place`; `new_message_update_becomes_message_create`.
- [ ] Step 2: Run. Expected: fail.
- [ ] Step 3: Implement `model.rs` (one function per Fluxer object: `guild`, `channel`, `member`, `user`, `message`) and the three routes.
- [ ] Step 4: Contract test: every JSON object from Step 3 parses with its zod schema in `ui/fluxer/packages/schema`. Run. Expected: pass.
- [ ] Step 5: Commit.

### Task 7: Screens, measurements and the gap list

**Files:**
- Create: `scripts/test-web-ui.py`, `docs/fluxer-ui-stage-1-findings.md`

- [ ] Step 1: `scripts/test-web-ui.py` starts `relay-server` from the existing harness, starts the built client in headless Chromium against a loopback copy of the bridge (test builds only, behind the existing `qa-loopback-identity` pattern), signs in and saves screenshots of: sign-in, server list, channel list, member list, a channel with encrypted history.
- [ ] Step 2: Run it. Expected: five PNG files, no error in the browser console from a missing route that stage 1 covers.
- [ ] Step 3: On Ben: build `relay-web`, sign in to Benjamin's own server, read an encrypted channel. Measure start time and memory for `relay-web` and for `relay`.
- [ ] Step 4: Write `docs/fluxer-ui-stage-1-findings.md`: every REST route and gateway event the client asked for that the bridge does not serve yet, every Fluxer screen with no Relay counterpart (to hide), the measurements, and an estimate per later stage.
- [ ] Step 5: Commit and open the draft PR.

## Open points for Benjamin

- Git tag `ui-egui-final` on main commit `a984783`: not set, waiting for his word.
- Running Fluxer's build steps in the cloud needs his explicit yes (asked 11 Dec, he answered that building does not start yet).
