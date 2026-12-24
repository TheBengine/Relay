# Fluxer client ↔ Relay: communities and their administration

Area: communities (Fluxer "guilds") and everything an owner or moderator does
with them. Written 11 Dec 2026 for the switch to Fluxer's TypeScript client
(overall plan: https://claude.ai/artifact/AAvKg8jTuc446AXw7TdJCD; stage 1 plan:
`docs/superpowers/plans/2026-12-11-fluxer-ui-stage-1-proof.md` on the
foundation branch).

Fluxer source read: `github.com/fluxerapp/fluxer` at `506ff4b`
(`fluxer_app/src/features/app/constants/Endpoints.ts`, the `*Commands.ts`
files named below, `fluxer_app/src/features/gateway/events/EventRouter.ts`,
`packages/schema/src/domains/{guild,channel,invite,webhook,user}`,
`packages/constants/src/{ChannelConstants,AuditLogActionType}.ts`).
Relay source read: `crates/relay-server/src/{lib,community,roles,timeouts,
webhooks,assets,server_settings,conversations,ordering,social}.rs`,
`crates/relay-protocol/src/{lib,channel_access}.rs`,
`crates/relay-client/src/{network,invitation,notifications}.rs` at main
`a984783`.

How to read the tables: **Relay side** is what the bridge does.
`Admin(METHOD path)` means `network::Command::Admin` with that method and
path (the answer arrives as `Update::AdminResult` / `Update::RequestFailed`
with the same request id). `Command::X` means a dedicated command. **Local**
means the bridge answers from what it already knows (bootstrap, client
preferences) with no server call. **Missing** means Relay has no such
function: the bridge answers with Fluxer's error shape and the UI must hide
the control (list in "Hide in the UI"). Code for all of this is in
`crates/relay-fluxer-bridge/src/guild_admin/`.

## 1. One community = one guild

Relay runs one community per server; the client can be signed in to several.
The bridge shows each connected community as one Fluxer guild.

| Fluxer guild field | From Relay | Note |
| --- | --- | --- |
| `id` | snowflake of the community's `server_id` | `world::Scope::guild_id` (key: the server id alone) |
| `name` | `bootstrap.server_presentation.name`, else `server_name` | |
| `icon`, `banner` | asset `server_icon` / `server_banner` named `community` (`bootstrap.assets`) | value = `"v<version>"`; the media route serves `/api/assets/<kind>/community` |
| `owner_id` | `Bootstrap.owner_id`; from an older server the guild's own id (matches no member) | The owner is an administrator whom nobody else can demote or remove. Every admin gets ADMINISTRATOR, the owner no more than that: `Guild.isOwner` is false in Relay (`011-owner`), so Fluxer's owner-only actions (delete guild, no leaving) stay away. The crown and the transfer look at `ownerId` |
| `system_channel_id` | `server_presentation.system_channel_id` | |
| `rules_channel_id` | `server_presentation.welcome_channel_id` | closest Relay match: the welcome channel |
| `features` | see §2 | |
| `disabled_operations` | 0 | |
| `afk_*`, `splash*`, `vanity_url_code`, `verification_level`, `mfa_level`, `nsfw*`, `content_warning_*`, `explicit_content_filter`, `badge_ids` | fixed neutral values | Missing in Relay, hidden in the UI |
| `default_message_notifications` | 1 (only mentions) | Relay's default is client-side (`mentions_only` preference) |
| accent colour | `server_presentation.accent` | Fluxer has no guild accent field; offered to the theme as Relay's blue unless the community set one |

## 2. Open and encrypted communities

`bootstrap.protection.level` is `Protected` (end-to-end encrypted, the
default) or `Open` (the host can read messages). `bootstrap.chat_features.available`
is true only for Open communities on a community server (not the Friends
service). One function, `guild_admin::capabilities(&Bootstrap)`, decides
what a community can do; nothing else in the bridge or UI re-derives it.

| Function | Encrypted | Open | How the UI learns it |
| --- | --- | --- | --- |
| Webhooks | never (server answers 409) | yes, with Manage Channels | guild feature `RELAY_WEBHOOKS`; without it `MANAGE_WEBHOOKS` is never granted, so Fluxer hides the Webhooks tab and channel Integrations |
| Link previews | never | opt-in (`chat_features.settings.link_previews`) | feature `RELAY_LINK_PREVIEWS`; `EMBED_LINKS` granted only when on |
| Community-wide search | never (search is local per channel) | opt-in (`community_search`) | feature `RELAY_COMMUNITY_SEARCH` |
| Invitation that verifies the friend's device | yes (one use) | no | invite `relay.verifiable` |
| Kind badge in the guild header and settings overview | "End-to-end encrypted" | "Open: the host can read messages" | feature `RELAY_ENCRYPTED` or `RELAY_OPEN` (exactly one) |

Changing the mode itself (`Command::SetProtection`) is owned by "Build new UI
for Relay-only features".

## 3. Permissions

