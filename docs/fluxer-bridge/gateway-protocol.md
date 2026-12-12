# Fluxer gateway protocol for the Relay bridge

This note describes what the Fluxer web client (commit 506ff4b) expects from a server, so the Rust bridge can be written without opening Fluxer's code. Every rule cites the file and lines it was read from. Paths are relative to the Fluxer checkout root (`/tmp/fluxer-build/src`). Where the code does not settle a question, the text says so.

Two kinds of "required" appear below:

- Schema required: the zod schema or TypeScript interface lists the field without `?`/`.optional()`.
- Client required: the client code reads the field without a guard, or a parser rejects the payload without it. The gateway side does no zod validation at run time (handlers cast `unknown` to a TypeScript type), so a missing client-required field shows up as a thrown exception, not a validation error. Section 4 explains what a thrown exception does.

## 1. Wire format

### What the client sends in the URL

`fluxer_app/src/features/gateway/transport/GatewaySocket.ts` lines 1495-1506 build the URL from the discovery document's `endpoints.gateway`:

```
<endpoints.gateway>?v=1&encoding=json&compress=zstd-stream&stream=1
```

- `v` is `DEFAULT_API_VERSION` = `1` (`packages/constants/src/AppConstants.ts` line 4; passed in `fluxer_app/src/features/gateway/transport/PooledGatewayConnection.ts` line 479). Fluxer's own server closes with 4012 `Invalid API version` when `v` is not `"1"` (`fluxer_gateway/src/fluxer_gateway/gateway/socket.gleam` lines 197-200 and 339-344).
- `encoding` is always `json`. There is no ETF or other binary encoding in the client.
- `compress` is `zstd-stream` and `stream=1`. The foreground connection hard-codes this: `const compression: CompressionType = 'zstd-stream';` (`PooledGatewayConnection.ts` line 469). The only other value the client knows is `none` (`GatewayCompression.ts` line 14). The client only switches to `none` by itself after a decompression failure (below).

### Frames from server to client

`GatewaySocket.ts` lines 915-934 (`extractPayload`):

- A text frame (`string`) is parsed as JSON directly. No decompression, whatever `compress` said.
- A binary frame (`ArrayBuffer`) is fed to the zstd stream decoder. If it decodes to an empty string the client waits for more chunks.
- A `Blob` is read as text.

So the server may answer every frame as a plain JSON text frame even though the URL asked for `zstd-stream`. Fluxer's own server sends text frames when compression is off and binary frames when it is on (`fluxer_gateway/src/fluxer_gateway/gateway/socket.gleam` lines 1581-1605).

Every inbound JSON must be an object with numeric `op`; `s`, if present, must be a number; `t`, if present, must be a string (`GatewaySocket.ts` lines 179-196). The envelope is `{"op": number, "d": any, "s": number, "t": string}` (`GatewaySocket.ts` lines 86-91).

### Frames from client to server (the surprise)

`GatewaySocket.ts` lines 1508-1535 (`sendPayload`): when the configured compression can compress (`zstd-stream`), the client compresses every outbound payload and sends a binary frame. It sends text only when compression is `none`. With the hard-coded `zstd-stream`, IDENTIFY, HEARTBEAT and everything else arrive as zstd binary frames.

The zstd stream format, from `fluxer_app/rust/libfluxcore/src/zstd_stream.rs`:

- One compression context per connection and direction, kept for the life of the socket (`GatewayCompression.ts` lines 34-77, `zstd_stream.rs` lines 31-78).
- Each frame is the output of `compress_stream2(..., ZSTD_e_flush)` for one JSON message (`zstd_stream.rs` line 62). A frame is a flushed block of one continuous zstd stream, not a standalone zstd frame. Level 3, window log 17 (`zstd_stream.rs` lines 7-9, `GatewayCompression.ts` line 16).
- The client's decoder caps window log at 21 and output at 64 MiB per message (`zstd_stream.rs` lines 7, 10, 84-91).

In Rust this is one `zstd::stream::raw::Decoder` (or `zstd_safe::DCtx`) per connection, fed each binary frame and drained until the input is consumed. Fluxer's server does the same with window log max 21 (`fluxer_gateway/src/fluxer_gateway/gateway/compress.gleam` lines 36, 109-130).

### The simplest combination a server may use

1. Accept `compress=zstd-stream`, decode inbound binary frames with one streaming zstd decoder per connection, and send every outbound message as a plain JSON text frame. This needs a zstd decoder only.
2. Alternative with no zstd at all, untested: the client falls back to `none` when it fails to decode an inbound binary frame. `handleRecoverableCompressionDecodeError` (`GatewaySocket.ts` lines 936-955) sets `options.compression = 'none'` for this `GatewaySocket` object and reconnects with close code 4002. A bridge could send one deliberately invalid binary frame right after accepting a `compress=zstd-stream` connection; the next URL then says `compress=none` and all client frames become text. The setting lives on the `GatewaySocket` object, so every new socket (new sign-in, account switch) repeats the dance, and the first connection costs one reconnect (0 to 2 s, `GatewaySocket.ts` lines 1336-1346 and 1378-1380). Treat this as a hack to confirm on a running client.

Nothing in the discovery document or the URL lets the server ask for `none` up front. The only lever is the fallback above or a patch to `PooledGatewayConnection.ts` line 469.

### Transports

`fluxer_app/src/features/gateway/transport/GatewayWireTransport.ts` lines 763-800: the client uses `window.electron.nativeGatewayTransport` only when the page is a desktop local-app document (`isDesktopLocalAppDocument()`, which is true only for `window.location` protocol `fluxer-app:` and host `app`; `fluxer_app/src/features/platform/DesktopLocalAppRuntime.ts` lines 9-21, `packages/desktop_ipc/src/LocalAppRouteContract.ts` lines 3-6), `isAvailable === true`, and the API has the six methods `create`, `sendText`, `sendBinary`, `close`, `dispose`, `onEvent` (`GatewayWireTransport.ts` line 32). Otherwise it opens a browser `WebSocket` on the URL. The native contract is in `packages/desktop_ipc/src/GatewayTransportContract.ts` lines 3-95: events carry `connectionId`, `kind` (`open`, `message`, `binary`, `close`, `error`), `data` (text), `binary` (ArrayBuffer), `code`, `reason`, `wasClean`, `message`; frames are capped at 8 MiB and close reasons at 123 bytes. Binary client frames reach the shim through `sendBinary` with an `ArrayBuffer` payload, still zstd-compressed.

## 2. Opcodes

