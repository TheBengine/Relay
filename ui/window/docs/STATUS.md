# Status

| Part | Owner | State | Differs / not tried |
| --- | --- | --- | --- |
| `rx`, `view` | lead | works; `scripts/test-view.sh` | |
| `router` | lead | works; `pages` in `scripts/test-view.sh` | not driven by the window's own table yet |
| `css`, `icons` | lead | generated, 669 style files, 264 icons | icons drawn but not compared yet |
| comparison | lead | the present window against itself: 11 `friends/` screens, no pixel differs | other areas not run from the new setup |
| `base`, `host` | server connection | texts, permissions, numbers, dates, constants, wire types; requests, live connection, storage, accounts, `relay.invoke`. `tests-host/run.mjs`: 137 moments of the saved screens written the same; against a real relay-server it finds the present window's sign-in, connects, sends and deletes a message, uploads a file, connects again after a break and after the server was away, signs in and out, and the present window goes on afterwards | `base::rules` answers as the source does (its own cases, and every combination for accounts). Not tried: several accounts in the browser, RESUME against Relay (its core always answers READY); 3 MB sent in one piece got 413 from relay-web; choices below |
| `state`: `input`, `keybindings` | server connection | defaults, own shortcuts, their storage, older versions and syncing; keys, mouse, gamepad; what each shortcut does. `scripts/build.sh tests-keys && node tests-keys/run.mjs` gives the source's own code and this the same settings and the same keys: 51,340 made-up events on Windows, macOS and Linux answered the same, down to `preventDefault` and `stopPropagation` | What the shortcuts do is not in that comparison (`default_handlers.rs`, `message_handlers.rs`); choices below |
| `ui-base` | scrolling and popups | focus ring, scroller, virtual list, placing, keyboard mode, accessibility settings: compared | popups' hover and dismiss, drag and drop not compared; motion shows only the end state |
| `ui` | buttons and menus | buttons, text fields, switch, avatars: 22 of 23 scenes the same as the original in `gallery/run.sh` | |
| `state` | live data | people, communities, channels, members, permissions, settings; 90 native tests | nothing feeds the live events into it yet; messages, sending and read states empty; not run in a browser |
| `markdown` | message text | text, code with colours, formulas, spoilers, timestamps, emoji, mentions, links and pills drawn: 24 gallery scenes and 28,800 made-up texts give the same elements as the original (one 3 pixels off) | names, roles, channels and settings come from the stores (`markdown::start()`), tried with a unit test only; tooltips compared; missing: custom emoji by id (`state::emoji`), the section's name in a settings pill (P11's list), refreshed attachment addresses, link menus; colours in code: the one saved screen (Rust) is the same, 101 of 103 languages colour, `perl` and `fsharp` crash in the library itself and stay plain; not run on whole screens (`messages/`) yet |
| `editor` | text field | the message field works in Chromium; 63 of 64 random runs of 60 steps the same as the present one | one test fails (`createSlashSlotStateSegmentId`, 5 of 844 calls); typeahead menus, toolbar and search field missing |
| P16 | Relay's screens | start page, guest's home, join, sign-in, host and account dialogs: the 15 `account/` screens have the same elements as the original, pictures differ by at most 0.1 % of the pixels. Group invitations, encryption bars above the composer, protection and kind marks, kind notice: same elements as the saved screens. Squads, security codes, lines above the window, sound setup: drawn with made-up answers and looked at | choices below. In sound setup the sliders and lists are stand-ins until `ui` has them. Not tried: saved history, the restart button, going to a place after joining, a real microphone. The settings pages wait for P11 |
| P1 to P15 | | | |

## Choices in `base` and `host`

- `tr!` holds the English texts only, as Relay's window is English everywhere.
- An event that cannot be read is logged and skipped; an unreadable READY makes the connection start again.
- `compress=none` always: page and core are on the same PC.
- One server, the page's own origin, and one live connection for the account in use. The source's pool of connections,
  its handoff between them and the snapshot cache are not there.
- Settings from before the source's present storage (its own older versions) are not moved over; the present window did that.
- Stores with `persist` have their values as soon as they are made, because `app().start()` is awaited first.
- New account records carry a short `instance`; the present window fills in the rest when it opens.
- `on_reset` tells the stores that the account changed; they clear themselves.
- relay-web never answers op 8 (members): `GUILD_MEMBERS_CHUNK` is read but was never seen from a real server.
- Not written, as nothing in the saved screens needs them: prices (Relay sells nothing), the list of time zones for profiles
  (needs the `@vvo/tzdb` table), rules that only the server uses.

## Choices in the shortcuts

- The frame calls `keybind_manager().init()` when the window is shown and `destroy()` when it goes; whoever covers the
  window or records a shortcut calls `suspend()` and `resume()`.
- Shortcuts outside of the window (Electron's) are not there: `window.electron` does not exist in Relay.
- Areas fill the slots in `state/src/slots/keys.rs`; until then their shortcuts do nothing. An answer that is not
  filled counts as "no": no call rings, none is on the full screen.
- `state::component_bus` holds the source's ComponentDispatch as one typed bus per message, `FOCUS_TEXTAREA.dispatch(..)`.
- `keybindings/awaited.rs` stands in for read states, message editing and the focused message until those stores have
  the methods; an inherent method of the same name takes over, then the trait goes.
- `misc_help` does nothing, as in Relay today: it has no address to open.
- A changed list of shortcuts lets go of held keys only when the list really differs; the source does it every time.

## Choices in `area-relay`

- `ui::dialogs` (windows over the page), `ui::nagbar`, `ui::radio_group`, `ui::stepped_carousel` and `ui::Trans` were written with
  this part. Radio values are text. `FocusManager` and `Overlay` are our own stand-ins for floating-ui's.
- Left out of the sign-in layout: every page but `/login`, branding pictures, codes by app or mail, single sign-on.
- Left out of the windows: the pin that holds their size (Electron only) and the "Having fun?" toast.
- What other areas ask of Relay's core without a screen is in `state::relay`: sounds, notifications, voice messages, how a
  community protects its messages, what invitations and webhooks may say. `relayOffers` is always false in the source, so what
  stands behind it is left out.
- Saving files (`relay/host/RelayFiles.ts`) and the reports page wait for toasts and the settings window.
