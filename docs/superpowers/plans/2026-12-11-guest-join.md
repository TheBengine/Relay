# Guest Join Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A person with a valid invitation joins a Relay server with only a name, the owner can switch that off, and an invitation link can name a channel and survive the download.

**Architecture:** A guest is an ordinary `users` row with `role = 'guest'` and a password value that never verifies, so sessions, encryption devices, voice and removal work unchanged. The owner's switch is a replicated `metadata` key. The client core gains one invitation version, three commands and a first-start clipboard check; the egui UI only calls them.

**Tech Stack:** Rust, axum, rusqlite (server); Rust, egui, reqwest (client); serde types in `relay-protocol`.

**Spec:** `docs/superpowers/specs/2026-12-11-guest-join-design.md`

## Global Constraints

- Guest joining is on when `metadata.guest_access` is absent or `on`; only the value `off` switches it off.
- `GUEST_ROLE` is the string `guest`. The stored password value for a guest is `!guest-account-cannot-sign-in`.
- At most 50 active guests; no guest when the server has 64 or more active members.
- A guest has permission bits 15 (read, send, join, stream) and nothing else, whatever roles say.
- `SCHEMA_VERSION` becomes 35; migration 35 only re-creates the metadata replica triggers.
- Invitation links without a channel stay byte-identical to today's (versions 1 to 5). Version 6 is written only when a channel is set.
- Nothing joins a server or a call, and no microphone opens, without a click.
- The repository is not rustfmt-clean and has CRLF files: never run `cargo fmt` on a crate; keep each file's line endings.
- Server tests run on Linux: `CARGO_TARGET_DIR=/tmp/relay-target cargo test -p relay-server <name>`. Client code is checked on Linux with `cargo check -p relay-client --no-default-features` (after `apt-get install -y libasound2-dev`); client tests run in the Windows CI job.

## Review Focus

1. A name with no ASCII letters ("🎮", "Ødis") must still join: the derived username falls back to `guest-NNNN` and the display name keeps the original.
2. Two guests posting the same name at the same moment: the second gets 409 "name in use", never a 500 from the UNIQUE index, and its invitation use is not consumed.
3. Guests switched off between the server check and the click: 403 with code `guests_off`, the invitation is not consumed, and the client shows the account form.
4. A link whose `ch` names a channel that was deleted or that the person cannot see: the join succeeds and lands on the default channel, with no error.
5. A clipboard holding megabytes of text, or a non-invitation, at first start: ignored without delay or message, and never stored.

(1, 2, 3 are pinned in Task 3; 4 in Task 8; 5 in Task 9.)

---

### Task 1: Protocol types

**Files:**
- Modify: `crates/relay-protocol/src/lib.rs` (next to `AuthRequest`)

**Interfaces:**
- Produces: `pub const GUEST_ROLE: &str = "guest";`
  `pub struct GuestJoinRequest { pub name: String, pub invite: String }`,
  `pub struct GuestKeepRequest { pub username: String, pub password: String }`,
  `pub struct GuestAccess { pub enabled: bool }`. All `Serialize + Deserialize + Clone`, `deny_unknown_fields`; the two requests get a hand-written `Debug` that prints no invite or password, like `AuthRequest`.

- [ ] Step 1: test `guest_requests_never_print_secrets` in the protocol crate's test module: `format!("{:?}", GuestJoinRequest{name:"Ann".into(),invite:"SECRET".into()})` contains `Ann` and not `SECRET`; same for the password of `GuestKeepRequest`.
- [ ] Step 2: run `cargo test -p relay-protocol guest_requests` and see it fail to compile.
- [ ] Step 3: add the constant and types.
- [ ] Step 4: run it again, PASS.
- [ ] Step 5: commit.

### Task 2: The owner's switch, health flag, replication, restore