From `packages/constants/src/GatewayConstants.ts` lines 5-24. Directions and payloads from `GatewaySocket.ts` (line numbers given per row).

| op | Name | Direction | Payload `d` |
|---|---|---|---|
| 0 | DISPATCH | server to client | event object; envelope also has `t` (event name) and `s` (sequence). Handled at lines 1035-1080 |
| 1 | HEARTBEAT | both | client to server: `d` = last sequence number seen, a number, `0` before any dispatch (lines 1261-1264). Server to client: `{"op":1,"d":null}` asks for an immediate heartbeat (lines 1004-1007; Fluxer server form in `fluxer_gateway/src/fluxer_gateway/gateway/encode.gleam` lines 41-43) |
| 2 | IDENTIFY | client to server | see section 3 (lines 1165-1178) |
| 3 | PRESENCE_UPDATE | client to server | `{status, afk?, mobile?, custom_status?}` (lines 617-646). Resent in full after RESUMED |
| 4 | VOICE_STATE_UPDATE | client to server | `{guild_id, channel_id, self_mute, self_deaf, self_video, self_stream, viewer_stream_keys?, connection_id, p2p?, is_mobile, latitude?, longitude?}` (lines 118-128, 648-660) |
| 5 | VOICE_SERVER_PING | not sent by the client code read | |
| 6 | RESUME | client to server | `{token, session_id, seq}` (lines 1180-1196) |
| 7 | RECONNECT | server to client | no `d`. Client closes with 4000 and reconnects at once, resuming (lines 1017-1021) |
| 8 | REQUEST_GUILD_MEMBERS | client to server | `{guild_id or guild_ids, query?, limit?, user_ids?, presences?, nonce?}` (lines 677-711). Answer is `GUILD_MEMBERS_CHUNK` |
| 9 | INVALID_SESSION | server to client | `d` = boolean, resumable or not (lines 1132-1163) |
| 10 | HELLO | server to client | `{"heartbeat_interval": ms}` (lines 1115-1130) |
| 11 | HEARTBEAT_ACK | server to client | no `d` needed. Fluxer sends `{"op":11}` (`encode.gleam` lines 45-47) |
| 12 | GATEWAY_ERROR | server to client | `{code: string, message: string}`; anything else is logged and ignored (lines 198-200, 1022-1031). Codes listed in `GatewayConstants.ts` lines 50-80 |
| 13 | VOICE_SIGNAL | client to server | `{guild_id, channel_id, to, data}`, max 16000 bytes JSON (lines 130-137, 666-675) |
| 14 | LAZY_REQUEST | client to server | `{subscriptions: {<guild_id>: subscription}}`, see section 5 (lines 713-718) |
| 15 | REQUEST_GUILD_COUNTS | client to server | `{guild_ids: [..]}` (lines 720-728) |
| 16 | REQUEST_CHANNEL_MEMBER_COUNTS | client to server | `{guild_id, channel_ids: [..], nonce?}` (lines 730-743) |
| 28 | REQUEST_FORUM_UNREADS | client to server | `{guild_id, channel_id, threads: [{thread_id, ack_message_id}]}` (lines 745-755) |

The client ignores any other inbound op (the `switch` at lines 999-1033 has no default). A bridge should ignore client ops it does not implement rather than close: any close other than 4004/4007/4009 makes the client reconnect (section 4).

IDENTIFY flags the client sets (`GatewayConstants.ts` lines 30-35, `PooledGatewayConnection.ts` lines 471-475): `DEBOUNCE_MESSAGE_REACTIONS` 2, `CHANNEL_THREADS` 4, `GUILD_VISITS` 8, `STAGE_CHANNELS` 16, so `flags` = 30.

## 3. Handshake

### Order

1. Client opens the socket and starts a 20 s HELLO timer (`GatewaySocket.ts` lines 46-60, 841, 1461-1467). No HELLO in 20 s: client closes 4000 and reconnects.
2. Server sends HELLO.
3. Client starts heartbeating, then sends RESUME if it has a resumable session, else IDENTIFY (lines 1115-1130).
4. Server sends DISPATCH `READY` (or `RESUMED` for a resume).
5. Dispatches follow with increasing `s`.

The foreground connection also has a 60 s ready timeout (`fluxer_app/src/features/gateway/transport/GatewayReadinessWaiters.ts` line 3, handled in `PooledGatewayConnection.ts` lines 802-823): no READY in 60 s and the socket reconnects.

### HELLO

```json
{"op":10,"d":{"heartbeat_interval":41250}}
```

Only `heartbeat_interval` is read (`GatewaySocket.ts` lines 1121-1124). Fluxer's server uses 41250 ms (`fluxer_gateway/src/fluxer_gateway/config/settings.gleam` line 604) and the exact byte form above (`encode.gleam` lines 33-39).

### IDENTIFY (every field the client sends)

`GatewaySocket.ts` lines 1165-1178, with properties from `fluxer_app/src/features/platform/utils/ClientInfo.ts` lines 327-347 and presence from `PooledGatewayConnection.ts` lines 482-489:

```json
{
  "op": 2,
  "d": {
    "token": "<account token>",
    "properties": {
      "os": "Linux", "os_version": "", "browser": "Chrome", "browser_version": "...",
      "device": "x64", "system_locale": "en-US", "locale": "en-US",
      "user_agent": "...", "build_version": "dev",
      "desktop_app_version": null, "desktop_app_channel": null,
      "desktop_arch": "x64", "desktop_os": "Linux",
      "e2ee_capable": true,
      "latitude": "...", "longitude": "..."
    },
    "presence": {"status": "online", "afk": false, "mobile": false, "custom_status": null},
    "flags": 30,
    "initial_guild_id": "<selected guild id>"
  }
}
```

- `token` (string, at most 16 KiB on the client side, `GatewaySocket.ts` line 215). It is whatever the REST sign-in returned and the client stored.
- `properties`: `os`, `os_version`, `browser`, `browser_version`, `device`, `system_locale`, `locale`, `user_agent`, `build_version`, `desktop_app_version`, `desktop_app_channel`, `desktop_arch`, `desktop_os`, `e2ee_capable`, and `latitude`/`longitude` only when known. The bridge can ignore all of them.
- `presence` present only when the client has a local presence (`...(this.options.presence && {presence})`, line 1173).
- `flags` integer, always sent.
- `initial_guild_id` only when a guild is selected at connect time (line 1175). See section 5: the client treats that guild as already synced after READY.

### READY