Relay has ten bits (`relay_protocol::PERMISSION_*`); Fluxer has about forty.
The bridge sends Fluxer the *expanded* set so the client's own checks work,
and reads back only the *primary* bit of each group.

| Relay bit | Fluxer bits sent (primary first) |
| --- | --- |
| READ (1) | VIEW_CHANNEL, READ_MESSAGE_HISTORY, VIEW_CHANNEL_MEMBERS |
| SEND (2) | SEND_MESSAGES, ADD_REACTIONS, ATTACH_FILES, USE_EXTERNAL_EMOJIS, USE_EXTERNAL_STICKERS, and EMBED_LINKS only when link previews are on |
| JOIN (4) | CONNECT, SPEAK, USE_VAD, REQUEST_TO_SPEAK |
| STREAM (8) | STREAM |
| CHANNELS (16) | MANAGE_CHANNELS, MANAGE_EXPRESSIONS, CREATE_EXPRESSIONS, MANAGE_WEBHOOKS (Open only) |
| MESSAGES (32) | MANAGE_MESSAGES, PIN_MESSAGES, BYPASS_SLOWMODE |
| MEMBERS (64) | KICK_MEMBERS, BAN_MEMBERS, MODERATE_MEMBERS, VIEW_AUDIT_LOG |
| INVITES (128) | CREATE_INSTANT_INVITE |
| ROLES (256) | MANAGE_ROLES |
| ADMIN (512) | ADMINISTRATOR, MANAGE_GUILD |

Reading back (role editor, channel overwrite editor): a Relay bit is set when
its primary Fluxer bit is set; for MEMBERS any of KICK/BAN/MODERATE counts;
for ADMIN either ADMINISTRATOR or MANAGE_GUILD. Every other Fluxer bit is
ignored. The role and overwrite editors must show only the primary bits
(relay-patch on the permission list), otherwise a toggle the user flips would
silently not stick.

### Roles

| Relay | Fluxer |
| --- | --- |
| built-in role `member` (bits 15) | `@everyone` role, id = guild id, position 0, not editable |
| built-in role `moderator` (15 + MESSAGES + MEMBERS + INVITES) | synthetic role "Moderator", position 1001, id from the key `<server>/builtin:moderator`, not editable, not deletable |
| built-in role `admin` (all bits) | synthetic role "Administrator", position 1002, same rules |
| custom roles (`/api/roles`, up to 128, positions 1–1000) | ordinary roles; `hoist` false, `mentionable` false, `icon` null, `unicode_emoji` null |
| member's built-in role (`User.role`) | the member holds the matching synthetic role id |
| member's custom roles (`bootstrap.member_roles`) | `roles` on the member |

## 4. REST routes