**Files:**
- Create: `crates/relay-server/src/guests.rs`, `crates/relay-server/src/guests/tests.rs`
- Modify: `crates/relay-server/src/lib.rs` (mod, routes, `health`), `community.rs` (`SCHEMA_VERSION`, migration 35, `restore_database`), `replica.rs` (`METADATA_KEYS`)

**Interfaces:**
- Produces: `guests::enabled(db: &Connection) -> bool`;
  `guests::get_access` (`GET /api/settings/guests`) and `guests::put_access` (`PUT /api/settings/guests`, body `GuestAccess`), both require `PERMISSION_ADMIN`; the PUT audits `server.guests` with target `on`/`off` and notifies `"channels"`.
  `/api/health` field `guest_join: bool` = `enabled && !config.people && users exist`.

- [ ] Step 1: tests in `guests/tests.rs`:
  - `guests_are_on_until_the_owner_switches_them_off`: fresh server with an owner: health `guest_join == true`; `PUT {"enabled":false}` as admin gives 200, health false, `GET` gives `{"enabled":false}`; a member's GET and PUT give 403; the audit log has `server.guests`/`off`.
  - `a_server_without_an_owner_offers_no_guest_join`: health `guest_join == false` before the first signup.
  - `the_switch_is_replicated_and_survives_an_older_backup`: `replica::METADATA_KEYS.contains(&"guest_access")`; switch off, restore a backup taken before the switch, `guests::enabled` is still false.
  - `migration_35_refreshes_metadata_triggers`: open a database, set `user_version` 34 and drop trigger `replica_metadata_insert` (name from `replica::trigger_definitions`), run `migrate_database`, the trigger exists again and its SQL contains `guest_access`.
- [ ] Step 2: run `cargo test -p relay-server guests::`, FAIL.
- [ ] Step 3: implement. Migration arm `GUEST_SCHEMA => crate::replica::refresh_upload_metadata_triggers(&tx)?` with `const GUEST_SCHEMA: u32 = 35`. In `restore_database`, read `guest_access` from the current database before the swap and write it into the restored one when it is `off` (beside the device-revocation carry-over).
- [ ] Step 4: run `cargo test -p relay-server guests:: replica:: server_settings::`, PASS.
- [ ] Step 5: commit.

### Task 3: Joining as a guest

**Files:**
- Modify: `crates/relay-server/src/guests.rs`, `guests/tests.rs`, `lib.rs` (route `POST /api/guest`, the unauthenticated path list and the `signin` list in `rate_limit`)

**Interfaces:**
- Consumes: `guests::enabled`, `GuestJoinRequest`, `GUEST_ROLE`.
- Produces: `guests::join` returning `Session`; `pub(crate) const NO_PASSWORD: &str = "!guest-account-cannot-sign-in"`; `pub(crate) const MAX_GUESTS: u32 = 50`; `pub(crate) const MAX_MEMBERS_FOR_GUESTS: u32 = 64`; `guests::is_guest(db, user_id) -> ApiResult<bool>`; `guests::name_in_use(db, name: &str, except_user: Option<&str>) -> ApiResult<bool>` (case-insensitive against username and display name of every member whose status is not `removed`); `guests::username_for(db, name: &str) -> ApiResult<String>`.

- [ ] Step 1: tests:
  - `a_guest_joins_with_a_name_and_an_invitation`: 200; `user.role == "guest"`; `user.profile.display_name == "Søren K"`; username matches `^soren-k-\d{4}$`; bootstrap with the token works; the invite's `remaining_uses` dropped by one; `member_invitations` has the row; a system event `joined` exists; `POST /api/login` with that username and any password is 401.
  - `a_guest_needs_a_valid_invitation_exactly_once`: empty, wrong and used-up codes give 403 and create no user.
  - `guests_off_refuses_before_spending_the_invitation`: 403, body code `guests_off`, uses unchanged. (Review Focus 3)
  - `a_guest_cannot_be_the_first_owner_or_join_friends`: empty server 403; a people-service state 403.
  - `a_guest_name_must_be_free_and_plain`: names of 1 and 33 characters, with a control character or U+202E give 400; a name equal ignoring case to a member's username, or to a member's display name, gives 409 and spends nothing; the same name twice gives 200 then 409. (Review Focus 2)
  - `a_name_without_ascii_letters_still_joins`: "🎮🎮" joins, username matches `^guest-\d{4}$`, display name kept. (Review Focus 1)
  - `guests_stop_at_the_caps`: with `MAX_GUESTS` guest rows inserted directly, the next join is 409; with 64 active members inserted directly, 409.
