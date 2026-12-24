# Compared with the present window

What was run in both windows, how, and what still differs. The numbers per part are in `STATUS.md`, speed and memory in `MEASURES.md`.
The last comparison of all areas is in `FOLLOWING.md`. Everything here ran in headless Chromium on Linux unless it says otherwise.

## Together with Relay's Windows program

What the present page and `crates/relay-client` do together. "Yes" means that our window does its part. "Program" means that the program
does it alone, whatever page it shows. **Nothing here has run in WebView2**: "driven" means Chromium on Linux against a real relay-server,
where `window.ipc` does not exist; "read" means that both sides were compared in the code only.

| What | Same? | How we know |
|---|---|---|
| Server connection as frames over IPC (`web_shell_init.js` replaces `WebSocket`) | yes | read: we open an ordinary `WebSocket`, which the script replaces |
| Page to program: `relay.invoke`, all 50 methods the present page calls | yes | driven for calls: every message of both windows written down over one course of 40 steps and compared |
| Program to page: `__relayHost.deliver`, answers and all topics | yes | read: every topic the present page subscribes to has a subscriber |
| `page.up`, `page.down`, `page.error` (`page_health.js`) | yes | the script reads the page itself; our crash screens carry the names it looks for, compared with the present ones |
| Crash screen, "Reload app", "Reset app data" | yes | driven: same elements; both buttons bring the window back |
| Empty or broken window: recovery screen, saved page token, new profile | program | |
| Window buttons, title bar, least size, saved size and place | program | an ordinary Windows frame; the page draws no buttons in either window |
| Tray, closing to the tray, starting in the tray | program | the setting is in the panels, which we draw from `panel` |
| Unread number on the taskbar | program | counted in the program |
| Window title | yes | driven, in another thread |
| Updates: panel, progress, button that restarts | yes | read (`area-relay`, `relay_restart.rs`); no update was run |
| New version, old files kept by WebView2 | yes | the folder name changes with the content; built, not seen in WebView2 |
| Invitation links, second start, invitation on the clipboard at first start (`screens`, `screens.take`) | yes | read (`relay_startup.rs`) |
| Notifications (`people.notify`) and the click on one | yes | read (`relay_notifications.rs`) |
| Sounds through the program | yes | read (`sounds.play`, `sounds.stop`) |
| Saving files (`files.save`; ordinary downloads are refused) | yes | read (`file_download_utils.rs`) |
| Links open in the browser, with the warning first | yes | driven up to `window.open`; the program does the rest |
| Leaving the page's own address, permissions, downloads refused | program | |
| Video frames through shared buffers | yes | driven with buffers made by a script ("A real call"); never seen with a picture from Windows |
| Staying signed in: accounts and tokens in the page's storage | yes | the same databases and names; driven in Chromium |
| Storage names hidden from the page | yes | driven, the same in both |
| Gamepads, HID and USB hidden from the page | program | we use none of them |
| Private threads marked in messages (`direct_threads.js`) | yes | driven: messages carry the role and ids it looks for |
| Picture of the last screen while the window starts | yes | driven: kept on closing and shown at the next start in both |
| Going back to a call after a restart | yes | driven: the same bar in both |

## Sent or read by the present window, but not by ours

