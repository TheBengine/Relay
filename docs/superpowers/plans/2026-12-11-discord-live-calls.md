# Live Relay Calls in Discord Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** While a call is live in the shared Relay room, one Discord message says so and carries a join link; a webhook or the existing bot can carry it.

**Architecture:** A new server module `discord_live` with its own supervisor task. It counts the room with the existing rules, creates one message per call, edits it, and deletes it when the room has been empty for a minute. Both carriers are plain Discord REST calls through one small reqwest client, so the gateway connection is needed only for `/relay`. The old status message path is left untouched and is switched off while a live carrier is chosen.

**Tech Stack:** Rust 1.97.0, axum, rusqlite, reqwest 0.12 (already a server dependency), serde. egui for the settings screen.

**Spec:** `docs/superpowers/specs/2026-12-11-discord-live-calls-design.md`

## Global Constraints

- Off by default. With carrier `off` the server behaves exactly as before, including the standing "0 people" message.
- `DiscordBridgeSettings` is never changed (old clients use `deny_unknown_fields`). New settings: struct `DiscordLiveSettings`, endpoint `/api/discord/live`, metadata key `discord-live-v1`, capability `discord-live-v1`.
- Only the count leaves Relay. No names, no pings: every write sends `allowed_mentions: {"parse": []}` and flags `4 | 4096` on create, `4` on edit.
- Link: `https://thebengine.github.io/Relay/#v=1&server=<address>&server_id=<id>&invite=<code>`. Never `access`, `it`, `iid`, `hd`, `hf`, `vk`. The address must be reachable from the internet (no loopback, private, link-local or 100.64.0.0/10 address, no bare host name).
- Per-call invite: 25 uses, label `Discord live call`, database expiry two hours, pushed forward while live, cut to 30 minutes when the call ends.
- Timing: edits at most every 15 seconds, message deleted after the room has been empty for 60 seconds.
- `/relay` never carries the link.
- Webhook URL accepted only as `https://discord.com/api/webhooks/<digits>/<token>` (also `discordapp.com`, `canary.` and `ptb.` hosts), write-only, stored in a private file under the data folder, never in the database.
- Live mode never waits for manual recovery.
- Do not run `cargo fmt` on a whole crate. Format only new files.
- Server tests: `cargo test -p relay-server discord_live`. Protocol tests: `cargo test -p relay-protocol discord_live`.

## Review Focus

1. Someone deletes the Discord message by hand during a call: the next edit gets 404. Expected: nothing is reposted for that call, status `message_removed`, the next call posts again. (Task 5)
2. The webhook was deleted in Discord: create gets 404 or 401. Expected: status `webhook_gone`, no retry loop, a new attempt only after the settings change or at the next call. (Task 5)
3. Discord answers 429: expected the `retry_after` wait is honoured and no second request is sent before it. (Task 4)
4. Label or join text contains markdown, a link or `@everyone`: expected escaped text and no mention. (Task 2)
5. The room gets channel rules or becomes private during a call: expected the message is deleted and the invite cut, as if the call ended. (Task 5)
6. The server restarts during a call: expected the left-over message is deleted at start and the old invite is cut. (Task 5)

## File Structure

- Create `crates/relay-protocol/src/discord_live.rs`: wire types, validation, link and webhook URL parsing. Pure.
- Create `crates/relay-server/src/discord_live.rs`: settings storage, routes, message text.
- Create `crates/relay-server/src/discord_live/secret.rs`: webhook URL store.
- Create `crates/relay-server/src/discord_live/rest.rs`: Discord REST calls for both carriers and the voice channel status.
- Create `crates/relay-server/src/discord_live/run.rs`: supervisor, per-call invite, stored record.
- Create `crates/relay-server/src/discord_live/tests.rs`: local Discord fixture and tests.
- Modify `crates/relay-server/src/lib.rs`: module, state field, routes, capability, `run_discord_live`.
- Modify `crates/relay-server/src/people.rs`: capability filter.
- Modify `crates/relay-server/src/main.rs`: spawn and shutdown wait.
- Modify `crates/relay-server/src/discord_bridge.rs`: expose `public_room`, `literal`, a `call_count` helper; `/relay` text in live mode.
- Modify `crates/relay-server/src/discord_channel_status.rs`: inactive while a live carrier is chosen.
- Modify `crates/relay-client/src/discord_ui.rs`, `admin_ui.rs`: settings block.
- Create `docs/discord-live.md`; modify `docs/operator` backup page and the spec.