- [ ] Step 2: run `cargo test -p relay-server guests::`, FAIL.
- [ ] Step 3: implement `join`. Order inside one transaction: people/first-user/switch checks, name validation, name in use, caps, redeem invitation (the `UPDATE invites … remaining_uses>0` statement of `register`), inserts, `new_session`. Then `state.notify("members", None, Some(id), None)`. A refusal returns before `tx.commit()`, so nothing is spent.
  `username_for`: lower-case ASCII letters and digits kept, every other run of characters becomes one `-`, trimmed of `-`, cut to 27 characters, `guest` when shorter than 2, then `-` and four random digits; retry up to 8 times on a taken name.
- [ ] Step 4: run, PASS.
- [ ] Step 5: commit.

### Task 4: What a guest may not do

**Files:**
- Modify: `roles.rs` (`permissions`, `set_member_roles`), `community.rs` (`edit_member`, `access_facts`), `profiles.rs` (`update_profile`), `password_reset.rs` (`issue_reset`, `issue_recovery`), `guests/tests.rs`

**Interfaces:**
- Consumes: `guests::is_guest`, `guests::name_in_use`, `GUEST_ROLE`.

- [ ] Step 1: tests:
  - `a_guest_has_member_rights_and_nothing_more`: a guest sends a message in the default channel (200), cannot create an invitation (403), cannot be given a community role that grants `PERMISSION_INVITES` (`PUT` member roles 400/403), and after a role row is inserted directly `roles::permissions` is still 15.
  - `a_guest_cannot_be_promoted_but_can_be_removed`: admin `PATCH /api/members/{guest}` with `{"role":"moderator"}` gives 400 with "keep their place"; a moderator's `{"status":"removed"}` gives 200 and the guest's token then fails.
  - `channel_rules_for_members_bind_guests`: a `channel_permissions` row for subject role `member` with permissions `PERMISSION_READ` makes a guest's send 403.
  - `a_guest_cannot_rename_to_a_name_in_use`: profile update to a member's username is 409; to a free name is 200.
  - `a_guest_gets_no_reset_or_recovery_code`: admin `issue_reset` for a guest is 403; the guest's own `issue_recovery` is 403.
- [ ] Step 2: run, FAIL.
- [ ] Step 3: implement. `permissions`: return `Ok(15)` for `GUEST_ROLE` after `active_user`. `edit_member`: when the target is a guest, `input.role` other than `None`/`guest` is refused; the moderator rule treats `guest` like `member`; the stored role stays `guest`. `access_facts`: look up the base-role rule with `member` when the role is `guest` (keep `base_role` as stored for the explanation).
- [ ] Step 4: run `cargo test -p relay-server guests:: roles effective_access`, PASS.
- [ ] Step 5: commit.

### Task 5: Keep my place

**Files:**
- Modify: `guests.rs`, `guests/tests.rs`, `lib.rs` (route `POST /api/guest/keep`)

**Interfaces:**
- Produces: `guests::keep`, body `GuestKeepRequest`, returns `User`. Uses `validate_auth`-equivalent rules, `plain_username`, `password_policy::validate`, the `password_jobs` permit and `seal.seal_password` exactly as `register` does. Username must be free or the guest's own. Sets `password_hash`, `role='member'`, `username`; audits `guest.kept`; notifies `"members"`.

