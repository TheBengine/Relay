# Fluxer UI: messaging map

What Fluxer's client asks for when it sends, reads and changes messages, and
how Relay's bridge (`crates/relay-client/src/fluxer_bridge/`) answers it with
`network::Command` (in) and `network::Update` (out).

Read with the foundation's notes in `docs/fluxer-bridge/` (especially
`extension-points.md`). Messaging owns every `/channels/...` route that is
about messages (history included), the message object itself
(`relay_fluxer_bridge::messaging::message::to_fluxer`) and the `/media/...`
path. Code: pure layer in `crates/relay-fluxer-bridge/src/messaging/`, wiring
in `crates/relay-client/src/fluxer_bridge/messaging.rs`.

Sources: Fluxer commit `506ff4b13bdfb99083528349f93ae8c495844063`
(`fluxer_app/src/features/app/constants/Endpoints.ts`, the command and state
files named in each row, `packages/schema/src/domains/message/*`), Relay `main`
at `a984783` (`crates/relay-client/src/network.rs`, `network_v2.rs`,
`polls_ui.rs`, `voice_clips.rs`, `online_gifs.rs`, `relay-protocol/src/lib.rs`,
`relay-server/src/conversations.rs`).

## Rules this map follows

1. **Plain text stays in Rust until it is shown.** The WebView gets decrypted
   message text and decrypted file bytes from the bridge, and hands new text and
   file bytes back to the bridge. Encryption, keys and uploads to the host run in
   Rust as today (`SendRich`, `StartUpload`, `FetchChatMedia`). The WebView never
   talks to a Relay server or to GIPHY directly.
2. **Relay wins where the two differ.** Relay's poll format, voice-message
   format, read model (sequences), send-wait states and protection badges stay;
   the bridge translates them into Fluxer's shapes, and where Fluxer has no shape
   for a Relay state, the new UI gets a small Relay component (marked
   **Relay-only UI** below).
3. **Fluxer-only features are switched off, not faked.** Where Relay has no
   counterpart and it is not worth adding, the bridge turns the feature off in
   the discovery document or answers 404 in Fluxer's error shape, and the UI
   hides the control (marked **Hide**).
4. **Old clients keep working.** Every message the new UI sends must look the
   same on the wire as one the egui client sends, so a community can mix both.

Status words: **Map** = direct translation, no Relay change. **Partial** =
works with a limit noted. **Add** = needs a small new piece in Relay's core
(listed under "Changes Relay's core needs"). **Local** = kept on this PC by the
bridge, never sent to the host. **Hide** = off in the new UI.

## Ids and order

Relay messages have a string `id` and a per-conversation `sequence`; Fluxer
uses snowflakes. The bridge uses the foundation's `ids::IdMap` with
`Kind::Message` and the key `<server id>/<message id>`, built from `created_at`
(high bits) so Fluxer's time and order logic works. A reply target that was
never shown is looked up with `Ids::existing` and never created with a guessed
time. The bridge also keeps `message snowflake -> (target, relay id,
sequence)` for every message it has shown, because Relay's paging, read marks
and "around" take a sequence or a Relay id, not a time.

A Relay `Target::Channel(id)` is a Fluxer guild channel, thread or forum post
(`Kind::Channel`, key `<server id>/<channel id>`); `Target::Direct(peer)` is a
Fluxer DM channel (`Kind::DmChannel`, key `<server id>/<peer user id>`).

## REST calls

### Sending, editing, deleting