---

### Task 1: Wire types

**Files:** Create `crates/relay-protocol/src/discord_live.rs`; modify `crates/relay-protocol/src/lib.rs` (`pub mod discord_live;`).

**Produces:**

```rust
pub const INVITATION_PAGE: &str = "https://thebengine.github.io/Relay/";
pub const CAPABILITY: &str = "discord-live-v1";
pub enum LiveCarrier { Off, Bot, Webhook }        // serde snake_case, default Off
pub enum LiveLanguage { En, Da }                  // serde snake_case, default En
pub struct DiscordLiveSettings {                  // serde(default), unknown fields ignored
    pub carrier: LiveCarrier,
    pub room_id: Option<String>,                  // Relay voice room, at most 128 chars
    pub label: String,                            // at most 80 chars
    pub join_text: String,                        // at most 700 chars, '\n' allowed
    pub language: LiveLanguage,
    pub link_enabled: bool,
    pub link_server: String,                      // at most 200 chars
    pub voice_status_channel_id: Option<String>,  // Discord snowflake
}
impl DiscordLiveSettings { pub fn valid(&self) -> bool; }
pub struct DiscordLiveView {
    pub settings: DiscordLiveSettings,
    pub status: String,
    pub voice_status: String,
    pub webhook_saved: bool,
    pub bot_ready: bool,
    pub preview: Option<String>,
}
pub struct WebhookUrl { pub id: u64, pub token: String }
pub fn webhook_url(input: &str) -> Option<WebhookUrl>;
pub fn public_address(input: &str) -> bool;
pub fn live_link(server: &str, server_id: &str, code: &str) -> String;
```

`valid()`: length and control-character limits always; with a carrier other than `Off` it also needs a room and a non-blank label; with `link_enabled` it needs `public_address(link_server)`; `voice_status_channel_id` must be a snowflake when present.

- [ ] Tests first, in the same file:
  - `webhook_url("https://discord.com/api/webhooks/123456789012345678/AbC-_dEf")` gives id `123456789012345678`; the `discordapp.com`, `canary.discord.com` and `ptb.discord.com` hosts and a `/api/v10/webhooks/` path are accepted; refused: `http://`, another host, user info, a port, a query, a fragment, extra path parts, a non-digit id, a token with other characters or longer than 200.
  - `public_address`: true for `https://relay.example.org` and `http://203.0.113.5:4580`; false for `http://localhost:4580`, `http://127.0.0.1:4580`, `http://192.168.1.5:4580`, `http://10.0.0.1`, `http://100.85.18.105:4580`, `http://169.254.1.1`, `http://[::1]:4580`, `http://[fd00::1]`, `http://myserver:4580`, `ftp://x.org`, a URL with user info, query or fragment, and anything over 200 characters.
  - `live_link("https://relay.example.org", "0f0e...uuid", "code_-")` equals `https://thebengine.github.io/Relay/#v=1&server=https%3A%2F%2Frelay.example.org&server_id=<uuid>&invite=code_-` and is under 512 characters for a 200-character address.
  - `valid()` cases for each rule above; a default value is valid; JSON with an unknown field still parses.
- [ ] Run `cargo test -p relay-protocol discord_live`, expect failures, implement, expect pass, commit.

### Task 2: Settings, text and the switch between old and new

