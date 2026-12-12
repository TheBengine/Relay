# Live Relay calls in Discord: design

Date: 11 December 2026. Status: approved by Benjamin on 11 December 2026
and built (see `docs/superpowers/plans/2026-12-11-discord-live-calls.md`).

## Differences in the build

- The link is built by the server from a server address the admin confirms
  in the settings (prefilled from the current connection when it is public),
  not from a template made by the client. It is a version 1 invitation; the
  version 6 channel target arrives with the guest join work.
- The webhook URL is a private file under the data folder on every platform,
  not the Windows credential store.
- A room that stops being public ends the announcement at once, without the
  60 second grace period.

## Intent and why

Benjamin's friends are still on Discord. When a call is running in Relay they
cannot see it, and getting from Discord into Relay takes several manual steps.
His note asks for two things: "Discord status: call live (in channel)" and
"link to Relay in the channel (with a bot?)".

The outcome he wants: someone looking at the Discord server sees that a Relay
call is live right now and can click once to get into it.

On 11 December he chose "both": improve the Discord bot Relay already has, and
add a webhook as the easy way to set it up.

## What exists today (main a984783)

Relay's server has had an opt-in Discord bot since October 2026.

- `crates/relay-server/src/discord_bridge.rs`: gateway connection with no
  intents, one guild command `/relay` with an ephemeral reply, settings stored
  under the metadata key `discord-bridge-v1`.
- `crates/relay-server/src/discord_channel_status.rs`: one bot message in one
  Discord text channel. It is created once, edited at most every 15 seconds,
  and deleted on opt-out or shutdown. A stored record with a nonce prevents
  duplicates after a crash ("uncertain" and "missing" states with manual
  recovery).
- `crates/relay-server/src/discord_host.rs`: the bot token. Windows credential
  store on a Windows host, or the environment variable
  `RELAY_DISCORD_BOT_TOKEN` (the only way on a Linux host). It can only be
  written through the loopback host API.
- `crates/relay-protocol/src/discord.rs`: `DiscordBridgeSettings` (with
  `deny_unknown_fields`) and `DiscordBridgeView`.
- `crates/relay-client/src/discord_ui.rs`: the settings screen in the egui UI.
- Capabilities: `discord-command-v1`, `discord-host-credentials-v1`,
  `discord-channel-status-v1`.

The text is `Relay · <label> / N people in the call / How to join / <free text>`.
It covers one public voice room without channel rules. By design it shares no
names, no invitation and no server address, suppresses embeds, escapes markdown
(so pasted links do not work), and stays in place at "0 people".

## Goals

1. The Discord message exists only while a call is live, and says so.
2. The message carries a link that opens Relay and joins the server, landing in
   the call's voice channel once the invite flow supports a channel target.
3. A webhook can carry the same message, set up by pasting one URL, with no
   Discord application and no bot token.
4. The bot can optionally set the status line of a Discord voice channel.
5. Everything stays off until a server admin turns it on, per server.

## Non-goals

- Personal Discord profile status (Rich Presence). Not chosen. Discord's RPC
  documentation limits `SET_ACTIVITY` to approved apps or 50 testers.
- More than one shared Relay room. The settings keep one room in this version.
- Sharing who is in the call. Only the count leaves Relay.
- Reading anything from Discord (messages, members, presence).
- Joining from Discord without the Relay app.

## Anti-goals

- A link that still works long after the call ended, sitting in Discord.
- A link that marks the joiner's device as Verified. A public link must never
  carry the invitation proof fields (`iid`, `hd`, `hf`, `vk`).
- Publishing a lasting secret. A link that needs a Tailscale share (`access`)
  or the iroh admission token (`it`) is refused for publishing. The iroh token
  is host-wide and long-lived (`iroh-helper/src/token.rs`), and rotating it
  cuts off every friend. The link therefore needs a server address that is
  reachable from the internet. Other hosts get the live message without a
  link, and the settings screen says why. (The iroh route is disabled in the
  current Windows release anyway.)
- Manual repair after every call. Live mode must recover by itself.
- Old clients breaking on the Discord settings page after a server update.
- Pings. The message never mentions anyone and is sent silently.

## Constraints

