# Status

| Part | Owner | State | Differs / not tried |
| --- | --- | --- | --- |
| `rx`, `view` | lead | works; `scripts/test-view.sh` | |
| `router` | lead | works; `pages` in `scripts/test-view.sh` | not driven by the window's own table yet |
| `css`, `icons` | lead | generated, 669 style files, 264 icons | icons drawn but not compared yet |
| comparison | lead | the present window against itself: 11 `friends/` screens, no pixel differs | other areas not run from the new setup |
| `base`, `host` | server connection | texts, permissions, numbers, dates, constants, wire types; requests, live connection, storage, accounts, `relay.invoke`. `tests-host/run.mjs`: 137 moments of the saved screens written the same; against a real relay-server it finds the present window's sign-in, connects, sends and deletes a message, uploads a file, connects again after a break and after the server was away, signs in and out, and the present window goes on afterwards | `base::rules` answers as the source does (its own cases, and every combination for accounts). Not tried: several accounts in the browser, RESUME against Relay (its core always answers READY); 3 MB sent in one piece got 413 from relay-web; choices below |
| `state`: `input`, `keybindings` | server connection | defaults, own shortcuts, their storage, older versions and syncing; keys, mouse, gamepad; what each shortcut does. `scripts/build.sh tests-keys && node tests-keys/run.mjs` gives the source's own code and this the same settings and the same keys: 51,340 made-up events on Windows, macOS and Linux answered the same, down to `preventDefault` and `stopPropagation` | What the shortcuts do is not in that comparison (`default_handlers.rs`, `message_handlers.rs`); choices below |
| `ui-base` | scrolling and popups | whole crate written: focus ring, scrollers, virtual list, scroll manager of the message list, tooltips, popouts, focus trap, motion (framer-motion and animejs as far as used, `layout` too), themes, accessibility, keyboard mode, drag and drop with mouse and keyboard, panes, popped-out windows, shared hooks. `scripts/test-ui-base.sh` does the same steps with the original and with ours in one page | choices and callbacks to fill in below. Not tried: WebView2, files dragged in from Windows, popouts in a second window, restoring the scroll at start |
| `ui` | buttons and menus | buttons, text fields, switch, avatars: 22 of 23 scenes the same as the original in `gallery/run.sh` | |
| `state` | live data | people, communities, channels, members, permissions, settings; 90 native tests | nothing feeds the live events into it yet; messages, sending and read states empty; not run in a browser |
| `markdown` | message text | text, code with colours, formulas, spoilers, timestamps, emoji, mentions, links and pills drawn: 24 gallery scenes and 28,800 made-up texts give the same elements as the original (one 3 pixels off) | names, roles, channels and settings come from the stores (`markdown::start()`), tried with a unit test only; tooltips compared; missing: custom emoji by id (`state::emoji`), the section's name in a settings pill (P11's list), refreshed attachment addresses, link menus; colours in code: the one saved screen (Rust) is the same, 101 of 103 languages colour, `perl` and `fsharp` crash in the library itself and stay plain; not run on whole screens (`messages/`) yet |
| `editor` | text field | the message field works in Chromium; 63 of 64 random runs of 60 steps the same as the present one | one test fails (`createSlashSlotStateSegmentId`, 5 of 844 calls); typeahead menus, toolbar and search field missing |
| P16 | Relay's screens | start page, guest's home, join, sign-in, host and account dialogs: the 15 `account/` screens have the same elements as the original, pictures differ by at most 0.1 % of the pixels. Group invitations, encryption bars above the composer, protection and kind marks, kind notice: same elements as the saved screens. Squads, security codes, lines above the window, sound setup: drawn with made-up answers and looked at | choices below. In sound setup the sliders and lists are stand-ins until `ui` has them. Not tried: saved history, the restart button, going to a place after joining, a real microphone. The settings pages wait for P11 |
| P1 | frame and rail | table of pages, root, layouts, rail with folders and drag and drop, user area, bars, tooltips, title, links inside the window, window with all shortcuts, start: signed in on the rig, on the nine states of rail and user area, `settings/shortcuts-cheatsheet` and `dm/unread-on-rail` rail, user area and that window have the same elements as the saved screens (a live message brings the person onto the rail) | what others draw is empty: menus, user popout, own microphone. `start/` screens wait for the channel page. Choices and stand-ins below |
| P2 to P15 | | | |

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

## `ui-base`: what others fill in

- At the start: `layer_manager().init()`, `overlay::dismiss_guard::install()`, `migrate_theme_profiles().await`, `theme_library().init().await`,
  `popout_window::set_layers_of_document(..)`; `<Popouts/>` in every window, one `<DndContext>` around everything.
- Outermost component: `use_rem_scale_tracking`, `use_page_classes`, `use_theme_css_variables`, `use_instance_custom_css`, `use_custom_theme_style`;
  with the pages: `use_holiday_classes`, `use_keyboard_mode_listener`.
- Menus and dialogs: `state::above::{set_context_menu_open, set_close_all_modals}`, `set_context_menu_target`, `connect_focus_blockers`.
- Live data: `save_synced_theme_with`, `account_theme().update_server_theme`, `connect_user_settings`, `refresh_attachment_urls_with`,
  `note_text` (the stub in `state` has to reach it) and `note_locale`, `keyboard_mode().{on_show_intro, set_intro_seen}`.
- Message list: the traits `MessageWindow` and `MessageStores`; `key` = channel; `dimension().reset()` when the account changes.

## Choices in `ui-base`

- Left out: phone, Mac and Electron branches, desktop theme targets and linked theme files, `SearchableListPopout` (belongs in `ui`).
- `drag="y"` of framer-motion is used only by the banner of an incoming call: whoever carries that over writes a small pointer handler.
- `anime(..)` takes seconds, animejs milliseconds. Children of `AnimatePresence` need a `key`.
- Where a library throws, ours writes to the console and goes on.
- `view::flush_sync` inside an event handler draws when the handler ends, not at once as in React.
- web-sys' `client_x()` and `scroll_top()` cut fractions off: use `dom::client_x(&e)` and its like.

## Choices in `area-frame`

- `window/connect.rs` answers what the lower crates ask of the stores (`register()` before the stores start, `connect()` after).
- The layout of the sign-in pages comes from the matched route; `START_PAGE` stands on all of them. Discovery always leads away.
- If the server does not answer at the start the window is drawn and asks again after 0.5, 1, 2, 5 and then every 10 seconds.
- Access denied and "link unavailable" are shown through `ERROR_DIALOG`.
- Left out: phones, Electron, gifts and payments, the set-up of a server of one's own, moving between browsers, several accounts,
  web push, the skeleton while loading, the menu of text fields, the badge on the app's icon.
- Links: a thread mention with Shift opens like any other; a link into the settings passes only its tab; nothing flashes at the message yet.
- `awaiting/` holds what has no owner yet: voice (states, restoring a call, the bar about software encoding, the push-to-talk hint), turning custom
  CSS off, the media viewer and quick switcher being open, menus of the home, favourites and folder buttons (no slots yet), the page with
  which "Create or join" begins, typing dots and the dot on the settings button. Custom emoji and attachment addresses in themes are not refreshed.
- There is one `layer_manager()` and one `overlay_stack()`, those of `ui-base`. Escape closes what lies on top across menus, windows and popouts.
- In `view`, what a key or click heard by a `Listener` changes also has its effects run at once, as in React; handlers of `also_on` that
  come back with the attributes they were put on run once.
- `compare/rig`: Mira's window is always the present one, so she can write before our composer can.