| Fluxer call (file) | Relay | Status |
| --- | --- | --- |
| `POST /channels/{c}/messages` JSON `{content, nonce, attachments, message_reference, allowed_mentions, flags, poll, sticker_ids, favorite_meme_id, tts}` (`messaging/state/MessageQueue.tsx`) | `Command::SendRich {target, content, attachment_ids, client_id: nonce, reply_to_id: message_reference.message_id -> relay id, mentions}`. Mentions: `<@snowflake>` in `content` is rewritten to Relay's `@username` text (what `composer_ui::reference_ranges` recognises) and the user ids go in `mentions`; on read, `@username` ranges for ids in `mentions` become `<@snowflake>` again. The REST call answers when `Update::SentRich {client_id}` arrives, with the message as stored; `MESSAGE_CREATE` follows from `Update::Messages`/`Changes`. | Map |
| The same with `message_reference.type` 1 (Forward) | Rust reads the original (`messaging_forward.rs`), and sends its text and files as a new message, encrypted for the conversation it goes to, without pinging anyone. The first line `↪ Forwarded` with an invisible mark in front (`messaging/forwards.rs`) makes the window show it as Fluxer's forwarded message; older Relays show the line. Polls and unreadable messages are refused. The window warns before an encrypted message goes to a community without end-to-end encryption. | Map |
| same, multipart with `payload_json` + `files[n]` (used when `presigned_attachment_uploads` is off) | Each file goes through the upload path below first, then `SendRich` with the new attachment ids. | Map (bridge keeps the feature on, so this is a fallback) |
| same, error replies | `SendFailed` -> 400 with Fluxer error shape. `SendRateLimited {retry_after_ms, code}` -> 429 with `retry_after` (Fluxer's slowmode UI handles it). `SendWaiting {wait}` -> see "Send waits" below. | Map / **Relay-only UI** |
| `tts: true`, `flags` (silent `@silent`, suppress embeds) | Relay has no text-to-speech or silent flag. | Hide (`tts` off in discovery; silent prefix stays plain text). Reading a message aloud on this PC ("Speak message") stays, with installed voices only: patch `0003-speech-on-this-pc-only` drops WebView2's online voices, which would send the text to a speech service. |
| `sticker_ids`, `favorite_meme_id` | A sticker travels as `<sticker:name:asset id>` in the text (`messaging/expressions.rs`); a saved meme is sent as an upload of the local file (see "Saved media"). | Partial |
| `PATCH /channels/{c}/messages/{m}` `{content}` (`MessageCommands.tsx`) | `Command::EditMessage {message_id, content}`. Answer on `Update::Edited(id)`; `EditFailed` -> 400, `EditRateLimited` -> 429. | Map |
| `PATCH` with `attachments` (remove one attachment), alt text (`EditAltTextModal.tsx`), `DELETE .../attachments/{a}` | Relay cannot change attachments after sending. | Hide |
| `DELETE /channels/{c}/messages/{m}` | `Command::DeleteMessage(relay id)`. 204 at once; `MESSAGE_DELETE` follows from `Update::Changes` (`kind = "deleted"`). | Map |
| `POST .../messages/purge`, `POST /channels/{c}/messages/bulk-delete-mine`, `/users/@me/.../bulk-delete-mine` | No bulk delete in Relay. | Hide |
| `POST .../crosspost`, `GET .../crosspost-source` (announcement following) | Relay announcement channels have no following. | Hide |

### Reading

| Fluxer call | Relay | Status |
| --- | --- | --- |
| `GET /channels/{c}/messages?limit&before` | `Command::History {target, before: sequence of `before`}` -> `Update::History {page}`. Newest first. Stage 1 builds this; listed here because `after`/`around` below reuse it. | Map (stage 1) |
| `?after=` | `Command::HistoryAfter {after: sequence}` -> `Update::UnreadHistory`. | Map |
| `?around=` (jump to a reply, pin, search hit, mention) | `Command::AroundMessage {message_id}` -> `Update::History`. | Map |
| `GET /channels/{c}/messages/{m}` (`getMessage`) | From the bridge's cache, else `AroundMessage` and pick the hit. | Map |
| `POST /channels/messages/bulk` (unread previews, `UnreadChannelsContent.tsx`) | From the bridge's cache of last messages per target; targets with nothing cached get `History {before: None}` limited to the asked count. | Partial |
| `POST /users/@me/preload-messages` (DM list previews) | Same as above for `Target::Direct`. | Partial |
| Messages that cannot be decrypted | Stage 1 rule: a placeholder message in place, `content` = Relay's own placeholder text, flag in `relay` extension field (see "Protection badges"). | Map (stage 1) |

### Replies and mentions

| Fluxer | Relay | Status |
| --- | --- | --- |
| `message_reference {message_id}` on send | `reply_to_id`. | Map |
| `referenced_message` on read | From cache by `reply_to_id`; when not cached, `null` with `message_reference` kept (Fluxer shows "original message could not be loaded"; clicking jumps with `around`). | Map |
| `mentions`, `mention_roles`, `mention_everyone` on read | Relay `Message.mentions` (user ids). Role and @everyone mentions are not in Relay's model. | Partial |
| `GET /users/@me/mentions` (inbox) | `Command::MentionInbox {remaining}` -> `Update::MentionInbox {messages, remaining}`; the bridge keeps `remaining` as the paging cursor. | Map |
| `DELETE /users/@me/mentions/{m}`, `POST /users/@me/mentions/read` | No server state for "dismissed". The bridge keeps a dismissed list per account and filters the inbox; emits `RECENT_MENTION_DELETE`. | Local |

### Reactions

| Fluxer | Relay | Status |
| --- | --- | --- |
| `PUT .../messages/{m}/reactions/{emoji}/@me` | `Command::React {target, message_id, target_client_id, emoji, active: true}`; answer on `ReactionFinished {error}`. | Map |
| `DELETE .../reactions/{emoji}/@me` | Same with `active: false`. | Map |
| `GET .../reactions/{emoji}` (who reacted) | From the last `ReactionSnapshot.rows[].user_ids` for the message; one page, `has_more: false`. | Map |
| `DELETE .../reactions/{emoji}/{user}`, `DELETE .../reactions`, `DELETE .../reactions/{emoji}` (moderator removal) | Relay has no moderator removal of others' reactions. | Hide |
| Emoji format | Unicode emoji pass through. Custom emoji `name:id` <-> Relay's custom emoji token, through the expressions area's emoji id map. | Map (custom: depends on expressions thread) |
| Poll votes | Reactions named `relay-poll-vote:N` are never shown as reactions; see Polls. | Map |

### Polls

Relay's poll is a message whose content is `relay-poll:v1:{"question","options","multiple"}`
(2-10 options, at most 300/100 characters, unique options). A vote is a reaction
`relay-poll-vote:<index>`; with `multiple = false` only the first vote per
person counts (`polls_ui.rs::PollContent::counts`). This stays the format, so
egui clients and the new UI see the same polls.

| Fluxer | Relay | Status |
| --- | --- | --- |
| `poll {question.text, answers[].poll_media.text, allow_multiselect, duration, anonymous_voting}` on send | `content = "relay-poll:v1:" + json`, `multiple = allow_multiselect`. Refused with 400 and Fluxer's validation shape when Relay's limits are broken. | Map |
| `duration`, `POST /channels/{c}/polls/{m}/expire` | Relay polls do not end. Fluxer requires `expiry`, so the bridge sends `9999-12-31T23:59:59.000Z` and a `// relay-patch` in `Poll.tsx` hides "time left" for it. Duration picker and "End poll" hidden. Answer emoji are dropped. | Hide |
| `anonymous_voting` | Relay votes are reactions, so voters are visible. Option hidden. | Hide |
| `PUT /channels/{c}/polls/{m}/answers/@me {answer_ids}` | Diff against the current own votes -> one `React {emoji: "relay-poll-vote:N", active}` per change. | Map |
| `GET /channels/{c}/polls/{m}/answers/{n}` (voters) | `user_ids` of reaction `relay-poll-vote:n`. | Map |
| Read: `message.poll` | Bridge parses the content, sets `content = ""` and builds `poll {question, answers, allow_multiselect, expiry: null, results}` from reaction counts with Relay's one-vote rule. | Map |

### Attachments and uploads

Relay uploads first and sends after: `StartUpload {target, path, operation_id}`
-> `UploadProgress` -> `UploadFinished {attachment}` -> `SendRich {attachment_ids}`.
In protected communities the file is encrypted on this PC inside that path.
Fluxer's presigned flow has the same shape, so the bridge turns
`presigned_attachment_uploads` on and points the upload URL at itself.

| Fluxer | Relay | Status |
| --- | --- | --- |
| `POST /channels/{c}/attachments {attachments[{id, filename, file_size, content_type}]}` (`upload/AttachmentUploadPlan.ts`) | Bridge checks size against `Bootstrap.upload_limits` (`upload_plain_limit`, which subtracts the encryption overhead), makes an `operation_id` per file and answers `upload_mode: "singlepart"`, `upload_url = /api/v1/channels/{c}/attachments/uploads/{operation_id}` on the page's own origin. Too big -> 413 `FILE_SIZE_TOO_LARGE`. | Map |
| `PUT {upload_url}` with the file bytes (`Request.raw`) | Bridge hands the bytes to Relay's upload. The reply is held until `UploadFinished` so the client's progress bar covers the real upload; `UploadFailed {cancelled}` -> 4xx/499. Needs **Add 1**. | Add |
| `POST /channels/{c}/attachments/complete`, `.../abort` | `complete`: no-op (single part). `abort` -> `Command::CancelUpload {operation_id}`. | Map |
| `attachments[{id, filename, upload_filename}]` on send | `upload_filename` = the operation id -> the Relay attachment id from `UploadFinished`. | Map |
| Reading: attachment `url`, `proxy_url`, image `width/height` | `url = /media/attachments/{attachment snowflake}` on the page's origin; the bridge serves decrypted bytes with the stored MIME type. Needs **Add 2**. Width/height come from the first decode or are left out (Fluxer then sizes after load). | Add |
| `POST /attachments/refresh-urls`, `GET /users/@me/attachment-token` | Bridge URLs never expire: echo the same URLs; token is a fixed dummy. | Map |
| Download/"Save as" | The page runs in browser mode, so a `// relay-patch` sends "save" through `relay.invoke` (`files.save {name, attachment, data}`, `ui/fluxer/relay/host/RelayFiles.ts`): the page hands over the bytes it already shows, Rust opens the "Save as" window and writes the file (`messaging_files.rs`). The result comes on the topic `files`. | Map (patch) |
| Local review before upload (`attachment_staging.rs`, `StartReviewedUpload`) | The egui client previews a picked file and pins its size and SHA-256 before uploading. Fluxer's composer already previews attachments before send, and with bytes in memory (Add 1) there is no file that can change on disk, so no extra step. | Map |

### Voice messages

Relay's voice message is an attachment with MIME `audio/x-relay-voice`,
extension `.rvc`: Opus 48 kHz mono 20 ms packets plus a 64-bar waveform
(`relay-protocol/src/voice_clip.rs`), recorded in Rust from the chosen
microphone (`voice_clips.rs`). Fluxer records in the WebView with
`MediaRecorder` (`channel/components/VoiceMessageRecorder.tsx`), which would not
work: the WebView's microphone permission is denied by the shell (stage 1,
Task 2), and it would bypass Relay's device choice.

