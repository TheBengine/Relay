# Status

| Part | Owner | State | Differs / not tried |
| --- | --- | --- | --- |
| `rx`, `view` | lead | works; `scripts/test-view.sh` | |
| `router` | lead | works; `pages` in `scripts/test-view.sh` | not driven by the window's own table yet |
| `css`, `icons` | lead | generated, 669 style files, 264 icons | icons drawn but not compared yet |
| comparison | lead | the present window against itself: 11 `friends/` screens, no pixel differs | other areas not run from the new setup |
| `base`, `host` | server connection | texts, permissions, numbers, dates, constants, wire types; requests, live connection, storage, accounts, `relay.invoke`. `tests-host/run.mjs`: 137 moments of the saved screens written the same; against a real relay-server it finds the present window's sign-in, connects, sends and deletes a message, uploads a file, connects again after a break and after the server was away, signs in and out, and the present window goes on afterwards | `base::rules` answers as the source does (its own cases, and every combination for accounts). Not tried: several accounts in the browser, RESUME against Relay (its core always answers READY); 3 MB sent in one piece got 413 from relay-web; choices below |
| `ui-base` | scrolling and popups | focus ring, scroller, virtual list, placing, keyboard mode, accessibility settings: compared | popups' hover and dismiss, drag and drop not compared; motion shows only the end state |
| `ui` | buttons and menus | buttons, text fields, switch, avatars: 22 of 23 scenes the same as the original in `gallery/run.sh` | |
| `state` | live data | people, communities, channels, members, permissions, settings; 90 native tests | nothing feeds the live events into it yet; messages, sending and read states empty; not run in a browser |
| `markdown` | message text | text, code with colours, formulas, spoilers, timestamps, emoji, mentions, links and pills drawn: 24 gallery scenes and 28,800 made-up texts give the same elements as the original (one 3 pixels off) | names and settings come through `markdown::lookup::fill`, which waits for the stores; tooltips and link menus wait for `ui-base` and `ui`; colours in code: the one saved screen (Rust) is the same, 101 of 103 languages colour, `perl` and `fsharp` crash in the library itself and stay plain; not run on whole screens (`messages/`) yet |
| `editor` | text field | the message field with its menus of suggestions and the buttons above selected text, and the search field, written and driven side by side with the present ones in Chromium (`editor-page/drive.mjs`): 44 mixed runs of the finished message field and 36 of the search field, 40 to 80 random steps each, end the same; 844 calls of the rules answer the same | choices below. Not tried: a real input method, Windows' spelling menu, screen readers, WebView2 |
| P16 | Relay's screens | start page, guest's home, join, sign-in, host and account dialogs: the 15 `account/` screens have the same elements as the original, pictures differ by at most 0.1 % of the pixels. Group invitations, encryption bars above the composer, protection and kind marks, kind notice: same elements as the saved screens. Squads, security codes, lines above the window, sound setup: drawn with made-up answers and looked at | choices below. In sound setup the sliders and lists are stand-ins until `ui` has them. Not tried: saved history, the restart button, going to a place after joining, a real microphone. The settings pages wait for P11 |
| P1 to P15 | | | |

## Choices in `editor`

- What P7 gives `LexicalComposerInput`: `suggestions` (list, listbox id, what choosing does, and a callback that draws `Autocomplete`), the look
  of mentions and emoji in the context `COMPOSER_PILLS`, resolvers, `plain_text`. `LexicalRichInput.tsx` and `useLexicalAutocomplete.ts`
  are left to P7: they are stores and lists around this field.
- What the search gives `LexicalSearchInput`: `tokenize`, the chips of a query (`SearchQueryParser.ts` with its dates is the search's).
- Only Chromium's ways of Lexical, and only what the window uses: no node selection, no state as JSON, no slots, no listeners for
  changes in the page. Faults are logged, not thrown. Texts are not cached.
- The suggestions' unseen anchor element is not made; when the written word is scrolled out of sight the menu closes at once, not
  at the next scroll event.
- Copying writes `text/plain` alone, as the source does. Pasting trusts a serialized message only when it reads exactly.
- The present field breaks when half a slash command was deleted ("Invariant failed"); this one goes on.
- `allowEmpty` stands last in the state of a slash command's slot, as the source writes it.
- One known difference: after a delete at the very end the caret may stand inside the last text instead of behind it; same place to see.
- The bench leaves out where the buttons stand (`use_anti_shift_floating` is compared by itself) and their tooltips.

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

## Choices in `area-relay`

- `ui::dialogs` (windows over the page), `ui::nagbar`, `ui::radio_group`, `ui::stepped_carousel` and `ui::Trans` were written with
  this part. Radio values are text. `FocusManager` and `Overlay` are our own stand-ins for floating-ui's.
- Left out of the sign-in layout: every page but `/login`, branding pictures, codes by app or mail, single sign-on.
- Left out of the windows: the pin that holds their size (Electron only) and the "Having fun?" toast.
- What other areas ask of Relay's core without a screen is in `state::relay`: sounds, notifications, voice messages, how a
  community protects its messages, what invitations and webhooks may say. `relayOffers` is always false in the source, so what
  stands behind it is left out.
- Saving files (`relay/host/RelayFiles.ts`) and the reports page wait for toasts and the settings window.