Fluxer method + path | Fluxer caller | Relay side
--- | --- | ---
`POST /guilds` | GuildCommands.create (Add server → Create) | **Relay-only flow**: hosting a new community is Relay's "Host a community" (`Command::CreateLocal` / `HostLocal` / `HostIroh`…). The bridge answers 400 `RELAY_HOST_FLOW` and the Add-server modal opens Relay's host screen (relay-patch in `GuildCreateForm`). Templates: Missing.
`PATCH /guilds/{g}` | GuildCommands.update (Overview tab) | `Admin(PATCH /api/server-settings)` for `name`, `system_channel_id`, `rules_channel_id`→`welcome_channel_id` (body is the whole `ServerPresentation`: the bridge fills unchanged fields from the bootstrap). `icon`/`banner` as base64 → `Admin(PUT /api/assets/server_icon/community)` / `server_banner` (body `{image_base64, crop?}` per `assets::AssetUpload`); `null` → `Admin(DELETE …)`. Other fields: ignored, and their controls hidden.
`POST /guilds/{g}/delete` | GuildCommands.remove | Missing as a REST call. Deleting a community = stopping hosting and deleting its data, owned by "Build new UI for Relay-only features" (hosting page). Answer 403.
`DELETE /users/@me/guilds/{g}` | GuildCommands.leave | `Command::ForgetCommunity { url }`: leaves on this PC only. Relay's server has no self-leave route; membership stays until an admin removes the person. The leave dialog must say so (relay-patch). `delete_messages` query: Missing.
`POST /users/@me/guilds/{g}/messages/bulk-delete-mine` | GuildCommands.bulkDeleteMyMessages | Missing.
`POST /guilds/{g}/transfer-ownership` | GuildCommands.transferOwnership | `POST /api/community/owner {user_id}`. Only the owner may; the new owner becomes administrator, the old one stays one, and nobody is signed out. Who hosts does not change (`relay-server/src/ownership.rs`).
`GET/PATCH /guilds/{g}/vanity-url` | Overview tab | Missing.
`GET/POST/PATCH/DELETE /guilds/{g}/discovery`, `/discovery/*` | Discovery | Missing (Relay has no public directory).
`PUT /guilds/{g}/self-assignable-roles` | Roles tab | Missing.
`POST /users/@me/guild-visits/{g}`, `…/join` | GuildVisitCommands | Missing (no visiting).
`PATCH /guilds/{g}` with `features` toggles | GuildCommands.toggleFeature | Missing.
**Channels** | |
`POST /guilds/{g}/channels` `type 0` (text) / `2` (voice) | ChannelCommands.create | `Admin(POST /api/channels)` body `CreateChannel {name, kind:"text"/"voice", topic, visibility, category_id, position, slowmode_seconds}`; `parent_id`→`category_id`, `rate_limit_per_user`→`slowmode_seconds`, `permission_overwrites` → follow-up `Admin(PUT /api/channels/{id}/permissions)`.
… `type 4` (category) | | `Admin(POST /api/categories)` body `{name, position}`.
… `type 15` (forum), `5` (announcement), `13` (stage) | | `Admin(POST /api/conversations)` body `{name, kind:"forum"/"announcement"/"stage"}` (Relay creates these as conversations; they have no category or topic on creation: the bridge follows up with `PATCH /api/channels/{id}` for `category_id`).
… `type 16` (media), `998` (link) | | Missing; hidden from the channel type picker.
`PATCH /channels/{c}` (guild channel) | ChannelCommands.update, ChannelSettings | `Admin(PATCH /api/channels/{id})` body `EditChannel {name?, topic?, visibility?, category_id? ("" = none), position?, slowmode_seconds?}` (slowmode only on text). On a category: `Admin(PATCH /api/categories/{id})` `{name?, position?}`. `nsfw`, `bitrate`, `user_limit`, `rtc_region`, `content_warning_*`: Missing, hidden.
`DELETE /channels/{c}` (guild channel) | ChannelCommands.remove | `Admin(DELETE /api/channels/{id})`; category → `Admin(DELETE /api/categories/{id})`.
`PATCH /guilds/{g}/channels` (positions) | GuildCommands.moveChannel | One `Admin(PUT /api/channels/{id}/move)` per moved channel, body `{before_id?, category_id?}` (`preceding_sibling_id` → the channel after it becomes `before_id`; `parent_id` → `category_id`); categories → `Admin(PUT /api/categories/{id}/move)` `{before_id?}`. `lock_permissions`: Missing (ignored).
`PUT /channels/{c}/permissions/{target}` / `DELETE …` | channel Permissions tab | Relay stores the whole list: the bridge reads `Admin(GET /api/channels/{id}/permissions)`, changes the one entry and writes `Admin(PUT /api/channels/{id}/permissions)` `{entries:[{subject_kind:"role"/"user", subject_id, read, send, join, stream}]}`. Overwrite `type 0` + role id → `subject_kind "role"` (`@everyone` → `"member"`, synthetic roles → `"moderator"`/`"admin"`); `type 1` → `"user"`. See §5 for allow/deny.
`PATCH /channels/{c}/slowmode` | | `Admin(PATCH /api/channels/{id})` `{slowmode_seconds}`.
`GET/POST /channels/{c}/followers`, `follower-stats` | announcement follow | Missing.
`GET /channels/{c}/rtc-regions` | voice settings | Local: empty list.
`/channels/{c}/tags…`, `post-data` (forum tags) | forum settings | Missing (owned with forum posts by "Move messaging to the new UI"; listed here because it sits in channel settings).
**Invites** | |
`POST /channels/{c}/invites` | InviteCommands.create (Invite people) | `Command::Invite { origin, request_id }` (not raw admin: the client adds the device proof and the routes to the link). Answer `Update::Invite {code, proof}`; the bridge builds the Relay link and returns a Fluxer invite whose `code` is an opaque local handle (§6). `max_age`, `max_uses`, `temporary`: Relay's `Command::Invite` takes no options today (encrypted: 1 use / 24 h; open: server default 1 use / 24 h). **Gap to close in Relay:** pass `max_uses`/`expires_in`/`label` through `Command::Invite` (server already accepts them: 1–1000 uses, 60 s–30 days).
`GET /guilds/{g}/invites`, `GET /channels/{c}/invites` | Invites tab | `Admin(GET /api/invites)` → `[{id, expires_at, remaining_uses, label}]`. The code itself is never listed (the server keeps only its hash), so the list shows label, uses left and expiry, and no "copy link" (relay-patch in the invite row).
`DELETE /invites/{code}` | Invites tab | `Admin(DELETE /api/invites/{id})` with the hash id the list returned (the list's handle maps to it).
`GET /invites/{code}` | Join form, invite embeds | Local for a handle made from a pasted `relay://join…` link (§6): server address, community name if `Command::CheckServer` has answered. 404 otherwise.
`POST /invites/{code}` (accept) | Join form | The Relay join flow for that invitation (`invitation_launch`: `CheckServer`, then sign-in/registration with the invite). It is a sign-in to another server, so it may need the sign-in screen; the bridge answers 202 `RELAY_JOIN_STARTED` and later dispatches `GUILD_CREATE` when `Update::Connected` arrives.
`POST /invites/{code}/visit` | | Missing.
**Members** | |
`GET /guilds/{g}/members/...`, `POST /guilds/{g}/members-search` | member list, Members tab | Local from `bootstrap.members` + `member_roles` + `presence`; moderators also get status and timeouts from `Admin(GET /api/members)` (`{id, username, role, status, timeout_until_ms}`).
`PATCH /guilds/{g}/members/{u}` `{roles}` | GuildMemberCommands.update | custom roles → `Admin(PUT /api/members/{u}/roles)` `{user_id, role_ids}`; a synthetic built-in role added/removed → `Admin(PATCH /api/members/{u})` `{role:"admin"/"moderator"/"member"}`.
… `{communication_disabled_until, timeout_reason}` | Timeout dialog | date in future → `Admin(PUT /api/members/{u}/timeout)` `{minutes, reason}` (minutes rounded up; Relay allows 1 minute to 28 days, reason up to 500 characters); `null` → `Admin(DELETE /api/members/{u}/timeout)`.
… `{nick}` | | Missing (Relay names are per account, set by the person). Hidden for others; for oneself it opens Relay's profile (friends/DMs/user settings thread).
… `{mute, deaf, channel_id}` (server voice mute/move) | voice context menu | Missing (owned by the voice thread if added).
`PUT/DELETE /guilds/{g}/members/{u}/roles/{r}` | role menu | same as `{roles}` above, after reading the member's current roles locally.
`DELETE /guilds/{g}/members/{u}` (kick) | GuildMemberCommands.kick | `Admin(PATCH /api/members/{u})` `{status:"removed"}`. Reason: Missing (dropped). Relay also signs the person out everywhere.
`PUT /guilds/{g}/bans/{u}` | GuildCommands.banMember | `Admin(PATCH /api/members/{u})` `{status:"banned"}`. `delete_message_seconds`, `reason`, `ban_duration_seconds` (temporary bans): Missing. The ban dialog hides them (relay-patch) rather than accepting values it would drop.
`DELETE /guilds/{g}/bans/{u}` | unban | `Admin(PATCH /api/members/{u})` `{status:"active"}`.
`GET /guilds/{g}/bans` | Bans tab | `Admin(GET /api/members)`, rows with `status == "banned"`; `reason` null, `moderator_id` and `banned_at` from the audit log entry `member.updated` for that user when present, else the guild id and the Unix epoch.
**Roles** | |
`POST /guilds/{g}/roles` | GuildCommands.createRole | `Admin(POST /api/roles)` `CommunityRole {name, color, position, permissions}` (Relay bits from §3; position = top custom position + 1, at most 1000).
`PATCH /guilds/{g}/roles/{r}` | updateRole | `Admin(PUT /api/roles/{r})` with the full role (unchanged fields from the bootstrap). Built-in synthetic roles and `@everyone`: 403 `RELAY_BUILT_IN_ROLE`. `hoist`, `mentionable`, `icon`, `unicode_emoji`: Missing, hidden.
`DELETE /guilds/{g}/roles/{r}` | deleteRole | `Admin(DELETE /api/roles/{r})`.
`PATCH /guilds/{g}/roles` (order) | setRoleOrder | one `Admin(PUT /api/roles/{r})` per changed custom role with its new `position` (Fluxer order → 1..n among custom roles).
`PATCH/DELETE /guilds/{g}/roles/hoist-positions` | | Missing (no hoisting).
**Audit log, moderation, reports** | |
`GET /guilds/{g}/audit-logs` | Audit Log tab | `Admin(GET /api/audit-log)` (last 200, needs MEMBERS) → entries per §7. Fluxer's filters (`user_id`, `action_type`, `before`) are applied locally on those 200.
`GET /reports/flows/{target}`, `POST /reports/flows/{target}/submissions` | Report message/user | `Admin(POST /api/reports)` `{reported_id, reason, evidence, share_evidence, message_id?}`. The flow document (`GET`) is Local: one step with Relay's reasons. Message evidence in an encrypted community is only sent when the reporter ticks "share" (Relay rule, `share_evidence`).
Moderators' report queue | Fluxer has none in the client | Relay-only: `Admin(GET /api/reports)` and `Admin(PUT /api/reports/{id})` (marks it resolved). Needs a new "Reports" tab in guild settings (to build in this area).
`/reports/dsa/*` | DSA flow | Missing.
**Webhooks** (Open communities only) | |
`GET /guilds/{g}/webhooks`, `GET /channels/{c}/webhooks` | Webhooks tab, channel Integrations | `Admin(GET /api/webhooks)` (filtered by channel locally).
`POST /channels/{c}/webhooks` | WebhookCommands.create | `Admin(POST /api/webhooks)` `{name, channel_id}`. The answer carries the secret path once: shown in Fluxer's "copy URL" as `https://<community>/api/hooks/<id>/<token>`. `avatar`: Missing.
`PATCH /webhooks/{w}` | edit | `Admin(PATCH /api/webhooks/{w})` `{name?, channel_id?}`.
`DELETE /webhooks/{w}` | delete | `Admin(DELETE /api/webhooks/{w})`.
Relay-only: new secret | | `Admin(POST /api/webhooks/{w}/token)`; shown as a "Replace secret" button (relay-patch in the webhook row).
**Emoji and stickers** | |
`GET /guilds/{g}/emojis` / `stickers` | Emoji/Stickers tabs | Local from `bootstrap.assets` (`kind` `emoji` / `sticker`).
`POST /guilds/{g}/emojis` `{name, image}` | | `Admin(PUT /api/assets/emoji/{name})` body `{image_base64}` (128×128, name 2–32 `[A-Za-z0-9_]`, up to 250). Sticker: `Admin(PUT /api/assets/sticker/{name})` (320×320); `description`, `tags`: Missing.
`PATCH /guilds/{g}/emojis/{e}` `{name}` | rename | Relay names are the key: rename = upload under the new name + delete the old one (two calls, bridge does both; on failure of the second the old one stays and the error says so).
`DELETE /guilds/{g}/emojis/{e}` / `stickers/{s}` | | `Admin(DELETE /api/assets/emoji/{name})` / `sticker`.
`POST /guilds/{g}/emojis/clone`, bulk create, `/emojis/{e}/metadata`, `/source` | | Missing.
**Notification settings per community** | |
`PATCH /users/@me/guilds/{g}/settings`, `PATCH /users/@me/guilds/@me/settings` | Notification settings modal | Local: Relay keeps these on this PC (`notifications::NotificationPolicy {mode: "all"/"mentions"/"none"/"", muted_until, hide_muted_channels}`, keyed per community and per channel). `message_notifications` 0/1/2 ↔ `all`/`mentions`/`none`; `muted` + `mute_config.end_time` ↔ `muted_until`; `channel_overrides` ↔ per-channel policies. `suppress_everyone`, `suppress_roles`, `mobile_push`, `unread_badges`: Missing, hidden. The policy store lives in the egui app today (`app.rs notification_policies`): the bridge needs it moved to a small shared store (ask the foundation).

## 5. Channel overwrites

Relay's channel rules *replace* the default: a rule for a person wins; else
the custom-role rules combine; else the built-in role's rule; else the
community default for public channels, nothing for private ones
(`relay_protocol::channel_access::resolve`). A rule lists the four channel
bits it grants; the others are not granted.

Sent to Fluxer as an overwrite: `allow` = expand(rule bits), `deny` =
expand(channel bits not in the rule). Read back: Relay bit = primary allow
bit. Fluxer's third state ("inherit") does not exist in Relay: an unset bit
means "not granted". The overwrite editor must show two states for these four
permissions (relay-patch).

A private channel in Relay is `visibility: "private"`. Fluxer has no flag:
the bridge shows a private channel as an `@everyone` overwrite that denies
VIEW_CHANNEL, and turning that deny on/off in the editor flips `visibility`.

## 6. Invitation secrets stay in Rust

A Relay invitation is a `relay://join?…#…` link; the secret code lives in the
fragment and must never reach an HTTP address, preferences or logs
(`invitation.rs`). Fluxer puts invite codes in request paths and logs them
(`InviteCommands.fetch` logs `code`). So the WebView never sees a Relay
invite code:

- A link created here is kept in Rust; Fluxer gets a random handle
  (`rlh_` + 32 hex characters) as `code`, and the "copy link" action
  asks Rust for the real link through the host shim (`relay.copyInvite(handle)`),
  which writes it to the clipboard from Rust.
- Joining with a pasted invitation is not this area's: "Build new UI for
  Relay-only features" replaces Fluxer's Add a Server modal with Relay's join
  and host flows (route check, server identity, account). The
  `guild_admin.registerInvitation` method stays for a pasted link that only
  needs to be shown, never joined, through Fluxer's invite page.
- Handles are memory-only and die with the window.

## 7. Audit log

Relay entries `{sequence, actor_id, action, target_id, created_at}` →
Fluxer `{id: snowflake(sequence), user_id: actor, target_id, action_type,
changes: [], reason: null}` plus a `users` list from the bootstrap.

| Relay action | Fluxer action_type |
| --- | --- |
| server.updated, server.protection, chat_features.updated | 1 GUILD_UPDATE |
| channel.created, category.created, conversation.created | 10 CHANNEL_CREATE |
| channel.updated, channel.moved, category.updated, category.moved | 11 CHANNEL_UPDATE |
| channel.deleted, category.deleted | 12 CHANNEL_DELETE |
| channel.permissions.updated | 14 CHANNEL_OVERWRITE_UPDATE |
| member.updated | 24 MEMBER_UPDATE (kick/ban are the same Relay action; the bridge cannot tell them apart) |
| member.roles.updated | 25 MEMBER_ROLE_UPDATE |
| member.timeout, member.timeout_lifted | 24 MEMBER_UPDATE |
| role.created / role.updated / role.deleted | 30 / 31 / 32 |
| invite.created / invite.revoked | 40 / 42 |
| webhook.created / webhook.updated, webhook.secret_replaced / webhook.deleted | 50 / 51 / 52 |
| asset.saved / asset.removed | 60 EMOJI_CREATE / 62 EMOJI_DELETE (target is the asset; stickers and server images look the same) |
| message.deleted / message.pinned / message.unpinned | 72 / 74 / 75 |
| stage.speaker | 84 STAGE_INSTANCE_UPDATE |
| everything else (hosting.*, takeover.*, replica.*, passkey.*, password.*, account.*, discord.*, event.*, report.resolved) | not shown in Fluxer's list; shown in Relay's own "Community log" section (Relay-only, to build) |

**Gap to close in Relay:** separate audit actions for kick (`member.removed`)
and ban (`member.banned`), so the log and the ban list can tell them apart.

## 8. Gateway events

Relay's server sends coarse "something changed" topics (`channels`,
`members`, …); the client answers each with a new bootstrap
(`Update::Bootstrap` / `Update::CommunityBootstrap`). The bridge keeps the
last bootstrap per community and turns the difference into Fluxer events
(`guild_admin::events::diff`).