| Fluxer | Relay | Status |
| --- | --- | --- |
| Record button, level meter, stop/cancel | `// relay-patch`: the recorder calls `relay.invoke` (`clips.start`, `clips.stop`, `clips.cancel`, `clips.level`, owned by messaging) instead of `MediaRecorder`; Rust runs `voice_clips::Recorder` and uploads the `.rvc` file through `StartUpload`. The patch keeps Fluxer's look. | Add (patch + shim) |
| Send and show: message flag `VOICE_MESSAGE` (1 << 13), attachment `duration`, `waveform` | Set by the bridge from the clip. Old clients see the same `.rvc` attachment. | Map |
| Play: `VoiceMessagePlayer.tsx` loads the attachment URL in an `<audio>` element | `/media/attachments/...` serves the `.rvc` repacked as Ogg Opus (same packets, no re-encoding; `messaging::voice::to_ogg_opus`), `duration` and `waveform` (base64 of the 64 bars) on the attachment. | Map |

### Pins

| Fluxer | Relay | Status |
| --- | --- | --- |
| `GET /channels/{c}/messages/pins` | `Command::FetchPins {channel_id}` -> `Update::PinsLoaded {pins}` -> `{items[{message, pinned_at}], has_more: false}`. DMs have no pins in Relay. | Map |
| `PUT /channels/{c}/pins/{m}` / `DELETE` | `Command::SetPin {pinned}`; answer on the next `PinsChanged`/`RequestFailed {request_id}`. `can_manage_pins` from the channel sets the permission bit. | Map |
| `POST /channels/{c}/pins/ack` | No server state; the bridge keeps the last seen pin time per channel. | Local |

