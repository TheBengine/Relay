# Relay-only features in the Fluxer UI

Inventory made on 11 December 2026 from Relay `main` (a984783, tag `ui-egui-final`) against Fluxer's client (`fluxerapp/fluxer` `fluxer_app`, commit 506ff4b). It lists every function that Relay had in the former egui UI and where it lives in the Fluxer-based Relay window.

Status (12 Dec 2026): the former egui UI has been removed and `relay.exe` ships only this window. All core Relay-only features (including local server auto-restore & Start/Stop, Tailscale join/host/invite, Windows Hello passkeys, first-account creation from Relay account, replica copy management, owner guest-access switch, game activity sharing, Start with Windows & tray settings, clipboard invite on first start, guest resume, whisper/ducking/join sounds/taskbar badge, and native Windows repair/WebView2 dialogs) are implemented here. Only **R39 LAN first-use pairing UI** (G13) and **R67 scheduled events** (G14) remain open pending a product decision.

The rule from Benjamin (11 Dec 2026): every function only Relay has stays and
gets proper UI in the new client. Nothing here is dropped. Where a function is
merged into an existing Fluxer screen, the row names that screen.

Owners: **R** = "Relay-only features" (this document's work stream),
**F** = foundation (bridge, window, sign-in), **V** = voice and screen share,
**A** = server administration, **D** = friends and DMs, **M** = messaging.

Method names refer to the Relay-only channel (`relay.invoke`, see
`docs/fluxer-ui/relay-channel.md`).

## 1. End-to-end encryption

| ID | Function | Relay source | Fluxer has | New UI | Owner |
| --- | --- | --- | --- | --- | --- |
| R1 | Encryption overview: this server's protection mode, readiness ("Encryption is not ready", "needs a compatible Relay version"), retry | `encryption_ui.rs` (`encryption_page`) | Nothing | New settings tab **Encryption** (Your account group) | R · `e2ee.status` |
| R2 | Security-code changes: banner "A security code changed / n people", accept new code or compare first | `encryption_ui.rs`, `e2ee_trust.rs` | Nothing | Banner on the Encryption tab and a notice bar in the app | R · `e2ee.trust.accept` |
| R3 | People and devices: list per person, verify by comparing security codes, "verified n people" | `encryption_ui.rs`, `safety_number.rs` | Nothing | Encryption tab section; **Verify security code** modal (also opened from the profile card, hook from D) | R · `e2ee.people`, `e2ee.verify` |
| R4 | Your registered devices, revoke another device (type its id to confirm) | `encryption_ui.rs` | Fluxer's Devices tab lists login sessions, not encryption devices | Encryption tab section **Your devices** | R · `e2ee.devices`, `e2ee.devices.revoke` |
| R5 | Reset this device (new fingerprint, warning about old history) | `encryption_ui.rs` | Nothing | Danger section on the Encryption tab with confirm modal | R · `e2ee.device.reset` |
| R6 | Accept a server's open (unencrypted) mode on this PC (`unencrypted_ok`) | `encryption_ui.rs`, `app.rs` | Nothing | Encryption tab, open-mode card | R · `e2ee.open_mode.accept` |
| R7 | History backup: create with its own passphrase, open a backup, read "Saved history" view | `history_backup_ui.rs`, `network_history_backup.rs` | Nothing | Encryption tab sub-tab **Backup and recovery**; saved-history viewer modal | R · `e2ee.backup.*` |
| R8 | Move history to another PC (transfer code, approve on the old PC) | `history_transfer_ui.rs`, `history_transfer.rs` | Nothing | Same sub-tab; approval modal on the old PC | R · `e2ee.transfer.*` |
| R9 | Message protection mode for a community (turn encryption off/on, each member asked) | `protection_ui.rs`, `protection.rs` | Nothing | Server settings tab **Message protection** | R · `protection.*` |
| R10 | Waiting / cannot-decrypt states above the composer and in messages | `conversation_readiness_ui.rs`, `e2ee_history.rs` | Nothing | Component `ConversationReadinessBar` that M mounts above the composer; placeholder message from the bridge | R (component), M (mounting) |
| R11 | Lock in the channel header and DM list for protected conversations | `protection_ui.rs`, `channel_sidebar.rs` | Fluxer has an encrypted *voice* channel icon only | `ProtectedBadge` component, mounted by M and D | R (component) |
| R12 | Encrypted call badge | `e2ee_call.rs`, `voice_view.rs` | `VoiceE2EEIndicator` | Fluxer's indicator, driven by Relay call state | V |

## 2. Voice and video settings

Fluxer's **Voice & video** tab stays the entry point. Its device pickers, input
mode, push-to-talk key and sensitivity are kept and wired to Relay's
`AudioSettings`. Relay's extra controls are added as sub-tabs and sections
inside the same tab, in Fluxer's style. Audio never runs in the WebView.

| ID | Function | Relay source | Fluxer has | New UI | Owner |
| --- | --- | --- | --- | --- | --- |
| R13 | Input and output device, input volume, output volume | `settings_pages.rs` `voice_page` | Yes (browser devices) | Fluxer's pickers, data from V's `devices.*` | R (page), V (devices) |
| R14 | Input mode voice activity / push-to-talk, push-to-talk key, release delay | `voice_page`, `ptt_control` | Yes | Fluxer's controls on Relay values | R · `audio.settings.*` |
| R15 | Automatic or manual sensitivity with live level meter and readout | `input_sensitivity_ui`, `sensitivity_readout` | Partly (auto threshold) | Fluxer's meter on Relay's level events | R · `audio.meter` events |
| R16 | Voice-activity hold, fade-in, fade-out (gate 5/200/80 ms) | `voice_page`, `debug_page` | No | Section **Voice activity** (advanced, folded) | R |
| R17 | Noise suppression on/off, model (Normal, Enhanced, others), Enhanced strength, notice when a saved model was removed | `noise_suppression_ui`, `noise_suppressor.rs`, `dpdfnet.rs` | Its own browser models | Fluxer's "Voice processing" radio rebuilt for Relay's models | R |
| R18 | **Keep the beginning of words** (`preserve_speech_start`) | `voice_preroll.rs` | No | Switch in Voice processing, on by default; Benjamin's rule: stays on | R |
| R19 | **Compare voice models** (bounded A/B of suppression models) | `audio_model_lab.rs`, `voice_page` | No | Modal opened from Voice processing | R · `audio.compare.*` |
| R20 | Automatic microphone volume and its model; "Compare speech detection" (Silero, passive) | `voice_page` | Auto gain only | Section in Voice processing | R |
| R21 | Echo cancellation (experimental) and echo delay | `voice_page`, `debug_page` | Browser AEC | Section in Voice processing | R |
| R22 | Voice chain: presets (Natural and others), one card per stage (high-pass, expander, de-esser, EQ, compressor, limiter) with live activity | `voice_chain_ui.rs`, `voice_chain.rs` | No | Sub-tab **Voice chain** | R · `audio.chain.*` |
| R23 | Pinned voice-delay counter with per-stage details and measured round trip | `voice_delay_counter`, `delay_estimate.rs` | No | Sticky bar at the top of the Voice & video tab | R · `audio.delay` |
| R24 | Receive latency (Automatic 10–80 ms or manual), audio per packet (2.5/5/10/20 ms), loss recovery (Automatic/Always/Off), bitrate | `voice_page`, `debug_page` | No | Section **Delay and quality** | R |
| R25 | What you hear: make everyone the same volume, clean up what I hear | `voice_page` | No | Section **What you hear** | R |
| R26 | Short Windows output buffer (PR 22), speech-start catch-up (PR 19) | open PRs | No | Same sections once merged | R |
| R27 | Advanced connections: shortest Windows audio period, direct voice, approved local voice gateways, high-priority voice packets (QoS), TCP voice if UDP is blocked | `voice_page` | No | Section **Advanced audio and voice connections** | R |
| R28 | In-game tools: speaking overlay and position, lower other apps (ducking), private whispers (F8), priority speakers and their volume | `voice_page` | No | Section **In-game tools** | R (settings), V (whisper target and priority in the call) |
| R29 | Bluetooth headset hint | `bluetooth_hint` | No | Warning row under the output picker | R |
| R30 | Listen to Myself (full processing, nothing sent), "Which settings matter?" help | `voice_page`, `self_listen.rs` | Mic test only | Fluxer's MicTestSection replaced by Relay's Listen to Myself | R · `audio.listen.*` |
| R31 | Guided sound setup ("Set up your sound"), offered on first voice join | `audio_setup_ui.rs`, `audio_setup.rs` | No | Modal; V calls it on first join | R (modal), V (trigger) |
| R32 | Camera choice and test, camera quality, screen-share defaults (application audio, layered VP9 for slow viewers), encoder choice per source, refresh devices | `video_page` | Camera and screen basics | Video sub-tab, Relay extras as sections | R (settings), V (share picker) |
| R33 | Troubleshooting: live connection diagnostics (packets, drops, late frames, receive target, device periods, route, UDP/TCP state, RTT), video upload stats, manual tuning, reset voice and video settings | `debug_page` | Debug stats overlay | Sub-tab **Troubleshooting** | R · `audio.diagnostics` events |
| R34 | Voice on a local network: LAN profile preset | `lan_profile.rs`, `advanced_page` | No | Section in Advanced audio | R · `lan.profile.*` |
| R35 | Squads: named whisper groups | `squads.rs` | No | Section **Squads** in Voice & video; V adds "whisper to squad" to the member menu | R · `squads.*` |
| R36 | Event sounds with a local WAV library, sound volume, join sounds | `sound_settings_ui.rs`, `sound_customization.rs`, `voice_clips.rs` | Notification sounds with custom sounds, entrance sounds | Fluxer's Notifications sounds and entrance-sound section, with Relay's library behind them | R |

## 3. Connections and joining

| ID | Function | Relay source | Fluxer has | New UI | Owner |
| --- | --- | --- | --- | --- | --- |
| R37 | How to connect: Automatic, direct address, Tailscale, iroh account-free; allow http sign-in over the internet | `connection_route_settings`, `route_choice.rs` | No | New settings tab **Connections** (App settings group) replacing Fluxer's linked-accounts tab label clash: Fluxer's "Connections" is renamed "Linked accounts" | R · `connection.*` |
| R38 | Your communities: saved servers, add a community, sign out of one community, remove one from this PC. A joined community keeps the connection it was joined with: to change it, remove it and join again with an invitation | `relay_only_settings.rs` | Server list only | Same tab, list section | R |
| R39 | Join with an invitation that offers several routes; route choice; firewall check; Tailscale connect; LAN first-use pairing code | `routing_ui.rs`, `invitation*.rs`, `firewall_check.rs`, `tailscale_connect.rs`, `lan_pairing_ui.rs` | Invite accept modal | Fluxer's InviteAcceptModal plus a Relay **route step** | R · `invite.*` |
| R40 | relay:// links and invitations from another app instance | `invitation_launch*.rs`, `url_protocol*.rs` | Deep links | Same route step | R (UI), F (link delivery) |

## 4. Hosting your own server

| ID | Function | Relay source | Fluxer has | New UI | Owner |
| --- | --- | --- | --- | --- | --- |
| R41 | Create a server on this PC: guided setup, sharing choice (only this PC, without extra accounts, Tailscale, both), router and firewall checks, change connection later | `host_setup_ui.rs`, `server_creation.rs`, `local_host.rs`, `onboarding_ui.rs` | "Create server" makes a guild on Fluxer's cloud | Fluxer's AddGuildModal: "Create" opens Relay's **Host a server** flow | R · `hosting.create.*` |
| R42 | Hosting status, stop this server, start it again | `admin_ui.rs` | No | Server settings tab **Hosting** | R · `hosting.status` |
| R43 | Hosts page: co-hosts and their accepted roles (data copy, voice gateway), takeover protection, "if the host goes offline" | `host_ui.rs` | No | Server settings tab **Hosts** | R · `hosts.*` |
| R44 | Move this community to another host (handover, full-data consent, resumable) | `handover_ui.rs`, `handover_*.rs` | No | Guide modal from the Hosts tab | R · `handover.*` |
| R45 | Copy on this PC (replica) | `replica_copy_ui.rs`, `replica_copy.rs` | No | Card on the Hosts tab | R · `replica.*` |
| R46 | Find on my local network (LAN discovery for a server this PC hosts) | `lan_host_ui.rs` | No | Hosting tab section | R |
| R47 | Community backups: save to this PC, create on server, restore (confirm-it's-you) | `admin_ui.rs` `backup_settings_ui` | No | Server settings tab **Backups** | R · `backup.*` |
| R48 | Discord /relay sharing, and live calls in Discord (webhook or bot, hosts with `discord-live-v1`) | `discord_ui.rs`, `discord_live_ui.rs`, `network_discord_host.rs` | No | Server settings tab **Discord sharing** | R |
| R49 | File allowances per role | `upload_settings_ui.rs` | Plan-based limits | Server settings tab **File limits** | R |
| R50 | Chat features: host link previews, fast community search (open communities only) | `chat_features_admin_ui.rs` | No (webhooks yes) | Server settings tab **Chat features**; webhooks list stays in Fluxer's Webhooks tab (A) | R; A for webhooks; capability from A's `guild_admin::capabilities` |
| R51 | Access check: what this person can do in this channel, and why | `access_check.rs` | No | Section in Fluxer's channel permissions tab (agreed with A) | R |
| R52 | Data location: where Relay keeps messages, settings and hosted servers on this PC | `data_location_ui.rs` | No | App settings tab **Storage** | R · `storage.*` |
| R53 | Always-on server | No client screen today (operator guide) | No | Link in the Host a server flow to the operator guide | R |

## 5. Account and safety

| ID | Function | Relay source | Fluxer has | New UI | Owner |
| --- | --- | --- | --- | --- | --- |
| R54 | Relay account (shared account service): sign in with browser, stay signed in on this PC, renew, sign out, copy Relay name | `central_account_ui.rs`, `account_start_ui.rs` | Its own login | Account tab section **Relay account**; start page where Relay's flow has no Fluxer step | R (screens), D (routes) |
| R55 | Link a community login to the Relay account, remove the link | `account_link_ui.rs` | No | Account tab section | R · `account.link.*` |
| R56 | Community password recovery code; "Use a reset or recovery code" sign-in | `admin_ui.rs`, `password_reset_ui.rs` | Email reset | Account tab section; link on the sign-in screen | R |
| R57 | Sessions on this server, authenticator, passkeys (Windows Hello), backup codes, confirm it's you | `admin_ui.rs`, `authenticator_ui.rs`, `passkeys.rs`, `confirm_ui.rs` | Yes | Fluxer's Account security screens wired to Relay's routes; Windows Hello through the host | R (wiring) |
| R58 | Download my data, plus the readable protected messages kept on this PC | `admin_ui.rs`, `network_v2.rs` | Data export | Fluxer's DataExportTab with a Relay note and the local addition | R |
| R59 | Remember my login, remember message drafts, clear drafts and unsent messages | `privacy_page` | No | Privacy & safety tab section **This PC** | R |
| R60 | Game activity, shared only when switched on | `game_activity*.rs` | Activity status | Privacy & safety section; "Playing" line by D | R |

## 6. App, help and updates

| ID | Function | Relay source | Fluxer has | New UI | Owner |
| --- | --- | --- | --- | --- | --- |
| R61 | Updates: automatic checks, signed and verified download, restart when idle (never in a call), stop local hosting first, expiry warning | `update_ui.rs`, `app_update` | Electron updater | App settings tab **Updates** and Fluxer's updater icon driven by Relay | R · `update.*` |
| R62 | Help: getting started, live connection status per service, recovery help ("what happened?"), support report preview before sharing | `help_ui.rs`, `service_health.rs`, `recovery_help.rs`, `support_report.rs` | No | Tab **Help** | R · `help.*` |
| R63 | Start with Windows, keep running in the background (tray) | `advanced_page`, `startup.rs`, `tray.rs` | Desktop tab | Fluxer's Desktop tab wired to Rust | R |
| R64 | About Relay, licences (Twemoji, AGPL), build details | `advanced_page` | About | Advanced tab section | R |
| R65 | Reset appearance and local preferences | `advanced_page` | No | Advanced tab section | R |
| R66 | Show link previews from communities (host-made previews) | `advanced_page` | Link settings | Fluxer's Chat settings links section | R |
| R67 | Scheduled events in a community | `conversations_ui.rs` (in tag `ui-egui-final`) | No | Open pending product decision (G14) | open |
| R68 | Installation repair & WebView2 dialogs | `web_shell.rs` (`show_installation_repair_dialog`) | No | Native Windows `MessageBoxW` dialogs before the WebView exists | R (done) |

## Fluxer screens that cover Relay functions as they are

These need wiring by the owning stream but no Relay-only screen: profiles and
avatar/banner/effects, friends and requests, mentions inbox, appearance themes,
accessibility, notifications per community, keybinds, language and spellcheck,
streamer mode, taskbar badge, polls, forum, threads, voice messages, emoji and
GIF picker (Relay's GIPHY key and local GIF library go into Fluxer's GIF
picker, M), reports, timeouts, audit log, roles (Relay's role templates become
a preset menu in Fluxer's role editor, A), invites, bans.
