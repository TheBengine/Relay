# Keeping level with the present window

**Ours is level with `main` at `05cc89c6` (24 December 2026).** Fluxer itself is still at the commit in
`scripts/build-web-ui.sh` (`506ff4b1`); as long as that line does not change, only Relay's own changes have to be followed.

## Taking over what is new

1. See what changed, from the root of the repository. Everything the present window is made of lies in these places:

   ```bash
   git fetch origin main
   git log --oneline 05cc89c6..origin/main -- ui ':!ui/window' scripts/build-web-ui.sh
   git diff 05cc89c6 origin/main -- ui ':!ui/window' scripts/build-web-ui.sh
   git log --oneline 05cc89c6..origin/main -- crates/relay-client/src/fluxer_bridge crates/relay-fluxer-bridge
   ```

   The last one is the program behind both windows. A new answer there can switch on something the window already
   knew (as `GET /experiments` did with polls), without any change under `ui/`.
2. For each change: which file of the source does it touch, and which Rust file is written from it?
   `grep -rn "From fluxer_app/src/.*<File>" crates` finds it; Relay's own files are in `ui/fluxer/relay`.
   Search in ours for the behaviour, not only the name: some faults were never carried over.
3. Write what is missing, with the source's test if it has one, and the row in the table below.
4. Build the present window and its programs from that commit, and use them as the reference:

   ```bash
   rustup target add --toolchain 1.100.1 wasm32-unknown-unknown      # or the build stops at the compiler of its own
   scripts/build-web-ui.sh --out <web> --work <somewhere with 6 GB>  # in a worktree of main; about 11 minutes, later 3
   cargo build --locked -p relay-server -p relay-client --no-default-features --features \
     relay-client/web-ui-loopback,relay-client/qa-loopback-identity,relay-server/qa-loopback-identity --bin relay-server --bin relay-web
   ```

   Put them in a folder like `$RW_HOME`, with `web/` and `bin/` new and links to the rest of the old one.
5. Compare the areas that changed, both windows drawn anew: `RW_HOME=<that folder> scripts/compare-live.sh composer/`.
   The saved pictures in `$RW_HOME/reference` are of 2.1.0 and do not know what came later.
6. Give the others the new reference: `web/` and `bin/` as `.tar.xz` in parts, with `SHA256`, in
   `/mnt/project-files/rust-window/kit/main-<commit>`, and that name as `PRESENT` in `scripts/setup.sh`.
7. Merge `main` into the branch, and write the new commit at the top of this file.

A change of Fluxer's commit is another matter: compare the two versions of `fluxer_app/src` and `packages/`, file by file,
through the same `From …` lines, and make `css` and the texts anew from the new source.

## The last comparison

24 December 2026, all 17 areas (407 screens), both windows drawn live, the present one from `28fea39e` (up to `f09a9d5b`
only the bridge changed): no real difference in the pictures. What the numbers show is time and chance, in both
windows: the made-up people go offline after a while, invitation links are random, and the list on the left of the
settings is scrolled by the test's own clicking. Known difference in what is sent: saving a voice channel (`CHOICES.md`, `area-community`).
Tried by hand in both with the same outcome: dragging channels within and between categories, who voted, who reacted,
the reply mention preference across a reload.

## Since 2.1.0 (`a56ae383`)