### Typing

| Fluxer | Relay | Status |
| --- | --- | --- |
| `POST /channels/{c}/typing` (`typing/rolling/RollingTypingSender.ts`, every ~8 s while typing) | `Command::Typing {target, typing: true}`. The bridge sends `typing: false` when a message is sent or 10 s pass without a new call. | Map |

### Read state and unread markers

| Fluxer | Relay | Status |
| --- | --- | --- |
| `POST /read-states/ack {read_states[{channel_id, message_id, mention_count, manual}]}` (`read_state/state/ReadStates.ts`) | `Command::MarkRead {target, last_read_sequence: sequence of message_id}` per entry. Answer from `Update::ReadMarked {result}` (`ReadState.unread_count`, `mention_count`). | Map |
| READY `read_states` and channel `last_message_id` | Messaging loads the newest message of each conversation at start (`History {before: None}`, one message) so `last_message_id` is a real id with its real time; read states come from `Bootstrap.read_states` (sequence -> message snowflake via the cache). | Map |
| Mark server read (context menu) | `Command::MarkCommunityRead`. | Map |
| "New messages" bar, jump to first unread | From `ack` + `HistoryAfter`. | Map |

### Threads and forum posts

Relay threads and forum posts are conversations (`Bootstrap.conversations`,
`ConversationInfo {kind: "thread", parent_id, archived, member_ids}`) whose
channel is a normal text channel. A forum post is a thread whose parent is a
`kind = "forum"` channel. They are created with
`POST /api/conversations {name, kind, parent_id, member_ids}` and changed with
`PATCH /api/conversations/{id}` (name, archived), which the egui UI sends through
`Command::Admin`.