| Fluxer event | When |
| --- | --- |
| `GUILD_CREATE` | community connected (`Update::Connected`, `CommunityMoved`) |
| `GUILD_DELETE` (`unavailable: true` when only disconnected) | community forgotten / connection lost (foundation decides) |
| `GUILD_UPDATE` | name, presentation, icon/banner version, protection level or chat features changed |
| `CHANNEL_CREATE` / `CHANNEL_UPDATE` / `CHANNEL_DELETE` | a channel or category appeared / changed (name, topic, position, category, visibility, slowmode, rules) / vanished |
| `GUILD_ROLE_CREATE` / `GUILD_ROLE_UPDATE` / `GUILD_ROLE_DELETE` | custom role list changed |
| `GUILD_MEMBER_ADD` / `GUILD_MEMBER_UPDATE` / `GUILD_MEMBER_REMOVE` | member appeared, built-in or custom roles changed, left/removed/banned |
| `GUILD_EMOJIS_UPDATE` / `GUILD_STICKERS_UPDATE` | the set of emoji / sticker assets changed |
| `GUILD_BAN_ADD` / `GUILD_BAN_REMOVE` | only after this client's own ban/unban succeeds (the bootstrap does not list banned people) |
| `INVITE_CREATE` / `INVITE_DELETE` | only after this client's own create/revoke |
| `WEBHOOKS_UPDATE` | after this client's own webhook change |
| `USER_GUILD_SETTINGS_UPDATE` | after a local notification setting change |
| `GUILD_MEMBER_LIST_UPDATE`, `GUILD_COUNTS_UPDATE`, `GUILD_SYNC`, `GUILD_HEALTH_UPDATE`, `CHANNEL_UPDATE_BULK`, `GUILD_ROLE_UPDATE_BULK` | not sent; the client copes with individual events |