Sent as `{"op":0,"t":"READY","s":1,"d":{...}}`. The client sets `s` as its sequence if larger than the last one (`GatewaySocket.ts` lines 891-897).

Top level, from `fluxer_app/src/features/gateway/events/GatewayReady.ts` lines 67-89 and its use at lines 118-205:

| Field | Type | Client required? | Notes |
|---|---|---|---|
| `session_id` | string | yes | stored for RESUME (`GatewaySocket.ts` lines 1038-1042). A new value clears cached messages (`GatewayReady.ts` lines 119-130) |
| `user` | UserPrivate object | yes | `user.id` must equal the user id the client got at sign-in, or the handler throws (`GatewayReady.ts` lines 110-113; again in `ForegroundGatewayDispatchProcessor.ts` lines 89-93) |
| `guilds` | array of guild objects | yes | iterated directly (line 136) |
| `private_channels` | Channel[] | no | DMs |
| `users` | User[] | no | extra users to cache |
| `user_settings` | object | no | if absent, user settings stay unhydrated (`fluxer_app/src/features/user/state/UserSettings.ts` lines 699-716); effect not verified |
| `user_guild_settings` | array | no | |
| `read_states` | array | no | |
| `presences` | PresenceRecord[] | no | |
| `relationships`, `notes`, `pinned_dms`, `favorite_memes`, `rtc_regions`, `webauthn_credentials` | various | no | default to empty |
| `country_code`, `latitude`, `longitude` | string | no | |
| `auth_session_id_hash` | string | no | |
| `stage_channels`, `stage_channels_everyone` | boolean | no | |
| `_timings`, `_timings_gw` | object | no | debug only (`GatewaySocket.ts` lines 1104-1113) |

Guild object (`fluxer_app/src/features/gateway/types/GatewayGuildTypes.ts` lines 13-33). Note the shape: the guild's own fields sit under `properties`, not at the top level.

| Field | Type | Client required? | Notes |
|---|---|---|---|
| `id` | snowflake string | yes | must equal `properties.id` (the store is keyed by `id`, the record built from `properties`; `fluxer_app/src/features/guild/models/Guild.ts` lines 328-345, `fluxer_app/src/features/guild/state/Guilds.ts` lines 51-63) |
| `properties` | `Guild` minus `roles` | yes | see below |
| `channels` | Channel[] | yes | the client adds `guild_id` itself (`GatewayReady.ts` lines 136-140) |
| `roles` | GuildRole[] | yes | reduced directly (`Guild.ts` line 330) |
| `members` | GuildMemberData[] | yes | |
| `emojis` | GuildEmoji[] | yes | `[]` is fine |
| `member_count` | number | yes (type) | |
| `joined_at` | string or null | key in type; code uses `?? undefined` | ISO timestamp of the user's join |
| `online_count`, `presences`, `voice_states`, `stage_instances`, `stage_counts`, `stickers`, `threads` | | no | |
| `unavailable`, `visiting`, `unavailable_hidden`, `degraded` | boolean | no | `unavailable: true` skips the guild |

For `GUILD_CREATE`/`GUILD_SYNC` the client also treats the guild as unavailable unless `channels`, `members`, `roles` and `emojis` are all arrays (`fluxer_app/src/features/guild/events/GuildCreate.ts` lines 33-41).

`properties` uses the TypeScript `Guild` interface (`packages/schema/src/domains/guild/GuildResponseSchemas.ts` lines 339-386). Required there: `id`, `name`, `icon` (string or null), `vanity_url_code` (string or null), `owner_id`, `system_channel_id` (string or null), `features` (string[]). Everything else is optional; the `Guild` model fills missing values with null or defaults (`Guild.ts` lines 87-143). The REST zod `GuildResponse` (lines 201-299) is stricter (for example `splash_card_alignment`, `system_channel_flags`, `afk_timeout`, `badge_ids`, `verification_level`, `nsfw`, `disabled_operations`, `self_assignable_role_sections` are required there). If Task 6's contract test validates READY guilds with `GuildResponse`, the bridge must send the stricter set; the client itself does not need it.

Channel (`packages/schema/src/domains/channel/ChannelSchemas.ts` interface lines 159-185, zod lines 58-118): required `id` and `type` (number). Text channel `type` is `0`, category `4` (`packages/constants/src/ChannelConstants.ts` lines 5-20). Useful optional fields: `name`, `topic`, `position`, `parent_id`, `last_message_id`, `permission_overwrites` (`[{id, type, allow, deny}]`, `allow`/`deny` as decimal strings, lines 13-18), `nsfw`, `rate_limit_per_user`.

Role (`packages/schema/src/domains/guild/GuildRoleSchemas.ts` lines 7-18), all required: `id`, `name`, `color` (int), `position` (int), `permissions` (decimal string of a 64-bit bitfield, parsed with `BigInt`, `fluxer_app/src/features/guild/models/GuildRole.ts` line 33), `hoist`, `mentionable`, `icon` (string or null), `unicode_emoji` (string or null); `hoist_position` optional. The `@everyone` role has the guild id as its id; the client takes base permissions from it (`fluxer_app/src/features/permissions/utils/PermissionUtils.ts` lines 160-172). The guild owner (`properties.owner_id` equal to the user) gets every permission (line 160). Fluxer's default member permissions value is `18577490301013569` (`ChannelConstants.ts` lines 279-296, bits at lines 193-232); the minimum for reading and writing is `VIEW_CHANNEL` 1024, `SEND_MESSAGES` 2048, `READ_MESSAGE_HISTORY` 65536.

Member (`packages/schema/src/domains/guild/GuildMemberSchemas.ts` interface lines 52-65, zod lines 14-38): client-required `user` (UserPartial), `roles` (role id strings, without the `@everyone` id), `joined_at` (ISO datetime). Optional: `nick`, `avatar`, `banner`, `accent_color`, `mute`, `deaf`, `communication_disabled_until`, `profile_flags`, `mention_flags`. The zod schema also requires `mute` and `deaf`.

UserPartial (`packages/schema/src/domains/user/UserResponseSchemas.ts` interface lines 550-561, zod lines 54-74): required `id`, `username`, `discriminator` (string), `global_name` (string or null), `avatar` (string or null), `avatar_color` (int or null), `flags` (int). Optional `bot`, `system`, `mention_flags`.