| Fluxer | Relay | Status |
| --- | --- | --- |
| `POST /channels/{c}/messages/{m}/threads {name}` (thread from a message) | `Admin POST /api/conversations {kind: "thread", parent_id: c, name}`, then a first message that replies to `m`. Relay has no message-to-thread link; the bridge remembers it locally so the starter message shows "thread". | Partial |
| `POST /channels/{c}/threads {name, message?}` (new thread or forum post with first message, `forum/commands/ForumCommands.ts`) | Same create, then `SendRich` of the first message (and uploads) in the new channel. | Map |
| `PATCH /channels/{t}` `{archived, name}` | `Admin PATCH /api/conversations/{t}`. Locking, auto-archive time, slowmode per thread: not in Relay. | Partial |
| `GET .../threads/archived/public`, `.../archived/private`, `.../users/@me/threads/archived/private` | From `Bootstrap.conversations` where `archived`. | Map |
| `GET .../threads/search` | Name filter over the known conversations, done by the bridge. | Map |
| `PUT/DELETE /channels/{t}/thread-members/@me`, `PATCH .../@me/settings` | Relay threads have no follow list. The bridge stores "following" and notification level locally; join returns 204. | Local |
| `POST /channels/{c}/post-data` (forum list previews: first message, counts) | First message via `History` of each post (cached), counts from read state. | Partial |
| Forum tags `POST/PUT/DELETE /channels/{c}/tags...` | No tags in Relay. | Hide |

