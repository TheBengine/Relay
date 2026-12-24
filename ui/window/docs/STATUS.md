# Status

| Part | Owner | State | Differs / not tried |
| --- | --- | --- | --- |
| `rx`, `view` | lead | works; `scripts/test-view.sh` | |
| `router` | lead | works; `pages` in `scripts/test-view.sh` | not driven by the window's own table yet |
| `css`, `icons` | lead | generated, 669 style files, 264 icons | icons drawn but not compared yet |
| comparison | lead | the present window against itself: 11 `friends/` screens, no pixel differs | other areas not run from the new setup |
| `base`, `host` | server connection | texts, permissions, numbers, dates, constants, wire types; requests, live connection, storage, accounts, `relay.invoke`. `tests-host/run.mjs`: 137 moments of the saved screens written the same; against a real relay-server it finds the present window's sign-in, connects, sends and deletes a message, uploads a file, connects again after a break and after the server was away, signs in and out, and the present window goes on afterwards | `base::rules` answers as the source does (its own cases, and every combination for accounts). Not tried: several accounts in the browser, RESUME against Relay (its core always answers READY); 3 MB sent in one piece got 413 from relay-web; choices below |
| `state`: `input`, `keybindings` | server connection | defaults, own shortcuts, their storage, older versions and syncing; keys, mouse, gamepad; what each shortcut does. `scripts/build.sh tests-keys && node tests-keys/run.mjs` gives the source's own code and this the same settings and the same keys: 51,340 made-up events on Windows, macOS and Linux answered the same, down to `preventDefault` and `stopPropagation` | What the shortcuts do is not in that comparison (`default_handlers.rs`, `message_handlers.rs`); choices below |
| `state`: `emoji`, `expressions` | server connection | lists of emojis and stickers, search, most used, favorites, saved media, all synced; whether something may be used in a channel. `node tests-emoji/run.mjs [rounds] [seed]` gives the source's own code and this the same made-up accounts: 4,500 cases answered the same (lists, search, ranking, merging with another computer) | Not in that comparison: stickers and saved media (same counting code), emojis found in a message's text. Favorite GIFs, GIF search, saved media and the changes of emojis and stickers are requests that no server has answered here yet; their addresses are read as the source reads them (`node tests-keys/addresses.mjs`, 50,000 the same). Choices below |
| `ui-base` | scrolling and popups | whole crate written: focus ring, scrollers, virtual list, scroll manager of the message list, tooltips, popouts, focus trap, motion (framer-motion and animejs as far as used, `layout` too), themes, accessibility, keyboard mode, drag and drop with mouse and keyboard, panes, popped-out windows, shared hooks. `scripts/test-ui-base.sh` does the same steps with the original and with ours in one page | choices and callbacks to fill in below. Not tried: WebView2, files dragged in from Windows, popouts in a second window, restoring the scroll at start |
| `ui`, `shared::avatars`, own icons | buttons and menus | buttons, fields, forms, small controls, avatars, icons, context menus, windows and questions, toasts, comboboxes, colour picker, searchable lists: all 175 gallery scenes the same as the original (elements, focus, callbacks, pixels) | react-aria's spoken texts in English only; a closed menu goes at once. Not tried: touch, right-to-left menus, input methods, menus in a window of their own. `scripts/british.py` puts the window's British texts in place of the source's: run it before a push |
| `state` | live data | every store of people, communities, channels, threads, forum, members, permissions, settings, navigation, invites, messages, sending, drafts, reactions, votes, saved messages, read states; all events of the server; `state::start`. 200 native tests. `scripts/build.sh tests-state && node tests-state/run.mjs` runs all of it in Chromium against a real relay-server, with the present window as the other person: start, message shown at once and sent, changed, deleted, reactions, typing, unread marks, signing out | emoji, stickers and saved GIFs are written by the server connection thread. Not tried: files, polls, forum, threads against a server; choices below |
| `host::synced` | live data | settings that follow the account; bytes equal to protobuf-es on 9 messages | not tried with two computers |
| `markdown` | message text | text, code with colours, formulas, spoilers, timestamps, emoji, mentions, links and pills drawn: 24 gallery scenes and 28,800 made-up texts give the same elements as the original (one 3 pixels off) | names, roles, channels and settings come from the stores (`markdown::start()`), tried with a unit test only; tooltips compared; missing: custom emoji by id (`state::emoji`), the section's name in a settings pill (P11's list), refreshed attachment addresses, link menus; colours in code: the one saved screen (Rust) is the same, 101 of 103 languages colour, `perl` and `fsharp` crash in the library itself and stay plain; not run on whole screens (`messages/`) yet |
| `editor` | text field | the message field with its menus of suggestions and the buttons above selected text, and the search field, written and driven side by side with the present ones in Chromium (`editor-page/drive.mjs`): 36 mixed runs of the finished message field and 39 of the search field, 60 random steps each, end the same (one more message run stops where the present field itself breaks); 844 calls of the rules answer the same | choices below. Not tried: a real input method, Windows' spelling menu, screen readers, WebView2 |
| P3 | friends and DMs | `area-people`: friends page, DM list, a direct conversation with its welcome part, groups (list, windows, menus, members), member lists, Members page. All 42 screens of `friends/`, `dm/` and `group/` open; pictures differ by 0.00 % in `friends/`, at most 0.08 % in `dm/` (one screen more, by the time of its messages) and at most 0.5 % in `group/`, apart from who is online and random avatar colours. Beside the present window without saved screens (`scripts/compare-live.sh people/`, `crew/`): two people writing to each other, a blocked person (at most 0.19 %), a group whose messages load. 15 native tests | friends in calls under "Active now" and what a screen reader hears of a new conversation are repaired but were not seen in a run. Relay switches personal notes off (`personal_notes`), so they cannot be reached. Not tried: a call |
| P6 `area-actions`: `reactions` | friends and DMs | the row below a message, its tooltip, the window of who reacted, the window of who voted. `scripts/compare-live.sh react/`: 14 of 14 screens open, pictures differ by at most 0.06 % (the action bar of the message is not drawn yet) | the choices for phones are left out. Relay's bridge has no list of who reacted (the window asks for `/reactions/{emoji}/users`, the bridge knows `/reactions/{emoji}`), so both windows were given the same two people; loading more than one page was not tried |
| `state`: `notification` | server connection | when a sound is heard and which (`sound()`, `sound_commands`), when somebody is told of a message or a friend (`notification()`), its text, the greeting and other words of system messages (`system_message_utils`), what a screen reader hears | Unit tests of settings, cooldowns and texts only; no notification has been shown by a signed-in window yet |
| P16 | Relay's screens | start page, guest's home, join, sign-in, host and account dialogs: the 15 `account/` screens have the same elements as the original, pictures differ by at most 0.1 % of the pixels. Group invitations, encryption bars above the composer, protection and kind marks, kind notice: same elements as the saved screens. Squads, security codes, lines above the window, sound setup: drawn with made-up answers and looked at | choices below. In sound setup the sliders and lists are stand-ins until `ui` has them. Not tried: saved history, the restart button, going to a place after joining, a real microphone. The settings pages wait for P11 |
| P5 `area-media` | message text | pictures alone and 2 to 10 together, GIFs, files, link previews, forwarded messages, spoilers, sound and video players (seeking, volume, speed, keys, full screen): 32 gallery scenes (`gallery/run.sh media/`) give the same elements and pixels as the original | viewer, menus, invites, polls and text previews missing; stickers never drawn; small window (picture in picture) never pressed; not run on whole screens (`messages/`) yet |
| P4 `area-messages` | messages and inbox | message rows, grouping, system messages, the list with scrolling, loading, unread bar, keyboard, copying; channel page, header, barriers, access states, the gates of mature channels and communities. Gallery: `messages/` 15 of 16 (one pixel at a hover), `list/` 10 of 10, `page/` 6 of 6. Against the present window run side by side in the same order (23 Dec, evening): all of `messages/` (39), `channel/` (21), `threads/` (5), `start/` and `search/` open; in `messages/` 0.967 to 0.998 of the lines are the same and at most 1.6 % of the pixels off | "Speak message" is missing where the machine has no voices: the present window falls back to eSpeak, which has no counterpart here. Which action bar is shown can differ, that is the moment of the picture. The settings window's scrollbar shows at once when it opens under the pointer; the present window does the same from the second time on, the first time its page is still being fetched. Not tried: stage and voice pages in a call, folded blocked messages. Left out: `ChannelFollowModal`, the store of people wrongly marked as spammers |
| P5 `area-media` | message text | pictures alone and 2 to 10 together, GIFs, files, link previews, forwarded messages, spoilers, sound and video players (seeking, volume, speed, keys, full screen), the media viewer (zoom, turning, small pictures, keys), previews of text files and tables (unfolding, whole file, choosing the language, wrapping), polls: 32 gallery scenes, 8 of the viewer, 14 of text files and 4 of polls (`gallery/run.sh media/,viewer/,text/,poll/`) give the same elements and pixels as the original | the menu of a picture is written but waits for `MESSAGE_MENU` (P6); who voted in a poll waits for `OPEN_POLL_VOTERS` (P6); stickers never drawn; small window (picture in picture) never pressed; not run on whole screens (`messages/`) yet |
| P6 `area-actions`, pins and inbox | messages and inbox | pinned messages with resizing, inbox with mentions, bookmarks and unread channels: the six `channel/` screens open | the action bar on the messages shown there. In the saved `channel/pins` the pin button is not yet lit; the present window lights it when run again |
| P5 `area-media` | message text | pictures alone and 2 to 10 together, GIFs, files, link previews, forwarded messages, spoilers, sound and video players (seeking, volume, speed, keys, full screen), the media viewer (zoom, turning, small pictures, keys), previews of text files and tables (unfolding, whole file, choosing the language, wrapping), polls: 32 gallery scenes, 8 of the viewer, 14 of text files and 4 of polls (`gallery/run.sh media/,viewer/,text/,poll/`) give the same elements and pixels as the original | the menu of a picture is written but waits for `MESSAGE_MENU` (P6); stickers never drawn; small window (picture in picture) never pressed; not run on whole screens (`messages/`) yet |
| P13 | Relay's screens | `area-community`: community settings (overview, roles, activity log, emojis, stickers, webhooks, invites, bans), channel, forum and category settings, the window that accepts an invitation. the 36 screens of `community-settings/` and `channel-settings/` that show these differ in at most 0.82 % of the pixels, mostly times and log entries of the test itself | not tried: files dragged in, the invitation window against the present one, uploading against a real server |
| P12 | Relay's screens | `area-preferences`: appearance, themes, chat, accessibility, language, shortcuts, advanced, and the quick CSS editor with its own code field, formatter, suggestions, checks, outline, element picker, docking and separate window. The 7 `settings/quick-css-` screens differ inside the editor by at most 0.016 % of the pixels. 25 actions in the editor were run beside the present window (search, menus, formatting, undo, docking, resizing, picking, separate window): the pictures are the same but for the points below | WebView2; importing files from Windows; composing with an input method; screen readers |
| P13 | Relay's screens | `area-community`: community settings (overview, roles, activity log, emojis, stickers, webhooks, invites, bans), channel, forum and category settings, the window that accepts an invitation. the 36 screens of `community-settings/` and `channel-settings/` that show these differ in at most 0.82 % of the pixels, mostly times and log entries of the test itself What they do: 35 steps (name and icon of a community, roles, emojis, webhooks, invitations, permissions, saving text, voice, forum and category channels, banning and lifting a ban, deleting a channel) driven in both windows with `scripts/compare-live.sh manage/`; Relay is asked the same apart from the two points below | not tried: files dragged in, the invitation window against the present one, moving roles by dragging |
| P10 `area-profiles` | profiles and menus | menus on a person, their dialogs (nickname, note, roles, timeout, kick, ban, block), small profile, profile window, status popout, custom status, role and badge lists, reporting a message, a person or a community On the rig the 25 `people/` screens, `friends/profile-from-row` and `messages/mention-profile` have the same elements in everything laid over the page; pictures differ by 0.0 to 0.2 % of the pixels where the page below is the same. Sending a report (also twice), going back in it, a note, a role, a status, a custom status and blocking ended the same in both windows | reporting a message is written but was never opened (it waits for `MESSAGE_MENU`, P6); timeout, kick and ban were opened, not confirmed; voice activity in a profile was never seen; choices below |
| P5 `area-media` | message text | pictures alone and 2 to 10 together, GIFs, files, link previews, forwarded messages, spoilers, sound and video players (seeking, volume, speed, keys, full screen), the media viewer (zoom, turning, small pictures, keys), previews of text files and tables (unfolding, whole file, choosing the language, wrapping), polls: 32 gallery scenes, 8 of the viewer, 14 of text files and 4 of polls (`gallery/run.sh media/,viewer/,text/,poll/`) give the same elements and pixels as the original | the menu of a picture is written but waits for `MESSAGE_MENU` (P6); stickers never drawn; small window (picture in picture) never pressed; `compare.sh messages/`: in the 24 of 39 screens that open, nothing of this area differs except the viewer's "Reply", which waits for `MESSAGE_ABILITIES` (P6, message menus); the other 15 wait for the message menu. In `text/` a different scene now and then differs by about 370 pixels at its start and is the same when run alone (timing, cause not found); `media/forwarded` differed once by the button "Forwarded from" |
| P6 `area-actions`: `threads` | message text | thread beside the channel, the sign below a message, list of threads with search and closed ones, new thread from a channel or a message, field, menu, settings. `compare.sh threads/`: 4 of 5 screens open, 0.959 to 0.970 of the lines the same, pictures 0.14 to 1.63 % off, what is left stands in other parts | the threads button once looked pressed where the saved screen does not; locked threads (Relay has none) never drawn |
| P6 `area-actions`: `message` | controls | the bar over a message, its menu with quick reactions, searching, translating and copying the chosen text, retrying and deleting unsent messages; the window for forwarding, which Relay never offers. Gallery: `actions/` 30 of 30. `compare.sh messages/`: all 38 screens open | "Speak message" is missing in the saved menus only because Linux has no voice of its own there. `messages/everyone`: the saved screen also has the `/poll` that `composer/slash-unknown-sent` sends, which is not run with `messages/` |
| P6 `area-actions`: `threads` | message text | thread beside the channel, the sign below a message, list of threads with search and closed ones, new thread from a channel or a message, field, menu, settings. `compare.sh threads/`: 4 of 5 screens open, 0.959 to 0.970 of the lines the same, pictures 0.14 to 1.63 % off, what is left stands in other parts | `threads/new-from-message` waits for the message menu; the threads button once looked pressed where the saved screen does not; locked threads (Relay has none) never drawn |
| P6 `area-actions`: `forum` | message text | list and gallery of posts, search, order, new post with preview, emojis and files, menu of a post. `compare.sh forum/`: 5 of 5 screens, no element of this part differs, pictures at most 0.04 % off. Sorting, gallery, search with and without hits, preview, emoji picker, posting with and without a picture, closing a post from its menu: 16 more moments driven against a real relay-server in both windows, all pictures the same | Relay keeps no tags or pinned posts of a forum (`messaging/threads.rs` and `routes.rs` in the bridge), and its first message has another number than the post: tags, their window, `DefaultReactionButton`, pinning, viewer from a card and the buttons below a post (`ForumPostActions`) are written but never drawn; guidelines and more than one page of posts not tried |
| The window in WebView2 | message text | `scripts/try-window.py` gives the published, unchanged Relay 2.1.1 this window with its own option `--client` and starts, signs in, opens a channel, sends and types messages, switches 16 times, opens seven settings pages and loads again. On GitHub's Windows machine (WebView2 158) all 16 steps pass, no panic, nothing uncaught, in three runs. To run it: change `scripts/windows-run.txt` and push to `claude/project-thread-o8vgcn` or `-is0v05` (`.github/workflows/rust-window-windows.yml`, about 20 minutes, never on main). Also there (runs 5 to 10): calls without a sound card (join, mute, other room, deafen, leave), and the first 16 steps at 125 and 150 % (`--force-device-scale-factor`, a stand-in for Windows' own setting). `scripts/windows_hands.py` works through Windows itself (`SendInput`, Danish keyboard): æøå, dead keys, AltGr signs, Ctrl+B/Z/A/X/V, the quick switcher, pasting a picture, choosing a file in Windows' dialog and dragging one in all pass in both windows, and the messages reach the server. Pictures 0.2 to 0.4 % off, mostly the avatar's colour, which comes from the account's random number; `signed-in` (3 to 4 %) not looked into; `signed-in-after-reload` was 5 % off in a narrow window only because the present window is up to 2 seconds later to go to the newest message and to mark unread channels. After that they are the same, so the step now waits. Middle channel switch 82 ms (present 90), at 125 % 85 (96) | The emoji panel (Win and full stop) opens but gives no emoji on GitHub's machine, in either window, and both do the same with it; try it on a real PC. Not tried: a microphone, sharing, tray, a slow PC, a real graphics card. Seconds from the program's start are not comparable, as the first program on the machine is always slower |
| P1 to P15 | | | |
| P8 `area-pickers` | server connection | the pickers for emojis, stickers, saved media and GIFs (search, skin tones, folding, keys, resizing, menus, favourites), the info card of an emoji or sticker, saving and changing media, role icons; in `shared::expressions` the lists of a community's emojis and stickers with renaming, editing and deleting. the 23 `pickers/` gallery scenes give the same elements, pixels and requests; two of the lists are now and then a pixel off at a hover. 12 native tests | No signed-in window tried, nor WebView2. The join button of the info card for a listed community is not compared: Relay has no listing |
| P1 | frame and rail | table of pages, root, layouts, rail with folders and drag and drop, user area, bars, tooltips, title, links inside the window, window with all shortcuts, start: signed in on the rig, on the nine states of rail and user area, `settings/shortcuts-cheatsheet` and `dm/unread-on-rail` rail, user area and that window have the same elements as the saved screens (a live message brings the person onto the rail) | what others draw is empty: menus, user popout, own microphone. `start/` screens wait for the channel page. Choices and stand-ins below |
| P7 `area-composer` | text field and controls | sending, editing, replying, drafts, suggestions, names and emojis in the field, files, voice messages, sending dialogs: compared step by step with the present window on two real servers, and the 33 `composer/` screens differ only outside the composer | Ctrl+Up waits for `ADJACENT_MESSAGE` (P6); voice messages tried with a pretend core only; not tried: video preview, upload progress on a slow line, WebView2 |
| The other areas | | | |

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