## 9. Hide in the UI (Fluxer has it, Relay does not)

Each is hidden cleanly (no dead button), never faked. Done with relay-patch
edits or by leaving the permission/feature that gates it off.

- Server templates, server discovery and its application, vanity URL, guild
  visits, splash and invite splash images, AFK channel and timeout, verification
  level, MFA requirement, NSFW and content warnings, explicit content filter,
  guild feature toggles, custom badges.
- Delete server from the client (Relay: stop hosting, on
  the hosting page), "delete my messages" when leaving, bulk delete my messages.
- Role icons, role emoji, hoisted roles and hoist order, mentionable roles,
  self-assignable roles.
- Nicknames for others, server mute/deafen/move in voice, member prune.
- Temporary bans, ban reasons, deleting messages on ban.
- Invite max age/max uses/temporary membership (until the Relay gap above is
  closed), invite list "copy link", invite visits.
- Media and link channel types, NSFW channels, voice bitrate/user limit/region,
  announcement following, permission sync with category.
- Emoji clone/bulk upload, sticker description and tags, expression metadata.
- Webhook avatars.
- Notification: suppress @everyone/@roles, mobile push, unread badge level.
- DSA report flow.

## 10. Relay-only in this area (needs proper UI)

- Kind badge Open / End-to-end encrypted on every community (guild header,
  settings overview, invite screen).