### Search

| Fluxer | Relay | Status |
| --- | --- | --- |
| `POST /search/messages {content, author_id, channel_ids, has, sort, page, hits_per_page, context_guild_id}` (`search/utils/SearchUtils.ts`) | One channel -> `Command::Search {target, query, before}`. Several channels or the whole community -> `Command::CommunitySearch {query, filters, remaining}` with `SearchFilters {author_id, channel_id, peer_id, content, since}`. `has` maps to `ContentKind`. The bridge keeps Relay's `remaining`/`before` cursor per query and serves Fluxer's `page` from it. Search runs over what this PC can decrypt; the host never sees the words. | Map |
| Community-wide search switched off by the owner (`chat_features.community_search`) | Bridge limits scope to the current channel and says so with Fluxer's `indexing`-style notice. | **Relay-only UI** (one line) |
| `sort: relevance`, `has: embed/poll/sticker` | Relay returns newest first and knows file/link/image/video kinds. | Partial |

### Link previews

Fluxer's server fetches link previews and adds `embeds` with a
`MESSAGE_UPDATE`. In Relay the client asks the host only when the owner allows
it (`chat_features.link_previews`): `Command::LinkPreview {link}` ->
`Update::LinkPreview {result: (LinkPreview, image)}`.

| Fluxer | Relay | Status |
| --- | --- | --- |
| `embeds` on a message | When a shown message has links and previews are allowed, the bridge sends `LinkPreview` per link once, caches the answer and emits `MESSAGE_UPDATE {embeds}`. Preview image served as `/media/previews/{hash}`. | Map |
| `POST /unfurl` (embed debugger in settings) | Not needed. | Hide |
| Previews switched off by the owner | No `embeds`; nothing to show. | Map |

### GIFs

Relay searches GIFs through the community's server when it offers a GIF proxy
(`gif_proxy` in its health reply), so GIPHY never sees this PC, and otherwise
talks to GIPHY with a key (`online_gifs.rs`). A sent GIF is a message whose
content is the GIF link (`online_gifs::message_id`).

| Fluxer | Relay | Status |
| --- | --- | --- |
| `GET /gifs/search`, `/gifs/trending`, `/gifs/featured`, `/gifs/suggest` | `online_gifs` worker with the current `Backend`; results mapped to Fluxer's GIF shape, image URLs rewritten to `/media/gifs/...` so the WebView never contacts GIPHY. Needs **Add 4**. These paths are outside `/channels`; registering them is agreed with the foundation in the PR. | Add |
| `POST /gifs/register-share` | GIPHY analytics; not sent. 204. | Map |
| Send a GIF | Same content as the egui client (the link). | Map |

### Saved media, favourite GIFs, saved messages

| Fluxer | Relay | Status |
| --- | --- | --- |
| Favourite memes `GET/POST/PATCH/DELETE /users/@me/memes...`, `POST /channels/{c}/messages/{m}/memes` (save from a message) | Relay keeps saved media as files in the local `saved-media` folder (`host_chat_ui`, `gif_library.rs`) and never on the host. The bridge lists that folder, saves a decrypted attachment, a GIF or a link preview's picture (`embed_index`) there, and emits `FAVORITE_MEME_CREATE/DELETE`. Sending one uploads the file. | Local |
| Favourite GIFs `.../favorite-gifs/resolve` | Relay's persisted favourite GIF ids. | Local |
| Saved messages `GET/POST/DELETE /users/@me/saved-messages...` | Not in Relay. The bridge stores message references (not text) per account and loads the messages with `AroundMessage` when the list opens; emits `SAVED_MESSAGE_CREATE/DELETE`. | Local (new, small) |

