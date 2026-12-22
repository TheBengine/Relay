# Using Relay

[Back to the short overview](README.md) · [Relay vs Discord](COMPARISON.md) · [Privacy](SECURITY.md)

## Download

| Package | Best for |
| --- | --- |
| [**Relay-Setup.exe**](https://github.com/TheBengine/Relay/releases/latest/download/Relay-Setup.exe) | Recommended: install or update Relay like a normal Windows app. |
| [Relay-Portable.zip](https://github.com/TheBengine/Relay/releases/latest/download/Relay-Portable.zip) | Extract the whole folder and open `Relay.exe`. Keep the files together. |
| [SHA256SUMS.txt](https://github.com/TheBengine/Relay/releases/latest/download/SHA256SUMS.txt) | Check that downloaded files match the release. |

This is an **unsigned preview**. Real audio hardware, extended streaming and calls between different homes still need practical acceptance. Local synthetic media tests do not establish that these work on every PC or network.

Relay starts quietly with Windows after installation or an update. Turn this off in **Settings > Desktop > Start Relay with Windows**. Your choice is kept across later updates.

Personalize your profile with built-in avatars, banners, color themes and effects in **Settings > Profiles**. In **Voice & Video**, choose Automatic, Balanced or Save data for your next stream. Adaptive quality follows connection pressure within the selected limits; audio and transport add some traffic.

Click a chat image to view it on a dark backdrop. Use Zoom, Copy or Save, and press Escape to return to the conversation. You can also right-click an image to copy or save it.

For a new PC, open Encryption > Backup and recovery to request history from a PC that can already read it. Approve the transfer on that original PC. Recovered history is read-only. Profile settings include crop/zoom and effect speed/amount controls.

## Get started

1. **Choose how to start in Relay:**
   - **Join with an invitation** if a friend sent you an invitation link or code.
   - **Sign in to a server** if you already have an account on a server and know its address.
   - **Continue with my Relay account** to use Friends and private messages across servers.
   - **Host a server on this PC** to start your own community on your computer. End-to-end encryption is on by default for new servers; you can turn it off during creation, and existing servers keep their settings.
2. **Invite your friends.** Open **Invite friends**, choose a reachable connection and copy the invitation, then send the link. Your friend opens the link or pastes it into **Join with an invitation**.

**Just visiting?** With an invitation, a friend can also join with only a name: no password and no Relay account. They show as **Guest**, cannot invite others, and can keep their place later under **Server settings > Overview** by choosing a username and password. Guest places that nobody uses go away after 30 days. The owner can switch this off under **Server settings > Invites > Let people join with only a name**. To send a friend straight to a channel, right-click it and choose **Copy invitation to this channel**.

With an HTTPS invitation and Relay installed, your friend chooses **Open Relay** in the browser. Already have a `relay://` invitation? The [invitation page](https://thebengine.github.io/Relay/) can turn it into a clickable link. Pasting the original invitation in **Join with an invitation** remains available.

**Keep the host computer on.** Closing or updating the host interrupts access while its server is stopped. A private LAN address alone will not connect a friend in another home.

<details>
<summary><b>Connection choices</b></summary>

- **Without extra accounts (iroh, the standard):** friends need only your invitation. Relay finds a direct path between the two homes and falls back to an encrypted relay when there is none. No router setup.
- **Direct address:** for the same network or a server that is already reachable. Public hosting can require additional network configuration.
- **With Tailscale (only if you ask for it):** everyone signs in with their own Tailscale account and accepts sharing. A separate Tailscale app is not required.

To let friends join a server that only your PC reaches, or one you shared through Tailscale, open **Server settings > Hosting** and choose **Let friends join**. Friends who already use Tailscale stay connected until you choose **Stop using Tailscale**. Relay can choose between routes included in an invitation, and older Tailscale invitations keep working. If a browser does not open the app, use **Join with an invitation** and paste the invitation.

</details>

## What is included?

| Conversations | Voice & sharing | Your community |
| --- | --- | --- |
| Channels, DMs and groups | Microphone selection and push-to-talk | Local server managed through the app |
| Replies, reactions and threads | Noise reduction and volume controls | Roles and permissions |
| Files and GIF search | Camera and screen sharing | Profile and server settings |
| Search on your own PC | Quality controls | Themes and adjustable text size |

New one-use invitations can confirm the host's and friend's devices automatically. Send them through a trusted contact route. You can compare the security number under **Settings → Encryption**, in person or over a call you already trust.

## Update Relay

1. Right-click Relay in the Windows notification area and choose **Quit Relay**.
2. Run the newer **Relay-Setup.exe** over your installation. The installer offers **Stop my local server and continue** for the installation's local server. Friends will be disconnected during the update.
3. Open Relay from the Start menu or your shortcut. Update both PCs for media fixes.

The installer preserves accounts, settings, device keys and server data. Uninstalling through Windows also leaves your data. Automatic background updates are not enabled.

## Current limits

- Windows only, experimental and unsigned; no independent security review of Relay's integration yet.
- Hardware listening tests, long camera/screen-sharing sessions and reliable WAN reconnects still need practical acceptance.
- Friends, private calls and groups require a configured, compatible Friends service. Updating the Windows app does not update a separately hosted server.
- Losing local device keys cannot be repaired with an account password or server backup alone.
- Public connection helpers and relays can still be involved. Self-hosted does not mean every connection is direct or independent of all infrastructure.

---

This repository contains Relay's application source, presentation and build guidance. Relay-authored code is **free and open source under the GNU AGPL v3** (AGPL-3.0-or-later); read [the licensing scope](LICENSING.md), including third-party terms and earlier license rights. Relay is independent of Discord. Online GIF search uses GIPHY.
