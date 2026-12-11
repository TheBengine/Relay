# Join without an account: guests, the server's choice, and links that find the channel

11 December 2026. Branch `claude/project-thread-wiilrk`.

## Intent

Benjamin's handwritten wish list (photo, 11 December) asks for four things that
belong together:

- "Download Relay! Intet krav til account, kun midlertidigt kaldenavn": a friend
  downloads Relay and joins with nothing but a temporary nickname.
- "Man kan vælge om account er påkrævet (for server)": the server decides
  whether an account is required.
- "Generel nem opsætning & start": getting started is easy in general.
- "Kanal findes automatisk efter download via invite link": after downloading
  through an invitation link, Relay finds the right channel by itself.

The picture behind it: someone sees in Discord that a Relay call is live, clicks
the link, installs Relay and is in the right channel a minute later, having
typed only a name. (The Discord side is another thread's work.)

Today a newcomer needs eight steps: open the link, download, install, go back to
the browser page, choose "Open Relay", choose a name, wait for the server check,
then either sign in to a Relay account or invent a username and a password of at
least ten characters for this server.

## Goals

1. A person with a valid invitation can join with only a name ("guest").
2. The owner can switch guest joining off ("account required").
3. An invitation link can name a channel; after joining, Relay opens it.
4. An invitation survives the download and installation, so the newly installed
   Relay opens on it without a second trip to the browser.
5. The logic lives in the server and the client core (`network.rs`,
   `invitation.rs`), so both the egui UI and the coming Fluxer-based UI use it.

## Non-goals

- No change to how encryption keys, device trust or MLS groups work.
- No change to invitation lifetime, use counts or who may create invitations
  (the Discord thread owns long-lived links).
- No guest access to Friends (the people service) and no guest owner: the first
  account of a server is always a real account.
- No anonymous viewing without an invitation.

## Anti-goals

- A guest must never be mistaken for a known member. A guest is labelled and
  cannot take a name that is in use.
- An owner who switched guests off must not find them on again after an update,
  a restore or a move to another host.
- Nothing may join a server, or open a microphone, without a click.

## Decisions

Decided by Benjamin (decision card, 11 December 16:36 UTC):

- **Guest joining is on by default on every server, existing ones included.**
  The owner can switch it off. Because this changes who can enter an existing
  server when it updates, the release note and `docs/encryption.md` say so.

My calls, told to Benjamin the same day and open to his correction:

- A guest has the rights of an ordinary member (read, send, join voice, share
  screen) and never more: no invitations, no moderator or admin role, no
  community roles.
- A guest that has not been used for 30 days is removed (this is the existing
  session lifetime). A guest can "keep their place" by choosing a username and
  password, which turns the same member into an ordinary account with the same
  encryption device and history.
- Switching guests off stops new guests. Guests already inside stay until they
  are removed by hand or expire; they are labelled in the member list.
- A link to a voice channel opens that channel and offers one click to join.
  It never joins the call or opens the microphone by itself.
- At the very first start (no saved server, no name, no account) Relay reads
  the clipboard once and looks only for a Relay invitation. The download page
  puts the invitation there. This relaxes the earlier rule in
  `invitation_clipboard.rs` ("never at start-up") for that single moment.

## Security reasoning

**Admission does not widen.** The server already has `POST /api/register`:
anyone holding a valid invitation can create a username-and-password account.
The invitation is the gate today and stays the gate. A guest skips the password,
not the invitation.

**Encryption is unchanged.** A device identity is community id + account id +
random device id + an Ed25519 key made on that PC (`docs/encryption.md`). A
guest is a row in `users` like any member, so its PC makes a device identity,
publishes KeyPackages, is trusted on first use and is admitted to MLS groups by
the key manager exactly like a new password account. A guest reads what is sent
after it was admitted, as every new member does.

**What an account gave that a guest lacks** is continuity, not secrecy: an
account can sign in again from another PC or after a reinstall and is the same
person to everyone else. A guest exists only in the saved login on one PC. When
that login is gone the guest is gone; coming back means a new invitation and a
new identity. That is the meaning of "temporary", and the reason for "keep my
place".

**Impersonation.** A guest picks its name. Mitigations: the name may not equal
(case-insensitively) any existing username or display name; role `guest` is
shown as a "Guest" label wherever members are listed; verification (safety
number, verified invitation) still works and remains the only real proof.

**Housekeeping matters for encryption limits.** The device directory lists at
most 256 active devices and a conversation supports 64. The directory already
lists only members whose `membership.status` is `active`, so removing an expired
guest takes its devices out of the directory and key managers drop them from
groups, as for any removed member. At most 50 guests can be active at once.

**The owner's switch is durable.** It is stored in `metadata` under
`guest_access` and added to the replicated keys, so a copy of the community to
another host keeps it.

**Public links.** A long-lived link posted in Discord plus guest joining means
everyone who can see that Discord channel can enter under a nickname. That
trade belongs to the Discord thread's design and Benjamin's choice there.

## Approaches considered

**A. A guest is a real member without a password (chosen).** `users.role =
'guest'` and a password value that can never verify. Everything that works for
members works for guests: sessions, encryption devices, voice, permissions,
removal, replicas. The server can tell guests apart, so it can refuse them,
label them and expire them. Cost: one small migration and care in the places
that change roles.

**B. A visitor outside membership.** A voice-only token with no user row, like a
meeting link. Relay's encryption is built on accounts and devices; a visitor
without them would need either an unencrypted side path or a second key scheme.
Rejected: it weakens the product's main property or costs far more.

**C. The app invents a password silently.** The client registers an ordinary
account with a random password and never shows it. No server change, works with
old servers. Rejected: the server cannot tell such accounts from real ones, so
it cannot require accounts, label guests or expire them.

Role as the marker was chosen over a new table or the password column because
`users.role` is already sent to clients (`User.role`), replicated to other
hosts, and unknown roles already fall back to member rights in
`roles::permissions` and in the clients. The webhook user (`role = 'webhook'`,
`webhooks.rs`) is the precedent.

## Design

### Protocol (`crates/relay-protocol`)

- `pub const GUEST_ROLE: &str = "guest";`
- `GuestJoinRequest { name: String, invite: String }` (redacted `Debug`).
- `GuestKeepRequest { username: String, password: String }` (redacted `Debug`).
- `GuestAccess { enabled: bool }`.

### Server (`crates/relay-server`, new module `guests.rs`)

**Setting.** `metadata` key `guest_access`, value `on` or `off`; absent means
on. `GET /api/settings/guests` (any signed-in member with `PERMISSION_ADMIN`)
and `PUT /api/settings/guests` with `GuestAccess`, audited as
`server.guests`. `guest_access` joins `replica::METADATA_KEYS`; migration 35
re-creates the metadata replica triggers (the same step migration 28 used for
`upload_policy`). `SCHEMA_VERSION` becomes 35.

**Health.** `/api/health` gains `"guest_join": bool`: true when the setting is
on, the server is a community (not the people service) and it has an owner.
It is a hint for the join form; `POST /api/guest` enforces the rule.

**Join.** `POST /api/guest` with `GuestJoinRequest`, no session. In one
transaction:

1. Refuse on the people service, on a server without users, and when the
   setting is off (403, code `guests_off`, "This server requires an account.").
2. Name: trimmed, 2 to 32 characters, no control or bidirectional-override
   characters. It may not equal, ignoring case, the username or display name of
   any member whose status is not `removed` (409, "That name is already in use
   here. Choose another.").
3. No more than 50 active guests (409, "This server has too many guests right
   now. Ask the owner, or join with an account.").
4. Redeem the invitation with the same statement `register` uses (403 if it is
   missing, expired or used up).
5. Insert the user with role `guest`, password value
   `!guest-account-cannot-sign-in`, a username derived from the name (ASCII
   letters and digits lower-cased, everything else a dash, `guest` if too
   short; a four-digit suffix when taken), the name as display name, an active
   membership, the `member_invitations` row (so verified invitations keep
   working), the "joined" system event, and a session.

The route is in the unauthenticated list and in the sign-in rate limit. A guest
can never be the first owner, so the network-ingress rule for first owners does
not apply.

**Limits on guests.**

- `roles::permissions` returns the member base (15) for a guest and ignores
  community role grants.
- `roles::set_member_roles` refuses a guest target.
- `community::edit_member` keeps a guest's role (`guest` is accepted only when
  it is unchanged), refuses a role change with "A guest must keep their place
  before getting a role.", and lets moderators remove or ban guests as they can
  members.
- Password, authenticator, passkey and identity-link routes already fail for a
  value that is not a password hash; tests pin that.

**Keep my place.** `POST /api/guest/keep` with `GuestKeepRequest`, signed in as
a guest. Username and password follow the rules of `register` (plain username,
length, `password_policy`); the username must be free or the guest's own. Sets
the sealed password hash, role `member` and the username; the current session
stays. Audited as `guest.kept`.

**Expiry.** The 10-second maintenance loop already deletes expired sessions.
Every sixth tick it then removes guests that have no session left: membership
`removed`, "left" system event, voice removed, members notified. Signing out as
a guest therefore ends the guest; the UI says so before signing out.

### Client core (`crates/relay-client`, UI-free parts)

**Invitation version 6** (`invitation.rs`). `Invitation.channel:
Option<String>`. Query fields `v`, `server`, `server_id`, optional `alt`,
`iroh`, `irelay`, `ch`; fragment fields `invite`, optional `access`, `iid`,
`hd`, `hf`, `vk`, `it`, `hp`. `ch` is 1 to 128 characters of letters, digits,
`-` and `_`. `link()` writes version 6 only when a channel is set, so every
link made today stays byte-identical. The https wrapper carries `ch` in its
fragment and moves it to the query. Older apps answer "This invitation version
is not supported. Update Relay and try again."

**Server check.** `ServerSummary.guest_join: bool`, default false, so old
servers simply show today's form.

**Commands and updates** (`network.rs`):

- `Command::GuestJoin { authority, url, expected_server_id, name, invite,
  request_id }` runs the same identity and route checks as `Command::Auth`,
  posts to `/api/guest` and adopts the session the same way. The saved login in
  Credential Manager is what brings a guest back the next day.
- `Command::GuestKeep { origin, username, password }`.
- `Command::GuestAccess { origin, set: Option<bool> }` reads or writes the
  owner's switch and answers `Update::GuestAccess { origin, enabled }`.

**Landing.** A join that came from an invitation with a channel remembers
`(server_id, channel)`. When that server's first bootstrap arrives and the
channel is visible, the core selects it (text) or reports
`Update::InvitedToVoice { channel_id }` (voice) for the UI to offer "Join
call". An unknown or hidden channel is ignored silently.

**First start** (`invitation_clipboard.rs`). `first_start_invitation(fresh,
source)`: when the profile is fresh (no saved community, no name, no Relay
account, no invitation from the command line), read the clipboard once and
return a parsed invitation. The app treats it exactly like one opened from a
link: the join form is filled in, nothing is joined without a click.

### egui UI (kept small; `main` still ships it)

- Join form: when the checked server reports `guest_join` and no Relay account
  is signed in, show one field ("Your name", filled from the profile name) and
  "Join". "Use an account instead" opens today's form. The first-run name step
  is skipped when an invitation is waiting.
- Server settings: one switch, "Let people join with only a name".
- Member list and profile card: "Guest" label.
- Account settings for a guest: "Keep my place" (username, password), and a
  confirmation before signing out.
- "Join call" notice for a voice landing.

### Where it lands in the new Fluxer-based UI

- Join flow (`relay_web` flow `join`, PR 29): use `ServerSummary.guest_join`
  and `Command::GuestJoin`.
- Server admin (PR 28): the switch through `Command::GuestAccess`.
- People (PR 26): guest label from `User.role == "guest"`; "keep my place".

### Website (`gh-pages`, a separate pull request from another branch)

- `invitation.mjs`: accept version 6 and `ch`.
- `page.mjs`/`index.html`: "Download for Windows" also copies the invitation to
  the clipboard; the text becomes "Install and open Relay. It finds this
  invitation by itself."

### Documentation

`docs/encryption.md` (section "Guests"), `GUIDE.md` (joining), release note
line about guests being on after the update and where the switch is.

## Testing

Server, on Linux: guest join happy path; setting off; invitation missing, used
up, consumed exactly once; first user refused; name rules and name in use; the
cap; a guest cannot create invitations, receive roles or be promoted; a
moderator can remove a guest; keep my place; expiry after the last session;
health flag; the setting is in the replica export; migration from 34.

Client: version 6 parse and link round trips and the unchanged older versions;
first-start clipboard rule with a fake source (run in the Windows CI job;
`cargo check -p relay-client --no-default-features` on Linux).

Not covered here: a real download and installation on a second PC.

## Settled after a reader's check (my calls)

A second reader checked this document against the code. These are settled:

- **Size limits.** A protected conversation refuses more than 64 authorized
  members (`e2ee.rs`, `MAX_ROSTER`). A guest is refused when the server already
  has 64 active members, as well as at 50 active guests, so guests can never be
  what pushes a server over that limit. Accounts are not limited by this change.
- **Expiry is "no session left", on purpose.** Sessions also end at the
  180-day cap, on a restore, on a move to another host and when a moderator
  edits the member. A guest without a session has no way back in, so keeping
  the row active would only keep its devices in every group. After a restore or
  a host move guests need a new invitation; the guide says so.
- **Channel rules.** For channel rules a guest counts as `member`
  (`community::access_facts` looks up the `member` rule), so a channel closed
  or read-only for members is the same for guests.
- **Names later on.** A guest's display name is checked against names in use
  on every profile edit, not only when joining. Members are not restricted.
- **Usernames.** A guest's username always carries a four-digit suffix
  (`soren-4821`), so a guest, expired or not, never blocks someone from
  registering the plain name. "Keep my place" lets the guest choose a new one.
- **Reset codes.** An administrator cannot issue a password reset code for a
  guest (`password_reset.rs`); "keep my place" is the only way to a password.
- **Restore.** Restoring an older backup keeps `guest_access=off` from the live
  database, the way device revocations are kept (`community.rs`
  `restore_database`).
- **Making a link to a channel.** In scope, small: the core's invitation
  builder takes an optional channel, and the egui channel menu gets "Copy
  invitation to this channel". The Discord thread builds its own links on the
  server with the same format.

## Left to the builder

Exact wording of the egui texts, the place of the switch in the settings page,
and the order of commits.
