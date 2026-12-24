# Fluxer UI: people and personal space, mapped to Relay

Part of the switch to Fluxer's TypeScript client (decision 11 Dec 2026; overall
plan https://claude.ai/artifact/AAvKg8jTuc446AXw7TdJCD, stage 1 plan
`docs/superpowers/plans/2026-12-11-fluxer-ui-stage-1-proof.md`).

This document lists every REST call and gateway event that Fluxer's client
(`fluxerapp/fluxer`, commit `506ff4b`, folder `fluxer_app`) uses for one area,
and says for each how the Rust translator ("bridge") answers it from Relay.

**Area:** account sign-in, friends and friend requests,
blocking, direct messages and group DMs, presence and custom status, profiles
and profile cards, avatars and banners, notifications, the
quick switcher, and the ordinary user settings both apps have (appearance,
language, notifications, keybinds).

**Not in this area:** message content and history (thread "Move messaging to
the new UI"), calls including private-call ringing (thread "Move voice and
screen share to new UI"), server administration ("Move server admin to the new
UI"), Relay-only screens such as account link, keep/forget sessions and the
E2EE verify/lock screens ("Build new UI for Relay-only features"), and the
skeleton itself: discovery document, id map, REST router, gateway session
("Switch Relay's UI to Fluxer's client").

Status words used below:

- **direct**: one Relay call or field answers it.
- **bridge**: Relay has no server route; the bridge answers from Relay state
  it already holds, or keeps a small local file per account.
- **partial**: Relay can do part of it; the rest is answered empty or refused
  with Fluxer's error shape.
- **missing**: Relay cannot do it today; answered with an empty result or a
  404/400 in Fluxer's error shape, and the matching Fluxer UI is hidden.
- **hide**: a Fluxer-only feature (premium, gifts, OAuth apps, email flows,
  connections...). The route answers 404 and the UI entry is hidden through the
  discovery document's feature flags or a small `// relay-patch` change.

## 1. How the two models differ

These differences decide most of the mapping. Where Relay and Fluxer differ,
Relay's behaviour wins.

### 1.1 One Fluxer account, several Relay servers

Fluxer's client signs in to one instance with one account and sees every guild,
friend and DM through that one account. Relay keeps a separate login per
community server (each with its own user id), and the account-wide friends live
on a separate Relay server, the **Friends service** (`service_kind = people-v1`,
`crates/relay-server/src/people.rs`), reached with the person's Relay account
(Keycloak OIDC, `central_account.rs`).

Mapping proposed here (the foundation thread decides the final shape):

- The Fluxer "account" is the person's Relay account. Its Fluxer user id is the
  snowflake of their user id on the Friends service. When the person has no
  Relay account (community-only logins), it is the user id on the first
  community they signed in to.
- Each Relay community is one Fluxer guild. The person's own member row in each
  guild uses the Fluxer account's user id, so the client sees one "me". The
  real per-community user id stays in the bridge, inside the `CommandOrigin` it
  uses for that community.
- Other people are keyed by `(server_id, user_id)`. When a community member has
  a `LinkedIdentity` (`issuer`, `handle`) that matches a Friends-service user,
  both map to the same Fluxer user, so a friend has one profile card across
  guilds. Without a link they stay separate users; equal names never merge
  people (rule from `community_friends.rs`).

### 1.2 Friends

Relay has two kinds of friendship:

- **Account-wide friends** on the Friends service (`people-v1`): requests by
  Relay name (`POST /api/people/requests {handle}`), accept, remove, block.
- **Per-community friends** on community servers with `social-v1`
  (`/api/friends/{id}`, `/api/blocks/{id}`), visible in that community only.

Fluxer has one relationship list. The bridge builds it from the Friends service
first, then adds per-community relationships for people who are not already
there (one Fluxer user per row, see 1.1). Each relationship remembers which Relay
server it came from, so accept/remove/block go back to the same server.

Relay's `SocialState` has lists, not timestamps: `since` is filled with the
bridge's first-seen time (kept in the local file), never invented as a
server time.

### 1.3 DMs and groups

- A Relay DM has no channel id: it is `Target::Direct(peer)` inside one server.
  The bridge gives each `(server_id, peer)` a stable Fluxer channel id of type
  `DM` (1). It needs a new id-map kind for this (asked of the foundation
  thread).
- The DM list (`private_channels` in READY) is: read states with a `peer_id`
  from each connected server, plus `ConversationMemory::recent_directs`, plus
  any DM that receives a message while the window is open.
- On the Friends service only an accepted, unblocked friend can be messaged
  (`direct_targets::actionable`). The bridge refuses `POST /users/@me/channels`
  for anyone else with Fluxer's error shape, and shows existing DMs with former
  friends as read-only (Fluxer's own "you cannot message this user" banner).
- A Relay **group** (Friends service conversation of kind `group`, at most
  `PEOPLE_GROUP_MAX_MEMBERS` = 8 people) maps to Fluxer's `GROUP_DM` (3), its
  conversation channel id mapped as a channel. Relay groups are joined by
  **invitation and acceptance**; Fluxer adds people at once. Relay wins:
  - Creating a group with recipients sends invitations; the channel shows only
    the owner until people accept.
  - Waiting invitations to the person (`Bootstrap.group_invitations`) need UI
    that Fluxer lacks. Proposal: show each as a message request-like row in the
    DM list ("<inviter> invited you to <name>", Accept / Decline), built in this
    thread. Sent invitations (`group_invitations_sent`) appear as greyed
    recipients.
  - The group's voice room (`group_voice` conversation) is a call in that
    GROUP_DM, owned by the voice thread.
- Groups on community servers (kind `group` there, joined at once, with their
  own voice room) belong to that community: they stay private channels inside
  its guild and are mapped with the guild's channels, not in the DM list.
- A Friends-service group that has its own `group_voice` room is a pair's
  private-call room, not a group the person made; it is left out of the DM
  list and shown by the voice area as a call in that DM.
- Fluxer's "personal notes" DM (`DM_PERSONAL_NOTES`, 999) has no Relay
  counterpart: missing, hidden.

### 1.4 Settings live on the PC, not on the server

Fluxer stores user settings and per-guild notification settings on its server
(`/users/@me/settings`, `/users/@me/guilds/{id}/settings`). Relay keeps them
on the PC: notification policies per scope (`notifications::NotificationPolicy`,
modes `all`/`mentions`/`none`/default and `muted_until`), theme, language and
keybinds in its preference files. The bridge answers Fluxer's settings routes
from a local JSON file per account (`fluxer-people.json`). Notification
choices are applied by Fluxer itself before it asks Rust to notify (1.5);
`local::policies` still maps them to Relay's `NotificationPolicy` scopes for
the Rust-side alerts that do not pass through the page (call ringing).

Notes on users (`/users/@me/notes/{id}`) and pinned DMs
(`/users/@me/channels/{id}/pin`) do not exist in Relay: the bridge keeps them
in the same local file (bridge). They never leave the PC.

### 1.5 Notifications are shown by Rust

Relay shows native Windows notifications and a tray icon from Rust
(`notifications.rs`, `tray.rs`, `taskbar_badge.rs`). Built (commit 78e8992):
Fluxer keeps deciding *when* to notify, with its own settings screen (the
person's notification settings, mutes, mentions, focus, streamer mode), and
`ui/fluxer-patches/people/002-native-notifications.patch` sends each
notification from `NotificationUtils.showNotification` to the Relay method
`people.notify {title, body, url}` instead of the browser Notification API
(`ui/fluxer/relay/people/RelayNotifications.ts`). Rust shows it with Relay's
`Notifications` and reports a click as the `people` event
`{notification_click: {url}}`; the page then opens that address. The text the
page sends is already on its screen, so nothing secret passes. They are off until the person turns them on
in Settings › Notifications (opt-in, as Relay's default). The WebView still denies every browser
permission.

A click also brings the window forward (`Core::show_window`, also from the
notification area). The same patch hides Fluxer's "Enable desktop
notifications" bar in the Relay window and makes the switch in Settings ›
Notifications turn Relay's notifications on and off without a browser
permission. The tray icon and close-to-tray are the window host's
(`web_shell.rs`, foundation). Native ringing for private
calls (`call_alerts`) is the voice thread's; in relay-web an incoming call
rings with Fluxer's own page sound for now, and native ringing will reuse
this area's `Notifications`. Fluxer's push subscription routes
(`/users/@me/push/*`) are hidden.

### 1.6 Relay-only behaviour that must survive

- Presence is per server in Relay ("Your status applies to this community").
  Fluxer's status picker sets one status; the bridge sends it to every
  connected server (Friends service first) and reports per-server failures in
  the status picker's error toast.
- Status `invisible` exists on both. Relay's `away` is Fluxer's `idle`.
- Custom status text: max 128 characters and expiry within 30 days (Relay's
  server rule). Fluxer's emoji in a custom status is kept only in the local
  file; Relay servers do not store it.
- Group presence on the Friends service is coarse (online/idle/dnd/offline,
  no text) for non-friends in a shared group: the bridge sends no custom status
  for those people.
- Game activity sharing (`/api/activity`, Relay-only) is the sibling thread's
  screen; the bridge passes the activity into Fluxer's presence `activities`
  only for current friends, as the Friends service already filters.
- E2EE: profile cards get a "Verify" action and DM channels a lock state that
  open the sibling thread's screens.

## 2. REST routes

Paths are relative to the bridge's API endpoint. "Fluxer caller" is the file
under `fluxer_app/src` that makes the call. "Relay" names the Relay server
route (always sent through `network::Command::Admin` with the right
`CommandOrigin` unless another `Command` is named) or the `Update` that answers.

### 2.1 Relationships (friends, requests, blocking)

| Fluxer call | Fluxer caller | Relay | Status |
| --- | --- | --- | --- |
| `POST /users/@me/relationships {username, discriminator}` (add by name) | `relationship/commands/RelationshipCommands.ts` | Friends service `POST /api/people/requests {handle}`; Fluxer's tag field is the Relay name, discriminator ignored | direct |
| `POST /users/@me/relationships/{id}` (send request to a known user) | same | `POST /api/friends/{relay_id}` on the server the user came from | direct |
| `PUT /users/@me/relationships/{id}` (accept) | same | `POST /api/friends/{relay_id}` (a reverse request accepts) | direct |
| `DELETE /users/@me/relationships/{id}` (remove friend, cancel or ignore request, unblock) | same | friend or request: `DELETE /api/friends/{id}`; blocked: `DELETE /api/blocks/{id}` | direct |
| `PUT /users/@me/relationships/{id} {type: 2}` (block) | same | `POST /api/blocks/{id}` | direct |
| `PATCH /users/@me/relationships/{id} {nickname}` (friend nickname) | same | not in Relay; kept in the local file | bridge |
| `GET /users/@me/relationships` | READY only in practice | `SocialState` from bootstrap | direct |
| bulk ignore requests | `BulkIgnoreFriendRequestsResponse` users | loop of `DELETE /api/friends/{id}` | direct |

Every Relay social route answers with the new `SocialState`; the bridge diffs
it against the last one and sends `RELATIONSHIP_ADD/UPDATE/REMOVE` (section 3),
then answers the REST call with 204. Relay's limit texts ("You have reached the
1,000 relationship limit", "Enter your friend's exact Relay name...") are passed
through as the error `message`.

### 2.2 DMs and groups

| Fluxer call | Fluxer caller | Relay | Status |
| --- | --- | --- | --- |
| `POST /users/@me/channels {recipient_id}` (open DM) | `channel/commands/PrivateChannelCommands.ts` | no server call; checks `direct_targets::actionable`, returns the DM channel for `(server, peer)`, sends `CHANNEL_CREATE` | bridge |
| `POST /users/@me/channels {recipients: [...]}` (new group) | same | Friends service `POST /api/conversations {name, kind: "group", member_ids}`; Fluxer sends no name and Relay requires one, so the bridge names it after the first members (cut to 64 characters) | direct |
| `PUT /channels/{id}/recipients/{user}` (add to group) | same | `POST /api/conversations/{id}/invitations {user_id}` (an invitation, see 1.3) | partial |
| `DELETE /channels/{id}/recipients/{user}` (remove from group) | same | owner: `PATCH /api/conversations/{id} {member_ids: rest}`; waiting invitation: `DELETE /api/conversations/{id}/invitations/{user}` | direct |
| `PATCH /channels/{id} {name}` (rename group) | `channel/commands/ChannelCommands.ts` | `PATCH /api/conversations/{id} {name}` (1 to 64 characters) | direct |
| `PATCH /channels/{id} {icon}` (group icon) | same | missing in Relay | missing |
| `DELETE /channels/{id}` on a GROUP_DM (leave group) | same | `DELETE /api/conversations/{id}` | direct |
| `DELETE /channels/{id}` on a DM (close DM) | same | no server state; the bridge hides it from the DM list until a new message | bridge |
| `PUT/DELETE /users/@me/channels/{id}/pin` (pin DM) | same | local file | bridge |
| `POST /users/@me/preload-messages {channels}` | `user/commands/UserCommands.ts` | last message per DM from `Command::History` (owned by messaging; this thread only lists the DM ids) | partial |
| group invitation accept / decline (new UI, see 1.3) | new Relay screen | `POST /api/group-invitations/{id}/accept` or `/decline` | direct |
| `GET /users/@me/channels` | `auth/.../useBotInviteDestinations.ts` (OAuth bot invite only) | not needed | hide |

### 2.3 Users and profiles

| Fluxer call | Fluxer caller | Relay | Status |
| --- | --- | --- | --- |
| `GET /users/@me` | `platform/state/AuthSession.ts`, `auth/state/AccountAccess.ts` | own `User` from the Friends service session (or first community) | direct |
| `PATCH /users/@me {global_name, bio, pronouns, accent_color, avatar, banner}` | `user/commands/UserCommands.ts` | `Command::SaveProfile` (display name, bio, `ProfileAppearance.pronouns/accent`, `ProfileAvatarChange::Prepared(bytes)` from the base64 avatar, `Remove` for `null`); banner: `PUT /api/assets/profile_banner/{user}`, sized 1200x480 as `assets_ui.rs` does. Sent to every connected server where the person has a profile, so the profile looks the same everywhere | direct |
| `PATCH /users/@me {username, email, password, new_password}` | same | username/email: hide (Relay names are fixed); password: see 2.6 | hide |
| `GET /users/{id}/profile?with_mutual_friends&with_mutual_guilds&guild_id` | `user/commands/UserProfileCommands.tsx` | `Command::FetchUserProfile` → `Update::ProfileLoaded`; mutual guilds = communities where the person is a member (bridge knows them); mutual friends = friends on the Friends service who are also friends of the person (Relay does not reveal others' friend lists: answered empty) | partial |
| `GET /users/check-tag` | same | Friends handle rules from `people.rs` (3 to 24 lowercase letters, digits, `_`) | bridge |
| `PUT /users/@me/notes/{id}` | `user/commands/UserNoteCommands.ts` | local file | bridge |
| `GET /users/@me/profile-badges/preview`, date of birth, age range, claim, premium reset, harvest | `user/...` | hide (Relay's "Download my data" is `Command::ExportAccount`, a Relay-only screen) | hide |

### 2.4 Presence and custom status

Fluxer sets status through the gateway (opcode 3, section 3.3), and custom
status through `PATCH /users/@me/settings {custom_status}`.

| Fluxer call | Relay | Status |
| --- | --- | --- |
| gateway op 3 `{status, afk, custom_status}` | `PUT /api/presence {status, text, expires_at}` on each connected server; `idle` → `away`, `online`/`dnd`/`invisible` unchanged | direct |
| `PATCH /users/@me/settings {status, status_resets_at, status_resets_to}` | same route; `status_resets_at` becomes `expires_at` for the text only (Relay has no timed status change); the reset itself is done by the bridge's timer | partial |
| `PATCH /users/@me/settings {custom_status: {text, expires_at, emoji_*}}` | same route, `text` and `expires_at`; emoji kept locally | partial |
| `PUT /users/@me/settings/voice-activity-sharing` | hide (Relay's game activity is its own screen) | hide |

### 2.5 Settings

| Fluxer call | Relay | Status |
| --- | --- | --- |
| `GET/PATCH /users/@me/settings` | local file with Fluxer's full default `UserSettingsResponse`; writes through `locale` → Relay's i18n language, `theme` → Relay's appearance, `afk_timeout` → Relay's idle timeout, `gif_auto_play`/`animate_emoji` → Relay chat preferences where they exist | bridge |
| `PATCH /users/@me/guilds/{id}/settings` and `/users/@me/guilds/@me/settings` (DMs) | local file; writes through to `NotificationPolicy` by scope: `message_notifications` 0 → `all`, 1 → `mentions`, 2 → `none`, 3 → default; `muted` + `mute_config.end_time` → `muted_until`; `channel_overrides[ch]` → scope `Target::Channel`; `@me` settings → `Target::Direct` scopes | bridge |
| `POST /users/@me/themes` (share a theme) | hide | hide |
| keybinds | stored by Fluxer's client in local storage; nothing on the server | none needed |

Global keybinds (push-to-talk while the window is not focused) are the voice
thread's; the WebView only sees in-window keys.

### 2.6 Sign-in, sign-up, sign-out, several accounts

Stage 1 covers the first sign-in. This thread adds the rest. Fluxer's client
keeps a token per account in local storage; in Relay's window that token is
only an opaque bridge handle. Real session secrets and remembered logins stay in
Rust (`credential_vault.rs`, Windows Credential Manager) and never enter the
WebView.

| Fluxer call | Fluxer caller | Relay | Status |
| --- | --- | --- | --- |
| `POST /auth/login {login, password}` (username login) | `auth/commands/AuthenticationCommands.ts` | `Command::Auth {request: AuthRequest{username, password}}`. Fluxer's username-instance form accepts `name@host`: the host is the community's address; a bare name means the community used last. The Relay account (Friends service) signs in on Relay's own start page (sibling thread) | direct |
| login answer `{mfa: true, ticket, totp}` then `POST /auth/login/mfa/totp {code, ticket}` | same | Relay answers `AUTHENTICATOR_REQUIRED`; the bridge returns Fluxer's MFA-required shape, then repeats `Command::Auth` with `second_factor` | direct |
| `POST /auth/webauthn/authentication-options`, `/auth/webauthn/authenticate` (passkey sign-in) | same | `Command::PasskeySignIn {url}` (Windows Hello runs in Rust; Fluxer's browser WebAuthn is not used) | partial |
| `POST /auth/register` | `auth/commands/AccountEntryCommands.ts` | `Command::Auth {register: true}` with the invite code (Relay sign-up needs an invite or a Relay account) | partial |
| `POST /auth/logout` | `platform/state/auth_session/AuthSessionDependencies.ts`, `auth/utils/AccountSwitcherModalUtils.tsx` | `Command::Logout`; "Remove account" in the switcher also `Command::ForgetCommunity` | direct |
| `GET /auth/sessions`, `POST /auth/sessions/logout` | `auth/commands/AuthSessionCommands.ts` | `GET /api/sessions`, `DELETE /api/sessions/{id}` per server | direct |
| account switcher (several accounts) | `auth/...AccountSwitcher...` | Fluxer's switcher is hidden (`ui/fluxer-patches/people/001-hide-account-switcher.patch`: the user-menu entry, its keybinds and the nagbar action). Relay accounts are switched in the Relay-only "Relay account" flow (sibling thread); the page then signs in again through `POST /auth/login`. Servers inside one account are Fluxer guilds, switched with `Core::on_server` | hidden, Relay flow |
| "remember me" | Fluxer stores the token | `Command::RememberSession` / `RememberNextLogins`, kept in the Windows vault | direct |
| `PATCH /users/@me/password`, password change flow | `user/...` | `PATCH /api/password` (with Relay's confirm-it's-you rule, `CONFIRMATION_REQUIRED`) | direct |
| TOTP enable/disable, backup codes | Relay's own section in the Account tab (`relay_only_two_step.rs`) | `/api/authenticator` GET/POST, recovery codes | direct. Fluxer's own card stays hidden: it makes the secret in the page, Relay's server makes its own |
| passkeys list/add/remove | `user/...WebAuthn...` | `Command::Passkey`, `/api/passkeys`, `/api/passkeys/{id}` | partial |
| forgot/reset password | `auth/...` | `Command::ResetPassword` with a reset or recovery code (Relay has no email) | partial |
| email verify, email change, SSO, IP authorization, handoff, passkey bridge, sign-in link, username suggestions | `auth/...` | hide | hide |

### 2.7 Mentions inbox

Moved to the messaging area (agreed 11 Dec): `/users/@me/mentions...`,
`/read-states/...`, saved messages, saved media and
`/users/@me/preload-messages` are answered there, together with READY's
`read_states`. The people area returns `None` for them.

### 2.8 Media: avatars and banners

Fluxer loads `{media}/avatars/{user}/{hash}.webp?size=N` and
`{media}/banners/{user}/{hash}.webp?size=N`. The bridge serves them on the media
endpoint: `hash` is the profile `version` in hex (so a new avatar is a new URL),
bytes come from `Command::FetchAvatar` / `Command::FetchAsset` (profile banner),
returned as PNG whatever the extension says. Default avatars are Fluxer's
bundled images (`AvatarUtils.ts`), no server call. The bytes come through
`Command::FetchAssetBytes` (`guild_images.rs`), four at a time; the rest wait.

## 3. Gateway

### 3.1 READY fields from this area

| READY field | Relay source |
| --- | --- |
| `user` (`UserPrivate`) | own `User` + profile; required Fluxer fields filled with fixed defaults (`email: null`, `mfa_enabled` from `/api/authenticator`, `premium_type: 0`, `verified: true`, `flags: 0`...) |
| `relationships` | `SocialState` of the Friends service + per-community (1.2) |
| `private_channels` | DMs (1.3) and groups from `Bootstrap.conversations` of kind `group` |
| `users` | every user named in relationships and private channels |
| `presences` | `Bootstrap.presence` and `group_presence` (`away` → `idle`) |
| `user_settings` | local file (2.5), `status`/`custom_status` from own presence |
| `user_guild_settings` | local file / `NotificationPolicy` (2.5) |
| `notes`, `pinned_dms` | local file |
| `read_states` for DMs | `Bootstrap.read_states` with `peer_id` (the messaging thread maps sequences to message ids) |

### 3.2 Dispatch events from this area

| Event | Sent when |
| --- | --- |
| `RELATIONSHIP_ADD` / `RELATIONSHIP_UPDATE` / `RELATIONSHIP_REMOVE` | a new `SocialState` (from a route answer, `Update::Bootstrap` or `Update::CommunityBootstrap` after the server's `members` event) differs from the last |
| `PRESENCE_UPDATE` | presence in a new bootstrap differs; group presence events |
| `USER_UPDATE` | own profile saved (`Update::ProfileSaved`) |
| `USER_SETTINGS_UPDATE`, `USER_GUILD_SETTINGS_UPDATE` | a settings PATCH was stored |
| `USER_NOTE_UPDATE`, `USER_PINNED_DMS_UPDATE` | local file changed |
| `CHANNEL_CREATE` (DM / GROUP_DM) | a DM opened, a group created or accepted |
| `CHANNEL_UPDATE` | group renamed |
| `CHANNEL_DELETE` | group left, or removed from it |
| `CHANNEL_RECIPIENT_ADD` / `_REMOVE` | group member list changed in a new bootstrap |
| `RECENT_MENTION_DELETE` | a mention hidden locally |
| `AUTH_SESSION_CHANGE` | sign-out or account switch |

`USER_CONNECTIONS_UPDATE`, `WEBAUTHN_CREDENTIALS_UPDATE` (Fluxer's browser
passkeys), `OPERATOR_PASS_UPDATE`: never sent.

### 3.3 Client-to-bridge opcodes from this area

| Opcode | Mapping |
| --- | --- |
| 3 `PRESENCE_UPDATE` `{status, afk, mobile, custom_status}` | 2.4 |

## 4. Things Relay is missing for this area

None of these block the switch; each is answered as described above.

1. Friend nicknames, notes on users, pinned DMs, hidden mentions: no server
   storage (kept on the PC, per account).
2. Group icons.
3. Server-side user settings and sync between PCs (Relay keeps settings per PC
   today; unchanged).
4. Relationship timestamps (`since`).
5. Mutual friends on a profile (Relay keeps others' friend lists private).
6. Timed status reset (bridge timer instead).
7. Emoji in custom status.

## 5. Fluxer UI to hide in this area

Premium and gifts, Operator Pass, connected accounts, OAuth applications and
authorized apps, email change and verification, SSO, date of birth and age
range, data harvest (Relay has its own export screen), push subscriptions,
theme sharing, personal-notes DM, profile badges, voice activity sharing.

## 6. Code

Pure layer: `crates/relay-fluxer-bridge/src/people/` (see
`docs/fluxer-bridge/extension-points.md` for how areas plug in).

| File | What it does |
| --- | --- |
| `mod.rs` | `View` (the bootstraps of every signed-in server, the person's own Fluxer id, the local file), user id mapping, `can_message` (same rule as `direct_targets::actionable`), ISO times, `ready()` |
| `users.rs` | UserPartial, UserPrivate, profile, avatar and banner hashes, media paths |
| `relationships.rs` | relationship list, precedence, first-seen times, `RELATIONSHIP_*` diff |
| `channels.rs` | DM and group channels, the DM list, group invitations, `CHANNEL_*` diff |
| `presence.rs` | status mapping, presence list and diff, opcode 3 and status patches to `PUT /api/presence` per server |
| `local.rs` | the per-account file, Fluxer's default settings (locale from the PC's language until the person picks one), notification settings and their Relay policies |
| `auth.rs` | `/auth/...`: sign-in with `name@host`, the TOTP step, sign-up, sign-out, sessions |
| `routes.rs` | `route()`: every REST route above as a `Plan` (answer now, Relay calls, save profile, sign-in) |
| `mod.rs` `notification()` | cleans a notification the page asks Rust to show; the address must stay inside the page |

Wiring: `crates/relay-client/src/fluxer_bridge/people.rs` (sends the plans to
Relay's core, answers the page, READY and diffs, the `people.*` invoke
methods `groupInvitations`, `answerGroupInvitation`, `notify`, the profile
avatar and banner pictures, native notifications and their clicks).

Route ownership (agreed with the foundation and messaging threads): each
area answers only its own list and returns `None` for everything else. This
area has `/auth`, `/users` (minus messaging's read-state, mention, saved and
preload routes) and `/relationships`, and under `/channels/{id}` only the DM
or group itself (`PATCH`, `DELETE`) and its `/recipients/{user}`. Messages,
typing and pins in DMs and groups are messaging's.

## 7. Tests (run on Linux, no Windows PC)

The pure mapping functions (Relay types in, Fluxer JSON out; Fluxer request in,
Relay request out; old/new state in, gateway events out) are tested with plain
Rust unit tests. The JSON they produce is checked against Fluxer's zod schemas
(`packages/schema`) by the foundation's contract test once it exists.

Live check (12 Dec, Linux, relay-server community + relay-web loopback +
Fluxer's built client in Chromium): sign-in, friends list, Pending tab,
accepting a request, opening a DM, Do Not Disturb, blocking and unblocking,
removing a friend and asking again by id, a note on a user, settings saved to
the local file, and a profile save (display name, bio, pronouns, avatar and
banner picture all on the Relay server afterwards). Adding friends by name and
groups answer "sign in to your Relay account" without the Friends service,
which needs an account provider and cannot run locally. Toasts only appear on
Windows.
