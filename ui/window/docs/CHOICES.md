# Choices

What was decided while writing each crate, what was left out and why, and what is known to differ. The big decisions are in
`DECISIONS.md`. "The source" is Fluxer's TypeScript with Relay's changes, "the present window" is that, running.

Left out everywhere, because Relay does not have it: phones and touch layouts, Electron and the browser as a host of its own, premium, gifts and
payments, stage channels, copying ids, several accounts at once, e-mail, single sign-on and two-factor sign-in, developer-only tools
such as marking people as spammers, Fluxer's staff and its experiments, the list of members inside a thread, and the snapshot of read states.
`relayOffers` (`ui/fluxer/relay`) is where the source itself says no; what stands behind a no is not written, unless a line below says otherwise.

## `state`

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

## `state`: shortcuts

- The frame calls `keybind_manager().init()` when the window is shown and `destroy()` when it goes; whoever covers the
  window or records a shortcut calls `suspend()` and `resume()`.
- Shortcuts outside of the window (Electron's) are not there: `window.electron` does not exist in Relay.
- What the shortcuts reach in other areas goes through the slots in `state/src/slots/keys.rs`.
- `state::component_bus` holds the source's ComponentDispatch as one typed bus per message, `FOCUS_TEXTAREA.dispatch(..)`.
- `misc_help` does nothing, as in Relay today: it has no address to open.
- A changed list of shortcuts lets go of held keys only when the list really differs; the source does it every time.

## `state`: emojis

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

## `view`

- `State::set` and `Ref::set` do nothing when the component is long gone (as in React); reading still stops the window, and a debug build then names where the hook stood.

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

## `base` and `host`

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

## What the browser keeps (`scripts/page.py`)

relay-web lets browsers keep `/assets/` for a year. Program and styles therefore lie in `/assets/window-<hash>/`: with
fixed names an update would have kept showing the old window. `assets/highlight/` and `assets/katex/` still have fixed
names; rename them when they change.

## `ui-base`

- Left out: phone, Mac and Electron branches, desktop theme targets and linked theme files.
- `drag="y"` of framer-motion is used only by the banner of an incoming call: whoever carries that over writes a small pointer handler.
- `anime(..)` takes seconds, animejs milliseconds. Children of `AnimatePresence` need a `key`.
- Where a library throws, ours writes to the console and goes on.
- `view::flush_sync` inside an event handler draws when the handler ends, not at once as in React.
- web-sys' `client_x()` and `scroll_top()` cut fractions off: use `dom::client_x(&e)` and its like.

What the areas give it (all of it is done; this says where to look when something is missing):

- At the start: `layer_manager().init()`, `overlay::dismiss_guard::install()`, `migrate_theme_profiles().await`, `theme_library().init().await`,
  `popout_window::set_layers_of_document(..)`; `<Popouts/>` in every window, one `<DndContext>` around everything.
- Outermost component: `use_rem_scale_tracking`, `use_page_classes`, `use_theme_css_variables`, `use_instance_custom_css`, `use_custom_theme_style`;
  with the pages: `use_holiday_classes`, `use_keyboard_mode_listener`.
- Menus and dialogs: `state::above::{set_context_menu_open, set_close_all_modals}`, `set_context_menu_target`, `connect_focus_blockers`.
- Live data: `save_synced_theme_with`, `account_theme().update_server_theme`, `connect_user_settings`, `refresh_attachment_urls_with`,
  `note_text` (the stub in `state` has to reach it) and `note_locale`, `keyboard_mode().{on_show_intro, set_intro_seen}`.
- Message list: the traits `MessageWindow` and `MessageStores`; `key` = channel; `dimension().reset()` when the account changes.

## `editor`

- What `area-composer` gives `LexicalComposerInput`: `suggestions` (list, listbox id, what choosing does, and a callback that draws `Autocomplete`), the look
  of mentions and emoji in the context `COMPOSER_PILLS`, resolvers, `plain_text`. `LexicalRichInput.tsx` and `useLexicalAutocomplete.ts`
  are in `area-composer`: they are stores and lists around this field.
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

## `area-frame`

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

## `area-channels`

- Compared with the reference: the `community/` menus, windows and the favourites have the same elements, classes and texts. What still differs: Base UI writes `pointer-events: auto` on an open submenu's parent, here it is absent; ids that are counted up.
- Left out because the present window never shows it with Relay: stage channels, the staff-only bar, visits to communities one is not in, phone layouts, premium, debug lines, ids, following channels, link channels' own menu lines, vanity addresses and the friend list in the invite window, and everything `relayOffers` hides.
- `SkeletonLayoutMemory` is left out: the skeleton always has its usual five rows or so, not those the community had last time.
- Dismissed bars above the channels come back after a reload.
- "Add a community" has the landing page only. Its two buttons open Relay's flows `host_setup` and `join`; the other pages belong to Fluxer's servers.
- Invitations to a person (`INVITE_TO_COMMUNITY`) are made with the usual length and sent as an ordinary message.
- "Follow this channel" (`OPEN_CHANNEL_FOLLOW`) is written, because the button in the header of an announcement channel is there in the present window too. Relay's core always refuses, so the window that says it worked is left out, and so are the two warnings about mature channels.
- Nobody fills `ACCOUNT_GATE`, `ACCOUNT_GATE_FLOW` and `OPEN_MATURE_MEDIA_GATE_DETAILS`, on purpose: the core always sends `account_tier: verified`, `nsfw: false`, warning level 0 and no mature pictures (`crates/relay-fluxer-bridge/src`, `world.rs`, `people/users.rs`, `guild_admin/model.rs`). They are needed the day the core sends something else.
- Tried in both windows with one script on 23 December 2026: joining two further communities, one with 60 members, switching, mentions, dragging channels and communities, and folders (made, named, opened, reordered, emptied, marked as read, deleted). Same answers and requests. A window opened from another window gives Tab back when it closes (`ui-base`, `portal.rs`).

## `area-people`

- `DM_LAYOUT` draws the conversation of the address itself, as the source does; `CHANNEL_PAGE` is not mounted for it.
- A private call comes whole from its owner through `USE_DIRECT_CALL`: its state, the bar for who is not in it, its participants.
- `RelationshipChange::{CancelRequest, IgnoreRequest}` ask nothing first, the others do, as in `RelationshipActionUtils`.
- `shared::controls::PictureStack` is `AvatarStack` with `children`.
- `markdown::guild_acronym` is where the letters of a community live, since `shared` needs `markdown`; `shared` offers it too.
- `scripts/compare-account.sh group/` signs in at a Friends service first; `compare.sh` has no groups.
- Tooltip of "Send friend request" for an unfinished account always says "Add an email"; Relay has no such accounts.

## `area-messages`

- `node compare/compare.js <reference> <out> channel/ --all` prints every line that differs, not only the first four.
- The widths of the grey placeholder lines come from the channel's id, which Relay gives anew on each server: they differ between any two runs.

## `area-media`

- Left out of polls, because Relay's never have them: an end (and `PollResultMessage` with it), emoji in answers, the note of anonymous votes.
- `InviteEmbed` and `ThemeEmbed` are left out. Relay's invitations are `https://thebengine.github.io/Relay/#…` and `relay://join`, which are
  ordinary links; only an address nobody is given (`relay-app.localhost/invite/<code>`) would show "Unknown invite" in the original.
- Players: `useVideoDecodability` (only a line in a log), the swap to a renewed address and the halves for small screens
  and Safari are left out. `ui::components::slider::SliderTooltipPortal` is carried over, so every
  `Slider` with `onValueRender` has its tooltip. The slot `ROUTE_MEDIA_FOR_SOUND_CAPTURE` answers nothing: Relay's core takes the sound of a shared window itself.
- Viewer: `MEDIA_VIEWER` draws it (`GlobalOverlays` does); `area-actions` answers what may be done with the message (`MESSAGE_ABILITIES`).
  `PanZoomSurface` knows only the
  settings the viewer uses. Left out: the halves for phones, searching the web for a picture (only pictures from outside Relay).
- The menu of a picture gives `MESSAGE_MENU` its parts: `inline_media_items`, `media_links` and `media_submenu`.
- Text previews: the button with a search field in its list is `ui::combobox::SearchCombobox`, for others too; its list comes
  into the page when it opens, the original's already when the button has the focus. The original side of the gallery takes the
  library that colours code from our `libraries/highlight`.
- `MediaPlace` carries what the source hands to every picture one by one: message, attachment, place in the list.
- Left out, as Relay's server never sends it: Bluesky and YouTube previews, videos that play as GIFs, files that run out,
  blurred regions, sounds drawn as waves; and deleting one of several files, hiding previews, changing descriptions
  (`relayOffers` says no).
- `shared::messaging::message_copy_text_utils` is the source's MessageCopyTextUtils, for previews, forwarded messages and "Copy text".
- `ChannelIcon` of the slots has a `size`, `1rem` for the source's `sm`.

## `area-actions`: threads and forums

- `MESSAGE_PREVIEW`, `MESSAGE_RESULTS`, `BARRIER_BASE` (filled by `area-messages`) and `EMBEDDED_COMPOSER` (`area-composer`) draw what
  the source takes straight from those folders. `OPEN_POST_MEDIA`, `FULL_VIEW_LABEL` and `SENSITIVE_MEDIA_HIDDEN` (`area-media`) are
  for the pictures of a post.
- `EmojiPick` has the channel, so that the community's own emojis come along, and whether the choice is a reaction.
- The field of a post says "Send a message in ..." from `placeholder_text` in `area-composer`; the source hands the sentence in.
- A draft of a post (`forum_post_drafts`) is held in this crate, its text in the ordinary drafts.
- Layouts for telephones are left out.

## `area-composer`

- Reading aloud (`area-actions/src/text_to_speech.rs`), the developer windows (`debug.rs`) and the cat (`area-preferences/src/neko_sprite`) were written with it. Left out: the source's own voice for a Linux without one, and the window that says that reading is not supported, which Chromium never needs.
- Slots taken away because nothing needs them: `WINDOW` (`app` draws the page itself), `CHANNEL_CONTENT_RENDERED` (the source waits with loading the call engine, which is part of this program), `POLL_RESULT_MESSAGE` (no poll ends in Relay), `CONTENT_BLOCKED` (now an ordinary dialog).
- Forwarding a message is offered since PR 122 (`area-actions/src/message/forward`, slot `FORWARD_MESSAGE`). It still has no shortcut, as in the present window (`RelayKeybinds.ts`). The place's permission to embed links is not asked for, because Relay sends no previews on (`messaging/0010`).
- The sending dialogs (too quick, slowmode, files, mature content) live here, in `dialogs/`.
- State the source keeps in this area and others read is in `state`: typing, `mention_reply_preference_utils`, `active_composer` (by `ComposerKey`).
  In `shared`: `AvatarStack`, `UserIdentityRow`, `AudioWaveform` (also for the entrance sound's window).
- Pictures and videos of files not sent yet are drawn by `area-media` through `SHOW_LOCAL_PICTURE` and `LOCAL_VIDEO`.
- The list stays at its bottom through `use_composer_boundary`, not through `ChannelAttachmentArea`.
- Voice messages have only the way through Relay's core. Closing the window while recording stops the recording first: `clips.discard` alone
  leaves the microphone open.
- `TextareaContextMenu` and `Spellcheck` are left out: the source opens that menu only in Electron, so Relay's window shows the browser's own.
- Left out as well: `/` commands typed as plain text and parsed when sent, new addresses for old saved media, the role menu in suggestions,
  developer options, gifts, mobile, the offer to buy larger files.
- Kept from the source though odd: `/me`, `/spoiler` and `/tts` ask twice about a mention of everyone.
- A file dragged within one drawing over several others can leave a drop mark until the next move; at a hand's speed both windows are the same.

## `area-pickers`

- Left out: premium and its previews of locked stickers and emojis, phones, Firefox, and searching GIFs with a picture.
- The widths of the panes and what is folded are kept where the present window keeps them.
- The favourites of channels and communities are in `area-channels`.
- The present window never shows what is wrong with a name in "Edit sticker" (the fields are not drawn again when saving is refused). Ours shows it.
- `shared::expressions` has `EmojiListItem`, `EmojiListHeader`, `StickerGridItem`, `EditGuildStickerModal`, `StickerFormFields`, `StickerPreview`
  and `TagListField`. `area-community` uses them all; its "Add sticker" sends the same request as the original, picture included (scene `pickers/add-sticker`).
- Added elsewhere: the slots `SAVE_FILE` and `STICKER_MENU`, `EmojiMenu.event` is the `MouseEvent` itself. In `view`, a pointer that comes from an
  element that is still on the page but has no handlers no longer counts as coming from outside, as in React.
- The gallery answers requests from `gallery/texts/answers.json` and compares what both sides asked the server.

## `area-search`

- The quick switcher does not look in other accounts, because the window has no account switcher. The parts for phones and
  the preparation while nothing happens are left out too.
- It recomputes when a channel or this user changes; the source is told by each of the server's events.
- The present window's switcher also finds seven parts of Privacy and one of Account that `RelayHidden.ts` hides, and they
  lead to nothing. They are not in the settings table here, so they are not found.
- An answer to an earlier search that comes late is dropped; the source shows it.
- `slots::SEARCH_RESULT_MESSAGES` draws messages of one channel outside its list: found, pinned, or a thread's first.
- `state::search::forward_destination_search` and `shared::channel_origin_icon` serve the forward window as well.
- `shared::search_providers`: `WebSearchMenuItems` and `TranslateSelectionMenuItems` for the menu of a message with selected
  text, `ReverseImageSearchMenuItems` (nothing for Relay's own pictures), and `SearchProvidersContent` for the three windows
  that the advanced settings open. The stores are in `state::search::url_template_providers`.
- Left out: `SearchFilterChip`, only for phones.
- Not tried: more members than the window has loaded, two communities, groups, a forum's posts by name, deep links.

## `area-profiles`

- Left out, as Relay has none of it: copying ids, dates of joining, menus of webhooks, connections, editing on a phone, the
  admin panel, reverse image search, reporting on the authorities' form.
- A profile in the settings is one component, `PROFILE_PREVIEW`; a press on it opens the profile window with nothing fetched.
- `ReportFlowMessagePreview` draws the message it was given through `MESSAGE_PREVIEW`, as pins and inbox do: messages
  never change in place here, so no copy is made.
- "Finish account setup" in a report opens the questions about the account through `ACCOUNT_GATE_FLOW`, also on a server that does not
  tell account levels; the source opens the same window without its reason there.
- `ExternalLink` and `openExternalUrl` stand in `shared`, `InfoAlert` in `ui`.

## `area-settings`

- Profile page and the windows for choosing and cutting a picture (`shared::expressions`): same elements as the saved screens; a real
  picture turned, cut and saved against a real server.
- Moving pictures (GIF, WebP, APNG) cannot be cut: the source does it with 1,300 lines of worker code. "Skip cropping" uses them as they
  are; saving a cut shows an error. Moving AVIF is always refused. Whether a picture can be cut is tried on the file, not read from its format.
- Switches for premium, pass and visionary badges are left out. Empty text is saved as `null`.
- Left out: e-mail, single sign-on, two-factor sign-in, passkeys, recovery kit, push to phones, Fluxer's own sounds.
- Notification settings of a community, folder settings and the cogwheel's menu: compared or tried against a real server (saving, overrides,
  changing and deleting a folder). Opened by `OPEN_GUILD_NOTIFICATION_SETTINGS` and `OPEN_GUILD_FOLDER_SETTINGS`.
- Fluxer's own microphone test and voice page are left out: Relay has its own. They only showed in the settings search.

## `area-preferences`

- Left out because Relay does not have it: zoom level, the desktop's spelling engines and system-wide shortcuts, the espeak voice, the
  notice about translations, links to pages, the voice entries of Advanced, the desktop theme, trusted sites, linked files and folders,
  the row "Share" on the Themes page.
- There is no recovery kit: Relay's core answers 404 to `/users/@me/recovery-kit`, so nobody can ever get one.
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

## `area-community`

- Every community is Relay's, so what the source hides for those is not there: role icons, hoisting and mentioning by role, roles people
  give themselves, voice settings of a channel, vanity addresses, a sticker's description and tags, "Purge", "Allow cloning".
- The activity log: Relay sends neither changes, options nor reasons, so no line opens. Of the 3,000 lines that word changes only the
  sentences remain that come out of who, what and which. When Relay starts to send changes, those have to be written:
  they are nearly all that `scripts/written.py --missing` still lists for P13.
- Saving a voice channel sends only what the window shows; the source also sends the unchanged bitrate and limits, which it hides for Relay.
- Emojis are always a list; nothing in the source sets the grid. A new name is sent once. The source sends it twice and then once more with the old
  name, and may say "Couldn't rename this emoji" although it did (seen in the present window with `scripts/compare-live.sh manage/`).
- Settings windows are pushed `of_type`, which keeps them drawn behind the windows they open.
- Relay marks nothing as mature and has no roles that people give themselves.
- The window that accepts an invitation does not offer accounts on other servers, a look before joining, or reporting the community.

## `area-calls`

Calls and sharing (P14 and P15 of the inventory) both live here: sharing needs the engine at every step.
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
- `ROUTE_MEDIA_FOR_SOUND_CAPTURE` answers nothing: Relay's core has no use for it.
- Tried on 23 December beside the present window, with the same result in both: full screen (entering, menus and tooltips inside, leaving by button and by the
  browser, a focused tile, hanging up in it); dragging, throwing and declining the card of an incoming call, in a large and a small window; losing the
  server for 6 and 75 s in the middle of a call (the same messages, and the call comes back by itself after about a second).
- Muting sends `call.setMicrophoneEnabled {enabled: false}` at once; the present window leaves it to the voice state. Relay's core does nothing with it.

## `area-relay`

- `ui::dialogs` (windows over the page), `ui::nagbar`, `ui::radio_group`, `ui::stepped_carousel` and `ui::Trans` were written with
  this part. Radio values are text. `FocusManager` and `Overlay` are our own stand-ins for floating-ui's.
- Left out of the sign-in layout: every page but `/login`, branding pictures, codes by app or mail, single sign-on.
- Left out of the windows: the pin that holds their size (Electron only) and the "Having fun?" toast.
- What other areas ask of Relay's core without a screen is in `state::relay`: sounds, notifications, voice messages, how a
  community protects its messages, what invitations and webhooks may say. `relayOffers` is always false in the source, so what
  stands behind it is left out.

## A trap in the source

- `<X /> {/* relay-patch */}` at the end of a line leaves a space in the page. In `UserMessage` it keeps the box under a message from
  being `:empty`, which is 4 px of height for every message. Four places, all in that file, all copied.