## Choices in the emojis

- `FlatEmoji` is one type for an emoji of a community and one that everybody has; its picture is asked for with `url()`.
- The lists are not observed, as in the source: whoever shows them listens to `component_bus::EMOJI_PICKER_RERENDER` and
  `STICKER_PICKER_RERENDER`.
- The search looks at every emoji instead of keeping lists for pieces of three letters; what it finds is the same.
- A skin color chosen on another computer counts at once; in the source only from the next start on.
- Favorite GIFs are `favorite_gif()`, the requests `expressions::{gif_commands, favorite_gif_commands,
  favorite_meme_commands, guild_emoji_commands, guild_sticker_commands}`; toasts and "too many" go through the slots
  `TOAST` and `ERROR_DIALOG`. "Too many saved media" is the window of a server of one's own, without prices.
- Pickers tell the composer over `component_bus::{GIF_SELECT, STICKER_SELECT, FAVORITE_MEME_SELECT}`.
- Added elsewhere: `host` `Request::send_with_reply`, `ui-base` `attachment_cdn_url` is public and can take signatures
  away, `messaging::api_attachment_url`, `shared::use_sticker_animation`.
- Whoever sends tells `emoji::sent_expression_usage`; whoever reacts calls `emoji().record_reaction_emoji_use(id, name)`.

