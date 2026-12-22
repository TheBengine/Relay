<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="assets/relay-banner-compact.svg">
    <img src="assets/relay-banner-en.svg" alt="Relay. Your friends. Your server. A self-hosted Discord alternative for chat, voice and screen sharing." width="100%">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/TheBengine/Relay/releases"><img src="https://img.shields.io/github/v/release/TheBengine/Relay?label=release&color=5865f2" alt="Latest release"></a>
  <a href="https://github.com/TheBengine/Relay/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/TheBengine/Relay/ci.yml?branch=main&label=CI" alt="CI status"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078d4" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/built%20with-Rust-b7410e" alt="Built with Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--or--later-blue" alt="AGPL-3.0-or-later"></a>
</p>

<p align="center">
  <a href="https://github.com/TheBengine/Relay/releases/latest/download/Relay-Setup.exe"><b>Download for Windows</b></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/TheBengine/Relay/releases/latest/download/Relay-Portable.zip">Portable version</a>
  &nbsp;·&nbsp;
  <a href="docs/operator/README.md">Host a server</a>
  &nbsp;·&nbsp;
  <a href="https://thebengine.github.io/Relay/">Open an invitation</a>
</p>

**Relay** is a chat, voice and screen-sharing app for groups of friends who want
to run their own server. Your community lives on a PC, mini PC or cheap VPS that
you control, and protected communities are end-to-end encrypted, so even the
server can't read what you send. It's a native Windows app written in Rust, with
no Electron and no subscription.