UserPrivate (`READY.user`, interface lines 563-617, zod from line 78): the interface lists about 40 more required fields, but the client's `User` model reads each one with a `hasKey` guard (`fluxer_app/src/features/user/models/User.ts` lines 201-289), so a UserPartial plus a few fields loads. Recommended additions for a calm UI: `verified: true`, `email: null`, `mfa_enabled: false`, `required_actions: []` (non-empty makes account access fail, `fluxer_app/src/features/auth/state/AccountAccess.ts` lines 95-98), `account_tier: "verified"` (otherwise the tier is derived from traits and identity mode, `User.ts` lines 665-679), `premium_type: null`, `nsfw_allowed: true`, `traits: []`, `acls: []`. Which of these change visible UI is not settled (section 8).

### Minimal READY example

One user, one guild, two text channels, two members (the second member is the other user). Ids are snowflake strings.

```json
{
  "op": 0,
  "t": "READY",
  "s": 1,
  "d": {
    "session_id": "relay-7f3c2a",
    "user": {
      "id": "1000000000000000001",
      "username": "benjamin",
      "discriminator": "0000",
      "global_name": "Benjamin",
      "avatar": null,
      "avatar_color": null,
      "flags": 0,
      "email": null,
      "verified": true,
      "mfa_enabled": false,
      "premium_type": null,
      "required_actions": [],
      "account_tier": "verified",
      "nsfw_allowed": true,
      "acls": [],
      "traits": []
    },
    "guilds": [
      {
        "id": "1100000000000000001",
        "properties": {
          "id": "1100000000000000001",
          "name": "Relay test",
          "icon": null,
          "vanity_url_code": null,
          "owner_id": "1000000000000000001",
          "system_channel_id": null,
          "features": []
        },
        "channels": [
          {"id": "1200000000000000001", "type": 0, "name": "general", "position": 0, "parent_id": null, "topic": null, "last_message_id": null, "permission_overwrites": []},
          {"id": "1200000000000000002", "type": 0, "name": "random", "position": 1, "parent_id": null, "topic": null, "last_message_id": null, "permission_overwrites": []}
        ],
        "roles": [
          {"id": "1100000000000000001", "name": "@everyone", "color": 0, "position": 0, "permissions": "18577490301013569", "hoist": false, "mentionable": false, "icon": null, "unicode_emoji": null}
        ],
        "members": [
          {"user": {"id": "1000000000000000001", "username": "benjamin", "discriminator": "0000", "global_name": "Benjamin", "avatar": null, "avatar_color": null, "flags": 0}, "roles": [], "joined_at": "2026-12-01T10:00:00.000Z", "nick": null, "mute": false, "deaf": false},
          {"user": {"id": "1000000000000000002", "username": "alice", "discriminator": "0000", "global_name": "Alice", "avatar": null, "avatar_color": null, "flags": 0}, "roles": [], "joined_at": "2026-12-02T10:00:00.000Z", "nick": null, "mute": false, "deaf": false}
        ],
        "emojis": [],
        "member_count": 2,
        "online_count": 1,
        "joined_at": "2026-12-01T10:00:00.000Z"
      }
    ],
    "private_channels": [],
    "presences": [],
    "read_states": [],
    "user_guild_settings": []
  }
}
```

## 4. Heartbeat, resume and close codes

### Heartbeat

- The first heartbeat goes out after 0.8 of the interval plus up to 5 % jitter (at most 1.5 s), and so does each next one (`GatewaySocket.ts` lines 1198-1230).
- Payload `{"op":1,"d":<last seq>}` (lines 1261-1264). The server answers `{"op":11}`.
- No ACK within 15 s: the client closes with 4000 and reconnects, resuming (lines 1283-1306). If a heartbeat is due while the previous is unacked, it waits up to the same 15 s first (lines 1240-1260).
- Server op 1 makes the client heartbeat at once (lines 1004-1007).
- The server does not need to enforce a heartbeat timeout for stage 1.

### Resume

- The client keeps `session_id` from READY and the highest `s` seen (lines 891-897, 1042). After a drop it reconnects and sends RESUME if it has a session id and saw gateway activity within the last 180 s (lines 1424-1432, `ResumeWindow` at line 49):

```json
{"op": 6, "d": {"token": "<token>", "session_id": "relay-7f3c2a", "seq": 42}}
```

- Success: the server replays dispatches after `seq` (with their original `s`), then sends dispatch `RESUMED` (`d` may be `{}`; the client reads nothing from it besides optional `_timings`). The client then re-sends its presence (lines 1062-1072).
- No RESUMED within 15 s: client clears the session and reconnects fresh (lines 1476-1486).
- Simplest server: never resume. Answer RESUME with `{"op":9,"d":false}`. While a resume is pending the client then sends IDENTIFY on the same socket after a random 0 to 1 s delay (lines 1132-1163). The bridge then sends a fresh READY with a new `session_id`; the client clears its message cache on a changed `session_id` (`GatewayReady.ts` lines 119-129) and reloads history over REST.
- `{"op":9,"d":true}` outside a pending resume: the client waits 2.5 to 3.5 s, closes 4000 and reconnects (resuming). `d:false` outside a pending resume: same, but with a fresh IDENTIFY.

### Close codes and what the client does

Codes from `packages/constants/src/GatewayConstants.ts` lines 36-49. Behaviour from `GatewaySocket.ts` lines 957-991 and `PooledGatewayConnection.ts` lines 518-526 and 971-1011.

| Code | Name | Client behaviour |
|---|---|---|
| 4004 | AUTHENTICATION_FAILED | Fatal. Socket goes to Disconnected with no reconnect; the client resets client state and logs the account out |
| 4007 | INVALID_SEQ | Reconnect fresh: session cleared, then reconnect with backoff and IDENTIFY |
| 4009 | SESSION_TIMEOUT | Reconnect fresh, same as 4007 |
| any code while a RESUME is pending | | Reconnect fresh |
| every other code, including 1000, 1001, 1006, 4000, 4001, 4002, 4003, 4005, 4008, 4010, 4011, 4012 | | Resumable: reconnect with backoff and send RESUME if within the 180 s window |

There is no other fatal code. In particular 4012 (bad API version) and 4003 (not authenticated) only cause reconnect loops. For "Relay lost the server connection" the plan's resumable choice is 4000 `UNKNOWN_ERROR`.

Backoff (lines 1336-1408): immediate reconnects are spread over 0 to 2 s; otherwise the delay is random between 0.5 s and a ceiling that doubles from 1 s up to 10 s (3 s while the client shows a restored view, 60 s after dispatch handler failures).

Two client-side failures matter for a bridge:

- A frame that is not valid JSON, or lacks a numeric `op`, is fatal: the client closes with 4002, logs out and shows a crash screen (`GatewaySocket.ts` lines 899-908, `PooledGatewayConnection.ts` lines 946-960). Only zstd decode errors are recovered (section 1).
- A dispatch handler that throws (for example a READY whose `user.id` does not match, or a field the client reads unguarded is missing) makes the client clear its session and close with 4000, then IDENTIFY again (`fluxer_app/src/features/gateway/transport/ForegroundGatewayDispatchProcessor.ts` lines 43-73, `GatewaySocket.ts` lines 1092-1102). The same bad READY then loops, with the backoff ceiling raised to 60 s.

Rate limiting: a dispatch `RATE_LIMITED` with `d` = `{"opcode": 2, "retry_after": <seconds>}` delays the next connect (`GatewaySocket.ts` lines 62-71, 1054-1061). Not needed for stage 1.

## 5. Guild subscriptions and the member list

All subscription traffic is op 14 `LAZY_REQUEST` with `d` = `{"subscriptions": {<guild_id>: {...}}}`. Per-guild fields (`fluxer_app/src/features/gateway/transport/GatewaySubscriptionLedger.ts` lines 3-16): `active`, `member_list_channels` (`{channel_id: [[start, end], ...]}`), `member_list_ops`, `typing`, `members` (user ids for presence), `sync`, `sync_nonce`, `threads`, `thread_member_lists`, `focused_channel_id`, `stage_audience`, `stage_watch`. Empty arrays or `null` release a subscription (lines 20-28, 78-103). The client clears its own ledger on every READY (`GatewaySocket.ts` line 1044).

### Guild sync

When a guild is opened the client sends (`fluxer_app/src/features/gateway/transport/GatewayGuildSubscriptionSynchronizer.ts` lines 58-83):

```json
{"op":14,"d":{"subscriptions":{"1100000000000000001":{"active":true,"sync":true,"sync_nonce":123456}}}}
```

It expects a dispatch `GUILD_SYNC` whose `d` has the same shape as a READY guild (section 3). The handler only uses `d.id` to mark the guild synced and then runs the GUILD_CREATE path (`fluxer_app/src/features/guild/events/GuildSync.ts` lines 7-11); the nonce is not checked anywhere in the code read. With no answer the client retries after 10 s, doubling up to 60 s, as long as that guild stays selected (`GatewayGuildSubscriptionSynchronizer.ts` lines 9-10, 35-37, 85-97). The guild named in IDENTIFY's `initial_guild_id` is marked synced on READY and gets no sync request (`PooledGatewayConnection.ts` lines 924-929, synchronizer lines 141-147). `GUILD_CREATE` for the selected guild also triggers `{active:true, sync:true}` (`GuildCreate.ts` lines 92-102).

Minimum for stage 1: answer `sync: true` with `GUILD_SYNC` carrying the full guild (cheap, and stops the retry warnings), or ignore it and accept a warning every 10 to 60 s.

### Member list

The member sidebar subscribes per channel (`fluxer_app/src/features/member/state/MemberSidebar.ts` lines 1526-1540):

```json
{"op":14,"d":{"subscriptions":{"1100000000000000001":{"active":true,"sync":true,"member_list_channels":{"1200000000000000001":[[0,99]]},"member_list_ops":1}}}}
```

`member_list_ops` is `MEMBER_LIST_OPS_PROTOCOL` = 1 (`fluxer_app/src/features/member/utils/MemberListOrdered.ts` line 5). Ranges are at most 100 rows wide (`GatewayConstants.ts` lines 25-29).

The rows only come from a dispatch `GUILD_MEMBER_LIST_UPDATE`; the READY member array does not fill the sidebar on its own (the sidebar can also show rows saved from a previous run, `MemberSidebar.ts` lines 448-480, which a first run does not have). The simplest accepted form is the unversioned SYNC (`fluxer_app/src/features/guild/events/GuildMemberListUpdate.ts` lines 9-51, 68-124):

```json
{
  "op": 0, "t": "GUILD_MEMBER_LIST_UPDATE", "s": 2,
  "d": {
    "guild_id": "1100000000000000001",
    "id": "everyone",
    "channel_id": "1200000000000000001",
    "member_count": 2,
    "online_count": 1,
    "groups": [{"id": "online", "count": 1}, {"id": "offline", "count": 1}],
    "ops": [
      {"op": "SYNC", "range": [0, 99], "items": [
        {"group": {"id": "online", "count": 1}},
        {"member": {"user": {"id": "1000000000000000001", "username": "benjamin", "discriminator": "0000", "global_name": "Benjamin", "avatar": null, "avatar_color": null, "flags": 0}, "roles": [], "joined_at": "2026-12-01T10:00:00.000Z", "presence": {"status": "online"}}},
        {"group": {"id": "offline", "count": 1}},
        {"member": {"user": {"id": "1000000000000000002", "username": "alice", "discriminator": "0000", "global_name": "Alice", "avatar": null, "avatar_color": null, "flags": 0}, "roles": [], "joined_at": "2026-12-02T10:00:00.000Z", "presence": {"status": "offline"}}}
      ]}
    ]
  }
}
```

Rules taken from the code:

- `guild_id`, `id` and an array `ops` are required or the update is dropped (`GuildMemberListUpdate.ts` line 78). Leave out `version`; its presence switches to the ordered protocol (lines 81-98), which is not documented here.
- `channel_id` should be the channel the client subscribed with. The update is dropped unless the resolved channel equals the active subscription's channel (`MemberSidebar.ts` lines 1303-1349). Without `channel_id` the client maps `id` through ids it learned before, which a first update does not have.
- Only `op: "SYNC"` with `range` = `[start, end]`, `0 <= start <= end`, `end - start <= 99`, is used (`GuildMemberListUpdate.ts` lines 53-66, 100-110).
- Each group takes one header row followed by `count` member rows; groups and group items with `count` 0 are skipped (`MemberSidebar.ts` lines 1376-1412). Group ids `online` and `offline` are what the code special-cases (`MemberSidebar.ts` line 1218); a hoisted role uses its role id. The list id `everyone` is what the client itself uses for a channel every member can see (`fluxer_app/src/features/member/utils/MemberListIdentity.ts` line 20, applied at `MemberSidebar.ts` lines 1920-1926).
- Each member item is a GuildMemberData with `user.id`, plus optional `presence: {status, custom_status?, mobile?}`; `status` is `online`, `idle`, `dnd` or anything else for offline (`MemberSidebar.ts` lines 1442-1462).

The minimum for a member list to show is therefore: answer each `member_list_channels` subscription for a channel with one `GUILD_MEMBER_LIST_UPDATE` SYNC covering the requested range, with `channel_id` set.