**Files:** Create `crates/relay-server/src/discord_live.rs`, `discord_live/tests.rs`; modify `lib.rs`, `people.rs`, `discord_bridge.rs`, `discord_channel_status.rs`.

**Consumes:** Task 1 types. Existing `discord_bridge::{public_room, literal}`, `discord_channel_status::authorized`, `roles::audit`.

**Produces:**

```rust
pub(super) fn settings(db: &Connection) -> ApiResult<DiscordLiveSettings>;
pub(super) fn active(db: &Connection) -> bool;                 // carrier != Off and valid
pub(super) struct Payload { pub text: String, pub button: Option<(String, String)> }  // (label, url)
pub(super) fn payload(s: &DiscordLiveSettings, count: usize, link: Option<&str>, masked: bool) -> Payload;
pub(super) fn command_text(state: &AppState, db: &Connection) -> Option<String>;
pub(super) fn routes() -> Router<AppState>;                    // GET, PATCH /api/discord/live
// in discord_bridge.rs
pub(super) fn call_count(state: &AppState, db: &Connection, room: &str) -> usize;
```

Text, English: line 1 `🔴 **Live now on Relay** · <label>`, line 2 `1 person in the call` or `<n> people in the call`, then the link line when `masked` and a link exists: `[Join in Relay](<url>)`, then a blank line and the join text when it is not blank. Danish: `🔴 **Live nu på Relay** · <label>`, `1 person i opkaldet`, `<n> personer i opkaldet`, `Deltag i Relay`. With `masked == false` the link goes in `button` instead. No call: `No call right now on Relay · <label>` or `Intet opkald lige nu på Relay · <label>`, plus the join text. Label and join text pass through `literal`.

`call_count` is the counting expression moved out of `public_content` unchanged; `public_content` calls it.

Switch: `discord_channel_status::snapshot` reports inactive while `discord_live::active`. `discord_bridge::command_content` returns `discord_live::command_text` while active (live line and count, or the no-call text; never a link).

Saving: admin with a live session; trims text fields; refuses an invalid value and, with a carrier chosen, a room that is not `public_room`; writes metadata, audit action `discord.live.updated`, bumps `discord_changes`.

- [ ] Tests first: text for 1 and 3 people in both languages; masked versus button; `[x](http://evil) @everyone *b*` as label and join text come out escaped (Review Focus 4); GET and PATCH need an admin; PATCH refuses a private room; with a live carrier saved, `discord_channel_status::snapshot(..).active` is false and `/relay` text has the live line without any `http`; capability present in the bootstrap list.
- [ ] Run, implement, run, commit.

### Task 3: Webhook URL store

**Files:** Create `crates/relay-server/src/discord_live/secret.rs`; modify `discord_live.rs` (routes `PUT` and `DELETE /api/discord/live/webhook`), `lib.rs` (state field `discord_live_secret: Mutex<secret::Store>`).

**Produces:**

```rust
pub(super) struct Store { /* folder, cached value, environment value, revision */ }
impl Store {
    pub(super) fn open(data: &Path) -> Self;
    pub(super) fn environment(&mut self, value: Option<String>);   // RELAY_DISCORD_WEBHOOK_URL
    pub(super) fn current(&mut self) -> (Option<WebhookUrl>, u64); // saved value wins over environment
    pub(super) fn save(&mut self, url: &WebhookUrl) -> std::io::Result<()>;
    pub(super) fn remove(&mut self) -> std::io::Result<()>;
}
```

File `<data>/discord-live/webhook.url`, folder made with `handover_target::private_directory`, file mode 0600 on Unix, written to a temporary name and renamed. The PUT body is `{"url": "..."}`, at most 512 bytes; an invalid URL gives `Paste the webhook URL copied from Discord`. Audit actions `discord.live.webhook.saved` and `discord.live.webhook.removed`. The view reports only `webhook_saved`.