> [!NOTE]
> Relay is an experimental preview for Windows x64. The installer is not yet code
> signed, so Windows SmartScreen may warn you the first time. See
> [current limits](#current-limits) before you move a whole group over.

<p align="center">
  <img src="assets/screenshots/hero.png" alt="Relay's main window: a text channel with replies, reactions, a mention and a pinned message, next to the channel list and member list" width="900">
</p>

## Why Relay

| | Relay | Discord |
| --- | --- | --- |
| **Who runs the server** | You do, on your PC, a mini PC or a VPS | Discord |
| **Where your data and backups live** | On your machine, where you choose | Discord's infrastructure |
| **End-to-end encrypted text** | Yes, in protected communities (the default for new servers) | No |
| **4K / 60 FPS screen sharing** | Included | Nitro |
| **Price** | Free; you pay only for your own hosting, if any | Free, with paid tiers |

[The full comparison, with sources and Discord's strengths too](COMPARISON.md)

## Features

<table>
<tr>
<td width="50%" valign="top">

**💬 Chat**
- Text channels, private messages and group chats
- Replies, reactions, threads, forums and polls
- Files, images with a full-screen viewer, GIF search
- Voice messages and saved media
- Link previews, webhooks and community search (open communities, opt-in)
- Danish and English, with spellcheck

</td>
<td width="50%" valign="top">

**🎙️ Voice and video**
- Voice channels and private calls with friends
- Studio-style mic chain: noise reduction, leveling, de-esser and limiter, with no added delay
- Push-to-talk or voice activity, per-person volume
- Camera and screen sharing up to 4K / 60 FPS
- Layered (VP9 SVC) screen sharing, so every viewer gets the best quality their connection allows
- *Listen to Myself* mic check and join sounds

</td>
</tr>
<tr>
<td valign="top">

**🔒 Privacy and accounts**
- End-to-end encryption for messages, files and calls in protected communities
- Device confirmation with security numbers
- Passkeys, "confirm it's you" for risky changes, and data export
- History transfer to a new PC, approved from your old one
- Timeouts and message reports for moderators

</td>
<td valign="top">

**🏠 Your own server**
- Host from the app on your own PC, or run an always-on Linux server with Docker
- Invitations that need no extra account or router setup ([iroh](https://www.iroh.computer)), with a direct address, LAN or Tailscale as alternatives
- Automatic verified backups, with a snapshot before every upgrade
- One-command updates that roll back if the new version fails
- Health report for keeping an eye on your server
- Roles, permissions and an audit log

</td>
</tr>
</table>

Some of these features are in `main` and ship with the next release. The
[release notes](https://github.com/TheBengine/Relay/releases) say what each
release contains.

## Screenshots

<table>
<tr>
<td width="50%"><img src="assets/screenshots/chat.png" alt="Chat with formatting and a code block"><br><sub>Rich text, code blocks and spoilers</sub></td>
<td width="50%"><img src="assets/screenshots/voice.png" alt="A voice channel with participant tiles"><br><sub>Voice channels</sub></td>
</tr>
<tr>
<td width="50%"><img src="assets/screenshots/screen-share.png" alt="A live screen share in focus view"><br><sub>Screen sharing up to 4K / 60 FPS</sub></td>
<td width="50%"><img src="assets/screenshots/friends.png" alt="The Friends page with online friends and call buttons"><br><sub>Friends, private messages and calls</sub></td>
</tr>
<tr>
<td width="50%"><img src="assets/screenshots/poll.png" alt="A poll with result bars"><br><sub>Polls, threads and forums</sub></td>
<td width="50%"><img src="assets/screenshots/server-settings.png" alt="Server settings overview"><br><sub>Server settings, roles and permissions</sub></td>
</tr>
<tr>
<td width="50%"><img src="assets/screenshots/encryption.png" alt="Encryption settings showing verified devices"><br><sub>End-to-end encryption with device verification</sub></td>
<td width="50%"><img src="assets/screenshots/invite.png" alt="The Invite someone dialog"><br><sub>Invite friends with one link</sub></td>
</tr>
</table>

## Get started

1. **Download and install** [Relay-Setup.exe](https://github.com/TheBengine/Relay/releases/latest/download/Relay-Setup.exe).
2. **Choose how to begin on the start screen:**
   - **Join with an invitation** — paste a friend's invitation link or code.
   - **Sign in to a server** — connect to an existing server by address with username and password (or passkey).
   - **Continue with my Relay account** — sign in to your shared Relay account for Friends and DMs.
   - **Host a server on this PC** — create and run a server directly on your computer.
3. **Invite your friends.** Open **Invite friends**, copy the invitation and send it.
   Your friend opens the link, chooses **Open Relay** (or **Join with an invitation**) and joins.

The server runs on the host's computer, so keep it on while your friends use it,
or [move it to an always-on machine](docs/operator/README.md).
[Setup, updates and connection choices](GUIDE.md)

## Host an always-on server

Want your community online when your own PC is off? Run `relay-server` on a
Raspberry Pi, a NAS, a mini PC or a small VPS:

```sh
git clone https://github.com/TheBengine/Relay.git
cd Relay/deploy/linux
cp .env.example .env
nano .env                  # community name and owner account
docker compose up -d --build
```

Open ports **4580/tcp** and **4581/udp**, then join from the app with
`http://<machine address>:4580`. The [server guide](docs/operator/README.md)
covers where to host, HTTPS, backups, updates and monitoring.

## Build from source

Relay is a Rust workspace:

| Crate | What it is |
| --- | --- |
| [`relay-client`](crates/relay-client) | The Windows app (WebView2 / Fluxer UI), with native WebRTC for calls |
| [`relay-fluxer-bridge`](crates/relay-fluxer-bridge) | Pure bridge translating Relay protocol, E2EE, voice and admin state for the UI |
| [`relay-server`](crates/relay-server) | The community server: accounts, chat, media signaling, backups |
| [`relay-protocol`](crates/relay-protocol) | Messages shared by the app and server |
| [`relay-crypto`](crates/relay-crypto) | End-to-end encryption and device keys |
| [`relay-audio-models`](crates/relay-audio-models) | Noise reduction models for the mic chain |
| [`relay-updater`](crates/relay-updater) | Windows update helper |

The server builds and tests on Linux with `cargo test -p relay-server`. The
Windows app needs Visual Studio Build Tools and Relay's prepared WebRTC SDK;
[docs/building.md](docs/building.md) walks through it.

## Current limits

- Windows only for now. The server also runs on Linux.
- The installer is unsigned, and Relay hasn't had an independent security review.
- Long calls, long screen-sharing sessions and reconnects across different home
  networks still need more real-world testing.
- Lost device keys can't be restored with your password or a server backup.
- Self-hosted doesn't mean every connection is direct: relays and network
  providers can still be involved.

## Contributing

Bug reports, ideas and pull requests are welcome. Read the
[contributing guide](CONTRIBUTING.md) first, and please report security problems
privately as described in [SECURITY.md](SECURITY.md). Everyone taking part is
expected to follow the [code of conduct](CODE_OF_CONDUCT.md).

## License

Relay is free and open source under the **GNU Affero General Public License v3**
(AGPL-3.0-or-later), the same license Fluxer uses. You may use, study, change,
share and host Relay. If you distribute a changed version, or let people use a
changed version over a network, you must offer them its source under the same
license. Third-party components keep their own terms.

[License details and earlier rights](LICENSING.md) ·
[Third-party notices](THIRD_PARTY_NOTICES.txt)

Relay is an independent project and is not affiliated with Discord. Online GIF
search is powered by GIPHY.