## Choices in `area-media`

- Left out of polls, because Relay's never have them: an end (and `PollResultMessage` with it), emoji in answers, the note of anonymous votes.
- `InviteEmbed` and `ThemeEmbed` are left out. Relay's invitations are `https://thebengine.github.io/Relay/#…` and `relay://join`, which are
  ordinary links; only an address nobody is given (`relay-app.localhost/invite/<code>`) would show "Unknown invite" in the original.
- Players: `useVideoDecodability` (only a line in a log), the swap to a renewed address and the halves for small screens
  and Safari are left out. `ui::components::slider::SliderTooltipPortal` was empty and is now carried over, so every
  `Slider` with `onValueRender` has its tooltip. The slot `ROUTE_MEDIA_FOR_SOUND_CAPTURE` answers nothing: Relay's core takes the sound of a shared window itself.
- Viewer: `MEDIA_VIEWER` draws it (`GlobalOverlays` does); `MESSAGE_ABILITIES`, `REPLY_TO_MESSAGE` and `FORWARD_MESSAGE` wait
  for `area-actions`, without them the viewer has no buttons for answering and forwarding. `PanZoomSurface` knows only the
  settings the viewer uses. Left out: the halves for phones, searching the web for a picture (only pictures from outside Relay).
- The menu of a picture gives `MESSAGE_MENU` its parts: `inline_media_items`, `media_links` and `media_submenu`.
- Text previews: the button with a search field in its list is `ui::combobox::SearchCombobox`, for others too; its list comes
  into the page when it opens, the original's already when the button has the focus. The original side of the gallery takes the
  library that colours code from our `libraries/highlight`.