| Change in the present window | Ours |
| --- | --- |
| `foundation/004`: no compression between the window and Relay, so that the first connection is kept | never compressed |
| `guild_admin/010`: an emoji's new name is sent once | sent once from the beginning |
| `messaging/0008` and `GET /experiments` (PR 97): "Create poll", at least two different answers | written 24 December: `area-composer/src/dialogs/{create_poll_modal,poll_form,use_poll_draft}.rs`, `state/src/messaging/polls_rollout.rs` |
| `messaging/0009`: messages are asked for again after a new session | had the fault; repaired 24 December in `message_commands/fetching.rs` |
| `voice/018`, `voice/019`: the menus of a call set Relay's own devices, volumes and noise (PR 103, 105) | `area-calls/src/state/relay_{devices,call_audio}.rs` |
| `RelayAudioSettings.ts`: read the settings again when something outside the page changed them | the same |
| `RelayAudioSettings.ts`: the live meter of the microphone (PR 106) | the same |
| Scrolling forward after a jump (PR 108), channels land where they are dropped, who reacted or voted, reply mention preference (PR 100, 101) | in the bridge; tried with ours |
| Groups of friends load and send (PR 97), typing and reactions in encrypted chats | in the bridge, nothing to do in the window |
| `RelayCallNotices.ts`: whoever rings hears that nobody answered, also before their first call (PR 113) | slot `START_CALL_NOTICES` |
| Channels never read on this PC are marked as read (PR 116), the window waits for this PC's own server (PR 115) | in the bridge |
| Letters typed at once in the quick switcher and when editing, one page load at a start (PR 118) | the letters were repaired here first; the page load is in Relay itself |
| `messaging/0010`, `window/001`, `RelayForwardNotice.tsx`: messages are forwarded, with a warning before an encrypted one goes to a place that is not (PR 122) | the window was written; "Forward" in the bar, the menu and the picture viewer, and `area-actions/src/message/forward/relay_forward_notice.rs`. Found on the way: a forwarded picture stayed a file, because its size, which comes a moment later, did not count as a change (`Message::eq`). `scripts/compare-live.sh forward/` compares it; the order of several files is random in both |
| `guild_admin/012`, the new `guild_admin/004`, `RelaySendInvite.ts` and `relayInvitationAction` (PR 122): "Invite" beside a friend, in the menus of a person too, and a click on a Relay invitation | written 24 December: `area-channels/src/invite/`, `state/src/relay/relay_send_invite.rs`, `relay_invitation_action`; 22 steps between three people (`steps-between.js`, `invite/`) in both windows from `05cc89c6`: the same |
| `guild_admin/011` and `002`: the owner can hand the community to someone else, has the crown, and is an administrator like others (PR 122) | `area-community/src/guild/{transfer_ownership_modal,tabs/owner_transfer_section}.rs`, `shared/src/user_card.rs`, `Guild::is_owner`, `base/src/perm.rs`; compared with `scripts/compare-drive.sh owner` |
| Two-step sign-in in the Account settings: block `qr`, lines kept in `.mono` (PR 122) | `ui/src/components/qr_code` makes the same squares as `qrcode` 1.5.4 (`made_by_qrcode.txt`, written by that library) |
| `window/004`: private calls only between friends: no menu entry, grey buttons, a shortcut that does nothing (PR 127) | `Relationships::can_call`, `area-calls/src/components/call_buttons.rs` |
| `window/005`, `RelayCallAttempt.ts`, `RelayDevices.ts`, `VoiceSections.tsx`: a private call may ring to its end, ends at once when it is declined, hanging up and muting reach Relay while it rings, a friend in another call is said to be busy, a device saved by name is listed once (PR 128) | found by the call test of this window and written here first: `area-calls/src/engine/{connection,media_engine,local_audio}.rs`, `commands/call_utils.rs`, `voice_sections.rs`; `scripts/test-accounts-and-servers.py groups` tries both windows |
| `RelayRestart.ts`: only errors, notes and texts are repeated (PR 122) | the same from the beginning |
| `relay_only/017`, `RelayRoute.ts`, `RelayRouteSign.tsx`: the line above the person's name says which way Relay reaches the server on screen | `area-relay/src/relay/{state/relay_route,components/relay_route_sign}.rs`, slot `RELAY_ROUTE_SIGN` |
| `window/008`, `RelaySharePicker.tsx`: notifications are on until switched off, no address of the page on the start screen, the sound of a shared window is chosen above the pictures | the same: `state/src/notification`, `area-relay/src/layout/auth_layout.rs`, `area-calls/src/relay/share_picker.rs` |
| `RelayAccountStart.tsx`: every way in stands on the start screen, the guest page is gone | the same: `area-relay/src/relay/screens/relay_account_start.rs` |

Only in ours, on purpose: plain words and a button in an empty friends list, "Friend's username" in the field for adding
one, "Send this link to a friend" when no friend is listed, no "mobile push notifications" for a folder, and no
"Refresh and try again", as the window has nothing to refresh.