Everything the present window can send or keep was listed from its source by script and looked up in ours, on 23 Dec 2026:
61 methods of `relay.invoke`, 271 kinds of requests to the server, the commands of the live connection, and every stored
setting. Contents were read side by side. This table holds only what is missing. What Relay's bridge refuses or hides
in the present window too (Fluxer's accounts, gifts, stages, forwarding, theme links and so on) is not counted.

| Missing | Source | Ours | What one notices |
|---|---|---|---|
| settings `showAttachmentExpiryIndicator`, `showMediaDeleteButton`, `showSuppressEmbedsButton` | `embeds/attachments/` | read by nothing | nothing: without effect in Relay's present window too, as the bridge sends no expiry and offers neither button |
| pictures of the quick reactions fetched ahead | `QuickReactionsRow.tsx` | `area-actions` | own emojis there may show a moment later the first time |

Repaired with this check: links inside messages were followed by two pieces of code, of which the last one won and left
out the question before a channel for adults; a linked profile opened before it was known whether it exists.

## Relay's own screens and the settings, driven by clicks

`scripts/compare-drive.sh` does the same in both windows, each on its own fresh server, and shows with `diff` where a request sent or a
word, switch or list shown is not the same (its top says how to call it). Results of 23 Dec 2026, on Linux:

| What | Done | Result |
|---|---|---|
| `settings` | every switch, choice, list and slider of all pages, on, off and after a reload | the same after the repairs below |
| `buttons` | every button of the pages, of a long list the first four | the same after the repairs below |
| `signin` | first start, an invitation, wrong, short, unknown and right password | the same |
| `trouble refuse`, `slow`, `gone` | refused and late answers; the server ends and comes back while a page is open | the same |
| `flows` | invite, join, set a server up, remove the community, move to another PC, report a person | the same; the rig has no server program and no key store, so there it ends in both with the same refusal |
| `devices` | people whose codes changed, comparing codes, backup, transfer, removing and resetting devices | the same. Relay's core is played by the script |
| `owner` (24 December, from `05cc89c6`) | choosing a member, handing the community over, refused and done, what the old and the new owner then see; the second step of signing in: wrong and right password and code, the code's picture dot by dot, recovery codes, new ones, off | the same after the repair of the short notices below |

Repaired 24 December: the short notices ("Community updated", "Copied…") stood three seconds in many places, the present window's one and
a half. `toast_commands::brief_success` is `createToast` without a time, `success` is `ToastCommands.success`; `brief_error` and `error` likewise.
Repaired: choices kept in the accessibility store (Accessibility, Appearance, Chat) were never sent and were forgotten after a reload
(`state/src/accessibility.rs`); the link to Themes did nothing while the settings were open; sounds went on after leaving Notifications;
the push-to-talk key was asked for late; requests for Encryption and Connections went one after another.

What still differs:

- The order of requests sent in the same moment, and the version and `x64` instead of `x86` at the foot of the menu.
- `/users/@me/recovery-kit` is not asked for (always 404). "Embed debugger" and "Design system" are left out of the developer tools.
- Not synced with the account, though the source does: `nagbars`, `localSpamOverrides`, `sudoPrompt`, `dismissedUpsells`.
- Not tried: a backup or transfer with the real core, creating a server to the end, all of it in WebView2.

## Keyboard and traffic (23 December 2026)

Both windows, each with its own server and the same messages (`compare/rig/up.sh`), driven by the same script on Linux in Chromium.

- `node compare/keys.js --base URL --out F [--only tab/,menu]`: Tab and Shift+Tab, arrows, Escape, focus after a dialog or menu closes, every shortcut
  of the cheat sheet, message keys, and the names a screen reader gets (`ariaSnapshot`). Compare the two outputs with `diff`.
- `node compare/traffic.js --base URL --mira URL --out F.json [--only voice/]`, then `--diff present.json ours.json`: every request, live-connection
  command and `relay.invoke`, with its time after the screen was begun.

Keyboard: about 450 presses, 60 shortcuts and 14 message keys do the same; names compared on about 115 screens. What differs and stays:

- The first time a popout or menu is opened the present window fetches its code and puts the focus on the popout itself; from the second time as ours.
- It leaves an empty "Typeahead menu" list (of its text field library) in the tree. After Enter on Close in "Create DM" it loses the focus to the page;
  ours goes back to the button.

Traffic: over 230 of about 290 screens, calls included. Repaired: our status went out twice at the start; a forum post was fetched twice; a sound being tried
went on after Notifications was left. What differs and stays:

- Not sent by ours, as Relay does not answer or use it: `/experiments`, `/premium/state`, `/users/@me/recovery-kit`, `/api/ip`, `/version.json`.
- The present window connects twice at its start, because its first connection is thrown away (repaired in the shipped app by PR 100/101).
- Messages and profiles are fetched at other moments, as the two windows keep different things from the last visit.
- In a call our op 4 leaves `viewer_stream_keys` out when nothing about watching changed; Relay then keeps what it had. Muting also sends
  `call.setMicrophoneEnabled {enabled: false}`, which the present window sends only when unmuting (then twice).
- `audio.ptt_key.get` was asked by ours only once push-to-talk is chosen.
- Notifications of Windows are not taken away when their channel is opened, in either window: the present one can do that only in Electron.

Lost letters when typing fast (`compare/first-letter.js`): the quick switcher selected its whole field again a frame and 10 ms after opening, so the
next key replaced what was typed meanwhile ("nacks", "ks" for "snacks"). The present window does the same. Ours now selects only what it opened with;
two lists with a search field had the same fault. Editing a message takes the focus at once, not a frame later (1 of 594 lost its first letter to the channel's field). The search field of messages lost none in about 500 tries.

## `people/` and `settings/` in the same order

Both windows driven through the same screens in the same order (23 Dec): 26 `people/` and 30 finished `settings/` screens hold the same elements. What still differs, and why it stays:

- The menu of the microphone button focuses its slider at once. The present window does so from the second opening on; at the first its content is still being loaded.
- With the password window open, what lies behind it is out of the Tab order already; in the present window it is only behind the window's focus trap. Nobody can notice.
- Scroll thumbs in the settings differ by up to 2 %, in the present window from one run to the next too: it measures while the window is still growing.
- Appearance, chat, accessibility, language, shortcuts and advanced settings: the same too. In the settings search the voice part is
  Relay's own page instead of Fluxer's, as chosen under `area-settings`. Choosing Danish leaves the window English.
- Files of these packages without a counterpart hold only texts and search lists that stand elsewhere in Rust, single sign-on, or
  system-wide shortcuts through a Linux desktop (`SystemShortcutsSection`, `SystemShortcutRowHint`), which Relay for Windows never shows.
- The list beside the settings may stand scrolled in one picture and not in the other: the test's own click scrolls it.

## The message list in motion (`compare/motion`)

23 Dec 2026, release build dcf094a8 beside the present window, 4000 messages, 1440x900, headless Chromium on Linux.

- Same painted positions in both: messages arriving at the bottom and while scrolled up, edits and deletions above, jumps from a reply, a pin, search and a mention, page after page forward after a jump, window size and text size.
- No worse than the present window: slow and fast scrolling, pictures that arrive late, the server gone for five seconds and back.
- "New messages" bar and marking as read: the same. When messages arrive within about 0.2 s of opening a channel, both windows count some of the unread ones as read; kept as it is.
- A fault of 2.1.x, repaired in Relay's core by PR 108: after a jump one could not scroll forward to the present, in either window. `history_arrived` in `crates/relay-client/src/fluxer_bridge/messaging.rs` gave 24 newer messages of 50 where the window asks for 25 before it believes there are more.
- Not tried: link previews that arrive late (no internet in the test), WebView2, a real touchpad.

## Random use (23-24 December 2026)

`compare/random.js` lets two people click, type, right-click, press keys and go back and forth at random from a fixed seed, in all screens of
`compare/screens.js`, against a real relay-server; it stops at panics, uncaught errors and empty pages and writes the steps down
(`--replay <file> --last n`; how to run: `compare/rig/README.md`). Many seeds on GitHub: change `compare/RANDOM`, with `[random]` in the last
commit's message (`.github/workflows/rust-window-random.yml`, outside this folder, not for main).
Hooks: a debug build says once which component calls fewer, more or other hooks than when first drawn, and from which line.
Random texts (`base::random_text::survives`, `RANDOM_TEXTS=<n>` for more) go through message text, message field, search, quick CSS, files and state.
Rounds on GitHub (16 runs of 25 minutes each; round 1 with one person in the present window, the others with both in ours): 1: over 115,000 steps; 2: about
61,700; 3: 63,667, one crash (a late use of a state of a component long gone; which one is not known) and one warning of the text field, both repaired;
4: 58,246 and 5: 63,282, nothing found. Lost letters after the repairs: none in 745 tries (editing) and 746 (quick switcher); the present window 63 and 50 of 802.
Choices and differences:
- A command chosen inside a word makes Lexical join texts in a state that is already shown; ours leaves them as they are. The field reads the same.
- The present window stops with "React error #185" when its profile fields are filled without any pause between keys (0 ms; not at 20 ms). Ours does not.

## Long use (23 December 2026)

Two people in both windows against a real relay-server in headless Chromium on Linux: 129 steps (writing, editing, replying, reactions,
threads, pins, search, channels made and deleted, all settings, private messages, many messages at once, reload), 480 quick channel
changes, 4000 messages, the server gone and back, reload while it is gone. No panics, and memory does not keep growing. Differences left on purpose or by
timing: the quick switcher does not offer the empty "Profile privacy"; a tooltip may miss a frame when a thread closes.
Both windows leave a channel that was just made at once for the first one: a fault of the present window, copied.
Not tried: WebView2, a real microphone, more than two people.

## Between people (24 December 2026)

`scripts/between-all.sh` (what it needs: `compare/rig/README.md`) runs two or three signed-in windows against a real Friends service in headless Chromium on Linux:
90 steps in six parts (friends, direct conversation with everything done to its messages and blocking, groups and status, private calls, coming back after being
offline, the same account on two PCs).
It keeps what everybody sees after each step, the sounds and notifications Relay's core is asked for, the title and every request that changes something.
Run on 24 Dec with the present window for everybody, this one for everybody, and mixed both ways (one with this window among two present ones, and the reverse): both kinds
understand each other in every step, and apart from the points below everybody sees the same elements, hears the same sounds and gets the same notifications. In taken calls
the seconds until the sound is there differ from run to run in both windows, and with them the sounds of coming and going.

Repaired after comparing it with the present window for everybody:

- **"Create poll" was missing.** Its window, the question to Relay whether polls are there and the sending are written (`area-composer/src/dialogs/create_poll_modal.rs`,
  `poll_form.rs`, `use_poll_draft.rs`, `state/src/messaging/polls_rollout.rs`), with the limits of patch `messaging/0008`. The rows about polls in the pages of roles
  and channel permissions follow from the same answer.
- The picture of a group with unread messages in the left rail had a status dot; so would have the picture of a ringing group and the one above search results.
- A popup whose list comes a moment later (pinned messages) gave the focus to the first message of that list, which showed its buttons. Now what is there when it opens gets it.

Different on purpose or by the present window's own faults:

- "The call was not answered." and other words of Relay's core about a call show from the start here. The present window begins to listen only at its first joined
  call, so whoever rings first is told nothing.
- When a call is taken, the present window starts the ringing sound once more for a moment.
- How high the picture of a call can be drawn is measured at once here (723 px in these runs); the present window keeps its first guess (680 px) until the window's size changes.
- A muted conversation is sent with `unread_badges: null`; the present window leaves out what was never set.
- Reactions: `click()` without resting on the reaction first does nothing in the present window (seen three times; why was not looked for). No hand is that quick.

## A real call (24 December 2026)

`scripts/real-call.sh` (its top says what it needs) starts two of main's Relay programs with the video part on Linux, a LiveKit server 1.13.10 and headless Chromium.
Only the devices are imitated: each person has two microphones that speak known texts, two loudspeakers that are recorded, two cameras and three things to share,
all with moving pictures of their own colour. After each of the 51 steps it is measured what came out of the loudspeakers, which tiles have a picture, whether it moves
and whose it is, and how long each speaking ring was lit; a picture of each window is kept. A whole run takes 12 minutes. Both mixes ran whole. The present
window for both and this one for both ran whole with 45 steps, and the steps about cameras and sharing again after the repairs.

The same in all four mixes: joining, and hearing each other 40 to 80 ms after the microphone; mute, deafen; rings while somebody speaks and none when muted; cameras on, off and
changed; a screen shared, watched, no longer watched, large and small, changed to a window, seen small from another channel, stopped, and the other way round; volume
of one person down to nothing and back; microphone and loudspeaker changed from the call's menus, the microphone also from the settings; leaving and joining; 6 seconds without network
(silence, then sound again by itself); reloading either window (the person leaves the call and can join again); a private call from ringing to hanging up, with camera.

Repaired after it:

- Behind "Watch stream" stood a still picture or nothing. The present window shows the living picture, darkened.
- Size and speed of a shared screen ("720p 15 FPS") were missing on its tile and in the header. They are read again every second here; the present
  window reads them when LiveKit tells it something, so its number can be older.
- "The play() request was interrupted" in the log when a picture went away early.

Differs, a fault of the present window: **changing the camera in the call leaves your own tile at "Camera loading"** until the camera is turned off and on (four of four runs; the other
person sees the new camera). `refreshCameraCaptureNow` (`VoiceEngineV2AppMediaExecutionAdapter.tsx`) takes the own publication out of the LiveKit participant, but `RelayVoiceEngine.syncOwn`
still has it in `own` and does not put it back. Repaired in PR 120. This window shows the new camera at once.

Changing the camera many times (`REAL_TIMES=15`, step `many-cameras`): the other person has the new camera after 15 of 15 changes with either window on both sides. For about 0.2 s in between
the picture is black in both windows, because Relay's core hands over the 8x8 black picture that WebRTC sends when the old camera stops. Earlier runs stayed black: the rig's
script passed such a small picture on without its shared buffer, so the page never gave the buffer back and Relay had none left. That was the rig's fault, not Relay's or the window's.

Not tried: real microphones, cameras, screens and graphics cards; shared memory of WebView2 (the script puts the pictures into such buffers itself); the sound of a shared
application; echo and noise; two homes with a slow connection; more than two people; closing the window for good instead of reloading it. From the
settings page only the microphone was changed, not the loudspeaker or the camera.
This was not run on GitHub's Windows machines: they have no sound card or camera, and calls without them ran there earlier.

## Faults of the present window seen on the way

- Headless on Linux neither window tells the server what was read: after opening `general` and writing in it, the server still counts
  41 unread for that person, and after a reload the channel is marked unread. Perhaps only because no real window has the focus;
  not tried on a PC.
- Its first connection fails in every run (Linux and Windows): "Gateway zstd-stream decompression failed", then it connects again without
  compression. It costs one connection at each sign-in. This window does not do it.
- Joining a call without a sound card: Rust says once "Microphone format: ... Relay will retry your selected devices." The source
  shows it as a toast, but the present window did not show it in any run on Linux, first join or second; probably it
  begins to listen (`ensureCallRuntime`) after it was said. This window shows it for 5 seconds. Kept, as the source means it.

## Sixth whole comparison (24 December, 02:00 UTC)

Present window of main 2.1.3 beside ours: all 371 screens open (`people/` run locally, GitHub's package server hung there). Largest difference in a
picture 1.3 %, but for `people/` where a made-up person went offline between the runs. The pictures of `compare/screens.js` cannot be decoded, so
copying one to the clipboard fails in both windows.
