# Status

What is true now, one row per part. Correct the row when something changes; do not add a second one. Decisions and what was left out are in
`CHOICES.md`, what was run beside the present window in `COMPARED.md`, speed in `MEASURES.md`.

**In short (24 December 2026):** every part is written. All 407 screens of `compare/screens.js` open and show no real difference in the pictures.
About 600 native tests, the browser tests and the gallery pass. The window runs in the published Relay for Windows on a machine of GitHub's.
What is missing is real use on Windows: see the end.

| Crate | What it holds | How it was checked | Differs, or not tried |
| --- | --- | --- | --- |
| `rx`, `view`, `view-macro` | observable state; components, hooks, `jsx!`, events | `scripts/test-view.sh` | |
| `router` | addresses, `Link`, moving between pages | `pages` in `scripts/test-view.sh` | |
| `css`, `icons` | class names, style files and icons, made by `scripts/tables.py` | through the gallery | |
| `base` | texts, permissions, numbers, dates, constants, wire types, matching | 137 moments of the saved screens are written the same; permissions answer as the source does | |
| `host` | requests, live connection, storage, `relay.invoke`, settings that follow the account | `tests-host/run.mjs` against a real relay-server: sign-in, messages, upload, connecting again; synced settings are the same bytes as protobuf-es on 9 messages | RESUME (Relay always answers READY). 3 MB sent in one piece got 413 from relay-web |
| `state` | every store, every event of the server, commands, the last visit | native tests; `tests-state/run.mjs` in Chromium, with the present window as the other person | |
| `state`: shortcuts | defaults, own shortcuts, older versions, keys, mouse, gamepad | `tests-keys/run.mjs`: made-up events on Windows, macOS and Linux answered as the source does | |
| `state`: emojis | lists, search, most used, favourites, saved media | `tests-emoji/run.mjs`: 4,500 made-up cases answered the same | |
| `ui-base` | scrollers, virtual lists, tooltips, popouts, focus, motion, themes, drag and drop | `scripts/test-ui-base.sh`: the same steps with the original libraries | popouts in a second window |
| `ui` | buttons, fields, menus, dialogs, toasts, comboboxes, colour picker | gallery | react-aria's spoken texts in English only. Not tried: touch, right-to-left menus |
| `shared` | what several areas draw: avatars, badges, copying text, emoji and sticker lists | gallery and the areas | |
| `markdown`, `markdown_ast`, `markdown_parser` | message text: code, formulas, spoilers, mentions, links | gallery `markdown/`; 28,800 made-up texts give the same elements | `perl` and `fsharp` crash in the colouring library itself and stay plain |
| `editor`, `editor-page` | the message field and the search field | `editor-page/drive.mjs`: 75 mixed runs of 60 random steps beside the present fields | a real input method, Windows' spelling menu, screen readers |
| `area-frame` | pages, layouts, rail, user area, bars, title, start, crash screen | `start/`, `dm/`, `settings/shortcuts-cheatsheet` | |
| `area-channels` | channel list, menus, invitations, making channels and communities, favourites | `community/`; dragging tried in both windows | |
| `area-people` | friends, DMs, groups, member lists | `friends/`, `dm/`, `group/`; two windows beside each other | |
| `area-messages` | message rows, list, channel page, header, barriers | `messages/`, `channel/`, `threads/`; the list in motion (`compare/motion`) | "Speak message" is missing where the machine has no voices |
| `area-media` | pictures, files, link previews, players, viewer, polls | gallery `media/`, `viewer/`, `text/`, `poll/` | stickers never drawn |
| `area-actions` | message menu and bar, reactions, pins, inbox, threads, forums | gallery `actions/`; `messages/`, `react/`, `threads/`, `forum/`, `channel/` | never drawn, as Relay keeps none: tags and pinned posts of a forum, locked threads. More than one page of who reacted |
| `area-composer` | sending, editing, drafts, suggestions, files, voice messages, polls | `composer/`; step by step beside the present window | voice messages with an imitated core only; upload progress on a slow line |
| `area-pickers` | emojis, stickers, GIFs, saved media | gallery `pickers/`, requests compared too | |
| `area-search` | search and quick switcher | `search/` | more members than the window has loaded |
| `area-profiles` | profiles, menus on a person, status, moderation, reports | `people/` | voice activity in a profile |
| `area-settings` | settings window, account, profile, privacy, notifications | `settings/`; every switch and button by `scripts/compare-drive.sh` | the community's Reports and Access check |
| `area-preferences` | appearance, themes, quick CSS, chat, accessibility, language, shortcuts, advanced | `settings/`; 25 actions in the editor beside the present one | |
| `area-community` | community, channel, forum and category settings; accepting an invitation | `community-settings/`, `channel-settings/`; 35 steps by `scripts/compare-live.sh manage/` | moving roles by dragging |
| `area-calls` | calls, their menus, sharing, small pane | `voice/` in a real call with the present window | see the end |
| `area-relay` | Relay's own screens: start, joining, hosting, devices, encryption, connections, updates | `account/`; `scripts/compare-drive.sh` | a backup or transfer with the real core, making a server to the end |
| `app` | puts it together | all of the above | |