### Presence and typing

- Presence subscriptions arrive as `{<guild_id>: {members: [user ids]}}` (`fluxer_app/src/features/presence/state/MemberPresenceSubscription.ts` around lines 98-112). The answer is dispatch `PRESENCE_UPDATE` with a PresenceRecord: `{guild_id?, user: UserPartial (at least id), status?, afk?, mobile?, custom_status?}` (`fluxer_app/src/features/gateway/types/GatewayPresenceTypes.ts` lines 6-13, `fluxer_app/src/features/presence/events/PresenceUpdate.ts` lines 7-9).
- No client code sends `typing: true` (searched); typing is pushed by the server for the open guild. Dispatch `TYPING_START` is `{channel_id, user_id, timestamp (number), guild_id?, member?}` (`fluxer_app/src/features/messaging/events/TypingStart.ts` lines 8-21). Neither is needed for stage 1.

## 6. Dispatch events for stage 1

Guilds and channels can all come in READY. `GUILD_CREATE` (same shape as a READY guild, `GuildCreate.ts` lines 43-103) is only needed when a guild appears after READY; `CHANNEL_CREATE` likewise for a new channel.

### MESSAGE_CREATE

Handler: `fluxer_app/src/features/messaging/events/MessageCreate.ts` lines 18-49. Shape: the `Message` interface in `packages/schema/src/domains/message/MessageResponseSchemas.ts` lines 340-374 (the REST zod base is lines 123-166).

| Field | Type | Required |
|---|---|---|
| `id` | snowflake string | yes |
| `channel_id` | snowflake string | yes (read unguarded) |
| `author` | UserPartial | yes (`author.id` read unguarded, line 38) |
| `type` | int, `0` = default (`ChannelConstants.ts` lines 63-64) | yes |
| `flags` | int | yes |
| `content` | string | yes |
| `timestamp` | ISO datetime | yes |
| `pinned`, `tts`, `mention_everyone` | boolean | yes |
| `mentions` | array of UserPartial (each may carry `member`) | yes |
| `mention_roles` | string[] | yes |
| `guild_id` | snowflake string | gateway only, needed for guild messages |
| `member` | GuildMemberData without `user` | no; used to fill the member cache |
| `edited_timestamp` | ISO datetime or null | no |
| `nonce` | string | no; echo the client's nonce so the pending message is replaced |
| `embeds`, `attachments`, `reactions`, `stickers`, `mention_channels`, `users`, `message_reference`, `referenced_message`, `message_snapshots`, `poll`, `call`, `thread`, `webhook_id` | | no |

Example:

```json
{"op":0,"t":"MESSAGE_CREATE","s":3,"d":{
  "id":"1300000000000000001","channel_id":"1200000000000000001","guild_id":"1100000000000000001",
  "author":{"id":"1000000000000000002","username":"alice","discriminator":"0000","global_name":"Alice","avatar":null,"avatar_color":null,"flags":0},
  "member":{"roles":[],"joined_at":"2026-12-02T10:00:00.000Z","nick":null,"mute":false,"deaf":false},
  "type":0,"flags":0,"content":"hello","timestamp":"2026-12-11T12:00:00.000Z","edited_timestamp":null,
  "pinned":false,"tts":false,"mention_everyone":false,"mentions":[],"mention_roles":[],
  "attachments":[],"embeds":[]
}}
```

The full list of dispatch names the client handles is in `fluxer_app/src/features/gateway/events/EventRouter.ts` lines 118-212. Unknown names are ignored. `SESSIONS_REPLACE` is accepted and ignored.

## 7. The discovery document

### Schema (`WellKnownFluxerResponse`)

`packages/schema/src/domains/instance/InstanceSchemas.ts` lines 545-593. "Zod" below is that schema; "client" is what the client's own parser (`packages/instance_bootstrap/src/Discovery.ts`) and runtime projection (`packages/instance_bootstrap/src/ClientRuntimeDiscovery.ts`) demand. The client never runs the zod schema on discovery; it uses the hand-written parser.

| Field | Zod | Client | Source |
|---|---|---|---|
| `codename` | optional string | if present must be `"tungsten"` or the client refuses the instance (`InstanceRequiresNewerClientError`) | `Discovery.ts` lines 522-534, `packages/instance_bootstrap/src/Types.ts` line 44 |
| `api_code_version` | int | required, integer >= 1 (`API_CODE_VERSION` = 1) | `ClientRuntimeDiscovery.ts` line 78, `fluxer_app/src/features/app/state/RuntimeConfig.ts` lines 774-783, `packages/constants/src/AppConstants.ts` line 3 |
| `version` | optional string | ignored | |
| `endpoints` | object, lines 218-238 | `api` and `gateway` checked at parse; `api_client`, `api_public`, `media`, `static_cdn`, `marketing`, `admin`, `invite`, `gift`, `webapp` required at projection; `api_transport`, `upload_relay`, `docs` optional | `Discovery.ts` lines 536-565, `ClientRuntimeDiscovery.ts` lines 100-121 |
| `captcha` | `{provider: "none" or "altcha"}` | not read by the client parser | lines 241-245 |
| `features` | object, lines 264-332 | `voice_enabled`, `stripe_enabled`, `self_hosted`, `presigned_attachment_uploads`, `emails_enabled` required booleans; others optional | `Discovery.ts` lines 567-621, `ClientRuntimeDiscovery.ts` lines 129-144 |
| `gif` | `{provider, display_name, attribution_required}` | required, non-empty strings | `Discovery.ts` lines 623-635 |
| `sso` | object (`packages/schema/src/domains/auth/AuthSchemas.ts` lines 177-193) plus optional `available` | optional (null if `enabled`, `enforced` or an http(s) `redirect_uri` is missing) | `Discovery.ts` lines 637-665 |
| `registration` | `{mode, admin_registration_urls_enabled}` | required | `Discovery.ts` lines 667-678 |
| `community` | lines 368-392 | required: `single_community`, `direct_messages_disabled` booleans | `Discovery.ts` lines 680-698 |
| `services` | lines 404-413 | required: `gif_enabled`, `youtube_enabled`, `bluesky_enabled`; `connection_providers` defaults to `[]` | `Discovery.ts` lines 769-801 |
| `limits` | `{version: 2, traitDefinitions, rules, defaultsHash}` (lines 35-53) | required; with `rules: []` and `version: 2`, `defaultsHash` must be a non-empty string; empty rules resolve to built-in defaults | `Discovery.ts` lines 803-857, `packages/limits/src/LimitResolver.ts` lines 13-26 |
| `push` | lines 419-434 | `public_vapid_key` key must be present (null allowed) | `Discovery.ts` lines 891-915, `ClientRuntimeDiscovery.ts` lines 146-151 |
| `app_public` | `{branding, setup, legal, registration}` | required, see below | `ClientRuntimeDiscovery.ts` lines 153-197 |
| `age_policy` | `{geos: []}` | optional | `Discovery.ts` lines 1026-1053 |
| `notice`, `domain_migration`, `guild_badges`, `guild_badges_partial`, `custom_badges_version`, `built_in_guild_badge_images`, `hidden_built_in_guild_badges`, `voice_origins` | optional | optional | |