## Gateway events the bridge sends for messaging

| Fluxer event | From Relay `Update` |
| --- | --- |
| `MESSAGE_CREATE` | `Messages {target, messages}` for messages newer than the cache, `Changes` with `kind = "created"`. Own sends carry `nonce = client_id` so Fluxer replaces its pending copy. |
| `MESSAGE_UPDATE` | `Changes` with `kind = "updated"` (edit, pin), a new `LinkPreview`, a changed `MessageProtections` entry. |
| `MESSAGE_DELETE` | `Changes` with `kind = "deleted"`. |
| `MESSAGE_REACTION_ADD` / `_REMOVE` | Difference between two `ReactionSnapshot`s for a message (vote reactions excluded). |
| `MESSAGE_POLL_VOTE_ADD` / `_REMOVE` | The same difference, for `relay-poll-vote:N` reactions. |
| `CHANNEL_PINS_UPDATE` | `PinsChanged`. |
| `TYPING_START` | `Typing {state}`: one event per user that is new in `state.users`. |
| `MESSAGE_ACK` | `ReadMarked {result: Ok}` and read states from a new `Bootstrap`. |
| `THREAD_CREATE` / `THREAD_UPDATE` / `THREAD_DELETE`, `THREAD_LIST_SYNC` | Difference in `conversations` between two `Bootstrap`/`CommunityBootstrap` updates. |
| `RECENT_MENTION_DELETE`, `SAVED_MESSAGE_*`, `FAVORITE_MEME_*` | Bridge's own local stores. |
| `FORUM_UNREADS` | Computed from read states of a forum's posts. |
| `MESSAGE_DELETE_BULK`, `MESSAGE_REACTION_REMOVE_ALL/_EMOJI`, `MESSAGE_REACTION_ADD_MANY` | Never sent (no Relay counterpart; `_MANY` is an optimisation). |

## Relay-only states that need UI in the new client

These have no Fluxer screen. Each gets a small Relay component in
`ui/fluxer/relay/` and one `// relay-patch` hook where it is shown. Messaging
builds the pieces inside the message list and composer (below), with the egui
client's wording; the screens they link to (key-change review, "Verify
security code", device approval, Encryption settings) belong to the
Relay-only thread and are opened with `RelayScreens.openVerify` and
`RelayScreens.openEncryption` from `ui/fluxer/relay/screens/`. Lock marks use
Phosphor `LockSimple` / `LockSimpleOpen`.

1. **Send waits** (`Update::SendWaiting {wait: SendWait}`): waiting for this
   device to be approved, for a key change, for key updates, for the other
   person's device, or for the user to review a changed security code. The
   send answers 400 `RELAY_SEND_WAITING` (`messaging/waits.rs`) and a
   `messaging.sendWait` event puts a bar above the composer
   (`RelayComposerNotices.tsx`, patch 0005) with Relay's existing wording and
   a button to Encryption settings; the next send clears it.
2. **Protection badges** (`Update::MessageProtections`, undecryptable
   placeholders, "Legacy message - not end-to-end encrypted"): a small lock or
   warning mark beside the message time (`RelayProtectionMark.tsx`, patch
   0004). Carried to the client in a `relay` object on the message JSON;
   patch 0004 keeps it on Fluxer's message model.
3. **Sending without encryption** (`Command::OpenConsent`): in a community
   whose owner allows plain messages, the composer shows Relay's consent bar
   (keep encryption / accept and continue / details) until the person
   decides, then a one-line "Not end-to-end encrypted" reminder.
   `messaging.protection`, `messaging.allowPlain`, `messaging.keepEncrypted`
   write the same preference as the Encryption tab;
   handing the stored choice to the core after a start is the Relay-only
   area's (`e2ee.open_mode.*`).