The names with `/` are folders of screens for `scripts/compare.sh`, or of scenes for `gallery/run.sh`.

## Slots that nobody fills

`python3 scripts/unused.py --slots` lists them. They stand where the source has something that Relay never shows, so that it is known where it belongs:

| Slot | Why it is empty |
| --- | --- |
| `ACCOUNT_GATE`, `ACCOUNT_GATE_FLOW`, `OPEN_MATURE_MEDIA_GATE_DETAILS` | Relay's core always says: verified account, nothing mature. Needed the day it says something else |
| `POPPED_OUT_BAR` | Relay never offers a call in a window of its own |
| `STAGE_HEADER`, `STAGE_PREJOIN`, `STAGE_SIDE_PANEL`, `STAGE_SYSTEM_MESSAGE`, `OPEN_STAGE_CHAT`, `WATCH_STAGE` | Relay has no stage channels |

Written, but switched off in the present window too: forwarding (`relayOffers('forward')`) and the empty menu of a role (`relayOffers('copy_ids')`).

## In the real Relay on Windows

`scripts/try-window.py` gives the published, unchanged Relay this window with its own option `--client`, on GitHub's standard Windows machine
(`.github/workflows/rust-window-windows.yml`: change `scripts/windows-run.txt` and push to a branch named there; about 20 minutes; never on main).

- Start, sign-in, channels, sending and typing, 16 channel changes, seven settings pages, loading again, and calls without a sound card (join, mute, other room, deafen, leave) pass;
  no panic and nothing uncaught. The first of these also at 125 and 150 % (`--force-device-scale-factor`, a stand-in for Windows' own setting).
- `scripts/windows_hands.py` works through Windows itself (`SendInput`, Danish keyboard): æøå, dead keys, AltGr signs, Ctrl+B/Z/A/X/V, the quick switcher, pasting a picture,
  choosing a file in Windows' dialog and dragging one in pass in both windows, and the messages reach the server.
- Pictures are 0.2 to 0.4 % off, mostly the avatar's colour, which comes from the account's random number. `signed-in` (3 to 4 %) is not looked into.
- The middle channel change took 82 ms, the present window 90 ms; at 125 % 85 and 96 ms. More numbers: `MEASURES.md`.
- The emoji panel (Win and full stop) opens but gives no emoji on GitHub's machine, in either window: try it on a real PC.
- Not tried: a microphone, sharing, the tray, a slow PC, a real graphics card, a real input method, screen readers.

## Calls: what must be tried on Windows

The Linux build of Relay's core refuses screens and cameras, so none of this has ever run with a real picture. Two people in one call, one of them in this window
and one in the present one; then the other way round.

1. **Share picker**: "Applications" and "Screens" show the real windows and screens with small pictures, and a window opened meanwhile appears. Sharing a screen, a window, and
   a window with "application sound" (heard by the other); "layered" on and off.
2. **Own share**: own tile with the picture, "Stop sharing", "Change source" without stopping, closing the shared window, pausing the own preview when Relay is not in front.
3. **Watching**: click on LIVE, the picture arrives (`frame_tracks.rs`, shared buffers), full size, smooth for five minutes, memory stays the same. Stop watching and watch again.
   Leaving the call and coming back while the other still shares: the picture comes without a new share (`call.state`).
4. **A stream that fails**: the watched person ends Relay in Task Manager: "Watching failed" after 15 s, and watching works again when they are back.
5. **Picture in picture** with a real picture: go to another channel, drag, resize, back to the call; no black picture and no second decoder.
6. **Camera**: on and off, own tile and mirrored, the other person's camera, two cameras in the menu "Camera settings" and changing between them while filming; no camera; a camera used by
   another program (the text of the error).
7. **Losing the line** (Wi-Fi off for 10 s) while sharing and with the camera on: both come back by themselves and the buttons say the truth.
8. **Full screen in WebView2**: the button, Escape, leaving while a menu is open, on a second screen and at 150 % scaling.
9. **Sound devices**: pulling the headset out and in during a call; the lists in the menus and in the settings follow. A device chosen in the settings is used.
10. **Keys**: push to talk and mute as system-wide shortcuts while a game is in front; the rings of who speaks match what is heard.
11. **Incoming call** with Relay in the background: the ringing, the notification, the taskbar; answering with a video call.
12. **Volume of one person** to 0, 200 and "Mute": heard at once, and the same after a restart of Relay.