`app_public` details:

- `branding` (zod lines 55-130). Client requires these keys to be present (value may be null): `product_name` (non-empty string), `icon_url`, `symbol_url`, `logo_url`, `wordmark_url`, `favicon_url`, `theme_color`. Every `*_url` value must be an absolute http(s) URL or it becomes null (`Discovery.ts` lines 89-104, 930-970, 1182-1198). Zod additionally requires `favicon_dark_url`, `status_page_url`, `status_page_instatus`, `status_page_incident_history_url`, `premium_product_name`, `premium_info_url`, `sign_in_backdrop_url`, `premium_page_color`, the four `premium_showcase_*_url`, `custom_css`, `upload_limit_message`, `trusted_domains`.
- `setup` (lines 154-190): client requires `configured` (boolean) and `admin_url` (http(s) URL or null). Set `configured: true`; otherwise a browser build without `window.electron` shows the self-hosted setup screen (`RuntimeConfig.ts` lines 891-899).
- `legal` (lines 193-202): client requires `terms_url` and `privacy_url` keys (null allowed); `guidelines_url` optional in the client, required in zod.
- `registration` (lines 204-208): `collect_date_of_birth` boolean, required.

Branding fields: everything under `app_public.branding` (name `product_name`; images `icon_url`, `symbol_url`, `logo_url`, `wordmark_url`, `favicon_url`, `favicon_dark_url`, `sign_in_backdrop_url`; colour `theme_color`; `custom_css`). Endpoint fields: everything under `endpoints`, plus `sso.redirect_uri`, `setup.admin_url`, the legal URLs and `push.external_relay_url`.

### Accepted URL forms

`packages/instance_bootstrap/src/EndpointNormalization.ts` lines 19-44 and `packages/instance_bootstrap/src/NetworkOrigin.ts` lines 12-20 and 90-133:

- `endpoints.gateway`: `ws:` or `wss:` only, path allowed, no query or fragment, no user info, port not 0.
- `endpoints.api` and the other service endpoints are parsed with the SERVICE rule: `http:` or `https:` only, path allowed, relative paths rejected.
- `endpoints.webapp`: `http:` or `https:`, origin only (no path).
- A scheme-less value gets `https://` prepended (`NetworkOrigin.ts` lines 78-88).
- A custom scheme such as `relay-app://api` is rejected. `parseEndpoints` then throws `endpoints.api is missing or not an absolute http(s) endpoint` and the instance cannot load (`Discovery.ts` lines 541-544). The plan's Task 4 test value `relay-app://api` will not work as written.
- The browser path also requires `endpoints.api` and `endpoints.api_client` to have the same origin as the URL the discovery document was fetched from (`Discovery.ts` lines 434-447), and discovery is fetched from `<origin>/.well-known/fluxer`, then `<origin><path>/.well-known/fluxer`, then `<origin>/api/.well-known/fluxer` (lines 262-281). The response must be HTTP 200 with a JSON content type (lines 351-356), at most 1 MiB, within 15 s (lines 50-54).

### How the client finds its instance

- Browser build (no `window.electron`): the instance is the page's own origin, which must be `http:` or `https:` (`fluxer_app/src/features/auth/flow/AuthRuntimeTargetBoundary.tsx` lines 152-173). A page served from a custom scheme fails here with `InvalidAuthDocumentLocationError`.
- Any page where `window.electron !== undefined` counts as desktop (`fluxer_app/src/features/ui/utils/ElectronRuntime.ts` lines 5-14). The sign-in flow then calls `window.electron.desktopRuntimeConfig.initialInput()` and throws `DesktopAuthRuntimeUnavailableError` if `desktopRuntimeConfig` is missing (`AuthRuntimeTargetBoundary.tsx` lines 175-187). The input is then resolved through `InstanceSnapshotStore.resolve`.
- Only on a `fluxer-app://app` page does discovery go through the desktop IPC: `desktopRuntimeConfig.resolve({input, requestId})` returns a `DesktopRuntimePlan` `{instanceKey, apiEndpoint, remoteApiEndpoint, document}` and the client parses `document` with the same parser, without the same-origin check (`fluxer_app/src/features/app/state/InstanceSnapshotStore.ts` lines 218-228, 525-600; `packages/desktop_ipc/src/LocalAppRuntimeContract.ts` lines 17-22, 86-96). The client then runs a prepare/commit/finalize transaction over the same API (`fluxer_app/src/features/app/state/DesktopRuntimeTransaction.ts` lines 51-140) and sends REST calls to `fluxer-app://app/api/<url-encoded instance key>` (`DesktopLocalAppRuntime.ts` lines 38-41), where the instance key is the normalised http(s) `endpoints.api` (`InstanceSnapshotStore.ts` lines 51-66). On any other page (for example `relay-app://...`) a present `window.electron` still forces the desktop sign-in path but discovery uses plain `fetch` and the gateway uses a browser WebSocket.

What this means for the plan (Task 2, 4 and 5), as far as the code shows:

1. A shim that only sets `window.electron = {nativeGatewayTransport, platform: "win32"}` on a non-`fluxer-app://app` page breaks sign-in (no `desktopRuntimeConfig`) and the native transport is never used (`GatewayWireTransport.ts` lines 763-764).
2. Workable option A: serve the client, the discovery document, the REST API and the WebSocket from one loopback http origin (for example `http://127.0.0.1:<port>`), no `window.electron`. Endpoints: `api`/`api_client`/`api_public` = `http://127.0.0.1:<port>/api`, `gateway` = `ws://127.0.0.1:<port>/gateway`. No Fluxer patch needed, but the port is reachable by other local processes, so it needs its own guard (for example a per-launch secret in the token).
3. Workable option B, untested: serve the client from the exact origin `fluxer-app://app`, and implement `window.electron.desktopRuntimeConfig` (all nine methods) and `window.electron.nativeGatewayTransport`. The discovery document can then name a placeholder https host that is never contacted, REST goes through the `fluxer-app://app/api/...` scheme handler and the gateway through the shim. The rest of the desktop `ElectronAPI` surface the client touches once `window.electron` exists is not mapped here (section 8).