4. **Community search off** notice (above).

## Changes Relay's core needs

Small and inside `network.rs` / `network_v2.rs`.

1. **Upload from bytes.** Done: `Command::StartUploadBytes {origin, target,
   name, bytes: Zeroizing<Vec<u8>>, operation_id}` beside `StartUpload`
   (`network_v2.rs`, `UploadSource::Bytes`), so a file picked in the WebView
   is encrypted and sent without writing plain text to a temp file. Same
   updates as `StartUpload`; the type is read from the bytes as before, and
   the name is cut to a safe last part (`upload_bytes_name`).
2. **Decrypted attachment bytes.** Done: `Command::FetchAttachmentBytes
   {origin, attachment, request_id}` -> `Update::AttachmentBytes {request_id,
   attachment_id, result: Result<Zeroizing<Vec<u8>>, String>}`. Download and
   decrypt are shared with image previews (`fetch_attachment_plain`), on the
   transfer client's 120 s timeout, at most four at once, up to Relay's 25 MiB
   file limit.
3. ~~Voice clip as Ogg Opus~~: done in the pure layer
   (`messaging::voice::to_ogg_opus`, tested against a strict Ogg reader).
4. **GIF backend without egui.** Done: `online_gifs::Blocking {browse,
   animation}` uses the same `Backend` (server proxy or GIPHY key) with no
   `egui::Context`; the bridge calls it from its own worker threads.

## Agreed with the foundation (11 Dec 2026)

1. Media on the page's own origin under `/media/...`; wiring
   `media(core, request) -> Option<Outcome>` is messaging's.
2. `Request.raw` carries upload bytes; replies can wait with
   `Outcome::Later(core.defer())` and `core.complete(ticket, response)`
   (504 after 30 s).
3. Messaging loads the newest message per conversation at start for
   `last_message_id`; no provisional ids.
4. `relay.invoke` namespaces `clips.*` and `files.*` are messaging's.
5. `Ids::existing` finds a snowflake without creating one.

## Order of work

1. Send, edit, delete, replies, typing, reactions (no core change).
2. Read state and unread markers (after foundation point 3).
3. Uploads and attachments (core changes 1 and 2).
4. Pins, polls, mentions inbox, search.
5. Threads and forum posts.
6. Link previews, GIFs, saved media, saved messages.
7. Voice messages (core change 3, recorder patch).
8. Relay-only UI pieces.

### Where the pure layer stands

`crates/relay-fluxer-bridge/src/messaging/` has every route above as a plan
(`routes::Plan`) with tests on Linux: `routes.rs` (one channel), `inbox.rs`
(previews, search, mention inbox, read marks, saved messages, saved media,
GIFs), `threads.rs`, `readstate.rs` (READY `read_states`, marks never move
back), `local.rs` (what is kept only on this PC). `messaging::route` is the
one entry point. Rules decided while writing them:

- Search filters Relay cannot apply (pinned, mentions, excluded authors,
  several `has` values, link host, file name ...) are answered 400 with the
  field named, rather than results that quietly ignore the filter. Fluxer's
  page numbers are served from hits Relay found so far
  (`SearchQuery::hits_needed`, `cache_key`).
- `SAVED_MESSAGE_CREATE` carries the message itself, as Fluxer expects.
- Saved media files are served at `/media/saved/<snowflake>`; GIF pictures
  only at `/media/gifs/<id>`, so the page never contacts GIPHY.
- Favourite GIFs stay in the client's own settings; `resolve` only rewrites
  GIPHY links to the bridge's picture URL and leaves other links out.

Each step: bridge code in `fluxer_bridge/messages.rs` (and smaller files per
topic), unit tests that feed recorded `Update`s and check the Fluxer JSON and
the `Command`s produced, and a contract test against Fluxer's zod schemas.