- `MediaPlace` carries what the source hands to every picture one by one: message, attachment, place in the list.
- Left out, as Relay's server never sends it: Bluesky and YouTube previews, videos that play as GIFs, files that run out,
  blurred regions, sounds drawn as waves; and deleting one of several files, hiding previews, changing descriptions
  (`relayOffers` says no).
- `markdown::text::message_copy_text` is the source's MessageCopyTextUtils, also for the "Copy text" of a message (P4, P6).
- `shared` has `SpoilerOverlay`, `GuildIcon`, `GuildAcronym` and `TimestampWithTooltip` for everybody.
- The slots `MESSAGE_REACTIONS`, `MESSAGE_THREAD_CHIP`, `MESSAGE_MENU` (P6), `MESSAGE_UPLOAD_PROGRESS` (P7), `STICKER_POPOUT`,
  `STICKER_MENU_ITEMS`, `MEDIA_IS_FAVORITE`, `TOGGLE_MEDIA_FAVORITE` (P8) and `OPEN_MATURE_MEDIA_GATE_DETAILS` (P13) wait for their owners.
- `ChannelIcon` of the slots has a `size`, `1rem` for the source's `sm`.

## Seen in the present window

- Headless on Linux neither window tells the server what was read: after opening `general` and writing in it, the server still counts
  41 unread for that person, and after a reload the channel is marked unread. Perhaps only because no real window has the focus;
  not tried on a PC.
- Its first connection fails in every run (Linux and Windows): "Gateway zstd-stream decompression failed", then it connects again without
  compression. It costs one connection at each sign-in. This window does not do it.
- Joining a call without a sound card: Rust says once "Microphone format: ... Relay will retry your selected devices." The source
  shows it as a toast, but the present window did not show it in any run on Linux, first join or second; probably it
  begins to listen (`ensureCallRuntime`) after it was said. This window shows it for 5 seconds. Kept, as the source means it.

## Choices in `area-actions`: threads and forums

- `MESSAGE_PREVIEW`, `MESSAGE_RESULTS`, `BARRIER_BASE` (filled by `area-messages`) and `EMBEDDED_COMPOSER` (`area-composer`) draw what
  the source takes straight from those folders. `OPEN_POST_MEDIA`, `FULL_VIEW_LABEL` and `SENSITIVE_MEDIA_HIDDEN` (`area-media`) are
  for the pictures of a post.
- `EmojiPick` has the channel, so that the community's own emojis come along, and whether the choice is a reaction.
- The field of a post says "Send a message in ..." from `placeholder_text` in `area-composer`; the source hands the sentence in.
- A draft of a post (`forum_post_drafts`) is held in this crate, its text in the ordinary drafts.
- Layouts for telephones are left out.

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

## Choices in `area-people`

- `DM_LAYOUT` draws the conversation of the address itself, as the source does; `CHANNEL_PAGE` is not mounted for it.
- A private call comes whole from its owner through `USE_DIRECT_CALL`: its state, the bar for who is not in it, its participants.
- `RelationshipChange::{CancelRequest, IgnoreRequest}` ask nothing first, the others do, as in `RelationshipActionUtils`.
- `shared::controls::PictureStack` is `AvatarStack` with `children`.
- `markdown::guild_acronym` is where the letters of a community live, since `shared` needs `markdown`; `shared` offers it too.
- `scripts/compare-account.sh group/` signs in at a Friends service first; `compare.sh` has no groups.
- Tooltip of "Send friend request" for an unfinished account always says "Add an email"; Relay has no such accounts.

## A trap in the source

- `<X /> {/* relay-patch */}` at the end of a line leaves a space in the page. In `UserMessage` it keeps the box under a message from
  being `:empty`, which is 4 px of height for every message. Four places, all in that file, all copied.
- One store, one place: a stand-in for `MemberList` in `area-messages` beside the real one in `state` made "Hide members" do
  nothing in groups. Search `pending.rs` and `awaiting.rs` when a store arrives.

## Choices in `area-relay`

- `ui::dialogs` (windows over the page), `ui::nagbar`, `ui::radio_group`, `ui::stepped_carousel` and `ui::Trans` were written with
  this part. Radio values are text. `FocusManager` and `Overlay` are our own stand-ins for floating-ui's.
- Left out of the sign-in layout: every page but `/login`, branding pictures, codes by app or mail, single sign-on.
- Left out of the windows: the pin that holds their size (Electron only) and the "Having fun?" toast.
- What other areas ask of Relay's core without a screen is in `state::relay`: sounds, notifications, voice messages, how a
  community protects its messages, what invitations and webhooks may say. `relayOffers` is always false in the source, so what
  stands behind it is left out.
- Saving files (`relay/host/RelayFiles.ts`) and the reports page wait for toasts and the settings window.

## Choices in `area-settings`

- Profile page and the windows for choosing and cutting a picture (`shared::expressions`): same elements as the saved screens; a real
  picture turned, cut and saved against a real server. `EMOJI_PICKER`, `GIF_PICKER` and `PROFILE_PREVIEW` are empty until those areas fill them.
- Moving pictures (GIF, WebP, APNG) cannot be cut: the source does it with 1,300 lines of worker code. "Skip cropping" uses them as they
  are; saving a cut shows an error. Moving AVIF is always refused. Whether a picture can be cut is tried on the file, not read from its format.