- Discord, checked against the documentation on 11 December 2026:
  - Link buttons need an http or https URL of at most 512 characters.
  - Ordinary webhooks can create (`?wait=true` returns the message), edit and
    delete their own messages. With `?with_components=true` they may send
    non-interactive components. Whether a link button counts was not confirmed
    word for word, so the webhook uses a masked markdown link in the text.
  - `PUT /channels/{id}/voice-status` sets a voice channel status of up to 500
    characters. It needs Set Voice Channel Status, and Manage Channels when the
    bot is not connected to that channel. serenity 0.12.5 has no method for it.
- Relay invitations are built by the client (route choice, versions 1 to 5,
  iroh token, authority pin). The server stores only the hash of the code, with
  at most 1000 uses and 30 days.
- `relay-server` builds and tests on Linux. `relay-client` compiles only on
  Windows, so the settings screen needs a Windows build.
- The UI is moving to the Fluxer TypeScript client. There the Discord settings
  are a Rust-described panel named `discord`, owned by the thread "Build new UI
  for Relay-only features". The egui screen is the one that ships today.
- The repository is not rustfmt-clean. Never run `cargo fmt` on a whole crate.

## Approaches considered

1. **Improve the bot.** Least new code, supports a real button, `/relay` and
   the voice channel status. Setup stays heavy: Discord application, token and
   IDs.
2. **Webhook.** Setup is one pasted URL. No button guarantee, no `/relay`, no
   voice channel status.
3. **Both** (chosen by Benjamin). One shared message model with two carriers.
   The admin picks one carrier per server. Most work, but the easy path and the
   full path share everything except the transport.
4. **Personal Discord status.** Per user instead of per server, and limited by
   Discord for unapproved apps. Dropped.

## Design

### Message

Live means at least one person counted by today's rules (alive voice session,
valid login session, join access) in the shared room.

- First person joins: a new message is posted, silent and without embeds:

  ```
  🔴 Live now on Relay · <label>
  3 people in the call
  [Join in Relay]            (button with the bot, masked link with the webhook)
  <optional join text>
  ```

- The count changes: the message is edited, at most every 15 seconds as today.
- The room is empty for 60 seconds: the message is deleted. A rejoin inside
  the 60 seconds keeps the same message.
- `/relay` answers with the live line and the count while live, and "No call
  right now" plus the join text otherwise. It never carries the link: the
  command reaches every member of the Discord server, which is wider than the
  one channel the admin chose.
- The fixed words exist in English and Danish. The admin picks the language.
  This is my call, not something Benjamin asked for.

### Link

- In the Discord settings the admin presses "Create the link for Discord". The
  client builds a normal browser invitation
  (`https://thebengine.github.io/Relay/#...`) through the existing route choice,
  without proof fields, without `access` and without `it`, and sends it to
  the server as the link template.
- The thread "Let people join Relay without setup" (branch
  `claude/project-thread-wiilrk`, spec
  `docs/superpowers/specs/2026-12-11-guest-join-design.md`) adds invitation
  version 6 with an optional target channel:
  `v=6&server=<url>&server_id=<uuid>&ch=<channel id>&invite=<code>`, about 250
  to 300 characters in its minimal form. Once that is merged the template is a
  v6 link with `ch` set to the shared room. Until then the template is a
  current-version link without a channel target, and the rest works unchanged.
  The server's validator is written for versions 1 and 4 now and gains 6 and
  `ch` in the same change that makes the client emit them.
  That thread does not touch invite creation or lifetime; this work owns the
  server-made code. `/api/health` will report `guest_join`, which the settings
  screen uses to say whether the link works without an account.
- The server validates the template: exact page origin, known fields only, no
  proof fields, no `access`, no `it`, bounded length.
- When a call goes live the server creates a fresh invite code (default 25
  uses) and puts it in the template. The code's life follows the call, never
  the Discord message: it is created with a two-hour expiry in the database,
  the expiry is pushed forward while the call is still live, and it is set to
  30 minutes from now when the call ends, so someone who clicked and is still
  installing can finish. After a crash or a Discord failure the code runs out
  by itself within two hours.
- No template, or the link switch is off: the message is posted without a link,
  as today.
- The bot uses a link button when the URL fits in 512 characters and a masked
  link otherwise. The webhook always uses a masked link.

What this reveals, and to whom: everyone who can read that Discord channel, and
Discord itself, get the server's address and a working invitation while a call
is live. Anyone of them can join the Relay server, as a guest where the server
allows guests. They become ordinary members who are trusted on first use, not
Verified. The settings screen says this in plain words next to the switch.