- [ ] Tests first: save then `current` returns it and a reopened store reads it back; remove clears it; environment is used only when nothing is saved; the response of PUT and GET never contains the token; a member gets 403; the database file does not contain the token bytes.
- [ ] Run, implement, run, commit.

### Task 4: Discord REST calls

**Files:** Create `crates/relay-server/src/discord_live/rest.rs`; extend `tests.rs` with the fixture.

**Produces:**

```rust
pub(super) enum Target {
    Bot { token: Zeroizing<String>, channel: u64, guild: u64 },
    Webhook { id: u64, token: Zeroizing<String> },
}
pub(super) enum Failure { Gone, Denied, WrongChannel, Limited(Duration), Unknown }
pub(super) struct Rest { /* reqwest client, base URL */ }
impl Rest {
    pub(super) fn new(state: &AppState) -> Self;  // base https://discord.com, or the test proxy
    pub(super) async fn check(&self, t: &Target) -> Result<(), Failure>;       // bot: channel is text or news in the guild
    pub(super) async fn create(&self, t: &Target, p: &Payload, nonce: &str) -> Result<u64, Failure>;
    pub(super) async fn edit(&self, t: &Target, message: u64, p: &Payload) -> Result<(), Failure>;
    pub(super) async fn delete(&self, t: &Target, message: u64) -> Result<(), Failure>;   // 404 is Ok
    pub(super) async fn voice_status(&self, token: &str, channel: u64, text: &str) -> Result<(), Failure>;
}
```

Paths under `/api/v10`: bot `channels/<c>/messages[/<m>]` with `Authorization: Bot <token>`; webhook `webhooks/<id>/<token>?wait=true` and `webhooks/<id>/<token>/messages/<m>`; voice status `PUT channels/<c>/voice-status` with `{"status": text}`. The bot create sends `nonce` and `enforce_nonce: true`, and the button as an action row with one link button. Client: 5 second connect and 10 second total timeout, no redirects, user agent `DiscordBot (https://github.com/TheBengine/Relay, <crate version>)`. Mapping: 401 and 404 `Gone`, 403 `Denied`, 429 `Limited(retry_after, at most 60 s)`, everything else including timeouts `Unknown`.

Fixture: an axum app on 127.0.0.1 that records method, path, headers and body, stores one message, and has switches for forbidden, gone, rate limited and no answer.

- [ ] Tests first: each call hits the expected method and path with the expected body for both targets; the webhook body has the masked link and no `components`; the bot body has the button and no link in the text; 429 gives `Limited` with the fixture's `retry_after` (Review Focus 3); 404 on delete is `Ok`; the token never appears in an error string.
- [ ] Run, implement, run, commit.

### Task 5: Supervisor and per-call invite

**Files:** Create `crates/relay-server/src/discord_live/run.rs`; modify `lib.rs` (`pub async fn run_discord_live(state: AppState)`, status fields), `main.rs` (spawn next to the bridge, read `RELAY_DISCORD_WEBHOOK_URL`, wait up to 7 seconds at shutdown).

**Consumes:** Tasks 2 to 4.

**Produces:** `pub(super) async fn run(state: AppState)`; statuses in `state.0.discord_live_status`: `off`, `idle`, `live`, `needs_webhook`, `needs_bot`, `needs_permission`, `wrong_channel`, `webhook_gone`, `connection_failed`, `message_removed`, `maybe_left`.

Behaviour:

- Wakes on `discord_changes`, on `discord_activity` (subscribed only while a carrier is chosen), on shutdown, and every 15 seconds while a call is tracked (a voice session can time out without an event).
- Target: webhook from the store; bot from `discord_credential` plus the server and text channel IDs of the old settings. Missing parts give `needs_webhook` or `needs_bot`.
- Count above zero and no call: write the record with `creating: true`, create the invite when the link is on, `check`, `create`. A bot create with `Unknown` is retried once after 2 seconds with the same nonce. On success store the message ID. On failure set the status from the failure, cut the invite, and do nothing more until the room has been empty or the settings change.
- Call tracked: push the invite expiry forward when under one hour is left; make a new code when the uses ran out; edit when the payload changed and 15 seconds passed since the last write. Edit `Gone` means the message was removed: status `message_removed`, no repost this call.
- Count zero for 60 seconds, the room no longer public, the carrier or target changed, or shutdown: delete the message (three tries, 30 seconds apart, except at shutdown where one try has 3 seconds), cut the invite to 30 minutes, clear the record. A delete that never succeeds gives `maybe_left`.
- Start: a stored record means the last run ended badly. Delete its message when the current target matches the record, cut its invite, clear it, then continue normally.
- Record, metadata key `discord-live-message-v1`: `{carrier, target (channel or webhook id), message, invite (code hash), creating}`. Never a token or a code.
- Test builds use 200 ms for the grace period, the edit interval and the tick, and 50 ms for the create retry.

- [ ] Tests first, each with the fixture and `ticket()` from the bridge tests: first join posts once with flags 4100 and the link; a second person edits to "2 people"; leaving deletes after the grace period and the invite expiry is at most 30 minutes away; a rejoin inside the grace period keeps the message; link off posts without a URL; invite row has 25 uses and the label; Review Focus 1, 2, 5 and 6 as written above; carrier switched to off during a call deletes the message; shutdown deletes the message; with carrier off no request is ever sent and `discord_activity` has no subscriber.
- [ ] Run, implement, run, commit.

### Task 6: Voice channel status

**Files:** Modify `run.rs`, `discord_live.rs` (view field), `tests.rs`.

With the bot carrier and `voice_status_channel_id` set, after a successful create or edit the supervisor sets the status `🔴 Live on Relay · 3 people` (Danish `🔴 Live på Relay · 3 personer`), only when the text changed. Ending a call sets an empty status. Failures never block the message; they set `voice_status` to `needs_permission` or `failed`, otherwise `ok`, or `off`.

- [ ] Before coding, read the current Discord documentation for the endpoint and confirm how a status is cleared.
- [ ] Tests first: set on create, changed on count change, cleared at the end, not called with the webhook carrier, a 403 leaves the message flow untouched.
- [ ] Run, implement, run, commit.

### Task 7: Settings screen

**Files:** Modify `crates/relay-client/src/discord_ui.rs`, `admin_ui.rs`.

A block "LIVE CALLS IN DISCORD" shown when the server has `discord-live-v1`: carrier choice (Off, Webhook, Bot); webhook URL field (password style, Save and Remove, shows only "saved"); room, label, join text, language; link switch with the address field prefilled from the current connection when `public_address` accepts it, and the warning "Everyone who can read that Discord channel can join this server while a call is live."; voice channel ID with the note that the bot needs Manage Channels; status line from `status` and `voice_status`; preview. The bot install link asks for Manage Channels (permission bit 16) and Set Voice Channel Status only when the voice channel ID is set. The old block stays for the bot IDs and token.

- [ ] Read the project notes on building the client on Linux before starting; the Windows CI job is the final check.
- [ ] Unit tests in the file for the status texts and the install link permissions, in the style of the existing tests.
- [ ] Build, test, commit.

### Task 8: Documentation and hand-over

- [ ] `docs/discord-live.md`: setup with a webhook (Discord channel settings, Integrations, Webhooks, copy URL) and with the bot, what is shared, how the link behaves.
- [ ] One line in the operator backup page: a whole-folder backup contains the webhook URL.
- [ ] Bring the spec in line where the build differs: the server builds the link from an address the admin confirms, and the webhook URL is a private file on every platform.
- [ ] Full `cargo test -p relay-server -p relay-protocol`, open a draft pull request, tell the new-UI thread about the `discord` panel fields.