- Switches for premium, pass and visionary badges are left out. Empty text is saved as `null`.
- Left out: e-mail, single sign-on, two-factor sign-in, passkeys, recovery kit, push to phones, Fluxer's own sounds.
- Right after a new avatar is saved the server answered 404 for it once, and 200 a little later; not looked into.
- Notification settings of a community, folder settings and the cogwheel's menu: compared or tried against a real server (saving, overrides,
  changing and deleting a folder). Opened by `OPEN_GUILD_NOTIFICATION_SETTINGS` and `OPEN_GUILD_FOLDER_SETTINGS`; no menu calls them yet.
- "Reply mention preference" there is not kept: Relay answers 404 to `PATCH /guilds/<id>/members/@me`, which the present window sends too.
- `CHOOSE_IMAGE`, `shared::{permission_components, recipient_list}` and `state::search::{forward_destination_search, search_text_matching}` are
  written; the search has unit tests, the others were never drawn. The quick switcher needs the same search.
- Fluxer's own microphone test and voice page are left out: Relay has its own. They only showed in the settings search.
- Community-side panels, Reports and Access check were never drawn.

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

## Choices in `area-community`

- Every community is Relay's, so what the source hides for those is not there: role icons, hoisting and mentioning by role, roles people
  give themselves, voice settings of a channel, vanity addresses, a sticker's description and tags, "Purge", "Allow cloning".
- The activity log: Relay sends neither changes, options nor reasons, so no line opens. Of the 3,000 lines that word changes only the
  sentences remain that come out of who, what and which. When Relay starts to send changes, those have to be written:
  they are nearly all that `scripts/written.py --missing` still lists for P13.
- Saving a voice channel sends only what the window shows; the source also sends the unchanged bitrate and limits, which it hides for Relay.
- Emojis are always a list; nothing in the source sets the grid. A new name is sent once. The source sends it twice and then once more with the old
  name, and may say "Couldn't rename this emoji" although it did (seen in the present window with `scripts/compare-live.sh manage/`).
- Settings windows are pushed `of_type`, which keeps them drawn behind the windows they open.
- The slots of the age gates (`MATURE_CONTENT_GATE`, `ASK_CHANNEL_GATE`, `CHANNEL_ACCESS_GATE`, `OPEN_MATURE_MEDIA_GATE_DETAILS`) and
  `SELF_ASSIGNABLE_ROLES_PAGE` stay empty: Relay marks nothing as mature and has no such roles.
- The window that accepts an invitation does not offer accounts on other servers, a look before joining, or reporting the community.

## Choices in `area-preferences`

- Left out because Relay does not have it: zoom level, the desktop's spelling engines and system-wide shortcuts, the espeak voice, the
  notice about translations, links to pages, the voice entries of Advanced, the desktop theme, trusted sites, linked files and folders,
  the row "Share" on the Themes page.
- The recovery kit (`RECOVERY_KIT`) is not filled: Relay's core answers 404 to `/users/@me/recovery-kit`, so nobody can ever get one.
- "Share" in the editor's menu is there as in the present window, and ends as there in "Couldn't create a theme link". The list of friends
  that stands behind it has never had a link to send.
- The code field is our own instead of CodeMirror, with its names and measures. It draws every line, not only those in view, so a
  very long theme costs more; nothing above 1,300 lines was tried.
- The formatter follows prettier 3.10.3: none of 1,282 samples differ. Known to differ: `--c:{a:b}` and `margin:- 1px`.
- Property names in the suggestions come from the browser. AltGr never sets off a shortcut. There is no "undo selection".
- After folding everything the cursor stands at the edge of the fold; CodeMirror leaves it inside, where it is not seen.
- Ctrl+Shift+M opens the list of problems; in the present window it did not when tried, though the source binds it.
- After a click on a button its tooltip stays away; in the present window it can come back while the pointer rests there.
- Frames and separate windows: `ui::register_mirrored_layers` gives them their dialogs, popups, menus and messages. From the first one on
  `dyn_into` also knows elements of other windows (`other_documents.js`). Animations count on the clock of their own document.

## Choices in `area-channels`

- Compared with the reference: the `community/` menus, windows and the favourites have the same elements, classes and texts. What still differs: Base UI writes `pointer-events: auto` on an open submenu's parent, here it is absent; ids that are counted up.
- Left out because the present window never shows it with Relay: stage channels, the staff-only bar, visits to communities one is not in, phone layouts, premium, debug lines, ids, following channels, link channels' own menu lines, vanity addresses and the friend list in the invite window, and everything `relayOffers` hides.
- `SkeletonLayoutMemory` is left out: the skeleton always has its usual five rows or so, not those the community had last time.
- Dismissed bars above the channels come back after a reload.
- "Add a community" has the landing page only. Its two buttons open Relay's flows `host_setup` and `join`; the other pages belong to Fluxer's servers.
- Invitations to a person (`INVITE_TO_COMMUNITY`) are made with the usual length and sent as an ordinary message.
- "Follow this channel" (`OPEN_CHANNEL_FOLLOW`) is written, because the button in the header of an announcement channel is there in the present window too. Relay's core always refuses, so the window that says it worked is left out, and so are the two warnings about mature channels.
- Nobody fills `ACCOUNT_GATE`, `ACCOUNT_GATE_FLOW`, `ASK_CHANNEL_GATE` and `OPEN_MATURE_MEDIA_GATE_DETAILS`, on purpose: the core always sends `account_tier: verified`, `nsfw: false`, warning level 0 and no mature pictures (`crates/relay-fluxer-bridge/src`, `world.rs`, `people/users.rs`, `guild_admin/model.rs`). They are needed the day the core sends something else.
- Tried in both windows with one script on 23 December 2026: joining two further communities, one with 60 members, switching, mentions, dragging channels and communities, and folders (made, named, opened, reordered, emptied, marked as read, deleted). Same answers and requests. A window opened from another window gives Tab back when it closes (`ui-base`, `portal.rs`).

## Choices in `area-pickers`

- Left out: premium and its previews of locked stickers and emojis, phones, Firefox, and searching GIFs with a picture.
- The widths of the panes and what is folded are kept where the present window keeps them.
- The favourites of channels and communities are in `area-channels`.
- The present window never shows what is wrong with a name in "Edit sticker" (the fields are not drawn again when saving is refused). Ours shows it.
- `shared::expressions` has `EmojiListItem`, `EmojiListHeader`, `StickerGridItem`, `EditGuildStickerModal`, `StickerFormFields`, `StickerPreview`
  and `TagListField`. `area-community` uses them all; its "Add sticker" sends the same request as the original, picture included (scene `pickers/add-sticker`).