- Moderators' report queue (list + resolve).
- Webhook "replace secret".
- Community log entries Fluxer cannot show (hosting, copies, passkeys…).
- Invitation verification note for encrypted communities ("this link lets your
  friend's device be verified; it works once").
- Leaving only on this PC, with the note that admins still see you as a member.

Owned elsewhere: protection mode switch, hosting/stop/delete community,
handover, backups, upload limits, chat-feature toggles, access check
("Build new UI for Relay-only features").

## 11. Gaps in Relay worth closing (small, server-side or command-side)

1. `Command::Invite` options: `max_uses`, `expires_in`, `label` (server already supports them).
2. Distinct audit actions for kick and ban.
3. A shared store for per-community notification policies outside `app.rs`, readable by the bridge.
4. Optional: ban reason (server column + `MemberEdit.reason`), so Fluxer's ban list can show it.

## 12. Wiring contract (for `crates/relay-client/src/fluxer_bridge/guild_admin.rs`)

The pure layer (`relay_fluxer_bridge::guild_admin`) returns a `Plan`; the
wiring carries it out:

- `Plan::Answer(response)`: answer now.
- `Plan::Calls { server_id, calls, mode, reply }`: one `Command::Admin` per
  call on that community's connection, in order. `Mode::Chain` stops at the
  first `RequestFailed` and answers it in Fluxer's error shape; `Mode::Each`
  runs all. Then `respond(&reply, &results, ids, &view, &caps)`.
  - A path starting with `routes::FOLLOW_UP` is completed with
    `routes::follow_up_path(path, &first_result)` (the id of the channel the
    first call created).
  - A body `{ routes::COPY_FROM: "/api/assets/…" }` means: download that
    asset (`Command::FetchAsset`) and send `{"image_base64": …}` instead.
- `Plan::Fetch { server_id, what }`: run `what.call()`, store the result in
  the view (channel rules or categories), route the same request again.
- `Plan::CreateInvite`: `Command::Invite`; on `Update::Invite` build the link
  as the egui UI does (`invitation.rs`), `Handles::register(link,
  Origin::Created{..})`, answer `routes::handle_invite(handle, guild)`.
- `Plan::Join { handle }`: start the join flow with the stored link.
- `Plan::Leave`: `Command::ForgetCommunity`.
- `Plan::NotificationSettings`: update the per-community policy on this PC,
  answer with the new `UserGuildSettings`, dispatch
  `USER_GUILD_SETTINGS_UPDATE`.
- `Plan::Report`: `POST /api/reports` with `reason`, `share_evidence`,
  `message_id`, and the decrypted message text as `evidence` only when
  `share` is true.
- After every `Update::Bootstrap`/`CommunityBootstrap`: `events::diff(old,
  new)` and dispatch each event. READY/GUILD_CREATE/GUILD_SYNC guilds go
  through `events::fill_guild`.
- Managers: fetch `GET /api/categories` and each channel's rules when the
  community connects, so overwrites in READY are real.

## 13. Wiring state (11 Dec 2026)

`crates/relay-client/src/fluxer_bridge/guild_admin.rs` carries out the plans
(§12) and is first in `AREAS`. Tried against a real `relay-server` on Linux
(`relay-web --loopback`, headless Chromium, encrypted community):

- Works through REST and the settings screens: community overview, roles
  (create, rename, delete; built-ins locked), channels and categories
  (create, edit, move into a category, delete), invites (create returns an
  `rlh_` handle, list), bans (ban, list, unban), timeouts (set, clear, the
  28-day limit), kick, activity log (times are the entries' own), webhooks
  and emoji tabs, report flow, "create community" goes to the host flow.
- Commands go through `core.on_server`, so a request for a community that is
  not the active connection switches to it first.
- Categories, channel rules (channel managers) and the moderator member list
  are read when the community connects and again after every change, then the
  guild is sent again as `GUILD_CREATE`.
- Voice companion channels are left out of the guild's channel list.
- Not done in the wiring yet: the decrypted message copy as report evidence
  (lives with messaging), joining from a pasted invitation (Relay's join
  screen). Emoji/sticker rename and saved notification settings are done
  (§15).

Seen in the browser and still to hide with relay-patches (§9): the Webhooks
tab in an encrypted community, AFK channel and timeout, role icon, "Delete
my messages" and "Pause invites", Delete on the built-in roles.

## 14. Fluxer patches (11 Dec 2026)

`ui/fluxer-patches/guild_admin/` with the helper
`ui/fluxer/relay/guild_admin/RelayGuildAdmin.ts`:

- `001-relay-permissions`: in a Relay community ADMINISTRATOR stands for
  Relay's full set (plus webhooks or link previews when the community has
  them), not every Fluxer permission; the role editor lists one bit per Relay
  permission, the channel permission editor the four a channel rule holds.
  The Rust test `page_admin_permissions_match_expand` keeps the TypeScript
  list equal to `perms::expand(PERMISSION_ALL)`.
- `002-settings-screens`: hides the Moderation tab, AFK, guild visits, the
  notification default, channel name style, the owner crown switch,
  "hide join messages", role icon and role display options, "pause
  invites", the "Message history threshold" button; Relay's built-in
  Moderator and Administrator roles are locked.
- `003-community-menus`: no "Delete my messages" or "Report community".

- `004-ban-and-invite-windows`: the ban window drops duration, "delete
  message history" and the reason (Relay's ban takes none of them) and says
  in one line what a ban does. The invite window shows "Relay invitation
  link" instead of the secret link, copies it through
  `window.__relayHost.call('guild_admin.copyInvite', {handle})` (the link is
  read on the Rust side and goes straight to the clipboard), and
  hides expiry and "Edit invite link". "Invite" beside a friend posts
  `/guilds/{g}/relay-invite {channel_id}` (`RelaySendInvite.ts`): Rust makes a
  new invitation for that friend and sends it in the direct conversation. An
  encrypted community's invitation carries the proof that vouches for the
  friend's device, so it is only sent in an end-to-end encrypted conversation;
  otherwise the window says to copy it instead. Groups are not offered. `012-invitations-to-friends`: "Invite to community" in a person's
  menu does the same (it used to send a link that leads nowhere), and a click on
  an invitation in a message opens Relay's join screen
  (`guild_admin.openInvitation`) instead of the browser.
- `011-owner`: Relay's owner passes the same checks as other administrators and
  gets a crown; the transfer window says what a transfer means in Relay.
- `005-channel-windows`: "Create channel" offers Text, Voice and
  Announcement only (no Link or Media channels); channel settings hide the
  voice section (bitrate, user limit, region), the safety section (age
  restriction), the advanced section and the announcement switch.

Seen in headless Chromium against a real server (pictures in the project
files, `fluxer-ui/server-admin/`). Copying an invitation needs the Relay-only
area's `RelayHost.ts` (`window.__relayHost`); without it the button does
nothing. The items left open here were done on 12 Dec (§15).

## 15. Finished on 12 Dec 2026

Everything below was tried in headless Chromium against a real
`relay-server` (pictures: project files `fluxer-ui/server-admin/round2/`).

- **Emoji and sticker rename.** New server route
  `PATCH /api/assets/{emoji|sticker}/{name}` `{name}` renames in place: same
  id, version + 1, audit `asset.renamed` (Fluxer type 61), 409 when the name
  is taken. The bridge sends one call; the old copy-then-delete plan is gone.
- **Pictures.** `/media/emojis`, `/media/stickers`, `/media/icons`,
  `/media/banners` are served from the active server through the new
  `Command::FetchAssetBytes` / `Update::AssetBytes` (only asset paths, 4 at
  once, 3 MiB cap) and kept in a 64 MiB memory cache
  (`fluxer_bridge/guild_images.rs`). Icon and banner are fetched when the
  guild is built. Discovery limits: 250 emoji and 250 stickers.
- **Expression windows** (`006`): no "allow cloning" switch; upload texts
  say Relay's sizes (128 and 320 px, no animation); a sticker's edit window
  has the name only.
- **Open or encrypted** (`007`, `RelayKindMark.tsx`): a lock before the
  community name (green: end-to-end encrypted, red: not) with a tooltip, a
  notice at the top of Overview and in the invite window.
- **Leave** (`007`): "Remove from this PC" in the menus and the dialog, with
  Relay's own words; it calls the Relay-only area's `remove_community`.
- **Invites** (`004`): friends are listed and invited one by one; the link can
  still be copied. Encrypted: "works once, for one person, for 24
  hours" and no options. Open: "Edit invite link" offers expiry (30 minutes
  to 7 days) and uses (1 to 100); the bridge sends them with the new
  `Command::InviteWith`. "Never" and "No limit" are not offered; the bridge
  refuses them (400).