- [ ] Step 1: test `a_guest_keeps_their_place_with_a_password`: 200, role `member`, same user id, the same token still works, `POST /api/login` with the new username and password works, the user's `crypto_devices` rows (insert one directly first) are untouched; a second call is 403 (no longer a guest); a member calling it is 403; a taken username is 409; a 9-character password is 400.
- [ ] Step 2: run, FAIL.
- [ ] Step 3: implement.
- [ ] Step 4: run, PASS.
- [ ] Step 5: commit.

### Task 6: Expiry

**Files:**
- Modify: `guests.rs`, `guests/tests.rs`, `lib.rs` (maintenance loop, after `DELETE FROM sessions WHERE expires<=?`)

**Interfaces:**
- Produces: `guests::expire(state: &AppState) -> ApiResult<Vec<String>>` (ids removed). Called every sixth tick of the 10-second loop.

- [ ] Step 1: test `a_guest_without_a_session_is_removed`: join a guest, call `expire` (nothing removed), delete its session, call `expire`: returns its id, membership is `removed`, a `left` system event exists, the device directory (as seen by the admin) no longer lists a device inserted for it; a member without sessions is untouched; a second call removes nothing.
- [ ] Step 2: run, FAIL.
- [ ] Step 3: implement (one transaction for the status changes; then `state.remove_voice` and one `notify("members", …)` per removed guest).
- [ ] Step 4: run `cargo test -p relay-server` (whole server suite, the first full run), PASS.
- [ ] Step 5: commit.

### Task 7: Invitation version 6

**Files:**
- Modify: `crates/relay-client/src/invitation.rs` (and its test module)

**Interfaces:**
- Produces: `Invitation.channel: Option<String>`; `Invitation::with_channel(self, channel: Option<&str>) -> Result<Self, String>` (1 to 128 characters of ASCII letters, digits, `-`, `_`; error "This invitation has an invalid channel."); `link()` writes `v=6` and `&ch=` in the query when `channel` is set.

- [ ] Step 1: tests:
  - `version_6_carries_a_channel_and_round_trips`: plain, with proof, with alternatives and with an authority pin; `parse(link()).channel` equal; the https wrapper form (`browser_link` or equivalent) with `ch` in the fragment parses to the same invitation.
  - `links_without_a_channel_are_unchanged`: for each existing fixture `link()` equals the previous string and contains no `v=6`.
  - `a_channel_is_refused_outside_version_6_and_when_malformed`: `v=5…&ch=x` is "unexpected or repeated fields"; `ch=` empty, 129 characters or `a/b` is refused.
- [ ] Step 2: add the field and code. (Tests cannot run on Linux.)
- [ ] Step 3: `cargo check -p relay-client --no-default-features`, clean.
- [ ] Step 4: commit.

### Task 8: Client core commands, server check, landing

**Files:**
- Modify: `crates/relay-client/src/connection_setup.rs` (`ServerSummary`), `network.rs` (`Command`, `Update`, worker), `app_update.rs` (landing)
- Create: `crates/relay-client/src/guest_join.rs` (pure helpers and their tests)