### Minimal discovery document for a single-user local bridge (option A)

Satisfies both the zod schema and the client parser, as far as reading the code shows. Replace the origin as needed.

```json
{
  "codename": "tungsten",
  "api_code_version": 1,
  "version": "relay",
  "endpoints": {
    "api": "http://127.0.0.1:47800/api",
    "api_client": "http://127.0.0.1:47800/api",
    "api_public": "http://127.0.0.1:47800/api",
    "gateway": "ws://127.0.0.1:47800/gateway",
    "media": "http://127.0.0.1:47800/media",
    "static_cdn": "http://127.0.0.1:47800/static",
    "marketing": "http://127.0.0.1:47800",
    "admin": "http://127.0.0.1:47800/admin",
    "invite": "http://127.0.0.1:47800/invite",
    "gift": "http://127.0.0.1:47800/gift",
    "webapp": "http://127.0.0.1:47800"
  },
  "captcha": {"provider": "none"},
  "features": {
    "voice_enabled": false,
    "stripe_enabled": false,
    "premium_enabled": false,
    "stripe_serviceable": false,
    "self_hosted": true,
    "presigned_attachment_uploads": false,
    "proxy_attachments_through_api": false,
    "emails_enabled": false,
    "phone_verification_enabled": false,
    "discovery_enabled": false,
    "desktop_modules_enabled": false,
    "account_identity": "username",
    "tag_style": "none",
    "identifier_first": false,
    "instant_accounts": false,
    "email_codes": false,
    "date_of_birth_step": false,
    "instant_account_availability": "registration_closed",
    "email_delivery_state": "off_username_mode",
    "verification_basis": "local_credential"
  },
  "gif": {"provider": "none", "display_name": "None", "attribution_required": false},
  "sso": {
    "enabled": false,
    "enforced": false,
    "username_from_provider": false,
    "display_name": null,
    "button_label": null,
    "redirect_uri": "http://127.0.0.1:47800/sso/callback",
    "available": false
  },
  "registration": {"mode": "closed", "admin_registration_urls_enabled": false},
  "community": {
    "single_community": false,
    "single_community_guild_id": null,
    "direct_messages_disabled": true,
    "friends_disabled": true,
    "personal_notes_enabled": false,
    "guild_create_access": false
  },
  "services": {"gif_enabled": false, "youtube_enabled": false, "bluesky_enabled": false, "connection_providers": []},
  "limits": {"version": 2, "traitDefinitions": [], "rules": [], "defaultsHash": "relay"},
  "push": {"public_vapid_key": null},
  "app_public": {
    "branding": {
      "product_name": "Relay",
      "icon_url": null,
      "symbol_url": null,
      "logo_url": null,
      "wordmark_url": null,
      "favicon_url": null,
      "favicon_dark_url": null,
      "theme_color": null,
      "status_page_url": null,
      "status_page_instatus": false,
      "status_page_incident_history_url": null,
      "premium_product_name": "Premium",
      "premium_info_url": null,
      "sign_in_backdrop_url": null,
      "premium_page_color": null,
      "premium_showcase_expressions_url": null,
      "premium_showcase_profile_url": null,
      "premium_showcase_stream_url": null,
      "premium_showcase_upload_url": null,
      "custom_css": null,
      "upload_limit_message": null,
      "trusted_domains": []
    },
    "setup": {"configured": true, "admin_url": null},
    "legal": {"terms_url": null, "privacy_url": null, "guidelines_url": null},
    "registration": {"collect_date_of_birth": false}
  },
  "age_policy": {"geos": []}
}
```

Notes on the choices: `discovery_enabled` must be sent as `false` because missing means true (`InstanceSchemas.ts` lines 282-285). `gif.provider` must be a non-empty string even with GIFs off (`Discovery.ts` lines 628-633). `direct_messages_disabled` and `friends_disabled` hide DM and friend UI that Relay has no counterpart for in stage 1; whether that hides enough is not verified. `account_identity: "username"` with `tag_style: "none"` matches a single local account; Relay may prefer email-style sign-in, which changes the sign-in screen. The `instant_account_availability`, `email_delivery_state` and `verification_basis` values are zod-valid; whether `off_username_mode` must accompany `account_identity: "username"` was not checked.

## 8. Unknowns that need a running client to settle

1. Whether the client works with server text frames while it sends zstd binary frames (the code says yes; not run), and whether the "send one bad binary frame" fallback to `compress=none` behaves as read.
2. Which `ElectronAPI` members a `fluxer-app://app` document touches beyond `desktopRuntimeConfig` and `nativeGatewayTransport` once `window.electron` exists (option B). `fluxer_app/src/types/electron.d.ts` was not read.
3. Whether a sparse `READY.user` (no `user_settings`, few UserPrivate fields) leaves the UI in a waiting or nagging state: unhydrated user settings, account-tier banners, "verify email" or premium nags.
4. Whether `GUILD_SYNC` is needed in practice for the guild in `initial_guild_id`, and whether ignoring sync requests for other guilds has visible effects beyond log warnings.
5. Whether the member sidebar shows anything from READY members alone for a small guild before `GUILD_MEMBER_LIST_UPDATE`, and whether the `everyone` list id and `online`/`offline` group ids render with correct headers.
6. What the client does after READY over REST (read states, settings, experiments, premium state, badges: `fluxer_app/src/features/gateway/events/AccountReadyWork.ts` lines 12-54 loads several of these) and which 404s break screens versus only log.
7. The preboot network handoff (`fluxer_app/src/features/platform/state/PrebootNetworkHandoff.ts` lines 84-96) may open a gateway socket or fetch discovery before the app boots; how it interacts with the bridge was not traced.
8. Whether READY's guild `properties` needs any of the stricter REST `GuildResponse` fields for screens such as guild settings, beyond what the `Guild` model defaults.
9. The plan's contract test (Task 6, Step 4) checks objects against zod schemas in `packages/schema`. There is no zod schema for the READY payload or the READY guild wrapper; only the inner objects (`GuildResponse`, `ChannelResponse`, `GuildMemberResponse`, `GuildRoleResponse`, `UserPartialResponse`, `MessageResponseSchema`) have schemas, and the zod versions are stricter than what the client needs.