### Carriers

One setting chooses the carrier: off, bot or webhook. Never both, so there is
never a second message.

- **Bot:** today's code path, extended with the button.
- **Webhook:** `POST <url>?wait=true`, `PATCH <url>/messages/<id>`,
  `DELETE <url>/messages/<id>` with reqwest. No gateway connection. `429`
  answers are honoured through `retry_after`.
- The create, edit and delete logic in `discord_channel_status.rs` is shared
  by both carriers.
- Recovery differs from today, because a message is now created once per call
  instead of once ever. Live mode never waits for an admin to paste a message
  ID. If a create gets no answer, the bot retries once with the same enforced
  nonce (Discord then returns the first message instead of a second one). If
  that also fails, or the carrier is a webhook (no documented nonce), nothing
  more is posted for that call and the next call starts clean. The worst case
  is one leftover message in Discord whose link has run out. The settings
  screen then shows "A message may be left in Discord. Delete it by hand."
  The manual recovery endpoints stay for servers that are not in live mode.

### Webhook URL

The URL is a secret that allows posting in one Discord channel.

- Accepted only as `https://discord.com/api/webhooks/<digits>/<token>`.
- A server admin may set it from any signed-in client. It is write-only and is
  never sent back to a client. This is looser than the bot token (host only),
  because the worst case is spam in that one channel. This is my call.
- Stored on the host only: Windows credential store on Windows, and on Linux a
  file readable only by the server's user in a private folder under the data
  folder (the pattern `handover_target::private_directory` uses). Never in the
  database, so never in a co-host's copy or a database backup. An operator who
  backs up the whole data folder (`docs/operator/backups.md`) does copy it;
  the operator page gets a line about that. `RELAY_DISCORD_WEBHOOK_URL` works
  as well.

### Voice channel status (bot only, optional, off by default)

The admin enters a Discord voice channel ID. While live the bot sets its status
to `🔴 Live on Relay · 3 people`, and clears it when the call ends. The install
link asks for Manage Channels only when this switch is on. It is a raw REST
call beside serenity. This is the last step and can be dropped without
affecting the rest.

### Settings and compatibility

- New settings live in a new struct and endpoint (`/api/discord/live`,
  metadata key `discord-live-v1`), gated by the capability `discord-live-v1`.
  `DiscordBridgeSettings` is not changed, because old clients reject unknown
  fields in it.
- The new struct is complete by itself: carrier (off, bot, webhook), shared
  room, label, join text, language, link switch, link template, voice status
  channel. The link template holds no lasting secret (see anti-goals), so it
  may sit in the database.
- While the carrier is not off, the live settings own the message and the
  `/relay` text. The old struct then supplies only the bot binding
  (application ID, server ID, text channel ID), and its `status_enabled`,
  room, label and join text are ignored. So an old client that saves the old
  page cannot start a second message.
- With the webhook carrier the gateway loop does not need to run. It runs only
  if the old `enabled` is also on, for `/relay`.
- With the carrier off, a server behaves exactly as today, including the
  standing "0 people" message. Nothing changes on update until the admin opts
  in.
- Saving the live settings and setting or removing the webhook URL are written
  to the audit log, like saving the old settings is today.

### Settings screen

The egui screen gets: carrier choice, webhook URL field (write-only), live
mode, link switch with the plain-words warning and the create button, language,
and the voice channel status block. The texts and states are produced by a
UI-neutral function so that the `discord` panel of the new UI can reuse them.

## Order of work

1. Server: live mode, link template and per-call invite, tests.
2. Server: webhook carrier and URL storage, tests against the existing local
   Discord fixture.
3. Client: settings screen (Windows build on Benjamin's PC "Ben" or CI).
4. Server and client: voice channel status.
5. Hand the panel description to the new-UI thread.
6. Benjamin tests against his own Discord server. He needs a webhook URL
   (Channel settings, Integrations, Webhooks) or his bot. This cannot be done
   from the cloud.

## Left to the builder

- Exact wording of the texts, in both languages.
- How the two carriers share the state machine (trait or enum).
- Whether the iroh token (`it`) in a template is tied to the original invite
  code. If it is, the client must hand over what the server needs to renew it,
  or iroh routes are refused for publishing in this version.
- The uses per call and the two grace periods as constants or settings.