- Added elsewhere: the slots `SAVE_FILE` and `STICKER_MENU`, `EmojiMenu.event` is the `MouseEvent` itself. In `view`, a pointer that comes from an
  element that is still on the page but has no handlers no longer counts as coming from outside, as in React.
- The gallery answers requests from `gallery/texts/answers.json` and compares what both sides asked the server.

## What the browser keeps (`scripts/page.py`)

relay-web lets browsers keep `/assets/` for a year. Program and styles therefore lie in `/assets/window-<hash>/`: with
fixed names an update would have kept showing the old window. `assets/highlight/` and `assets/katex/` still have fixed
names; rename them when they change.

## Choices in `area-frame`

- `window/connect.rs` answers what the lower crates ask of the stores (`register()` before the stores start, `connect()` after).
- The layout of the sign-in pages comes from the matched route; `START_PAGE` stands on all of them. Discovery always leads away.
- If the server does not answer at the start the window is drawn and asks again after 0.5, 1, 2, 5 and then every 10 seconds.
- Access denied and "link unavailable" are shown through `ERROR_DIALOG`.
- Left out: phones, Electron, gifts and payments, the set-up of a server of one's own, moving between browsers, web push, the menu of text fields. The page of roles one picks oneself only knows "nothing to pick", which is all Relay sends.
- Left out because Relay never asks for them: `set_layers_of_document` (windows popped out of the page) and `refresh_attachment_urls`
  in themes (Relay signs no attachment addresses).
- "Create" and "Join" in the menu for adding a community go straight to Relay's own flows.
- After a restart during a call the bar offers to connect again (`state::voice::voice_session_restore`, for five minutes). Camera and
  screen are not turned on again.
- The window opens at the last place. It is saved only once the server has said who is signed in, and restored without a step in the history.
- `state::messaging::tracking_url_sanitizer`: the rules are made from the source by `scripts/tracking_rules.mjs`. `tests-state/sanitize.mjs`
  compared 9,294 addresses with the source: none differed.
- `app/src/crash.js` draws the screen after a crash, without the wasm. It shows the final state at once, without "Checking for updates".
- Our own files lie in `assets/own-<sum>/`, because Relay lets WebView2 keep `assets/` for a year. Ask for one with `view::dom::own_file`.
- `view::dom::protect_storage()` hides `localStorage`, `sessionStorage`, `indexedDB` and `caches` at the start, as the present page does.
  Use `view::dom::local_storage()`; a script must take what it needs while it loads.
- There is one `layer_manager()` and one `overlay_stack()`, those of `ui-base`. Escape closes what lies on top across menus, windows and popouts.
- In `view`, what a key or click heard by a `Listener` changes also has its effects run at once, as in React; handlers of `also_on` that
  come back with the attributes they were put on run once.
- `compare/rig`: Mira's window is always the present one, so she can write before our composer can.
- Known differences: the box around dialogs on the sign-in pages has another `data-flx` name and one more hidden span for screen readers.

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
| Video frames through shared buffers | yes | read (`frame_tracks.rs`); never seen with a picture from Windows |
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
| `devices.select` | `relay/voice/RelayMediaPort.ts` | `area-calls`, passed on | a chosen microphone, speaker or camera is stored and nothing changes |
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

Repaired: choices kept in the accessibility store (Accessibility, Appearance, Chat) were never sent and were forgotten after a reload
(`state/src/accessibility.rs`); the link to Themes did nothing while the settings were open; sounds went on after leaving Notifications;
the push-to-talk key was asked for late; requests for Encryption and Connections went one after another.

What still differs:

- The order of requests sent in the same moment, and the version and `x64` instead of `x86` at the foot of the menu.
- `/users/@me/recovery-kit` is not asked for (always 404). "Embed debugger" and "Design system" are left out of the developer tools.
- The live connection sends the person's presence twice at the start, the present window once (`state/src/live/connection.rs`).
- Not synced with the account, though the source does: `nagbars`, `localSpamOverrides`, `sudoPrompt`, `dismissedUpsells`.
- Not tried: a backup or transfer with the real core, creating a server to the end, all of it in WebView2.
## Keyboard and traffic beside the present window (23 Dec 2026)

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

## people/ and settings/ beside the present window

Both windows driven through the same screens in the same order (23 Dec): 26 `people/` and 30 finished `settings/` screens hold the same elements. What still differs, and why it stays:

- The menu of the microphone button focuses its slider at once. The present window does so from the second opening on; at the first its content is still being loaded.
- With the password window open, what lies behind it is out of the Tab order already; in the present window it is only behind the window's focus trap. Nobody can notice.
- Scroll thumbs in the settings differ by up to 2 %, in the present window from one run to the next too: it measures while the window is still growing.
- Appearance, chat, accessibility, language, shortcuts and advanced settings: the same too. In the settings search the voice part is
  Relay's own page instead of Fluxer's, as chosen under `area-settings`. Choosing Danish leaves the window English.
- Files of these packages without a counterpart hold only texts and search lists that stand elsewhere in Rust, single sign-on, or
  system-wide shortcuts through a Linux desktop (`SystemShortcutsSection`, `SystemShortcutRowHint`), which Relay for Windows never shows.
- The list beside the settings may stand scrolled in one picture and not in the other: the test's own click scrolls it.
- Not compared: themes and the CSS editor, which were still being written.

## Choices in `area-profiles`

- Left out, as Relay has none of it: copying ids, dates of joining, menus of webhooks, connections, editing on a phone, the
  admin panel, reverse image search, reporting on the authorities' form.
- A profile in the settings is one component, `PROFILE_PREVIEW`; a press on it opens the profile window with nothing fetched.
- `ReportFlowMessagePreview` draws the message it was given through `MESSAGE_PREVIEW`, as pins and inbox do: messages
  never change in place here, so no copy is made.
- "Finish account setup" in a report opens the questions about the account through `ACCOUNT_GATE_FLOW`, also on a server that does not
  tell account levels; the source opens the same window without its reason there.
- `ExternalLink` and `openExternalUrl` stand in `shared`, `InfoAlert` in `ui`.
- To fill by the calls (P14, P15): `USER_VOICE_ACTIVITIES`, `USE_VOICE_JOIN`, `USE_STREAM_WATCH`, `COPY_VOICE_DIAGNOSTICS`,
  `VOICE_PARTICIPANT_MENU_ITEM`, `VOICE_CONNECTION`. Until then profiles show no voice activity.

## Choices in `area-search`

- The quick switcher does not look in other accounts, because the window has no account switcher. The parts for phones and
  the preparation while nothing happens are left out too.
- It recomputes when a channel or this user changes; the source is told by each of the server's events.
- The present window's switcher also finds seven parts of Privacy and one of Account that `RelayHidden.ts` hides, and they
  lead to nothing. They are not in the settings table here, so they are not found.