- **Reports**: a Reports tab (Relay-only tab list `RelayAdminTabs.ts`, needs
  Kick members). Each open report shows who, about whom, the reason, what the
  reporter shared and the server's copy of the message, with "Mark
  resolved". Routes `GET /guilds/{g}/relay-reports` and
  `POST /guilds/{g}/relay-reports/{id}/resolve`.
- **Webhooks** (`008`, open communities only): no avatar picture or upload.
  The secret address never reaches the page: the bridge lifts it out of the
  create and new-secret answers (`plan::take_webhook_secret`) and keeps
  server URL + path in memory for this run. "Copy address" copies it from
  Rust (`guild_admin.copyWebhook`); "New secret" (asks once more) calls
  `POST /webhooks/{id}/relay-secret` → `POST /api/webhooks/{id}/token` and
  copies the new address.
- **Channel permissions** (`009`): allow and deny only, no "inherit", with
  the line "this channel's rule replaces the usual permissions here". A
  permission that @everyone has no rule for shows neither button lit.
- **Notification settings** are saved in
  `<data dir>/fluxer-guild-notifications.json` and sent back in READY's
  `user_guild_settings`.

The member right-click menu was checked: it offers only what works
(profile, mention, note and block from the people area, report, timeout,
kick, ban, Roles with Moderator). Fluxer greys out Administrator for an
administrator because the role is not below their own highest; Relay itself
would allow it, so this is stricter than Relay, never looser.

Still open: report evidence from the decrypted message (messaging area), a
ban reason and separate kick/ban log entries on the server.