**Interfaces:**
- Produces: `ServerSummary.guest_join: bool` (`#[serde(default)]`).
  `Command::GuestJoin { authority: Option<RoutePin>, url: String, expected_server_id: Option<String>, name: String, invite: String, request_id: u64 }`,
  `Command::GuestKeep { origin: CommandOrigin, username: String, password: String }`,
  `Command::GuestAccess { origin: CommandOrigin, set: Option<bool> }`,
  `Update::GuestAccess { origin: CommandOrigin, enabled: bool }`, `Update::GuestKept { origin: CommandOrigin, user: User }`.
  `guest_join::Landing { server_id: String, channel: String }` and `guest_join::land(landing: &Landing, server_id: &str, channels: &[Channel]) -> Landed` where `enum Landed { Text(String), Voice(String), Nowhere }`.
  `guest_join::valid_name(input: &str) -> Result<String, &'static str>` (the server's name rule, for the form).

- [ ] Step 1: tests in `guest_join.rs`: `landing_picks_the_named_channel_only_on_its_own_server` (text → `Text`, voice → `Voice`, other server id → `Nowhere`); `a_missing_channel_lands_nowhere` (Review Focus 4); `names_follow_the_server_rule`.
- [ ] Step 2: implement. `GuestJoin` shares the pre-flight of `Command::Auth` (extract it into one function both arms call) and posts `GuestJoinRequest` to `/api/guest`, then `adopt_session_checked`. The app keeps `Option<Landing>` set when a join starts from an invitation with a channel and applies `land` on that server's first `Update::Bootstrap`: `Text` sends `Command::Select(Target::Channel)`, `Voice` selects nothing and raises the "Join call" notice (Task 10), then the landing is cleared.
- [ ] Step 3: `cargo check -p relay-client --no-default-features`, clean.
- [ ] Step 4: commit.

### Task 9: The invitation is found at first start

**Files:**
- Modify: `crates/relay-client/src/invitation_clipboard.rs`, `app.rs` (`App::new`)

**Interfaces:**
- Produces: `invitation_clipboard::first_start_invitation(fresh: bool, source: &mut dyn ClipboardSource) -> Option<Invitation>`: reads only when `fresh`, ignores text longer than `invitation::MAX_INPUT_BYTES` without parsing, returns a parsed invitation or `None`. `fresh` = no saved community, empty profile name and username, no Relay account, no invitation from the command line.

- [ ] Step 1: tests: `a_fresh_profile_finds_an_invitation_once` (the fake source counts one read); `a_used_profile_never_reads_the_clipboard` (zero reads); `other_or_huge_text_is_ignored` (a 5 MB string and "hello" give `None`). (Review Focus 5)
- [ ] Step 2: implement; in `App::new` feed the result into `invitation_launch::Pending::initial` when the launch brought none.
- [ ] Step 3: `cargo check`, clean. Update the module comment: the clipboard is read at start-up only in this one case.
- [ ] Step 4: commit.

### Task 10: egui surface

**Files:**
- Modify: `onboarding_ui.rs` (guest form, skip the name step when an invitation waits), `admin_ui.rs` or the server settings page (switch), `members_ui.rs` and the profile card (label), `settings_pages.rs`/account page (keep my place, sign-out confirmation), `channel_sidebar.rs` (menu "Copy invitation to this channel"), `app_update.rs` (updates)

**Interfaces:**
- Consumes: everything from Tasks 7 to 9.

- [ ] Step 1: join form. When `setup.result` is `Ok(summary)` with `summary.guest_join` and `central_account.account` is `None` and the flow is registering: heading "Join {server}", field "YOUR NAME", primary button "Join", link "Use an account instead". Errors from the server are shown under the field; `guests_off` switches to the account form.
- [ ] Step 2: switch "Let people join with only a name" with the line "They still need an invitation. Guests are labelled and cannot invite others." It reads with `GuestAccess { set: None }` when the page opens.
- [ ] Step 3: "Guest" label; "Keep my place" form; sign-out confirmation text "You joined as a guest. If you sign out, your place and your messages on this PC are gone. Keep your place first?".
- [ ] Step 4: "Join call" notice for `Landed::Voice`; channel menu item that asks for an invitation and copies its link with the channel.
- [ ] Step 5: `cargo check`, build the Linux client and capture the join form and the switch with the recipe in project memory (`linux-screenshots.md`).
- [ ] Step 6: commit.

### Task 11: Documentation

**Files:**
- Modify: `docs/encryption.md` (section "Guests"), `GUIDE.md` (joining), `README.md` if it lists the joining steps, `docs/versioning.md` or the release notes file if one exists (line: "After this update people with an invitation can join with only a name. Switch it off under Server settings.")

- [ ] Step 1: write; run `python scripts/test-data-privacy.py` and any doc-checking script the CI workflow runs.
- [ ] Step 2: commit, push, open the draft pull request.