- An answer to an earlier search that comes late is dropped; the source shows it.
- `slots::SEARCH_RESULT_MESSAGES` draws messages of one channel outside its list: found, pinned, or a thread's first.
- `shared::destination_search_sources` and `shared::channel_origin_icon` are meant for the forward window as well.
- `shared::search_providers`: `WebSearchMenuItems` and `TranslateSelectionMenuItems` for the menu of a message with selected
  text, `ReverseImageSearchMenuItems` (nothing for Relay's own pictures), and `SearchProvidersContent` for the three windows
  that the advanced settings open. The stores are in `state::search::url_template_providers`.
- Left out: `SearchFilterChip`, only for phones.
- Not tried: more members than the window has loaded, two communities, groups, a forum's posts by name, deep links.

## Choices in `state`

- Stores hold no other store when they are made. What the source does while its modules load is in `start/`, what an event does in `live/`.
- One server and one account per window, so `instanceId` is in no record. Left out with their screens: gifts, premium, mobile, developer tools, several accounts at once.
- What the last visit left is put back before the server has answered: see `boot_state` below.
- `AttachmentUrlRefresher` is left out: Relay signs no attachment addresses, so there is nothing to renew.
- `messaging_messages().get_messages(..)` is not followed, as in the source; read `.version()` too. Reactions and votes are followed without subscribing.
- Copied faults: a call's `ended_timestamp` is lost when a message is updated; a mute of more than 24.8 days overflows the timer.
- Guild visits and self-assignable roles answer false. `PollsRollout` asks `/experiments` once for each account that is ready: Relay answers since PR 97, and without that answer "Create poll" is not offered.
- Sounds: only Relay's core plays them, so the browser's playing, its queue, previews and own sound files are left out, and with them
  `CustomSoundDB`, `SoundLabels`, entrance sounds (Relay hides them) and `PLAY_SOUND`. Calls set `sound().set_self_deafened_resolver(..)`.
- Notifications: only Relay's own. Left out: `AccountEngineNotifications` (Electron), web push, `NotificationTracker` (nothing can be closed), icons.
  `markdown::start` fills `PLAINTEXT_PREVIEW`; without it the text is shown as it was written.
  Whoever ports `ScreenReaderAnnouncer` reads `screen_reader_announcements().message()`; calls carry over the reading aloud of messages.
- Slots to fill before `state::start`: `WINDOW_IS_FOCUSED` (without it nothing is marked as read by itself), `MEDIA_VIEWER_IS_OPEN`,
  `GUILD_VOICE_CALL_IS_EXPANDED`, `CALL_FULLSCREEN_SCOPE_KEY`. The dialogs are in `slots/{sending,user,app,channel,synced}.rs`.

## The last visit, shown while the window loads (`boot_state`)

- `state::boot_state` puts messages, members, unread marks and the place in the list back; `area-frame::boot_state` keeps
  them and the picture of the window. The picture and the grey window are drawn by the two scripts of the present window's
  page (`scripts/page.py`), so they do not wait for the wasm. The picture, IndexedDB and the keys pressed meanwhile are
  small JavaScript files (`store.js`, `picture.js`, `input.js`).
- The format is called `R1` and the build is part of the key: neither window reads what the other kept.
- Everything is put back at once; the source does it in steps. Left out: active-now cards, phones, and in the grey window
  the buttons Relay's rail does not have. The present window's flash after a reload in a channel is not copied.
- Filmed in the cloud (release, headless Chromium), this window and the present one: reload in a channel, picture 282 and
  279 ms, live 706 and 1207 ms; sign-in page 592 and 939 ms; new browser at `/` 963 and 1064 ms. Not measured in WebView2.

## The message list in motion (`compare/motion`)

23 Dec 2026, release build dcf094a8 beside the present window, 4000 messages, 1440x900, headless Chromium on Linux.

- Same painted positions in both: messages arriving at the bottom and while scrolled up, edits and deletions above, jumps from a reply, a pin, search and a mention, page after page forward after a jump, window size and text size.
- No worse than the present window: slow and fast scrolling, pictures that arrive late, the server gone for five seconds and back.
- "New messages" bar and marking as read: the same. When messages arrive within about 0.2 s of opening a channel, both windows count some of the unread ones as read; kept as it is.
- Fault outside this folder: after a jump one cannot scroll forward to the present, in either window. `history_arrived` in `crates/relay-client/src/fluxer_bridge/messaging.rs` gives 24 newer messages of 50 where the window asks for 25 before it believes there are more. With one line changed both windows scroll on and "Jump to present" works; tried with a relay-web built that way.
- Not tried: link previews that arrive late (no internet in the test), WebView2, a real touchpad.

## Choices in `area-messages`

- `node compare/compare.js <reference> <out> channel/ --all` prints every line that differs, not only the first four.
- The widths of the grey placeholder lines come from the channel's id, which Relay gives anew on each server: they differ between any two runs.
- A dialog makes what is around it `inert`, but goes inside whatever holds an `aria-live` element. Until the search field (P9)
  stands in the header, `inert` therefore sits further out than in the saved screens.

## Choices in `area-calls`

P14 and P15 both live here: sharing needs the engine at every step, and an area may not use another. `area-sharing` stays empty.
Compared in a real call between this window and the present one (`compare/screens.js`, `voice/*`): 13 screens of a voice channel and
three of a direct call.

- Only Relay's own engine. Left out: the browser's voice engine with its rooms, meshes, workers and statistics, stage channels, a call
  in several places at once, sounds on entering, moving to another region, a call without ringing (Relay always rings).
- Windows of their own for a call are left out: Relay never offers them (`call_windows`). `POPPED_OUT_BAR` stays empty.
- As in the present window: this device always counts as muted in `data-lk-audio-muted`, details say "Measuring…", no volume for the sound of a stream.
- Watching a screen: three states instead of the source's machine; it has failed after 15 s without a picture (-2303) or when it cannot be attached (-2302).
- `VoiceSettings` holds only how the call looks. The rest belongs to Relay's core.
- The page of an incoming call is looked up each time. In the source it is lost for good when leftovers of popouts are swept while nobody
  rings, and then a call rings without being seen.
- Reasons for a blocked call know no server that sends mail.
- Sheets for telephones and the pretended call of the developer menu are left out.
- Sharing: the volume of a stream (`StreamAudioPrefs`, `FocusedStreamVolumeControl`) is left out, as Relay's page never has a sound track
  of a shared screen. `CameraPreviewModal` is Relay's own (`RelayCameraPreview`). Pop-out, stage entries and copying ids are left out.
- Menus on devices (`state/relay_devices.rs`): Relay's own list, and the choice goes to Relay (`devices.select`), as in PR 103 of the shipped app, which is newer than the
  published window this one is compared with. Seen in a call with an imitated list of devices. A chosen camera goes along with `call.startCamera`.
- Volumes, noise filter, push-to-talk and input level in those menus (`state/relay_call_audio.rs`): Relay's own, as in PR 105 of the shipped app (f31f3d7a), and
  "Noise suppression" stands where the source has "Input profile". Seen in a call with imitated answers: the same messages as that PR sends (`audio.quick.patch`,
  `audio.level` every 80 ms while the menu is open). **Both methods need a Relay with PR 105**: with 2.1.1 and older these controls are refused and go back.
  The pictures `voice/menu-input`, `voice/menu-output` and `voice/menu-camera` therefore differ from the published window until it has PR 103 and 105.
- "Listen to Myself" and the levels of the voice settings page: asked for with `audio.live` every 80 ms while the page is open and can be seen, as in the change to the
  shipped app that comes after PR 105. Seen with imitated answers. An older Relay refuses the method, and then no level is shown.
- "Automatic" is the only region, and the sound
  groups of the browser's streaming mode are left out.
- "Copy voice diagnostics" copies a shorter text: what Relay's engine knows.
- Small pictures of shared screens (`hooks/stream_preview.rs`) are fetched only while looked at; another person's share and its spectators were seen with
  voice states changed on the way to the page, in both windows, not with a real screen.
- Picture in picture (`state/pip.rs`, `components/pip_overlay/`): opening, dragging, throwing, resizing by hand and keys, its menu and dialog
  gave the same places as in the present window. The 15 s until "Watching failed" start again when a shared screen moves between the call
  and the small pane; in the source they go on. Watching again on its own (`ScreenShareVideoSubscriptionRecovery`) is left to Relay's core.
- The page sends no pictures of an own share (`ScreenSharePreviewUploader`): Relay's core answers "unsupported" to `/streams/.../preview`,
  so small pictures of shared screens say "No preview yet" in both windows.
- `CHANNEL_CONTENT_RENDERED` stays empty and `ROUTE_MEDIA_FOR_SOUND_CAPTURE` answers nothing: Relay's core has no use for them.
## Random use (23-24 Dec 2026)

`compare/random.js` lets two people click, type, right-click, press keys and go back and forth at random from a fixed seed, in all screens of
`compare/screens.js`, against a real relay-server; it stops at panics, uncaught errors and empty pages and writes the steps down
(`--replay <file> --last n`; how to run: `compare/rig/README.md`). Many seeds on GitHub: change `compare/RANDOM`, with `[random]` in the last
commit's message (`.github/workflows/rust-window-random.yml`, outside this folder, not for main).
Hooks: a debug build says once which component calls fewer, more or other hooks than when first drawn, and from which line.
Random texts (`base::random_text::survives`, `RANDOM_TEXTS=<n>` for more) go through message text, message field, search, quick CSS, files and state.
Choices and differences:
- `State::set` and `Ref::set` do nothing when the component is long gone (as in React); reading still stops the window, and a debug build then names where the hook stood.
- The pictures of `compare/screens.js` cannot be decoded, so copying one to the clipboard fails in both windows.
- A command chosen inside a word makes Lexical join texts in a state that is already shown; ours leaves them as they are. The field reads the same.
- The present window stops with "React error #185" when its profile fields are filled without any pause between keys (0 ms; not at 20 ms). Ours does not.

## Long use, compared with the present window (23 Dec 2026)

Two people in both windows against a real relay-server in headless Chromium on Linux: 129 steps (writing, editing, replying, reactions,
threads, pins, search, channels made and deleted, all settings, private messages, many messages at once, reload), 480 quick channel
changes, 4000 messages, the server gone and back, reload while it is gone. No panics, and memory does not keep growing. Differences left on purpose or by
timing: the quick switcher does not offer the empty "Profile privacy"; a tooltip may miss a frame when a thread closes.
Both windows leave a channel that was just made at once for the first one: a fault of the present window, copied.
Not tried: WebView2, a real microphone, more than two people.
- Tried on 23 December beside the present window, with the same result in both: full screen (entering, menus and tooltips inside, leaving by button and by the
  browser, a focused tile, hanging up in it); dragging, throwing and declining the card of an incoming call, in a large and a small window; losing the
  server for 6 and 75 s in the middle of a call (the same messages, and the call comes back by itself after about a second).
- Muting sends `call.setMicrophoneEnabled {enabled: false}` at once; the present window leaves it to the voice state. Relay's core does nothing with it.

### Calls: what must be tried on Windows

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

## Choices in `area-composer`

- Reading aloud (`area-actions/src/text_to_speech.rs`), the developer windows (`debug.rs`) and the cat (`area-preferences/src/neko_sprite`) are written by this thread too. Left out: the source's own voice for a Linux without one, and the window that says that reading is not supported, which Chromium never needs.
- Slots taken away because nothing needs them: `WINDOW` (`app` draws the page itself), `CHANNEL_CONTENT_RENDERED` (the source waits with loading the call engine, which is part of this program), `POLL_RESULT_MESSAGE` (no poll ends in Relay), `CONTENT_BLOCKED` (now an ordinary dialog).

- Forwarding a message is left out: the present window never offers it (`relayOffers('forward')`, `RelayKeybinds.ts`), so nothing can open that window. It was written before this was seen and stands in commit 99bbf016 (`area-composer/src/forward`, not tried in a window), should Relay get forwarding. The slot `FORWARD_MESSAGE` stays empty.
- The sending dialogs (too quick, slowmode, files, mature content) are on P6's list but live here, in `dialogs/`.
- State the source keeps in this area and others read is in `state`: typing, `mention_reply_preference_utils`, `active_composer` (by `ComposerKey`),
  `match_sorter`. In `shared`: `AvatarStack`, `UserIdentityRow`, `AudioWaveform` (also for the entrance sound's window).
- Pictures and videos of files not sent yet are drawn by P5 through `SHOW_LOCAL_PICTURE` and `LOCAL_VIDEO`.
- The list stays at its bottom through `use_composer_boundary`, not through `ChannelAttachmentArea`.
- Voice messages have only the way through Relay's core. Closing the window while recording stops the recording first: `clips.discard` alone
  leaves the microphone open.
- `TextareaContextMenu` and `Spellcheck` are left out: the source opens that menu only in Electron, so Relay's window shows the browser's own.
- Left out as well: `/` commands typed as plain text and parsed when sent, new addresses for old saved media, the role menu in suggestions,
  developer options, gifts, mobile, the offer to buy larger files.
- `UploadDropZone` and `UploadSlotInfo` are used only by a community's emoji and sticker settings and belong there.
- Kept from the source though odd: `/me`, `/spoiler` and `/tts` ask twice about a mention of everyone.
- A file dragged within one drawing over several others can leave a drop mark until the next move; at a hand's speed both windows are the same.

## Between people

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
