//! Messaging: Fluxer's message routes and gateway events on Relay's core.
//!
//! The pure layer (`relay_fluxer_bridge::messaging`) turns a request into a
//! `Plan`; this file sends the matching `Command`, waits for the `Update` and
//! answers. Live changes from Relay (new, edited and deleted messages,
//! reactions, typing, pins) become gateway events. Message text reaches this
//! file already decrypted by Relay's core and leaves it only towards the page.
//!
//! Every command goes out through `Core::on_server`, which switches Relay's
//! core to the conversation's server first when another one is active.

use super::{Area, Bytes, Core, Outcome};
use crate::network::{Command, CommandOrigin, Target, Update};
use crate::search_filters::{ContentKind, SearchFilters};
use relay_fluxer_bridge::engine::Ticket;
use relay_fluxer_bridge::ids::Kind;
use relay_fluxer_bridge::messaging::events::{self, Place};
use relay_fluxer_bridge::messaging::expressions;
use relay_fluxer_bridge::messaging::inbox::{self, Author, Content, SearchArea, SearchQuery};
use relay_fluxer_bridge::messaging::local::{self, Local};
use relay_fluxer_bridge::messaging::media::{self, MediaRequest};
use relay_fluxer_bridge::messaging::message::{self, Lookup, Protection};
use relay_fluxer_bridge::messaging::routes::{
    self, Conversation, ConversationKind, Directory, FirstMessage, Page, Plan,
};
use relay_fluxer_bridge::messaging::{self as area, polls, readstate, threads};
use relay_fluxer_bridge::people;
use relay_fluxer_bridge::world::{self, iso_from_ms, Scope};
use relay_fluxer_bridge::{Ids, Request, Response};
use relay_protocol::{Bootstrap, Message, PinnedMessage, Reaction, User};
use serde_json::{json, Map, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};

#[path = "messaging_files.rs"]
mod files;
#[path = "messaging_forward.rs"]
mod forward;
#[path = "messaging_kept.rs"]
mod kept;
#[path = "messaging_protection.rs"]
mod protection;
#[path = "messaging_outbox.rs"]
mod outbox;
#[path = "messaging_saved.rs"]
mod saved;

pub(super) const AREA: Area = Area {
    name: "messaging",
    rest,
    media,
    on_update,
    guild,
    ready,
    invoke,
    tick,
    // GIF search goes through Relay's GIF backend (`Plan::Gifs`).
    features: |features| features.gifs = true,
    ..Area::NONE
};

/// Most messages kept per conversation for paging, replies and reaction
/// differences. Older ones are dropped first.
const CACHE_PER_CONVERSATION: usize = 1_000;

/// Pictures read at once to learn their size. Relay's core loads at most
/// four files together, and the page's own requests need room too.
const SIZE_READS: usize = 2;

/// Decrypted pictures kept in memory after their size was read, so the
/// page's request for the picture right after is answered at once.
const PICTURE_CACHE_BYTES: usize = 48 * 1024 * 1024;

/// Link previews asked of Relay's core at once (it runs four side fetches).
const PREVIEW_READS: usize = 2;

/// GIFs loaded at once for the page (see `PREVIEW_READS`).
const GIF_READS: usize = 2;

/// Link previews remembered, with their pictures. Oldest are dropped first.
const PREVIEWS_KEPT: usize = 300;

/// What a request id of ours is waiting for.
enum Waiting {
    History {
        /// The conversation, when this is a page of its own messages.
        kept_as: Option<Target>,
        ticket: Ticket,
        warm_scope: Option<(CommandOrigin, Target)>,
        server_id: String,
        page: Page,
        limit: u32,
    },
    GetMessage {
        ticket: Ticket,
        server_id: String,
        message_id: String,
    },
    /// A reaction or one part of a poll vote.
    React {
        group: u64,
    },
    Pins {
        ticket: Ticket,
        server_id: String,
    },
    Pin {
        ticket: Ticket,
        conversation: Conversation,
        message_id: String,
        pinned: bool,
    },
    Search {
        ticket: Ticket,
        server_id: String,
        query: Box<SearchQuery>,
    },
    /// The newest page, read after `SentRich` to find a sent message that
    /// no change event carried.
    SendLookup {
        server_id: String,
    },
    /// Decrypted bytes of an attachment for `/media/attachments/...`.
    Media {
        ticket: Ticket,
        server_id: String,
        attachment: relay_protocol::Attachment,
    },
    /// The mention inbox of one server.
    Mentions {
        ticket: Ticket,
        server_id: String,
    },
    /// One saved message loaded for the saved-messages list.
    SavedLoad {
        group: u64,
        server_id: String,
    },
    /// `POST /api/conversations` for a new thread or forum post.
    CreateThread {
        ticket: Ticket,
        parent: Conversation,
        name: String,
        first: Option<FirstMessage>,
    },
    /// `PATCH /api/conversations/{id}` for a thread.
    UpdateThread {
        ticket: Ticket,
        thread: Conversation,
    },
    /// The first page of one forum post, for `post-data`.
    PostFirst {
        group: u64,
        server_id: String,
        thread: String,
    },
    /// The newest page of an unread channel, read after READY so the
    /// channel can show as unread.
    Newest {
        server_id: String,
        user_id: String,
        channel_id: String,
    },
    /// A GIF search or trending list.
    Gifs {
        ticket: Ticket,
        query: inbox::GifQuery,
    },
    /// One GIF's animation for `/media/gifs/<id>`; the page's requests
    /// wait in `State::gif_waiters`.
    Gif {
        id: String,
        tries: u8,
    },
    /// A picture read to learn its width and height.
    Size {
        server_id: String,
        attachment: relay_protocol::Attachment,
        tries: u8,
    },
}

/// Several `React` commands answered as one request (a poll vote).
struct Group {
    ticket: Ticket,
    left: usize,
    error: Option<String>,
}

/// Search hits kept between pages of the same search.
struct Hits {
    messages: Vec<(Target, Message)>,
    remaining: Vec<(Target, Option<u64>)>,
    done: bool,
}

#[derive(Default)]
struct State {
    // Defer unread badges so the visible conversation gets the first request.
    unread_queue: VecDeque<(String, String, String)>,
    unread_due: Option<std::time::Instant>,
    warm: Option<WarmHistory>,
    last_opened: Option<(CommandOrigin, Target)>,
    waiting: HashMap<u64, Waiting>,
    /// Chats that open without waiting for their server.
    kept: kept::Kept,
    outbox: outbox::Outbox,
    edits: HashMap<String, (Ticket, String)>,
    groups: HashMap<u64, Group>,
    next_group: u64,
    /// `<server>/<c|d>:<id>` to messages in sequence order.
    cache: HashMap<String, Vec<Message>>,
    /// `<server>/<message>` of messages in `cache` that Relay read for itself
    /// and the page has not been given. The page ignores a change to a message
    /// it does not have, so these must reach it as new ones.
    untold: HashSet<String>,
    /// `<server>/<message>` to how Relay protected it.
    protections: HashMap<String, Protection>,
    /// `<server>/<c|d>:<id>` to the Fluxer user ids typing there.
    typing: HashMap<String, Vec<String>>,
    searches: HashMap<String, Hits>,
    /// Planned uploads by operation id.
    uploads: HashMap<String, Upload>,
    /// `<server>/<attachment>` to a picture's width and height. `None`
    /// while it is being read, or when it could not be read.
    sizes: HashMap<String, Option<(u32, u32)>>,
    /// Pictures waiting to be read for their size, with tries so far.
    size_queue: VecDeque<(String, relay_protocol::Attachment, u8)>,
    size_reads: usize,
    /// Pictures already decrypted: `<server>/<attachment>`, the answer.
    pictures: VecDeque<(String, Bytes)>,
    picture_bytes: usize,
    /// `<server>/<link>` to its preview, in the order they were asked for.
    previews: VecDeque<(String, Preview)>,
    preview_queue: VecDeque<(String, String)>,
    preview_reads: usize,
    /// Saved messages, mention marks and the like, kept on this PC
    /// (`local::Local`). Loaded on first use.
    local: Option<Local>,
    /// Where the mention inbox continues: server and the conversations
    /// left. `None` once the inbox has no more pages.
    mention_cursor: Option<(String, Remaining)>,
    /// Saved-message lists waiting for messages to load.
    saved_lists: HashMap<u64, SavedList>,
    /// First messages of new threads, sent once Relay's core knows the
    /// thread's channel.
    pending_firsts: Vec<(Conversation, FirstMessage)>,
    /// `post-data` requests waiting for first messages.
    post_groups: HashMap<u64, PostGroup>,
    /// The voice message being recorded or reviewed.
    clip: Option<Clip>,
    /// The voice message being uploaded and sent for `clips.send`.
    clip_send: Option<ClipSend>,
    /// The page's requests for each GIF being loaded.
    gif_waiters: HashMap<String, Vec<Ticket>>,
    gif_queue: VecDeque<(String, u8)>,
    gif_reads: usize,
    /// Conversations whose composer shows why a send waits (`target_key`),
    /// with the event that says so.
    waited: HashMap<String, Value>,
    /// Events about messages from before a restart that were not sent, until
    /// the page listens.
    not_sent: Vec<Value>,
    /// The page has asked about a conversation, so it hears these events.
    listening: bool,
}

/// Conversations a paged read (mention inbox) still has to go through,
/// with where each continues.
type Remaining = Vec<(Target, Option<u64>)>;

/// A voice message take. The WebView has no microphone, so Relay records.
enum Clip {
    Recording {
        recorder: crate::voice_clips::Recorder,
        level_sent: std::time::Instant,
    },
    /// Stopped: the take at `voice_clip::SAMPLE_RATE` and the same as Ogg
    /// Opus for the page's review, under `/media/clips/<token>`.
    Recorded {
        samples: Vec<f32>,
        token: String,
        ogg: Vec<u8>,
    },
}

/// `clips.send` in flight: the upload, then the message.
struct ClipSend {
    invoke_id: u64,
    operation_id: String,
    server_id: String,
    target: Target,
    client_id: String,
    /// The upload is done and the message is on its way.
    uploaded: bool,
}

/// A `post-data` request: each forum post's first message, by Fluxer id.
struct PostGroup {
    ticket: Ticket,
    found: Map<String, Value>,
    left: usize,
}

/// A page of saved messages waiting for the ones not in the cache.
struct SavedList {
    ticket: Ticket,
    entries: Vec<local::SavedMessage>,
    left: usize,
}

/// A link preview Relay's core fetched through the community's host.
enum Preview {
    Waiting,
    Ready {
        preview: relay_protocol::chat_features::LinkPreview,
        /// The picture as PNG, served at `/media/previews/<key>`.
        picture: Option<Bytes>,
    },
    None,
}

/// One file the page planned to upload (presigned flow).
struct Upload {
    server_id: String,
    target: Target,
    filename: String,
    /// The PUT of its bytes, while Relay encrypts and uploads them.
    ticket: Option<Ticket>,
    /// Relay's attachment id once uploaded.
    attachment_id: Option<String>,
    /// The bytes of a file for a new forum post, kept until the post
    /// exists: Relay encrypts files for the conversation they are sent in.
    held: Option<zeroize::Zeroizing<Vec<u8>>>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|state| f(&mut state.borrow_mut()))
}

/// Drop cached conversations and cancel their reads before the same community
/// is displayed for another user. Late replies then have no matching request.
pub(super) fn forget_history(core: &mut Core, server: &str) {
    for (ticket, binary) in state(|s| clear_history(s, server)) {
        if binary {
            core.complete_bytes(ticket, media_failed(404));
        } else {
            core.complete(ticket, not_connected());
        }
    }
}

fn clear_history(s: &mut State, server: &str) -> Vec<(Ticket, bool)> {
    if s.warm.as_ref().is_some_and(|w| w.owner.server_id == server) {
        s.warm = None;
    }
    if s.last_opened.as_ref().is_some_and(|(owner, _)| owner.server_id == server) {
        s.last_opened = None;
    }
    let prefix = format!("{server}/");
    let search_prefix = format!("{server}|");
    s.kept.forget(server);
    s.cache.retain(|key, _| !key.starts_with(&prefix));
    s.untold.retain(|key| !key.starts_with(&prefix));
    s.searches.retain(|key, _| !key.starts_with(&search_prefix));
    s.typing.retain(|key, _| !key.starts_with(&prefix));
    s.waited.retain(|key, _| !key.starts_with(&prefix));
    s.protections.retain(|key, _| !key.starts_with(&prefix));
    s.sizes.retain(|key, _| !key.starts_with(&prefix));
    s.pictures.retain(|(key, _)| !key.starts_with(&prefix));
    s.picture_bytes = s.pictures.iter().map(|(_, data)| data.bytes.len()).sum();
    s.previews.retain(|(key, _)| !key.starts_with(&prefix));
    s.preview_queue.retain(|(id, _)| id != server);
    s.size_queue.retain(|(id, _, _)| id != server);
    s.unread_queue.retain(|(id, _, _)| id != server);
    let mut cancelled = Vec::new();
    s.waiting.retain(|_, pending| {
        match pending {
            Waiting::Newest { server_id, .. } | Waiting::SendLookup { server_id }
                if server_id == server => {}
            Waiting::History { server_id, ticket, .. }
            | Waiting::GetMessage { server_id, ticket, .. }
            | Waiting::Pins { server_id, ticket }
            | Waiting::Search { server_id, ticket, .. }
            | Waiting::Mentions { server_id, ticket }
                if server_id == server => cancelled.push((*ticket, false)),
            Waiting::Media { server_id, ticket, .. } if server_id == server => {
                cancelled.push((*ticket, true));
            }
            Waiting::Size { server_id, .. } if server_id == server => {
                s.size_reads = s.size_reads.saturating_sub(1);
            }
            Waiting::SavedLoad { server_id, group } if server_id == server => {
                if let Some(list) = s.saved_lists.remove(group) {
                    cancelled.push((list.ticket, false));
                }
            }
            Waiting::PostFirst { server_id, group, .. } if server_id == server => {
                if let Some(post) = s.post_groups.remove(group) {
                    cancelled.push((post.ticket, false));
                }
            }
            _ => return true,
        }
        false
    });
    cancelled
}

#[test]
fn account_switch_discards_cached_and_inflight_history_for_only_that_community() {
    let mut s = State::default();
    for (id, server) in [(1, "home"), (2, "home2")] {
        s.cache.insert(format!("{server}/c:chat"), vec![Message::default()]);
        s.cache.insert(format!("{server}/d:friend"), vec![Message::default()]);
        s.unread_queue.push_back((server.into(), "alice".into(), "chat".into()));
        s.waiting.insert(id, Waiting::Newest {
            server_id: server.into(), user_id: "alice".into(), channel_id: "chat".into(),
        });
        s.waiting.insert(id + 10, Waiting::History {
            kept_as: None, ticket: Ticket(id), warm_scope: None, server_id: server.into(), page: Page::Newest, limit: 50,
        });
    }
    assert_eq!(clear_history(&mut s, "home"), vec![(Ticket(1), false)]);
    assert!(s.waiting.remove(&1).is_none());
    assert!(s.waiting.remove(&11).is_none());
    assert_eq!(s.waiting.len(), 2);
    assert_eq!(s.unread_queue.len(), 1);
    assert_eq!(s.unread_queue[0].0, "home2");
    assert_eq!(s.cache.len(), 2);
    assert!(s.cache.keys().all(|key| key.starts_with("home2/")));
    assert!(clear_history(&mut s, "home").is_empty());
}

// What the pure layer needs to know, from the servers' last snapshots.

struct View {
    servers: Vec<Bootstrap>,
    origin: String,
    now_ms: u64,
}

impl View {
    fn of(core: &Core) -> Self {
        View {
            servers: core.servers().to_vec(),
            origin: core.origin().to_owned(),
            now_ms: core.now_ms(),
        }
    }

    fn server(&self, server_id: &str) -> Option<&Bootstrap> {
        self.servers.iter().find(|s| s.server_id == server_id)
    }
}

impl Directory for View {
    fn own_user_id(&self, server_id: &str) -> Option<String> {
        self.server(server_id).map(|s| s.user.id.clone())
    }
    fn member(&self, server_id: &str, user_id: &str) -> Option<User> {
        self.server(server_id).and_then(|s| member_of(s, user_id))
    }
    fn channel_name(&self, server_id: &str, channel_id: &str) -> Option<String> {
        self.server(server_id)?
            .channels
            .iter()
            .find(|c| c.id == channel_id)
            .map(|c| c.name.clone())
    }
    fn upload_limit(&self, server_id: &str) -> Option<u64> {
        let server = self.server(server_id)?;
        Some(crate::network::upload_plain_limit(
            &server.upload_limits,
            false,
        ))
    }
    fn friends_server_id(&self) -> Option<String> {
        self.servers
            .iter()
            .find(|server| people::is_friends_service(server))
            .map(|server| server.server_id.clone())
    }
    fn bootstrap(&self, server_id: &str) -> Option<&Bootstrap> {
        self.server(server_id)
    }
    fn now_ms(&self) -> u64 {
        self.now_ms
    }
    fn media_origin(&self) -> String {
        self.origin.clone()
    }
}

fn member_of(server: &Bootstrap, user_id: &str) -> Option<User> {
    if server.user.id == user_id {
        return Some(server.user.clone());
    }
    server.members.iter().find(|m| m.id == user_id).cloned()
}

/// One server, for turning its messages into Fluxer JSON.
struct ServerLookup<'a> {
    server_id: &'a str,
    server: &'a Bootstrap,
    origin: &'a str,
}

impl Lookup for ServerLookup<'_> {
    fn member(&self, user_id: &str) -> Option<User> {
        member_of(self.server, user_id)
    }
    fn channel_by_name(&self, name: &str) -> Option<String> {
        self.server
            .channels
            .iter()
            .find(|c| c.name == name)
            .map(|c| c.id.clone())
    }
    fn is_group(&self, channel_id: &str) -> bool {
        people::channels::is_group(self.server, channel_id)
    }
    fn media_origin(&self) -> &str {
        self.origin
    }
    fn assets(&self) -> &[relay_protocol::MediaAsset] {
        &self.server.assets
    }
    fn voice_parent(&self, channel_id: &str) -> Option<String> {
        self.server
            .channels
            .iter()
            .find(|c| c.id == channel_id)?
            .voice_parent_id
            .clone()
    }
    fn image_size(&self, attachment_id: &str) -> Option<(u32, u32)> {
        let key = format!("{}/{attachment_id}", self.server_id);
        state(|state| state.sizes.get(&key).copied().flatten())
    }
    fn link_preview(
        &self,
        content: &str,
    ) -> Option<(String, relay_protocol::chat_features::LinkPreview, bool)> {
        let link = first_link(content)?;
        let key = format!("{}/{link}", self.server_id);
        state(|state| {
            state
                .previews
                .iter()
                .find(|(k, _)| *k == key)
                .and_then(|(_, p)| match p {
                    Preview::Ready { preview, picture } => {
                        Some((link.clone(), preview.clone(), picture.is_some()))
                    }
                    _ => None,
                })
        })
    }
}

// Keys and conversions

fn target_of(conversation: &Conversation) -> Target {
    match &conversation.kind {
        ConversationKind::Channel(id) => Target::Channel(id.clone()),
        ConversationKind::Direct(peer) => Target::Direct(peer.clone()),
    }
}

fn target_key(server_id: &str, target: &Target) -> String {
    match target {
        Target::Channel(id) => format!("{server_id}/c:{id}"),
        Target::Direct(id) => format!("{server_id}/d:{id}"),
    }
}

/// Where a message lives, seen from the signed-in user.
fn message_target(message: &Message, own_user_id: &str) -> Target {
    match &message.channel_id {
        Some(id) => Target::Channel(id.clone()),
        None if message.author.id == own_user_id => {
            Target::Direct(message.recipient_id.clone().unwrap_or_default())
        }
        None => Target::Direct(message.author.id.clone()),
    }
}

fn origin(core: &Core, server_id: &str) -> Option<CommandOrigin> {
    Some(CommandOrigin {
        url: core.server_url(server_id)?.to_owned(),
        server_id: server_id.to_owned(),
        user_id: core.server(server_id)?.user.id.clone(),
    })
}

fn server_by_url(core: &Core, url: &str) -> Option<String> {
    core.servers()
        .iter()
        .map(|s| s.server_id.clone())
        .find(|id| core.server_url(id) == Some(url))
}

fn not_connected() -> Response {
    Response::error(
        409,
        "RELAY_OTHER_SERVER",
        "Relay is connected to another server right now.",
    )
}

fn failed(error: &str) -> Response {
    Response::error(502, "RELAY_FAILED", error)
}

fn guild_of(core: &mut Core, server_id: &str, target: &Target) -> Option<String> {
    let server = core.server(server_id)?;
    let own = server.user.id.clone();
    match target {
        Target::Channel(id) if people::channels::is_group(server, id) => None,
        Target::Channel(_) => Some(
            Scope {
                server_id,
                own_user_id: &own,
                now_ms: core.now_ms(),
            }
            .guild_id(core.ids()),
        ),
        Target::Direct(_) => None,
    }
}

/// Messages in Fluxer's shape, in the order given. Replies are looked up in
/// the cache.
fn to_json(core: &mut Core, server_id: &str, messages: &[Message]) -> Vec<Value> {
    let Some(server) = core.server(server_id).cloned() else {
        return Vec::new();
    };
    read_sizes(core, server_id, messages);
    read_previews(core, server_id, &server, messages);
    let origin = core.origin().to_owned();
    let lookup = ServerLookup {
        server_id,
        server: &server,
        origin: &origin,
    };
    let now = core.now_ms();
    let scope = Scope {
        server_id,
        own_user_id: &server.user.id,
        now_ms: now,
    };
    let mut out = Vec::with_capacity(messages.len());
    for m in messages {
        let (reply, protection) = state(|state| {
            let reply = m.reply_to_id.as_deref().and_then(|id| {
                let key = target_key(server_id, &message_target(m, &server.user.id));
                state
                    .cache
                    .get(&key)
                    .and_then(|list| list.iter().find(|r| r.id == id).cloned())
            });
            let protection = state
                .protections
                .get(&format!("{server_id}/{}", m.id))
                .cloned();
            (reply, protection)
        });
        if let Some(value) = message::to_fluxer(
            &scope,
            core.ids(),
            &lookup,
            m,
            reply.as_ref(),
            protection.as_ref(),
        ) {
            out.push(value);
        }
    }
    out
}

fn with_guild(mut value: Value, guild: Option<&str>) -> Value {
    if let Some(guild) = guild {
        value["guild_id"] = json!(guild);
    }
    value
}

/// Puts messages in the cache and returns what was there before for each.
fn remember(server_id: &str, own_user_id: &str, messages: &[Message]) -> Vec<Option<Message>> {
    state(|state| {
        messages
            .iter()
            .map(|m| {
                let key = target_key(server_id, &message_target(m, own_user_id));
                let list = state.cache.entry(key).or_default();
                let before = match list.iter().position(|old| old.id == m.id) {
                    Some(index) => Some(std::mem::replace(&mut list[index], m.clone())),
                    None => {
                        let at = list.partition_point(|old| old.sequence < m.sequence);
                        list.insert(at, m.clone());
                        state.untold.insert(format!("{server_id}/{}", m.id));
                        None
                    }
                };
                if list.len() > CACHE_PER_CONVERSATION {
                    let extra = list.len() - CACHE_PER_CONVERSATION;
                    for old in list.drain(..extra) {
                        state.untold.remove(&format!("{server_id}/{}", old.id));
                    }
                }
                before
            })
            .collect()
    })
}

/// Like `remember`, for the newest messages of a conversation.
fn remember_newest(server_id: &str, own: &str, target: &Target, messages: &[Message], whole: bool) {
    let known = remember(server_id, own, messages).iter().any(Option::is_some);
    state(|s| kept::keep(s, server_id, target, messages, whole, known));
}

/// The page was given this message. True when it had not been before.
fn told(server_id: &str, message_id: &str) -> bool {
    state(|state| state.untold.remove(&format!("{server_id}/{message_id}")))
}

fn cached(server_id: &str, target: &Target, message_id: &str) -> Option<Message> {
    state(|state| {
        state
            .cache
            .get(&target_key(server_id, target))
            .and_then(|list| list.iter().find(|m| m.id == message_id).cloned())
    })
}

fn forget(server_id: &str, target: &Target, message_id: &str) {
    state(|state| {
        if let Some(list) = state.cache.get_mut(&target_key(server_id, target)) {
            list.retain(|m| m.id != message_id);
        }
        state.untold.remove(&format!("{server_id}/{message_id}"));
    })
}

fn own_user_id(core: &Core, server_id: &str) -> String {
    core.server(server_id)
        .map(|s| s.user.id.clone())
        .unwrap_or_default()
}

/// Waits for `waiting` under a new request id after `command` was sent to
/// the waiting request's server.
fn send_waiting(core: &mut Core, request_id: u64, command: Command, waiting: Waiting) -> Outcome {
    let ticket = match &waiting {
        Waiting::History { ticket, .. }
        | Waiting::GetMessage { ticket, .. }
        | Waiting::Pins { ticket, .. }
        | Waiting::Pin { ticket, .. }
        | Waiting::Search { ticket, .. }
        | Waiting::Media { ticket, .. }
        | Waiting::Mentions { ticket, .. }
        | Waiting::CreateThread { ticket, .. }
        | Waiting::UpdateThread { ticket, .. } => Some(*ticket),
        Waiting::SavedLoad { .. }
        | Waiting::Newest { .. }
        | Waiting::PostFirst { .. }
        | Waiting::Gifs { .. }
        | Waiting::Gif { .. }
        | Waiting::React { .. }
        | Waiting::SendLookup { .. }
        | Waiting::Size { .. } => None,
    };
    let server_id = match &waiting {
        Waiting::History { server_id, .. }
        | Waiting::GetMessage { server_id, .. }
        | Waiting::Pins { server_id, .. }
        | Waiting::Search { server_id, .. }
        | Waiting::SendLookup { server_id }
        | Waiting::Mentions { server_id, .. }
        | Waiting::PostFirst { server_id, .. }
        | Waiting::Newest { server_id, .. }
        | Waiting::SavedLoad { server_id, .. } => server_id.clone(),
        Waiting::CreateThread { parent, .. } => parent.server_id.clone(),
        Waiting::UpdateThread { thread, .. } => thread.server_id.clone(),
        Waiting::Pin { conversation, .. } => conversation.server_id.clone(),
        Waiting::React { .. } => String::new(),
        Waiting::Media { .. } | Waiting::Gifs { .. } | Waiting::Gif { .. } => String::new(),
        Waiting::Size { server_id, .. } => server_id.clone(),
    };
    if let Err(response) = core.on_server(&server_id, command) {
        if let Some(ticket) = ticket {
            core.complete(ticket, response);
        }
        return ticket.map_or(Outcome::Now(failed("Relay is busy.")), Outcome::Later);
    }
    state(|state| state.waiting.insert(request_id, waiting));
    match ticket {
        Some(ticket) => Outcome::Later(ticket),
        None => Outcome::Now(Response::no_content()),
    }
}

// REST

fn rest(core: &mut Core, request: &Request) -> Option<Outcome> {
    let view = View::of(core);
    let plan = area::route(request, core.ids(), &view)?;
    if request.query.iter().any(|(name, _)| name == routes::IN_LINE) {
        return Some(line_up(core, plan));
    }
    Some(run(core, plan))
}

/// The page sends the messages of a conversation one after the other. While
/// one waits it hands over the next ones like this, only to be kept should
/// Relay close before their turn.
fn line_up(core: &mut Core, plan: Plan) -> Outcome {
    if let Plan::Send {conversation, content, mentions, reply_to, nonce, uploads, saved: None} = plan {
        if !nonce.is_empty() && uploads.is_empty() {
            let draft = outbox::Draft {
                private: !protection::sends_plain(core, &conversation.server_id),
                origin: origin(core, &conversation.server_id),
                target: target_of(&conversation),
                server_id: conversation.server_id,
                content,
                attachment_ids: Vec::new(),
                client_id: nonce,
                reply_to_id: reply_to,
                mentions,
            };
            let now = core.now_ms();
            state(|state| state.outbox.line_up(draft, now));
        }
    }
    Outcome::Now(Response::no_content())
}

fn run(core: &mut Core, plan: Plan) -> Outcome {
    match plan {
        Plan::Now(response) => Outcome::Now(response),
        Plan::History {
            conversation,
            page,
            limit,
        } => history(core, conversation, page, limit),
        Plan::GetMessage {
            conversation,
            message_id,
        } => {
            let server_id = conversation.server_id.clone();
            let target = target_of(&conversation);
            if let Some(found) = cached(&server_id, &target, &message_id) {
                let guild = guild_of(core, &server_id, &target);
                let value = to_json(core, &server_id, &[found]).pop();
                return Outcome::Now(match value {
                    Some(value) => Response::ok(with_guild(value, guild.as_deref())),
                    None => unknown_message(),
                });
            }
            let request_id = core.request_id();
            let ticket = core.defer();
            send_waiting(
                core,
                request_id,
                Command::AroundMessage {
                    target,
                    message_id: message_id.clone(),
                    request_id,
                },
                Waiting::GetMessage {
                    ticket,
                    server_id,
                    message_id,
                },
            )
        }
        Plan::Send {
            conversation,
            content,
            mentions,
            reply_to,
            nonce,
            uploads,
            saved: saved_file,
        } => {
            let attachment_ids = match uploaded(&conversation, &uploads) {
                Ok(ids) => ids,
                Err(response) => return Outcome::Now(response),
            };
            // The page shows a server from its own memory before that server
            // has answered in this run. A message written then waits for it.
            let origin = origin(core, &conversation.server_id);
            let expected = core.server_url(&conversation.server_id).is_some_and(|url| {
                core.keeper().knows(url)
                    && core.keeper().problem(url) != Some(&super::keeper::Problem::SignIn)
            });
            if origin.is_none() && !expected {
                return Outcome::Now(not_connected());
            }
            let client_id = if nonce.is_empty() {
                uuid::Uuid::new_v4().to_string()
            } else {
                nonce
            };
            if let Some(file) = saved_file {
                return saved::send(
                    core,
                    &conversation,
                    &file,
                    content,
                    mentions,
                    reply_to,
                    client_id,
                    attachment_ids,
                );
            }
            let ticket = core.defer();
            let private = !protection::sends_plain(core, &conversation.server_id);
            queue_send(
                core,
                outbox::Draft {
                    private,
                    server_id: conversation.server_id.clone(),
                    origin,
                    target: target_of(&conversation),
                    content,
                    attachment_ids,
                    client_id,
                    reply_to_id: reply_to,
                    mentions,
                },
                ticket,
            );
            Outcome::Later(ticket)
        }
        Plan::Forward {
            conversation,
            source,
            message_id,
            part,
            nonce,
        } => {
            let client_id = if nonce.is_empty() {
                uuid::Uuid::new_v4().to_string()
            } else {
                nonce
            };
            forward::start(core, conversation, source, message_id, part, client_id)
        }
        Plan::Edit {
            conversation,
            message_id,
            content,
        } => {
            let Some(origin) = origin(core, &conversation.server_id) else {
                return Outcome::Now(not_connected());
            };
            // Fluxer edits only the words, so the message's stickers go back.
            let stickers = cached(
                &conversation.server_id,
                &target_of(&conversation),
                &message_id,
            )
            .map(|old| expressions::sticker_tokens(&old.content))
            .unwrap_or_default();
            let content = std::iter::once(content)
                .chain(stickers)
                .collect::<Vec<_>>()
                .join(" ");
            let ticket = core.defer();
            // Relay edits only in the selected conversation.
            let _ = core.on_server(
                &conversation.server_id,
                Command::SelectConversation(target_of(&conversation)),
            );
            if let Err(response) = core.on_server(
                &conversation.server_id,
                Command::EditMessage {
                    origin,
                    message_id: message_id.clone(),
                    content: content.clone(),
                },
            ) {
                core.complete(ticket, response);
                return Outcome::Later(ticket);
            }
            // The cache gets the new text when Relay confirms.
            state(|state| {
                state.edits.insert(
                    message_id,
                    (ticket, format!("{}\n{content}", conversation.server_id)),
                )
            });
            Outcome::Later(ticket)
        }
        Plan::Delete {
            conversation,
            message_id,
        } => {
            Outcome::Now(
                match core.on_server(&conversation.server_id, Command::DeleteMessage(message_id)) {
                    // MESSAGE_DELETE follows from Relay's change stream.
                    Ok(()) => Response::no_content(),
                    Err(response) => response,
                },
            )
        }
        Plan::React {
            conversation,
            message_id,
            emoji,
            active,
        } => react(core, &conversation, &message_id, vec![(emoji, active)]),
        Plan::Vote {
            conversation,
            message_id,
            answer_ids,
        } => {
            let server_id = conversation.server_id.clone();
            let own = own_user_id(core, &server_id);
            let rows = cached(&server_id, &target_of(&conversation), &message_id)
                .map(|m| m.reactions)
                .unwrap_or_default();
            let mut changes = Vec::new();
            for index in 0..polls::MAX_OPTIONS {
                let emoji = polls::vote_emoji(index);
                let has = rows
                    .iter()
                    .any(|r| r.emoji == emoji && r.user_ids.contains(&own));
                let wants = answer_ids.contains(&(index as i64 + 1));
                if has != wants {
                    changes.push((emoji, wants));
                }
            }
            if changes.is_empty() {
                return Outcome::Now(Response::no_content());
            }
            react(core, &conversation, &message_id, changes)
        }
        Plan::ReactionUsers {
            conversation,
            message_id,
            emoji,
            page,
        } => people_of(core, &conversation, &message_id, |scope, ids, lookup, message| {
            Some(message::reaction_users(scope, ids, lookup, message, &emoji, &page))
        }),
        Plan::PollVoters {
            conversation,
            message_id,
            answer_id,
            page,
        } => people_of(core, &conversation, &message_id, |scope, ids, lookup, message| {
            message::poll_voters(scope, ids, lookup, message, answer_id, &page)
        }),
        Plan::Typing { conversation } => Outcome::Now(
            match core.on_server(
                &conversation.server_id,
                Command::Typing {
                    target: target_of(&conversation),
                    typing: true,
                },
            ) {
                Ok(()) => Response::no_content(),
                Err(response) => response,
            },
        ),
        Plan::DirectThread { conversation, root, before } => {
            let ConversationKind::Direct(peer) = conversation.kind else {
                return Outcome::Now(unknown_message());
            };
            let server_id = conversation.server_id;
            let Some(origin) = origin(core, &server_id) else {
                return Outcome::Now(not_connected());
            };
            let request_id = core.request_id();
            let ticket = core.defer();
            send_waiting(core, request_id, Command::DirectThread {origin, peer, root, before, request_id},
                Waiting::History {kept_as: None, ticket, warm_scope: None, server_id, page: Page::Newest, limit: 51})
        }
        Plan::Pins { conversation } => {
            let Some(origin) = origin(core, &conversation.server_id) else {
                return Outcome::Now(not_connected());
            };
            let request_id = core.request_id();
            let ticket = core.defer();
            send_waiting(
                core,
                request_id,
                Command::FetchPins {
                    origin,
                    target: target_of(&conversation),
                    request_id,
                },
                Waiting::Pins {
                    ticket,
                    server_id: conversation.server_id.clone(),
                },
            )
        }
        Plan::Pin {
            conversation,
            message_id,
            pinned,
        } => {
            let Some(origin) = origin(core, &conversation.server_id) else {
                return Outcome::Now(not_connected());
            };
            let request_id = core.request_id();
            let ticket = core.defer();
            let command = Command::SetPin {
                origin,
                target: target_of(&conversation),
                message_id: message_id.clone(),
                pinned,
                request_id,
            };
            send_waiting(
                core,
                request_id,
                command,
                Waiting::Pin {
                    ticket,
                    conversation,
                    message_id,
                    pinned,
                },
            )
        }
        Plan::PrepareUploads {
            conversation,
            slots,
        } => {
            state(|state| {
                for slot in &slots {
                    state.uploads.insert(
                        slot.operation_id.clone(),
                        Upload {
                            server_id: conversation.server_id.clone(),
                            target: target_of(&conversation),
                            filename: slot.filename.clone(),
                            ticket: None,
                            attachment_id: None,
                            held: None,
                        },
                    );
                }
            });
            Outcome::Now(routes::upload_plan_response(&conversation, &slots))
        }
        Plan::UploadBytes {
            operation_id,
            bytes,
        } => upload_bytes(core, operation_id, bytes),
        Plan::CancelUploads { operation_ids } => {
            for operation_id in operation_ids {
                if state(|state| state.uploads.remove(&operation_id)).is_some() {
                    let _ = core.send(Command::CancelUpload { operation_id });
                }
            }
            Outcome::Now(Response::no_content())
        }
        Plan::Ack { entries } => {
            for entry in &entries {
                mark_read(core, &entry.conversation, &entry.message_id);
            }
            Outcome::Now(inbox::ack_response(&entries))
        }
        Plan::Search(query) => search(core, query),
        Plan::Previews { wants, shape } => {
            let mut found = Vec::new();
            for want in wants {
                let server_id = want.conversation.server_id.clone();
                let target = target_of(&want.conversation);
                let newest: Vec<Message> = state(|state| {
                    state
                        .cache
                        .get(&target_key(&server_id, &target))
                        .map(|list| {
                            list.iter()
                                .rev()
                                .take(want.limit as usize)
                                .cloned()
                                .collect()
                        })
                        .unwrap_or_default()
                });
                let guild = guild_of(core, &server_id, &target);
                let list = to_json(core, &server_id, &newest)
                    .into_iter()
                    .map(|v| with_guild(v, guild.as_deref()))
                    .collect();
                found.push((want.conversation, list));
            }
            Outcome::Now(inbox::previews_response(shape, found))
        }
        // Kept on this PC or not wired yet: empty answers keep the client's
        // panels working.
        Plan::Gifs(query) => gifs(core, query),
        Plan::CreateThread {
            parent,
            name,
            first,
            ..
        } => create_thread(core, parent, name, first),
        Plan::UpdateThread {
            thread,
            name,
            archived,
        } => update_thread(core, thread, name, archived),
        Plan::FollowThread { thread, follow } => {
            follow_thread(core, &thread, follow);
            Outcome::Now(Response::no_content())
        }
        Plan::ThreadSettings { thread, body } => {
            let key = thread_key(&thread);
            with_local(core, |local| {
                local.followed_threads.insert(key.clone());
                local.set_thread_settings(&key, &body);
            });
            store_local(core);
            Outcome::Now(match thread_member(core, &thread) {
                Some(member) => Response::ok(member),
                None => unknown_message(),
            })
        }
        Plan::PostData { threads, .. } => post_data(core, threads),
        Plan::Mentions {
            server_id,
            before_ms,
            ..
        } => mentions(core, server_id, before_ms),
        Plan::ForgetMentions { keys, dismiss } => forget_mentions(core, keys, dismiss),
        Plan::SavedMessages { before, limit } => saved_messages(core, before, limit),
        Plan::SaveMessage {
            conversation,
            message_id,
        } => save_message(core, conversation, message_id),
        Plan::UnsaveMessage { key } => unsave_message(core, &key),
        Plan::Memes => saved::list(core),
        Plan::SaveMeme { source, name } => saved::save(core, source, name),
        Plan::RenameMeme { file, name } => saved::rename(core, &file, &name),
        Plan::DeleteMeme { file } => saved::delete(core, &file),
        other => {
            let name = format!("{other:?}");
            let name = name
                .split([' ', '(', '{'])
                .next()
                .unwrap_or("this")
                .to_owned();
            Outcome::Now(Response::unsupported(&format!(
                "{name} in the new window yet"
            )))
        }
    }
}

/// Who reacted to or voted on a message the page shows.
fn people_of(
    core: &mut Core,
    conversation: &Conversation,
    message_id: &str,
    list: impl FnOnce(&Scope, &mut dyn Ids, &dyn Lookup, &Message) -> Option<Value>,
) -> Outcome {
    let server_id = &conversation.server_id;
    let found = cached(server_id, &target_of(conversation), message_id);
    let (Some(message), Some(server)) = (found, core.server(server_id).cloned()) else {
        return Outcome::Now(unknown_message());
    };
    let scope = Scope {
        server_id,
        own_user_id: &server.user.id,
        now_ms: core.now_ms(),
    };
    let lookup = ServerLookup {
        server_id,
        server: &server,
        origin: "",
    };
    Outcome::Now(match list(&scope, core.ids(), &lookup, &message) {
        Some(value) => Response::ok(value),
        None => unknown_message(),
    })
}

fn unknown_message() -> Response {
    Response::error(404, "UNKNOWN_MESSAGE", "Unknown message")
}

/// Relay's attachment ids for the uploads a message names, in its order.
fn uploaded(conversation: &Conversation, operations: &[String]) -> Result<Vec<String>, Response> {
    state(|state| {
        let mut ids = Vec::with_capacity(operations.len());
        for operation in operations {
            let Some(upload) = state.uploads.get(operation) else {
                return Err(Response::error(
                    400,
                    "INVALID_FORM_BODY",
                    "A file of this message was not uploaded.",
                ));
            };
            if upload.server_id != conversation.server_id
                || upload.target != target_of(conversation)
            {
                return Err(Response::error(
                    400,
                    "INVALID_FORM_BODY",
                    "A file was uploaded for another conversation.",
                ));
            }
            match &upload.attachment_id {
                Some(id) => ids.push(id.clone()),
                None => {
                    return Err(Response::error(
                        400,
                        "INVALID_FORM_BODY",
                        "A file of this message is still uploading.",
                    ))
                }
            }
        }
        for operation in operations {
            state.uploads.remove(operation);
        }
        Ok(ids)
    })
}

fn is_forum(core: &Core, server_id: &str, target: &Target) -> bool {
    let Target::Channel(channel_id) = target else {
        return false;
    };
    core.server(server_id).is_some_and(|bootstrap| {
        threads::channel_type(bootstrap, channel_id) == Some(threads::GUILD_FORUM)
    })
}

/// The bytes of a planned upload: Relay encrypts and uploads them from
/// memory; the PUT is answered when Relay is done.
fn upload_bytes(core: &mut Core, operation_id: String, bytes: Vec<u8>) -> Outcome {
    let bytes = zeroize::Zeroizing::new(bytes);
    let Some((server_id, target, filename)) = state(|state| {
        let upload = state.uploads.get(&operation_id)?;
        (upload.ticket.is_none() && upload.attachment_id.is_none() && upload.held.is_none()).then(
            || {
                (
                    upload.server_id.clone(),
                    upload.target.clone(),
                    upload.filename.clone(),
                )
            },
        )
    }) else {
        return Outcome::Now(Response::error(404, "UNKNOWN_UPLOAD", "Unknown upload."));
    };
    if is_forum(core, &server_id, &target) {
        // A forum takes no messages of its own: the file is for a new post
        // and is uploaded to it once the post exists.
        state(|state| {
            if let Some(upload) = state.uploads.get_mut(&operation_id) {
                upload.held = Some(bytes);
            }
        });
        return Outcome::Now(Response::ok(json!({})));
    }
    let Some(origin) = origin(core, &server_id) else {
        return Outcome::Now(not_connected());
    };
    let ticket = core.defer();
    let command = Command::StartUploadBytes {
        origin,
        target,
        name: filename,
        bytes,
        operation_id: operation_id.clone(),
    };
    if let Err(response) = core.on_server(&server_id, command) {
        core.complete(ticket, response);
        return Outcome::Later(ticket);
    }
    wait_for_file(core, ticket);
    state(|state| {
        if let Some(upload) = state.uploads.get_mut(&operation_id) {
            upload.ticket = Some(ticket);
        }
    });
    Outcome::Later(ticket)
}

/// A file on its way takes minutes on a slow connection. Relay's core sees when
/// it stands still and says so; the usual 30 seconds would end it before.
fn wait_for_file(core: &mut Core, ticket: Ticket) {
    let until = core.now_ms() + crate::network::PAGE_WAITS.as_millis() as u64;
    core.engine().extend(ticket, until);
}

fn upload_done(core: &mut Core, operation_id: &str, result: Result<String, String>) {
    let ticket = state(|state| {
        let upload = state.uploads.get_mut(operation_id)?;
        match &result {
            Ok(id) => upload.attachment_id = Some(id.clone()),
            Err(_) => {
                let ticket = upload.ticket.take();
                state.uploads.remove(operation_id);
                return ticket;
            }
        }
        upload.ticket.take()
    });
    if let Some(ticket) = ticket {
        core.complete(
            ticket,
            match result {
                Ok(_) => Response::ok(json!({})),
                Err(error) => Response::error(400, "RELAY_UPLOAD_FAILED", &error),
            },
        );
    }
}

// Only remember a navigation pointer, never message bodies. The first page
// comes from the authenticated server while the UI initializes.
const LAST_OPENED: &str = "last_opened_chat_v1";

struct WarmHistory {
    owner: CommandOrigin,
    target: Target,
    request: u64,
    started: std::time::Instant,
    messages: Option<Vec<Message>>,
    /// Nothing comes before `messages`.
    whole: bool,
}

impl WarmHistory {
    fn matches(&self, owner: &CommandOrigin, target: &Target) -> bool {
        &self.owner == owner && &self.target == target
            && self.started.elapsed() < std::time::Duration::from_secs(5)
    }
}

fn allowed_chat(server: &Bootstrap, owner: &CommandOrigin, target: &Target) -> bool {
    server.server_id == owner.server_id && server.user.id == owner.user_id && match target {
        Target::Channel(id) => server.channels.iter().any(|c| &c.id == id),
        Target::Direct(id) => server.read_states.iter().any(|r| r.peer_id.as_ref() == Some(id)),
    }
}

pub(super) fn save_last_opened() {
    let last = state(|s| s.last_opened.take());
    if let Some(last) = last {
        if super::media::prefs_get::<bool>("remember_session").unwrap_or(true)
            && super::media::prefs_get::<(CommandOrigin, Target)>(LAST_OPENED).as_ref() != Some(&last)
        {
            let _ = super::media::prefs_set(LAST_OPENED, &last);
        }
    }
}

fn prefetch(core: &mut Core, server: &Bootstrap) {
    state(|s| s.warm = None);
    if !super::media::prefs_get::<bool>("remember_session").unwrap_or(true) { return; }
    let Some((owner, target)) = super::media::prefs_get::<(CommandOrigin, Target)>(LAST_OPENED) else { return };
    if !allowed_chat(server, &owner, &target)
        || origin(core, &server.server_id).as_ref() != Some(&owner)
        || core.active_server() != Some(server.server_id.as_str())
    { return; }
    let request = core.request_id();
    if core.send(Command::History { target: target.clone(), before: None, request_id: request }).is_ok() {
        state(|s| s.warm = Some(WarmHistory {
            owner, target, request, started: std::time::Instant::now(), messages: None, whole: false,
        }));
    }
}

#[test]
fn warm_history_is_bound_to_login_server_target_access_and_time() {
    let mut server = Bootstrap::default();
    server.server_id = "room".into();
    server.user.id = "one".into();
    server.channels.push(relay_protocol::Channel { id: "a".into(), ..Default::default() });
    let owner = CommandOrigin { url: "https://example.test".into(), server_id: "room".into(), user_id: "one".into() };
    let target = Target::Channel("a".into());
    let mut warm = WarmHistory { owner: owner.clone(), target: target.clone(),
        request: 5, started: std::time::Instant::now(), messages: None, whole: false };
    assert!(warm.matches(&owner, &target) && allowed_chat(&server, &owner, &target));
    assert!(!warm.matches(&owner, &Target::Direct("a".into())));
    assert!(!warm.matches(&CommandOrigin { user_id: "two".into(), ..owner.clone() }, &target));
    assert!(!warm.matches(&CommandOrigin { url: "https://other.test".into(), ..owner.clone() }, &target));
    server.channels.clear();
    assert!(!allowed_chat(&server, &owner, &target));
    warm.started -= std::time::Duration::from_secs(6);
    assert!(!warm.matches(&owner, &target));
}

fn history(core: &mut Core, conversation: Conversation, page: Page, limit: u32) -> Outcome {
    let server_id = conversation.server_id.clone();
    let target = target_of(&conversation);
    let sequence_of = |id: &str| cached(&server_id, &target, id).map(|m| m.sequence);
    if page == Page::Newest {
        // The page opened this conversation: Relay's core follows it, which
        // also turns on typing for it.
        let _ = core.on_server(&server_id, Command::SelectConversation(target.clone()));
        if let Some(owner) = origin(core, &server_id) {
            state(|s| s.last_opened = Some((owner.clone(), target.clone())));
            if let Some(answer) = kept::open(core, &server_id, &target, limit) {
                return Outcome::Now(answer);
            }
            let warm = state(|s| s.warm.take());
            if let Some(warm) = warm.filter(|w| w.matches(&owner, &target)
                && core.active_server() == Some(server_id.as_str())
                && core.server(&server_id).is_some_and(|b| allowed_chat(b, &owner, &target))) {
                let ticket = core.defer();
                state(|s| s.waiting.insert(warm.request, Waiting::History {
                    kept_as: Some(target.clone()), server_id: server_id.clone(), ticket, warm_scope: Some((owner, target.clone())),
                    page: Page::Newest, limit,
                }));
                if let Some(messages) = warm.messages {
                    history_arrived(core, warm.request, &messages, warm.whole);
                }
                return Outcome::Later(ticket);
            }
        }
    }
    let request_id = core.request_id();
    let command = match &page {
        Page::Newest => Command::History {
            target: target.clone(),
            before: None,
            request_id,
        },
        Page::Before(id) => match sequence_of(id) {
            Some(sequence) => Command::History {
                target: target.clone(),
                before: Some(sequence),
                request_id,
            },
            None => return Outcome::Now(Response::ok(json!([]))),
        },
        Page::Oldest => {
            let Some(origin) = origin(core, &server_id) else {
                return Outcome::Now(not_connected());
            };
            Command::HistoryAfter {
                origin,
                target: target.clone(),
                after: 0,
                request_id,
            }
        }
        Page::After(id) => {
            let (Some(sequence), Some(origin)) = (sequence_of(id), origin(core, &server_id)) else {
                return Outcome::Now(Response::ok(json!([])));
            };
            Command::HistoryAfter {
                origin,
                target: target.clone(),
                after: sequence,
                request_id,
            }
        }
        Page::Around(id) => Command::AroundMessage {
            target: target.clone(),
            message_id: id.clone(),
            request_id,
        },
    };
    let ticket = core.defer();
    send_waiting(
        core,
        request_id,
        command,
        Waiting::History {
            kept_as: Some(target),
            ticket,
            warm_scope: None,
            server_id,
            page,
            limit,
        },
    )
}

/// What `Command::React` needs to know about the message. A reaction to an
/// end-to-end encrypted message is encrypted too and names the original by its
/// sender's id for it; without that id everyone's Relay ignores the reaction.
/// `None` is a message that was sent without encryption.
fn reacted_original(
    server_id: &str,
    target: &Target,
    message_id: &str,
) -> Result<Option<String>, &'static str> {
    let protection = state(|state| {
        state
            .protections
            .get(&format!("{server_id}/{message_id}"))
            .cloned()
    });
    match protection {
        Some(Protection::Protected) => cached(server_id, target, message_id)
            .and_then(|message| message.client_id)
            .map(Some)
            .ok_or("Open the conversation again before reacting to this message."),
        Some(Protection::Legacy) => Ok(None),
        Some(Protection::Recovered) => {
            Err("Reactions to transferred history are not available on this PC yet.")
        }
        Some(Protection::Unavailable(_)) | None => {
            Err("Relay cannot read this message yet, so it cannot react to it.")
        }
    }
}

fn react(
    core: &mut Core,
    conversation: &Conversation,
    message_id: &str,
    changes: Vec<(String, bool)>,
) -> Outcome {
    let Some(origin) = origin(core, &conversation.server_id) else {
        return Outcome::Now(not_connected());
    };
    let target = target_of(conversation);
    let target_client_id = match reacted_original(&conversation.server_id, &target, message_id) {
        Ok(id) => id,
        Err(why) => return Outcome::Now(Response::error(400, "RELAY_REACTION_FAILED", why)),
    };
    let ticket = core.defer();
    let group = state(|state| {
        state.next_group += 1;
        state.groups.insert(
            state.next_group,
            Group {
                ticket,
                left: changes.len(),
                error: None,
            },
        );
        state.next_group
    });
    for (emoji, active) in changes {
        let request_id = core.request_id();
        let command = Command::React {
            request_id,
            origin: origin.clone(),
            target: target.clone(),
            message_id: message_id.to_owned(),
            target_client_id: target_client_id.clone(),
            emoji,
            active,
        };
        match core.on_server(&conversation.server_id, command) {
            Ok(()) => state(|state| state.waiting.insert(request_id, Waiting::React { group })),
            Err(_) => {
                react_finished(core, group, Some("Relay is busy.".into()));
                None
            }
        };
    }
    Outcome::Later(ticket)
}

fn react_finished(core: &mut Core, group: u64, error: Option<String>) {
    let done = state(|state| {
        let entry = state.groups.get_mut(&group)?;
        entry.left = entry.left.saturating_sub(1);
        if entry.error.is_none() {
            entry.error = error;
        }
        if entry.left > 0 {
            return None;
        }
        state.groups.remove(&group)
    });
    if let Some(done) = done {
        core.complete(
            done.ticket,
            match done.error {
                None => Response::no_content(),
                Some(error) => Response::error(400, "RELAY_REACTION_FAILED", &error),
            },
        );
    }
}

fn mark_read(core: &mut Core, conversation: &Conversation, message_id: &str) {
    let server_id = &conversation.server_id;
    let target = target_of(conversation);
    let Some(message) = cached(server_id, &target, message_id) else {
        return;
    };
    let Some(origin) = origin(core, server_id) else {
        return;
    };
    let read = core.server(server_id).and_then(|s| {
        s.read_states
            .iter()
            .find(|r| match &target {
                Target::Channel(id) => r.channel_id.as_deref() == Some(id.as_str()),
                Target::Direct(id) => r.peer_id.as_deref() == Some(id.as_str()),
            })
            .cloned()
    });
    if let Some(sequence) = readstate::mark_sequence(read.as_ref(), &message) {
        let _ = core.on_server(
            server_id,
            Command::MarkRead {
                origin,
                target,
                last_read_sequence: sequence,
            },
        );
    }
}

fn search(core: &mut Core, query: Box<SearchQuery>) -> Outcome {
    // Relay searches one server at a time: the one asked for, else the
    // active one.
    let active = core.active_server().map(str::to_owned);
    let server_id = match &query.area {
        SearchArea::Conversations(list) => list.first().map(|c| c.server_id.clone()),
        SearchArea::Servers { server_ids, .. } => active
            .clone()
            .filter(|id| server_ids.contains(id))
            .or_else(|| server_ids.first().cloned()),
        SearchArea::Everywhere { .. } => active,
    };
    let Some(server_id) = server_id else {
        return Outcome::Now(not_connected());
    };
    let key = format!("{server_id}|{}", query.cache_key());
    let ready = state(|state| {
        state
            .searches
            .get(&key)
            .is_some_and(|hits| hits.done || hits.messages.len() >= query.hits_needed())
    });
    let ticket = core.defer();
    if ready && query.page > 1 {
        answer_search(core, ticket, &server_id, &query);
        return Outcome::Later(ticket);
    }
    let remaining = state(|state| {
        if query.page == 1 {
            state.searches.remove(&key);
        }
        state.searches.get(&key).map(|hits| hits.remaining.clone())
    });
    search_more(core, ticket, server_id, query, remaining)
}

fn search_more(
    core: &mut Core,
    ticket: Ticket,
    server_id: String,
    query: Box<SearchQuery>,
    remaining: Option<Vec<(Target, Option<u64>)>>,
) -> Outcome {
    let Some(origin) = origin(core, &server_id) else {
        core.complete(ticket, not_connected());
        return Outcome::Later(ticket);
    };
    let own = own_user_id(core, &server_id);
    let mut filters = SearchFilters {
        author_id: match &query.author {
            Some(Author::Own) => Some(own),
            Some(Author::Member { user_id, .. }) => Some(user_id.clone()),
            None => None,
        },
        content: match query.content {
            Content::Any => ContentKind::Any,
            Content::File => ContentKind::File,
            Content::Image => ContentKind::Image,
            Content::Video => ContentKind::Video,
            Content::Link => ContentKind::Link,
        },
        since: query.since_ms.map(|ms| (ms / 1000) as i64),
        ..SearchFilters::default()
    };
    if let SearchArea::Conversations(list) = &query.area {
        if let [only] = list.as_slice() {
            match &only.kind {
                ConversationKind::Channel(id) => filters.channel_id = Some(id.clone()),
                ConversationKind::Direct(id) => filters.peer_id = Some(id.clone()),
            }
        }
    }
    let request_id = core.request_id();
    let command = Command::CommunitySearch {
        origin,
        query: query.text.clone(),
        filters,
        remaining,
        request_id,
    };
    send_waiting(
        core,
        request_id,
        command,
        Waiting::Search {
            ticket,
            server_id,
            query,
        },
    )
}

fn search_found(
    core: &mut Core,
    server_id: &str,
    query: &SearchQuery,
    message: &Message,
    target: &Target,
) -> bool {
    let in_group = matches!(target, Target::Channel(id)
        if core.server(server_id).is_some_and(|s| people::channels::is_group(s, id)));
    let inside = match &query.area {
        SearchArea::Conversations(list) => list
            .iter()
            .filter(|c| c.server_id == server_id)
            .any(|c| target_of(c) == *target),
        SearchArea::Servers {
            channels, directs, ..
        }
        | SearchArea::Everywhere { channels, directs } => match target {
            Target::Channel(_) if !in_group => *channels,
            Target::Channel(_) | Target::Direct(_) => *directs,
        },
    };
    let ms = message::created_ms(
        &Scope {
            server_id,
            own_user_id: "",
            now_ms: core.now_ms(),
        },
        message,
    );
    inside && query.until_ms.is_none_or(|until| ms < until)
}

fn answer_search(core: &mut Core, ticket: Ticket, server_id: &str, query: &SearchQuery) {
    let key = format!("{server_id}|{}", query.cache_key());
    let (hits, total) = state(|state| {
        let Some(found) = state.searches.get(&key) else {
            return (Vec::new(), 0);
        };
        let start = (query.page.max(1) as usize - 1) * query.per_page as usize;
        let page: Vec<(Target, Message)> = found
            .messages
            .iter()
            .skip(start)
            .take(query.per_page as usize)
            .cloned()
            .collect();
        (page, found.messages.len())
    });
    let mut messages = Vec::new();
    for (target, hit) in &hits {
        let guild = guild_of(core, server_id, target);
        if let Some(value) = to_json(core, server_id, std::slice::from_ref(hit)).pop() {
            messages.push(with_guild(value, guild.as_deref()));
        }
    }
    let channels = channels_json(core, server_id);
    core.complete(
        ticket,
        inbox::search_response(messages, channels, total, query.page, query.per_page),
    );
}

fn channels_json(core: &mut Core, server_id: &str) -> Vec<Value> {
    let Some(server) = core.server(server_id).cloned() else {
        return Vec::new();
    };
    let scope = Scope {
        server_id,
        own_user_id: &server.user.id,
        now_ms: core.now_ms(),
    };
    let guild = scope.guild_id(core.ids());
    server
        .channels
        .iter()
        // The page has the groups already, as private channels.
        .filter(|c| !people::channels::is_group(&server, &c.id))
        .filter_map(|c| {
            let mut value = world::channel(&scope, core.ids(), c)?;
            value["guild_id"] = json!(guild);
            Some(value)
        })
        .collect()
}

// Media: decrypted attachments on the page's origin.

fn media(core: &mut Core, request: &Request) -> Option<Outcome> {
    let wanted = media::parse(&request.path)?;
    let snowflake = match wanted {
        MediaRequest::Attachment(snowflake) => snowflake,
        MediaRequest::Preview(key) => {
            return Some(Outcome::Bytes(
                preview_picture(&key).unwrap_or_else(|| media_failed(404)),
            ))
        }
        MediaRequest::Gif(id) => return Some(gif(core, id)),
        MediaRequest::Clip(token) => return Some(Outcome::Bytes(clip_take(&token))),
        MediaRequest::Saved(snowflake) => {
            return Some(Outcome::Bytes(saved::serve(core, &snowflake)))
        }
    };
    let Some((server_id, attachment)) = attachment_of(core, &snowflake) else {
        return Some(Outcome::Bytes(media_failed(404)));
    };
    if let Some(bytes) = kept_picture(&format!("{server_id}/{}", attachment.id)) {
        return Some(Outcome::Bytes(bytes));
    }
    let Some(origin) = origin(core, &server_id) else {
        return Some(Outcome::Bytes(media_failed(404)));
    };
    let request_id = core.request_id();
    let ticket = core.defer();
    let command = Command::FetchAttachmentBytes {
        origin,
        attachment: attachment.clone(),
        request_id,
    };
    if core.on_server(&server_id, command).is_err() {
        core.complete_bytes(ticket, media_failed(503));
        return Some(Outcome::Later(ticket));
    }
    state(|state| {
        state
            .waiting
            .insert(request_id, Waiting::Media { ticket, server_id, attachment })
    });
    Some(Outcome::Later(ticket))
}

/// Why a file did not come, for the page to show when the person saves it.
fn media_failed_because(status: u16, why: &str) -> Bytes {
    Bytes {
        bytes: zeroize::Zeroizing::new(why.as_bytes().to_vec()),
        ..media_failed(status)
    }
}

fn media_failed(status: u16) -> Bytes {
    Bytes {
        status,
        content_type: "text/plain; charset=utf-8".into(),
        bytes: zeroize::Zeroizing::new(Vec::new()),
    }
}

/// The attachment behind a Fluxer attachment id, from the messages the page
/// was shown.
fn attachment_of(core: &mut Core, snowflake: &str) -> Option<(String, relay_protocol::Attachment)> {
    let key = relay_fluxer_bridge::Ids::relay_id(
        &*core.ids(),
        relay_fluxer_bridge::ids::Kind::Attachment,
        snowflake,
    )?;
    let (server_id, attachment_id) = key.split_once('/')?;
    let prefix = format!("{server_id}/");
    let found = state(|state| {
        state
            .cache
            .iter()
            .filter(|(key, _)| key.starts_with(&prefix))
            .flat_map(|(_, list)| list.iter())
            .flat_map(|m| m.attachments.iter())
            .find(|a| a.id == attachment_id)
            .cloned()
    })?;
    Some((server_id.to_owned(), found))
}

fn media_arrived(
    core: &mut Core,
    request_id: u64,
    result: &Result<zeroize::Zeroizing<Vec<u8>>, String>,
) {
    let Some(waiting) = take_waiting(request_id) else {
        return;
    };
    if let Waiting::Size {
        server_id,
        attachment,
        tries,
    } = waiting
    {
        size_arrived(core, &server_id, attachment, tries, result);
        return;
    }
    let Waiting::Media { ticket, attachment, .. } = waiting else {
        state(|state| state.waiting.insert(request_id, waiting));
        return;
    };
    let answer = match result {
        Ok(plain) => match media::serve(&attachment, plain.to_vec()) {
            Ok((content_type, bytes)) => Bytes {
                status: 200,
                content_type,
                bytes: zeroize::Zeroizing::new(bytes),
            },
            Err(_) => media_failed(415),
        },
        Err(error) => media_failed_because(502, error),
    };
    core.complete_bytes(ticket, answer);
}

// Picture sizes: Relay's server does not store them, and Fluxer shows a
// picture inline only when it knows its width and height. Each picture the
// page is shown is decrypted once, its size read from the file's header and
// the message sent again with it. The decrypted picture is kept for a while,
// since the page asks for it right after.

/// Queues the pictures in `messages` whose size is not known yet.
fn read_sizes(core: &mut Core, server_id: &str, messages: &[Message]) {
    // Reading needs the server's connection; never switch servers for it.
    if core.active_server() != Some(server_id) {
        return;
    }
    state(|state| {
        for attachment in messages.iter().flat_map(|m| m.attachments.iter()) {
            if !message::wants_size(attachment) {
                continue;
            }
            let key = format!("{server_id}/{}", attachment.id);
            if state.sizes.contains_key(&key) {
                continue;
            }
            state.sizes.insert(key, None);
            state
                .size_queue
                .push_back((server_id.to_owned(), attachment.clone(), 0));
        }
    });
    pump_sizes(core);
}

fn pump_sizes(core: &mut Core) {
    loop {
        let next = state(|state| {
            if state.size_reads >= SIZE_READS {
                return None;
            }
            let next = state.size_queue.pop_front()?;
            state.size_reads += 1;
            Some(next)
        });
        let Some((server_id, attachment, tries)) = next else {
            return;
        };
        let request_id = core.request_id();
        let sent = core.active_server() == Some(server_id.as_str())
            && origin(core, &server_id).is_some_and(|origin| {
                core.on_server(
                    &server_id,
                    Command::FetchAttachmentBytes {
                        origin,
                        attachment: attachment.clone(),
                        request_id,
                    },
                )
                .is_ok()
            });
        if sent {
            state(|state| {
                state.waiting.insert(
                    request_id,
                    Waiting::Size {
                        server_id,
                        attachment,
                        tries,
                    },
                )
            });
        } else {
            // Another server is active now: try again when it is shown.
            state(|state| {
                state.size_reads -= 1;
                state
                    .sizes
                    .remove(&format!("{server_id}/{}", attachment.id));
            });
        }
    }
}

fn size_arrived(
    core: &mut Core,
    server_id: &str,
    attachment: relay_protocol::Attachment,
    tries: u8,
    result: &Result<zeroize::Zeroizing<Vec<u8>>, String>,
) {
    let key = format!("{server_id}/{}", attachment.id);
    state(|state| state.size_reads = state.size_reads.saturating_sub(1));
    let plain = match result {
        Ok(plain) => plain,
        Err(error) => {
            // Relay's core loads four files at most; the page may hold the rest.
            if error.contains("busy") && tries < 3 {
                state(|state| {
                    state
                        .size_queue
                        .push_back((server_id.to_owned(), attachment, tries + 1))
                });
            }
            pump_sizes(core);
            return;
        }
    };
    let size = picture_size(plain);
    if let Ok((content_type, bytes)) = media::serve(&attachment, plain.to_vec()) {
        keep_picture(
            key.clone(),
            Bytes {
                status: 200,
                content_type,
                bytes: zeroize::Zeroizing::new(bytes),
            },
        );
    }
    state(|state| state.sizes.insert(key, size));
    if size.is_some() {
        resend_with_picture(core, server_id, &attachment.id);
    }
    pump_sizes(core);
}

/// Width and height from a picture's header, without decoding its pixels.
fn picture_size(bytes: &[u8]) -> Option<(u32, u32)> {
    image::io::Reader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()
        .filter(|(w, h)| *w > 0 && *h > 0)
}

fn keep_picture(key: String, bytes: Bytes) {
    state(|state| {
        let size = bytes.bytes.len();
        if size > PICTURE_CACHE_BYTES / 4 {
            return;
        }
        state.picture_bytes += size;
        state.pictures.push_back((key, bytes));
        while state.picture_bytes > PICTURE_CACHE_BYTES {
            let Some((_, old)) = state.pictures.pop_front() else {
                break;
            };
            state.picture_bytes -= old.bytes.len();
        }
    })
}

fn kept_picture(key: &str) -> Option<Bytes> {
    state(|state| {
        state
            .pictures
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, bytes)| Bytes {
                status: bytes.status,
                content_type: bytes.content_type.clone(),
                bytes: bytes.bytes.clone(),
            })
    })
}

/// Sends every cached message that carries this picture again, now with
/// its size.
fn resend_with_picture(core: &mut Core, server_id: &str, attachment_id: &str) {
    resend_where(core, server_id, |m| {
        m.attachments.iter().any(|a| a.id == attachment_id)
    });
}

/// Sends the cached messages of a server that match `wanted` again, as
/// `MESSAGE_UPDATE`.
fn resend_where(core: &mut Core, server_id: &str, wanted: impl Fn(&Message) -> bool) {
    let prefix = format!("{server_id}/");
    let messages: Vec<Message> = state(|state| {
        state
            .cache
            .iter()
            .filter(|(key, _)| key.starts_with(&prefix))
            .flat_map(|(_, list)| list.iter())
            .filter(|m| wanted(m))
            .cloned()
            .collect()
    });
    let own = own_user_id(core, server_id);
    for m in messages {
        let target = message_target(&m, &own);
        let guild = guild_of(core, server_id, &target);
        if let Some(value) = to_json(core, server_id, std::slice::from_ref(&m)).pop() {
            core.dispatch(events::message_event(
                "MESSAGE_UPDATE",
                value,
                guild.as_deref(),
            ));
        }
    }
}

// Link previews: Relay's core asks the community's host for the page's
// title and picture (the PC itself never opens the link), as the old window
// does when the community allows previews. The picture is served by the
// bridge under `/media/previews/<key>`.

/// The first web link of a message outside code and spoilers, as the old
/// window picks it.
fn first_link(content: &str) -> Option<String> {
    let bounded: String = content.chars().take(10_000).collect();
    crate::message_format::parse(&bounded)
        .into_iter()
        .filter(|span| !span.style.code && !span.style.spoiler)
        .filter_map(|span| span.link)
        .find(|link| {
            link.len() <= relay_protocol::chat_features::MAX_PREVIEW_URL
                && url::Url::parse(link).is_ok_and(|u| matches!(u.scheme(), "https" | "http"))
        })
}

fn read_previews(core: &mut Core, server_id: &str, server: &Bootstrap, messages: &[Message]) {
    if !server.chat_features.link_previews() || core.active_server() != Some(server_id) {
        return;
    }
    state(|state| {
        for m in messages {
            // A GIF link shows the GIF instead.
            let Some(link) = first_link(&m.content) else {
                continue;
            };
            // An invitation's secret is not for the server that makes previews.
            if link.starts_with(crate::invitation::BROWSER_INVITATION_URL) {
                continue;
            }
            if relay_fluxer_bridge::messaging::inbox::gif_id(&link).is_some() {
                continue;
            }
            let key = format!("{server_id}/{link}");
            if state.previews.iter().any(|(k, _)| *k == key) {
                continue;
            }
            state.previews.push_back((key, Preview::Waiting));
            while state.previews.len() > PREVIEWS_KEPT {
                state.previews.pop_front();
            }
            state.preview_queue.push_back((server_id.to_owned(), link));
        }
    });
    pump_previews(core);
}

fn pump_previews(core: &mut Core) {
    loop {
        let next = state(|state| {
            if state.preview_reads >= PREVIEW_READS {
                return None;
            }
            let next = state.preview_queue.pop_front()?;
            state.preview_reads += 1;
            Some(next)
        });
        let Some((server_id, link)) = next else {
            return;
        };
        let sent = core.active_server() == Some(server_id.as_str())
            && origin(core, &server_id).is_some_and(|origin| {
                core.on_server(
                    &server_id,
                    Command::LinkPreview {
                        origin,
                        link: link.clone(),
                    },
                )
                .is_ok()
            });
        if !sent {
            // Asked again when the message is shown on its server.
            state(|state| {
                state.preview_reads -= 1;
                let key = format!("{server_id}/{link}");
                state.previews.retain(|(k, _)| *k != key);
            });
        }
    }
}

fn preview_arrived(
    core: &mut Core,
    url: &str,
    link: &str,
    result: &Result<
        (
            relay_protocol::chat_features::LinkPreview,
            Option<crate::chat_media::DecodedMedia>,
        ),
        String,
    >,
) {
    let Some(server_id) = server_by_url(core, url) else {
        return;
    };
    let key = format!("{server_id}/{link}");
    let asked = state(|state| {
        state.preview_reads = state.preview_reads.saturating_sub(1);
        state.previews.iter().any(|(k, _)| *k == key)
    });
    if !asked {
        // The old window's own request, or one already dropped.
        pump_previews(core);
        return;
    }
    let ready = match result {
        Ok((preview, picture)) => {
            let mut preview = preview.clone();
            let picture = picture.as_ref().and_then(|media| {
                let frame = media.frames.first()?;
                let [width, height] = frame.image.size;
                preview.image_width.get_or_insert(width as u32);
                preview.image_height.get_or_insert(height as u32);
                png_of(&frame.image)
            });
            Preview::Ready { preview, picture }
        }
        Err(error) if error == "Busy" => {
            // Relay's core was busy with other fetches: ask again.
            state(|state| {
                state.previews.retain(|(k, _)| *k != key);
            });
            pump_previews(core);
            return;
        }
        Err(_) => Preview::None,
    };
    let shown = matches!(ready, Preview::Ready { .. });
    state(|state| {
        if let Some((_, slot)) = state.previews.iter_mut().find(|(k, _)| *k == key) {
            *slot = ready;
        }
    });
    if shown {
        resend_where(core, &server_id, |m| {
            first_link(&m.content).as_deref() == Some(link)
        });
    }
    pump_previews(core);
}

/// A decoded preview picture as PNG for the page.
fn png_of(image: &eframe::egui::ColorImage) -> Option<Bytes> {
    use image::ImageEncoder;
    let [width, height] = image.size;
    let rgba: Vec<u8> = image
        .pixels
        .iter()
        .flat_map(|p| p.to_srgba_unmultiplied())
        .collect();
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(&rgba, width as u32, height as u32, image::ColorType::Rgba8)
        .ok()?;
    Some(Bytes {
        status: 200,
        content_type: "image/png".into(),
        bytes: zeroize::Zeroizing::new(png),
    })
}

fn preview_picture(key: &str) -> Option<Bytes> {
    state(|state| {
        state.previews.iter().find_map(|(k, preview)| {
            let (_, link) = k.split_once('/')?;
            if relay_fluxer_bridge::messaging::embeds::preview_key(link) != key {
                return None;
            }
            match preview {
                Preview::Ready {
                    picture: Some(bytes),
                    ..
                } => Some(Bytes {
                    status: bytes.status,
                    content_type: bytes.content_type.clone(),
                    bytes: bytes.bytes.clone(),
                }),
                _ => None,
            }
        })
    })
}

// GIFs: searched and loaded through the community's GIF proxy by Relay's
// core, so GIPHY never sees this PC and the page never contacts GIPHY.

fn gifs(core: &mut Core, query: inbox::GifQuery) -> Outcome {
    let text = match &query {
        inbox::GifQuery::Search(q) | inbox::GifQuery::Suggest(q) => q.clone(),
        inbox::GifQuery::Trending | inbox::GifQuery::Featured => String::new(),
    };
    let Some((server_id, origin)) = active_origin(core) else {
        return Outcome::Now(inbox::gifs_response(core.origin(), &query, &[]));
    };
    let request_id = core.request_id();
    let ticket = core.defer();
    let command = Command::BrowseGifs {
        origin,
        request_id,
        query: text,
    };
    if core.on_server(&server_id, command).is_err() {
        let answer = inbox::gifs_response(core.origin(), &query, &[]);
        core.complete(ticket, answer);
    } else {
        state(|state| {
            state
                .waiting
                .insert(request_id, Waiting::Gifs { ticket, query })
        });
    }
    Outcome::Later(ticket)
}

fn gif(core: &mut Core, id: String) -> Outcome {
    if let Some(bytes) = kept_picture(&format!("gif/{id}")) {
        return Outcome::Bytes(bytes);
    }
    let ticket = core.defer();
    queue_gif(&id);
    state(|state| state.gif_waiters.entry(id).or_default().push(ticket));
    pump_gifs(core);
    Outcome::Later(ticket)
}

/// Queues a GIF to load unless it is already loading for the page or for
/// a save. Call before adding the new waiter.
fn queue_gif(id: &str) {
    if saved::wants_gif(id) {
        return;
    }
    state(|state| {
        if state.gif_waiters.get(id).is_none_or(Vec::is_empty) {
            state.gif_queue.push_back((id.to_owned(), 0));
        }
    });
}

/// Loads queued GIFs, two at a time: Relay's core runs four side fetches,
/// shared with link previews.
fn pump_gifs(core: &mut Core) {
    loop {
        let next = state(|state| {
            if state.gif_reads >= GIF_READS {
                return None;
            }
            let next = state.gif_queue.pop_front()?;
            state.gif_reads += 1;
            Some(next)
        });
        let Some((id, tries)) = next else {
            return;
        };
        let request_id = core.request_id();
        let sent = active_origin(core).is_some_and(|(server_id, origin)| {
            core.on_server(
                &server_id,
                Command::FetchGif {
                    origin,
                    request_id,
                    id: id.clone(),
                },
            )
            .is_ok()
        });
        if sent {
            state(|state| state.waiting.insert(request_id, Waiting::Gif { id, tries }));
        } else {
            state(|state| state.gif_reads -= 1);
            gif_done(core, &id, media_failed(503));
        }
    }
}

fn gif_done(core: &mut Core, id: &str, answer: Bytes) {
    saved::gif_loaded(core, id, &answer);
    let waiters = state(|state| state.gif_waiters.remove(id)).unwrap_or_default();
    for ticket in waiters {
        core.complete_bytes(
            ticket,
            Bytes {
                status: answer.status,
                content_type: answer.content_type.clone(),
                bytes: answer.bytes.clone(),
            },
        );
    }
}

fn active_origin(core: &Core) -> Option<(String, CommandOrigin)> {
    let server_id = core.active_server()?.to_owned();
    let origin = origin(core, &server_id)?;
    Some((server_id, origin))
}

fn gifs_arrived(
    core: &mut Core,
    request_id: u64,
    result: &Result<crate::online_gifs::Page, String>,
) {
    let Some(waiting) = take_waiting(request_id) else {
        return;
    };
    let Waiting::Gifs { ticket, query } = waiting else {
        state(|state| state.waiting.insert(request_id, waiting));
        return;
    };
    // A failed search shows an empty list, as the old window's picker does.
    let items: Vec<inbox::GifItem> = result
        .as_ref()
        .map(|page| {
            page.gifs
                .iter()
                .map(|gif| inbox::GifItem {
                    id: gif.id.clone(),
                    title: gif.title.clone(),
                    width: None,
                    height: None,
                })
                .collect()
        })
        .unwrap_or_default();
    let answer = inbox::gifs_response(core.origin(), &query, &items);
    core.complete(ticket, answer);
}

fn gif_arrived(core: &mut Core, request_id: u64, result: &Result<Vec<u8>, String>) {
    let Some(waiting) = take_waiting(request_id) else {
        return;
    };
    let Waiting::Gif { id, tries } = waiting else {
        state(|state| state.waiting.insert(request_id, waiting));
        return;
    };
    state(|state| state.gif_reads = state.gif_reads.saturating_sub(1));
    match result {
        Ok(bytes) => {
            let answer = Bytes {
                status: 200,
                content_type: "image/gif".into(),
                bytes: zeroize::Zeroizing::new(bytes.clone()),
            };
            keep_picture(
                format!("gif/{id}"),
                Bytes {
                    status: 200,
                    content_type: answer.content_type.clone(),
                    bytes: answer.bytes.clone(),
                },
            );
            gif_done(core, &id, answer);
        }
        // Relay's core was busy with other fetches: try again shortly.
        Err(error) if error == "Busy" && tries < 5 => {
            state(|state| state.gif_queue.push_back((id, tries + 1)));
        }
        Err(_) => gif_done(core, &id, media_failed(502)),
    }
    pump_gifs(core);
}

// Kept on this PC: saved messages (references only, never text) and which
// mentions were dismissed or read. Fluxer keeps these on its server; Relay's
// host never learns them.

const LOCAL_FILE: &str = "fluxer-messaging.json";

fn with_local<T>(core: &Core, f: impl FnOnce(&mut Local) -> T) -> T {
    let path = core.data_dir().join(LOCAL_FILE);
    state(|state| {
        let local = state.local.get_or_insert_with(|| {
            std::fs::read_to_string(&path)
                .map(|text| Local::from_json(&text))
                .unwrap_or_default()
        });
        f(local)
    })
}

fn store_local(core: &Core) {
    let Some(text) = state(|state| state.local.as_ref().map(Local::to_json)) else {
        return;
    };
    let path = core.data_dir().join(LOCAL_FILE);
    let temporary = path.with_extension("json.tmp");
    let written = std::fs::create_dir_all(core.data_dir())
        .and_then(|()| std::fs::write(&temporary, text))
        .and_then(|()| std::fs::rename(&temporary, &path));
    if let Err(error) = written {
        log_line!("bridge", "could not keep saved messages: {error}");
    }
}

/// The mention inbox of the active community. Relay reads it per
/// community, so other communities' mentions show once they are opened.
fn mentions(core: &mut Core, server_id: Option<String>, before_ms: Option<u64>) -> Outcome {
    let Some(active) = core.active_server().map(str::to_owned) else {
        return Outcome::Now(Response::ok(json!([])));
    };
    if server_id.as_ref().is_some_and(|id| *id != active) {
        return Outcome::Now(Response::ok(json!([])));
    }
    let remaining = if before_ms.is_none() {
        None
    } else {
        match state(|state| state.mention_cursor.take()) {
            Some((server, left)) if server == active && !left.is_empty() => Some(left),
            _ => return Outcome::Now(Response::ok(json!([]))),
        }
    };
    let Some(origin) = origin(core, &active) else {
        return Outcome::Now(not_connected());
    };
    let request_id = core.request_id();
    let ticket = core.defer();
    send_waiting(
        core,
        request_id,
        Command::MentionInbox {
            origin,
            remaining,
            request_id,
        },
        Waiting::Mentions {
            ticket,
            server_id: active,
        },
    )
}

fn mentions_arrived(
    core: &mut Core,
    request_id: u64,
    messages: &[(Target, Message)],
    remaining: &[(Target, Option<u64>)],
) {
    let Some(waiting) = take_waiting(request_id) else {
        return;
    };
    let Waiting::Mentions { ticket, server_id } = waiting else {
        state(|state| state.waiting.insert(request_id, waiting));
        return;
    };
    state(|state| state.mention_cursor = Some((server_id.clone(), remaining.to_vec())));
    let own = own_user_id(core, &server_id);
    let list: Vec<Message> = messages.iter().map(|(_, m)| m.clone()).collect();
    remember(&server_id, &own, &list);
    let mut shown: Vec<Message> = with_local(core, |local| {
        list.into_iter()
            .filter(|m| !local.mention_dismissed(&local::message_key(&server_id, &m.id)))
            .collect()
    });
    shown.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    let mut values = Vec::with_capacity(shown.len());
    for m in &shown {
        let guild = guild_of(core, &server_id, &message_target(m, &own));
        if let Some(value) = to_json(core, &server_id, std::slice::from_ref(m)).pop() {
            values.push(with_guild(value, guild.as_deref()));
        }
    }
    core.complete(ticket, Response::ok(Value::Array(values)));
}

fn forget_mentions(core: &mut Core, keys: Vec<String>, dismiss: bool) -> Outcome {
    with_local(core, |local| {
        for key in &keys {
            if dismiss {
                local.dismiss_mention(key);
            } else {
                local.read_mention(key);
            }
        }
    });
    store_local(core);
    if dismiss {
        for key in &keys {
            let flake = core
                .ids()
                .existing(relay_fluxer_bridge::ids::Kind::Message, key);
            if let Some(flake) = flake {
                core.dispatch(inbox::mention_deleted(&flake.to_string()));
            }
        }
    }
    Outcome::Now(Response::no_content())
}

fn save_message(core: &mut Core, conversation: Conversation, message_id: String) -> Outcome {
    let now = core.now_ms();
    let saved = with_local(core, |local| local.save(&conversation, &message_id, now));
    if saved.is_err() {
        return Outcome::Now(Response::error(
            400,
            "MAX_BOOKMARKS",
            &format!("You can keep at most {} saved messages.", local::MAX_SAVED),
        ));
    }
    store_local(core);
    let server_id = conversation.server_id.clone();
    let target = target_of(&conversation);
    if let Some(found) = cached(&server_id, &target, &message_id) {
        let guild = guild_of(core, &server_id, &target);
        if let Some(value) = to_json(core, &server_id, &[found]).pop() {
            core.dispatch(inbox::saved_created(with_guild(value, guild.as_deref())));
        }
    }
    Outcome::Now(Response::no_content())
}

fn unsave_message(core: &mut Core, key: &str) -> Outcome {
    if with_local(core, |local| local.unsave(key)) {
        store_local(core);
        let flake = core
            .ids()
            .existing(relay_fluxer_bridge::ids::Kind::Message, key);
        if let Some(flake) = flake {
            core.dispatch(inbox::saved_deleted(&flake.to_string()));
        }
    }
    Outcome::Now(Response::no_content())
}

/// One page of saved messages. Messages not seen this run are loaded from
/// the active community first; other communities' show once opened.
fn saved_messages(core: &mut Core, before: Option<String>, limit: u32) -> Outcome {
    let entries: Vec<local::SavedMessage> = with_local(core, |local| {
        local.saved_page(before.as_deref(), limit as usize).to_vec()
    });
    let active = core.active_server().map(str::to_owned);
    let missing: Vec<&local::SavedMessage> = entries
        .iter()
        .filter(|e| Some(&e.server_id) == active.as_ref())
        .filter(|e| cached(&e.server_id, &saved_target(e), &e.message_id).is_none())
        .collect();
    if missing.is_empty() {
        return Outcome::Now(saved_response(core, &entries));
    }
    let ticket = core.defer();
    let group = state(|state| {
        state.next_group += 1;
        state.next_group
    });
    let loads: Vec<(Target, String, String)> = missing
        .iter()
        .map(|e| (saved_target(e), e.message_id.clone(), e.server_id.clone()))
        .collect();
    state(|state| {
        state.saved_lists.insert(
            group,
            SavedList {
                ticket,
                entries: entries.clone(),
                left: loads.len(),
            },
        )
    });
    for (target, message_id, server_id) in loads {
        let request_id = core.request_id();
        send_waiting(
            core,
            request_id,
            Command::AroundMessage {
                target,
                message_id,
                request_id,
            },
            Waiting::SavedLoad { group, server_id },
        );
    }
    Outcome::Later(ticket)
}

fn saved_target(entry: &local::SavedMessage) -> Target {
    if entry.kind == "direct" {
        Target::Direct(entry.conversation_id.clone())
    } else {
        Target::Channel(entry.conversation_id.clone())
    }
}

fn saved_loaded(core: &mut Core, group: u64) {
    let done = state(|state| {
        let list = state.saved_lists.get_mut(&group)?;
        list.left = list.left.saturating_sub(1);
        if list.left > 0 {
            return None;
        }
        state.saved_lists.remove(&group)
    });
    if let Some(list) = done {
        let answer = saved_response(core, &list.entries);
        core.complete(list.ticket, answer);
    }
}

fn saved_response(core: &mut Core, entries: &[local::SavedMessage]) -> Response {
    let mut list = Vec::with_capacity(entries.len());
    for entry in entries {
        let target = saved_target(entry);
        let Some(channel) = conversation_channel(core, &entry.server_id, &target) else {
            continue;
        };
        let message = cached(&entry.server_id, &target, &entry.message_id).and_then(|m| {
            let guild = guild_of(core, &entry.server_id, &target);
            to_json(core, &entry.server_id, &[m])
                .pop()
                .map(|v| with_guild(v, guild.as_deref()))
        });
        // The message's own id once shown; otherwise one dated by the save.
        let flake = match &message {
            Some(value) => value["id"].as_str().unwrap_or_default().to_owned(),
            None => core
                .ids()
                .snowflake(
                    relay_fluxer_bridge::ids::Kind::Message,
                    &entry.key(),
                    entry.saved_ms,
                )
                .to_string(),
        };
        list.push(inbox::saved_entry(&flake, &channel, message));
    }
    Response::ok(Value::Array(list))
}

// Voice messages (`clips.*`): Relay records, the page reviews and trims,
// Relay cuts, encodes, encrypts and sends its own `.rvc` format.

fn clips_call(core: &mut Core, id: u64, method: &str, params: &Value) {
    use relay_fluxer_bridge::messaging::clips::{self, ClipCall};
    let view = View::of(core);
    let call = match clips::parse(method, params, &*core.ids(), &view) {
        Some(Ok(call)) => call,
        Some(Err(refused)) => return clip_answer(core, id, Err(refused.json())),
        None => return,
    };
    let answer = match call {
        ClipCall::Start => clip_start(core),
        ClipCall::Stop => clip_stop(core),
        ClipCall::Discard => {
            state(|state| state.clip = None);
            Ok(json!({}))
        }
        ClipCall::Send {
            conversation,
            start_ms,
            end_ms,
        } => match clip_send(core, id, conversation, start_ms, end_ms) {
            // Answered once the message is sent.
            Ok(()) => return,
            Err(error) => Err(error),
        },
    };
    clip_answer(core, id, answer);
}

fn clip_answer(core: &mut Core, id: u64, answer: Result<Value, Value>) {
    core.deliver(&match answer {
        Ok(value) => json!({"kind": "result", "id": id, "ok": true, "value": value}),
        Err(error) => json!({"kind": "result", "id": id, "ok": false, "error": error}),
    });
}

fn clip_error(code: &str, message: &str) -> Value {
    json!({"code": code, "message": message, "field": null})
}

/// The microphone chosen in Relay's sound settings (`preferences.json`),
/// or the system's default.
fn chosen_microphone() -> Option<String> {
    let audio = crate::fluxer_bridge::media::prefs_get::<Value>("audio")?;
    audio["input_device"].as_str().map(str::to_owned)
}

fn clip_start(core: &mut Core) -> Result<Value, Value> {
    // A new take replaces the last one.
    state(|state| state.clip = None);
    let recorder = crate::voice_clips::Recorder::start(chosen_microphone())
        .map_err(|error| clip_error("microphone", &error))?;
    state(|state| {
        state.clip = Some(Clip::Recording {
            recorder,
            level_sent: std::time::Instant::now(),
        })
    });
    Ok(json!({}))
}

fn clip_stop(core: &mut Core) -> Result<Value, Value> {
    let Some(Clip::Recording { recorder, .. }) = state(|state| state.clip.take()) else {
        return Err(clip_error("not_recording", "Nothing is being recorded."));
    };
    let samples = recorder
        .finish_samples()
        .map_err(|error| clip_error("recording", &error))?;
    let clip =
        crate::voice_clips::encode(&samples).map_err(|error| clip_error("recording", &error))?;
    let ogg = relay_fluxer_bridge::messaging::voice::to_ogg_opus(&clip);
    let rate = u64::from(relay_protocol::voice_clip::SAMPLE_RATE);
    let duration_ms = samples.len() as u64 * 1000 / rate;
    let token = uuid::Uuid::new_v4().simple().to_string();
    let answer = relay_fluxer_bridge::messaging::clips::stopped(core.origin(), &token, duration_ms);
    state(|state| {
        state.clip = Some(Clip::Recorded {
            samples,
            token,
            ogg,
        })
    });
    Ok(answer)
}

fn clip_take(token: &str) -> Bytes {
    state(|state| match &state.clip {
        Some(Clip::Recorded { token: t, ogg, .. }) if t == token => Bytes {
            status: 200,
            content_type: media::OGG_OPUS.into(),
            bytes: zeroize::Zeroizing::new(ogg.clone()),
        },
        _ => media_failed(404),
    })
}

fn clip_send(
    core: &mut Core,
    invoke_id: u64,
    conversation: Conversation,
    start_ms: u64,
    end_ms: Option<u64>,
) -> Result<(), Value> {
    use relay_fluxer_bridge::messaging::clips;
    let rate = relay_protocol::voice_clip::SAMPLE_RATE;
    let encoded = state(|state| {
        let Some(Clip::Recorded { samples, .. }) = &state.clip else {
            return Err(clip_error("no_take", "Record a voice message first."));
        };
        let duration_ms = samples.len() as u64 * 1000 / u64::from(rate);
        let range = clips::cut(start_ms, end_ms, duration_ms, rate).map_err(|r| r.json())?;
        let part = &samples[range.start.min(samples.len())..range.end.min(samples.len())];
        crate::voice_clips::encode(part)
            .and_then(|clip| clip.encode().map_err(str::to_string))
            .map_err(|error| clip_error("encoding", &error))
    })?;
    if state(|state| state.clip_send.is_some()) {
        return Err(clip_error("busy", "A voice message is still being sent."));
    }
    let server_id = conversation.server_id.clone();
    let target = target_of(&conversation);
    let origin = origin(core, &server_id)
        .ok_or_else(|| clip_error("not_connected", "Relay is not signed in to that server."))?;
    let operation_id = uuid::Uuid::new_v4().to_string();
    core.on_server(
        &server_id,
        Command::StartUploadBytes {
            origin,
            target: target.clone(),
            name: crate::voice_clips::file_name(),
            bytes: zeroize::Zeroizing::new(encoded),
            operation_id: operation_id.clone(),
        },
    )
    .map_err(|_| clip_error("not_connected", "Relay is not signed in to that server."))?;
    state(|state| {
        state.clip = None;
        state.clip_send = Some(ClipSend {
            invoke_id,
            operation_id,
            server_id,
            target,
            client_id: uuid::Uuid::new_v4().to_string(),
            uploaded: false,
        });
    });
    Ok(())
}

/// The upload of a voice message finished: send it as a message.
fn clip_uploaded(core: &mut Core, operation_id: &str, result: &Result<String, String>) -> bool {
    let Some(send) = state(|state| {
        let ours = state
            .clip_send
            .as_ref()
            .is_some_and(|s| s.operation_id == operation_id);
        if ours {
            state.clip_send.take()
        } else {
            None
        }
    }) else {
        return false;
    };
    let attachment_id = match result {
        Ok(id) => id.clone(),
        Err(error) => {
            clip_answer(core, send.invoke_id, Err(clip_error("upload", error)));
            return true;
        }
    };
    let Some(origin) = origin(core, &send.server_id) else {
        clip_answer(
            core,
            send.invoke_id,
            Err(clip_error(
                "not_connected",
                "Relay is not signed in to that server.",
            )),
        );
        return true;
    };
    let command = Command::SendRich {
        origin,
        binding: None,
        target: send.target.clone(),
        content: String::new(),
        attachment_ids: vec![attachment_id],
        client_id: send.client_id.clone(),
        reply_to_id: None,
        mentions: Vec::new(),
    };
    if core.on_server(&send.server_id, command).is_err() {
        clip_answer(
            core,
            send.invoke_id,
            Err(clip_error(
                "not_connected",
                "Relay is not signed in to that server.",
            )),
        );
        return true;
    }
    state(|state| {
        state.clip_send = Some(ClipSend {
            uploaded: true,
            ..send
        })
    });
    true
}

/// `clips.send` is answered when its message was sent or refused.
fn clip_sent(
    core: &mut Core,
    client_id: Option<&str>,
    target: Option<&Target>,
    error: Option<&str>,
) {
    let Some(send) = state(|state| {
        let ours = state.clip_send.as_ref().is_some_and(|s| {
            s.uploaded
                && (client_id.is_some_and(|c| c == s.client_id)
                    || (client_id.is_none() && target == Some(&s.target)))
        });
        if ours {
            state.clip_send.take()
        } else {
            None
        }
    }) else {
        return;
    };
    let answer = match error {
        None => Ok(json!({})),
        Some(error) => Err(clip_error("send", error)),
    };
    clip_answer(core, send.invoke_id, answer);
}

fn tick(core: &mut Core) {
    state(|s| {
        if s.warm.as_ref().is_some_and(|w| w.started.elapsed() >= std::time::Duration::from_secs(5)) {
            s.warm = None;
        }
    });
    send_outbox(core);
    load_next_unread(core);
    kept::tick(core);
    files::tick(core);
    // The level meter of the voice message window, about 20 times a second.
    let level = state(|state| match &mut state.clip {
        Some(Clip::Recording {
            recorder,
            level_sent,
        }) if level_sent.elapsed() >= std::time::Duration::from_millis(50) => {
            *level_sent = std::time::Instant::now();
            Some(recorder.level())
        }
        _ => None,
    });
    if let Some(level) = level {
        core.deliver(&json!({
            "kind": "event",
            "topic": relay_fluxer_bridge::messaging::clips::TOPIC,
            "value": relay_fluxer_bridge::messaging::clips::level_event(level),
        }));
    }
}

// Threads and forum posts: Relay conversations of kind "thread" under a
// text or forum channel, created and edited with Relay's conversation API.

fn create_thread(
    core: &mut Core,
    parent: Conversation,
    name: String,
    first: Option<FirstMessage>,
) -> Outcome {
    let ConversationKind::Channel(parent_id) = &parent.kind else {
        return Outcome::Now(Response::unsupported("threads in direct messages"));
    };
    let Some(origin) = origin(core, &parent.server_id) else {
        return Outcome::Now(not_connected());
    };
    let request_id = core.request_id();
    let ticket = core.defer();
    let command = Command::Admin {
        origin,
        method: crate::network::AdminMethod::Post,
        path: "/api/conversations".into(),
        body: json!({"name": name, "kind": "thread", "parent_id": parent_id, "member_ids": []}),
        request_id,
    };
    send_waiting(
        core,
        request_id,
        command,
        Waiting::CreateThread {
            ticket,
            parent,
            name,
            first,
        },
    )
}

fn update_thread(
    core: &mut Core,
    thread: Conversation,
    name: Option<String>,
    archived: Option<bool>,
) -> Outcome {
    let ConversationKind::Channel(thread_id) = &thread.kind else {
        return Outcome::Now(unknown_message());
    };
    let Some(origin) = origin(core, &thread.server_id) else {
        return Outcome::Now(not_connected());
    };
    let mut body = Map::new();
    if let Some(name) = name {
        body.insert("name".into(), json!(name));
    }
    if let Some(archived) = archived {
        body.insert("archived".into(), json!(archived));
    }
    let request_id = core.request_id();
    let ticket = core.defer();
    let command = Command::Admin {
        origin,
        method: crate::network::AdminMethod::Patch,
        path: format!("/api/conversations/{thread_id}"),
        body: Value::Object(body),
        request_id,
    };
    send_waiting(
        core,
        request_id,
        command,
        Waiting::UpdateThread { ticket, thread },
    )
}

fn thread_key(thread: &Conversation) -> String {
    match &thread.kind {
        ConversationKind::Channel(id) | ConversationKind::Direct(id) => {
            local::message_key(&thread.server_id, id)
        }
    }
}

/// The person's membership of a thread, for the page.
fn thread_member(core: &mut Core, thread: &Conversation) -> Option<Value> {
    let own = core.server(&thread.server_id)?.user.id.clone();
    let now_ms = core.now_ms();
    let scope = Scope {
        server_id: &thread.server_id,
        own_user_id: &own,
        now_ms,
    };
    let user = scope.user_id(core.ids(), &own);
    let joined = json!(relay_fluxer_bridge::world::iso_from_ms(now_ms));
    with_local(core, |local| {
        local.thread_member(&thread_key(thread), &thread.fluxer_id, &user, &joined)
    })
}

/// Follow or stop following a thread, kept on this PC. The page shows the
/// thread as joined first when it is told so.
fn follow_thread(core: &mut Core, thread: &Conversation, follow: bool) {
    let key = thread_key(thread);
    with_local(core, |local| local.follow(&key, follow));
    store_local(core);
    if !follow {
        return;
    }
    let guild = {
        let Some(own) = core.server(&thread.server_id).map(|s| s.user.id.clone()) else {
            return;
        };
        Scope {
            server_id: &thread.server_id,
            own_user_id: &own,
            now_ms: core.now_ms(),
        }
        .guild_id(core.ids())
    };
    if let Some(mut member) = thread_member(core, thread) {
        member["guild_id"] = json!(guild);
        core.dispatch(relay_fluxer_bridge::Dispatch {
            event: "THREAD_MEMBER_UPDATE",
            data: member,
        });
    }
}

/// The thread as Fluxer shows it, from `info` and the thread's name.
fn thread_value(
    core: &mut Core,
    server_id: &str,
    info: &relay_protocol::ConversationInfo,
    name: Option<&str>,
) -> Option<Value> {
    let mut server = core.server(server_id)?.clone();
    // A new thread is not in the snapshot until Relay's core reads it again.
    match server.channels.iter_mut().find(|c| c.id == info.channel_id) {
        Some(channel) => {
            if let Some(name) = name {
                channel.name = name.to_owned();
            }
        }
        None => server.channels.push(relay_protocol::Channel {
            id: info.channel_id.clone(),
            name: name.unwrap_or_default().to_owned(),
            kind: "text".into(),
            ..Default::default()
        }),
    }
    server
        .conversations
        .retain(|c| c.channel_id != info.channel_id);
    server.conversations.push(info.clone());
    let own = server.user.id.clone();
    let scope = Scope {
        server_id,
        own_user_id: &own,
        now_ms: core.now_ms(),
    };
    threads::thread_json(&scope, core.ids(), &server, info)
}

fn admin_result(core: &mut Core, request_id: u64, data: &Value) {
    let Some(waiting) = take_waiting(request_id) else {
        return;
    };
    match waiting {
        Waiting::CreateThread {
            ticket,
            parent,
            name,
            first,
        } => {
            let Ok(info) = serde_json::from_value::<relay_protocol::ConversationInfo>(data.clone())
            else {
                return core.complete(ticket, failed("Relay's server gave an unreadable answer."));
            };
            let mut value = thread_value(core, &parent.server_id, &info, Some(&name));
            let fluxer_id = channel_snowflake(core, &parent.server_id, &info.channel_id);
            let thread = Conversation {
                server_id: parent.server_id.clone(),
                kind: ConversationKind::Channel(info.channel_id.clone()),
                fluxer_id,
            };
            // Whoever starts a thread is in it.
            follow_thread(core, &thread, true);
            if let (Some(value), Some(member)) = (value.as_mut(), thread_member(core, &thread)) {
                value["member"] = member;
            }
            if let Some(first) = first {
                state(|state| state.pending_firsts.push((thread, first)));
                send_pending_firsts(core, &parent.server_id);
            }
            core.complete(
                ticket,
                match value {
                    Some(value) => Response::ok(value),
                    None => failed("The thread was made, but Relay could not show it yet."),
                },
            );
        }
        Waiting::UpdateThread { ticket, thread } => {
            let info =
                serde_json::from_value::<relay_protocol::ConversationInfo>(data.clone()).ok();
            let ConversationKind::Channel(thread_id) = &thread.kind else {
                return;
            };
            let info = info.or_else(|| {
                core.server(&thread.server_id)
                    .and_then(|s| threads::conversation(s, thread_id).cloned())
            });
            let value = info.and_then(|info| thread_value(core, &thread.server_id, &info, None));
            core.complete(
                ticket,
                match value {
                    Some(value) => Response::ok(value),
                    None => Response::no_content(),
                },
            );
        }
        other => {
            state(|state| state.waiting.insert(request_id, other));
        }
    }
}

/// Sends the first message of new threads whose channel Relay's core now
/// knows (it must, to encrypt for the thread).
fn send_pending_firsts(core: &mut Core, server_id: &str) {
    let known: Vec<String> = core
        .server(server_id)
        .map(|s| s.channels.iter().map(|c| c.id.clone()).collect())
        .unwrap_or_default();
    let ready: Vec<(Conversation, FirstMessage)> = state(|state| {
        let (ready, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut state.pending_firsts)
            .into_iter()
            .partition(|(thread, _)| {
                thread.server_id == server_id
                    && matches!(&thread.kind, ConversationKind::Channel(id) if known.contains(id))
            });
        state.pending_firsts = waiting;
        ready
    });
    for (thread, first) in ready {
        // Files of a forum post were kept in memory (see `upload_bytes`)
        // or came in the request; they are uploaded to the post itself.
        let mut files: Vec<(String, zeroize::Zeroizing<Vec<u8>>)> = state(|state| {
            first
                .uploads
                .iter()
                .filter_map(|operation| state.uploads.remove(operation))
                .filter_map(|upload| Some((upload.filename, upload.held?)))
                .collect()
        });
        files.extend(
            first
                .files
                .into_iter()
                .map(|file| (file.filename, zeroize::Zeroizing::new(file.bytes))),
        );
        // The page learns of the message from MESSAGE_CREATE.
        if files.is_empty() {
            let _ = run(
                core,
                Plan::Send {
                    conversation: thread,
                    content: first.content,
                    mentions: first.mentions,
                    reply_to: None,
                    nonce: first.nonce,
                    uploads: Vec::new(),
                    saved: None,
                },
            );
            continue;
        }
        let ticket = core.defer();
        let client_id = if first.nonce.is_empty() {
            uuid::Uuid::new_v4().to_string()
        } else {
            first.nonce
        };
        saved::send_files(
            core,
            ticket,
            saved::Outgoing {
                conversation: thread,
                content: first.content,
                mentions: first.mentions,
                reply_to: None,
                client_id,
                attachment_ids: Vec::new(),
                files,
            },
        );
    }
}

fn post_data(core: &mut Core, threads: Vec<Conversation>) -> Outcome {
    if threads.is_empty() {
        return Outcome::Now(Response::ok(json!({"threads": {}})));
    }
    let ticket = core.defer();
    let group = state(|state| {
        state.next_group += 1;
        state.next_group
    });
    state(|state| {
        state.post_groups.insert(
            group,
            PostGroup {
                ticket,
                found: Map::new(),
                left: threads.len(),
            },
        )
    });
    for thread in threads {
        let target = target_of(&thread);
        let Some(origin) = origin(core, &thread.server_id) else {
            post_first(core, group, thread.fluxer_id, None);
            continue;
        };
        let request_id = core.request_id();
        send_waiting(
            core,
            request_id,
            Command::HistoryAfter {
                origin,
                target,
                after: 0,
                request_id,
            },
            Waiting::PostFirst {
                group,
                server_id: thread.server_id.clone(),
                thread: thread.fluxer_id,
            },
        );
    }
    Outcome::Later(ticket)
}

fn post_first(core: &mut Core, group: u64, thread: String, first: Option<Value>) {
    let done = state(|state| {
        let entry = state.post_groups.get_mut(&group)?;
        entry.found.insert(thread, json!({"first_message": first}));
        entry.left = entry.left.saturating_sub(1);
        if entry.left > 0 {
            return None;
        }
        state.post_groups.remove(&group)
    });
    if let Some(entry) = done {
        core.complete(entry.ticket, Response::ok(json!({"threads": entry.found})));
    }
}

// relay.invoke: Relay-only controls of the message view.

fn invoke(core: &mut Core, id: u64, method: &str, params: &Value) -> bool {
    if method.starts_with("clips.") {
        clips_call(core, id, method, params);
        return true;
    }
    if method.starts_with("files.") {
        files::call(core, id, method, params);
        return true;
    }
    if method == "messaging.protection" {
        tell_waits(core);
    }
    let answer = match method {
        // How a community protects its messages, for the composer's notice.
        // A direct conversation follows the server it is on, and is answered
        // with that server's guild (null when the page shows none for it).
        "messaging.protection" if params["channel_id"].is_string() => {
            let view = View::of(core);
            let channel = params["channel_id"].as_str().unwrap_or_default();
            routes::conversation(&*core.ids(), &view, channel).and_then(|conversation| {
                let mut value = protection::describe(core, &conversation.server_id)?;
                let guild = core
                    .ids()
                    .existing(relay_fluxer_bridge::ids::Kind::Community, &conversation.server_id);
                value["guild_id"] = json!(guild.map(|id| id.to_string()));
                Some(value)
            })
        }
        "messaging.protection" => server_of_guild(core, params)
            .and_then(|server_id| protection::describe(core, &server_id)),
        // The user agreed to send without end-to-end encryption in a
        // community that is open, for its current protection revision.
        "messaging.allowPlain" => {
            server_of_guild(core, params).and_then(|server_id| protection::allow(core, &server_id))
        }
        // The user takes that agreement back.
        "messaging.keepEncrypted" => server_of_guild(core, params)
            .and_then(|server_id| protection::keep_encrypted(core, &server_id)),
        _ => return false,
    };
    core.deliver(&match answer {
        Some(value) => json!({"kind": "result", "id": id, "ok": true, "value": value}),
        None => json!({
            "kind": "result", "id": id, "ok": false,
            "error": {"code": "UNKNOWN_GUILD", "message": "Relay is not signed in to that server."}
        }),
    });
    true
}

fn server_of_guild(core: &mut Core, params: &Value) -> Option<String> {
    let guild = params["guild_id"].as_str()?;
    relay_fluxer_bridge::Ids::relay_id(
        &*core.ids(),
        relay_fluxer_bridge::ids::Kind::Community,
        guild,
    )
}

// Gateway: the guild hook adds threads and forum posts.

fn guild(core: &mut Core, server_id: &str, guild: &mut Value) {
    let Some(server) = core.server(server_id).cloned() else {
        return;
    };
    let scope = Scope {
        server_id,
        own_user_id: &server.user.id,
        now_ms: core.now_ms(),
    };
    threads::adjust_guild(&scope, core.ids(), &server, guild);
    // Which threads the person follows is kept on this PC.
    let user = scope.user_id(core.ids(), &server.user.id);
    for info in server.conversations.iter().filter(|c| c.kind == "thread") {
        let flake = scope.channel_id(core.ids(), &info.channel_id);
        let Some(thread) = guild["threads"]
            .as_array_mut()
            .and_then(|threads| threads.iter_mut().find(|t| t["id"] == json!(flake)))
        else {
            continue;
        };
        let joined = thread["thread_metadata"]["create_timestamp"].clone();
        let key = local::message_key(server_id, &info.channel_id);
        if let Some(member) =
            with_local(core, |local| local.thread_member(&key, &flake, &user, &joined))
        {
            thread["member"] = member;
        }
    }
    // The newest message the bridge holds per channel, so unread channels
    // show as unread when the page compares it with its read state.
    let Some(channels) = guild.get_mut("channels").and_then(Value::as_array_mut) else {
        return;
    };
    for channel in channels {
        let Some(flake) = channel["id"].as_str().map(str::to_owned) else {
            continue;
        };
        let Some(key) = relay_fluxer_bridge::Ids::relay_id(
            &*core.ids(),
            relay_fluxer_bridge::ids::Kind::Channel,
            &flake,
        ) else {
            continue;
        };
        let Some((_, channel_id)) = key.split_once('/') else {
            continue;
        };
        if let Some(newest) = newest_cached(server_id, &Target::Channel(channel_id.to_owned())) {
            channel["last_message_id"] = json!(message::snowflake(&scope, core.ids(), &newest));
        }
    }
}

fn newest_cached(server_id: &str, target: &Target) -> Option<Message> {
    state(|state| {
        state
            .cache
            .get(&target_key(server_id, target))
            .and_then(|list| list.last().cloned())
    })
}

/// READY's `read_states`, from Relay's read marks. Unread channels of the
/// open community whose newest message is not known yet are read, and the
/// page told with `CHANNEL_UPDATE`.
fn ready(core: &mut Core, ready: &mut Value) {
    saved::ready(core, ready);
    let origin = core.origin().to_owned();
    let active = core.active_server().map(str::to_owned);
    let now = core.now_ms();
    with_local(core, |_| ());
    let (servers, ids) = core.engine().servers_and_ids();
    let (entries, loads) = state(|s| ready_reads(s, servers, ids, &origin, active.as_deref(), now));
    if let Some(list) = ready.get_mut("read_states").and_then(Value::as_array_mut) {
        list.extend(entries);
    } else {
        ready["read_states"] = Value::Array(entries);
    }
    state(|s| schedule_unread(s, loads, std::time::Instant::now()));
}

fn ready_reads(
    s: &State,
    servers: &[Bootstrap],
    ids: &mut relay_fluxer_bridge::ids::IdMap,
    origin: &str,
    active: Option<&str>,
    now_ms: u64,
) -> (Vec<Value>, Vec<(String, String, String)>) {
    let mut entries = Vec::new();
    let mut loads = Vec::new();
    for server in servers {
        let server_id = server.server_id.as_str();
        let lookup = ServerLookup {
            server_id,
            server,
            origin,
        };
        let scope = Scope {
            server_id,
            own_user_id: &server.user.id,
            now_ms,
        };
        for read in &server.read_states {
            let target = match (&read.channel_id, &read.peer_id) {
                (Some(id), _) => Target::Channel(id.clone()),
                (None, Some(peer)) => Target::Direct(peer.clone()),
                (None, None) => continue,
            };
            let known = s.cache.get(&target_key(server_id, &target))
                .map(Vec::as_slice).unwrap_or_default();
            let last = readstate::last_read(read, &server.user.id, known);
            let conversation_id = match &target {
                Target::Channel(id) | Target::Direct(id) => id,
            };
            let pins_key = local::message_key(server_id, conversation_id);
            let pins_seen = s.local.as_ref().and_then(|local| local.pins_seen.get(&pins_key).copied());
            if let Some(entry) = readstate::read_state_json(
                &scope,
                ids,
                &lookup,
                read,
                last,
                known.last(),
                pins_seen,
            ) {
                entries.push(entry);
            }
        }
        if active == Some(server_id) {
            loads.extend(unread_unknown(s, server));
        }
    }
    (entries, loads)
}

/// Channels with unread messages of which none is known here yet. The page
/// shows a channel as unread only once it knows the newest message.
fn unread_unknown(s: &State, server: &Bootstrap) -> Vec<(String, String, String)> {
    server
        .read_states
        .iter()
        .filter(|read| read.unread_count > 0)
        .filter_map(|read| read.channel_id.clone())
        .filter(|id| {
            s.cache
                .get(&target_key(&server.server_id, &Target::Channel(id.clone())))
                .is_none_or(Vec::is_empty)
        })
        .map(|id| (server.server_id.clone(), server.user.id.clone(), id))
        .collect()
}

#[test]
fn a_community_that_connects_later_has_its_unread_channels_read_too() {
    let mut s = State::default();
    let mut server = Bootstrap::default();
    server.server_id = "late".into();
    server.user.id = "alice".into();
    for (id, unread_count) in [("new", 2), ("read", 0), ("known", 1)] {
        server.read_states.push(relay_protocol::ReadState {
            channel_id: Some(id.into()),
            unread_count,
            ..Default::default()
        });
    }
    s.cache.insert(
        target_key("late", &Target::Channel("known".into())),
        vec![Message::default()],
    );
    assert_eq!(
        unread_unknown(&s, &server),
        [("late".to_owned(), "alice".to_owned(), "new".to_owned())]
    );
}

#[test]
fn ready_reads_many_channels_without_fetching_inactive_history() {
    use std::time::Instant;
    let dir = tempfile::tempdir().unwrap();
    let mut ids = relay_fluxer_bridge::ids::IdMap::open(dir.path()).unwrap();
    let mut s = State::default();
    let mut home = Bootstrap::default();
    home.server_id = "home".into();
    home.user.id = "alice".into();
    for i in 0..500 {
        let id = i.to_string();
        home.channels.push(relay_protocol::Channel { id: id.clone(), ..Default::default() });
        home.read_states.push(relay_protocol::ReadState {
            channel_id: Some(id.clone()), unread_count: 1, last_read_sequence: 1, ..Default::default()
        });
        if i % 2 == 0 {
            s.cache.insert(format!("home/c:{id}"), (1..=40).map(|sequence| Message {
                id: format!("{i}-{sequence}"), sequence, content: "x".repeat(256), ..Default::default()
            }).collect());
        }
    }
    let mut away = home.clone();
    away.server_id = "away".into();
    let servers = vec![home, away];
    let start = Instant::now();
    let (entries, loads) = ready_reads(&s, &servers, &mut ids, "http://localhost", Some("home"), 1800000000000);
    let elapsed = start.elapsed();
    assert_eq!(entries.len(), 1000);
    assert!(entries[0]["last_message_id"].is_string());
    assert_eq!(entries[1]["last_message_id"], "1");
    assert_eq!(loads.len(), 250);
    assert!(loads.iter().all(|(server, user, _)| server == "home" && user == "alice"));
    let copied_bytes: usize = s.cache.values().flatten().map(|m| m.content.len()).sum();
    eprintln!("READY 1000 channels, 10000 messages: {elapsed:?}, {copied_bytes} message body bytes no longer cloned, {} delayed reads", loads.len());
}

fn schedule_unread(s: &mut State, loads: Vec<(String, String, String)>, now: std::time::Instant) {
    s.unread_queue = loads.into();
    s.unread_due = Some(now + std::time::Duration::from_millis(350));
}

fn next_unread(s: &mut State, now: std::time::Instant) -> Option<(String, String, String)> {
    if s.unread_queue.is_empty() || s.unread_due.is_some_and(|due| now < due) {
        return None;
    }
    s.unread_due = Some(now + std::time::Duration::from_millis(100));
    s.unread_queue.pop_front()
}

#[test]
fn foreground_history_gets_a_head_start_and_background_reads_are_spaced() {
    let now = std::time::Instant::now();
    let mut s = State::default();
    let at = |ms| now + std::time::Duration::from_millis(ms);
    let channels = ["one", "two", "three"].into_iter()
        .map(|id| ("server".to_owned(), "user".to_owned(), id.to_owned())).collect();
    schedule_unread(&mut s, channels, now);
    assert!(next_unread(&mut s, at(349)).is_none());
    assert_eq!(next_unread(&mut s, at(350)).unwrap().2, "one");
    assert!(next_unread(&mut s, at(449)).is_none());
    assert_eq!(next_unread(&mut s, at(450)).unwrap().2, "two");
    // A replacement READY must discard pending reads from the old account.
    let replacement = ("server".to_owned(), "other".to_owned(), "four".to_owned());
    schedule_unread(&mut s, vec![replacement.clone()], at(500));
    assert!(next_unread(&mut s, at(550)).is_none());
    assert_eq!(next_unread(&mut s, at(850)), Some(replacement));
    assert!(next_unread(&mut s, at(950)).is_none());
}

fn load_next_unread(core: &mut Core) {
    if let Some((server_id, user, channel_id)) = state(|s| next_unread(s, std::time::Instant::now())) {
        if core.active_server() != Some(server_id.as_str())
            || !core.server(&server_id).is_some_and(|server| {
                server.user.id == user && server.channels.iter().any(|c| c.id == channel_id)
            }) {
            return;
        }
        if newest_cached(&server_id, &Target::Channel(channel_id.clone())).is_some() {
            channel_newest_changed(core, &server_id, &channel_id);
            return;
        }
        let request_id = core.request_id();
        send_waiting(
            core,
            request_id,
            Command::History {
                target: Target::Channel(channel_id.clone()),
                before: None,
                request_id,
            },
            Waiting::Newest {
                server_id,
                user_id: user,
                channel_id,
            },
        );
    }
}

/// Tells the page a channel's newest message, after it was read.
fn channel_newest_changed(core: &mut Core, server_id: &str, channel_id: &str) {
    let Some(server) = core.server(server_id).cloned() else {
        return;
    };
    let Some(channel) = server.channels.iter().find(|c| c.id == channel_id) else {
        return;
    };
    let Some(newest) = newest_cached(server_id, &Target::Channel(channel_id.to_owned())) else {
        return;
    };
    let scope = Scope {
        server_id,
        own_user_id: &server.user.id,
        now_ms: core.now_ms(),
    };
    let mut value = if people::channels::is_group(&server, channel_id) {
        // The page adds this to the group it has. It has none for the room of
        // a private call, which is part of a direct conversation.
        if world::in_call_room(&server, channel) {
            return;
        }
        json!({
            "id": Ids::snowflake(core.ids(), Kind::GroupDm, channel_id, scope.now_ms),
            "type": people::channels::GROUP_DM,
        })
    } else {
        let Some(mut value) = world::channel(&scope, core.ids(), channel) else {
            return;
        };
        if let Some(kind) = threads::channel_type(&server, channel_id) {
            value["type"] = json!(kind);
        }
        value
    };
    value["last_message_id"] = json!(message::snowflake(&scope, core.ids(), &newest));
    let channel_flake = value["id"].clone();
    core.dispatch(relay_fluxer_bridge::Dispatch {
        event: "CHANNEL_UPDATE",
        data: value,
    });
    // Where reading stopped, now that the page can know that message. A
    // community that connected after READY gets its marks only here.
    let Some(read) = server
        .read_states
        .iter()
        .find(|r| r.channel_id.as_deref() == Some(channel_id))
    else {
        return;
    };
    let known: Vec<Message> = state(|state| {
        state
            .cache
            .get(&target_key(
                server_id,
                &Target::Channel(channel_id.to_owned()),
            ))
            .cloned()
            .unwrap_or_default()
    });
    let last = readstate::last_read(read, scope.own_user_id, &known);
    if let Some(message_id) = readstate::read_mark(&scope, core.ids(), read, last, None) {
        core.dispatch(relay_fluxer_bridge::Dispatch {
            event: "MESSAGE_ACK",
            data: json!({
                "channel_id": channel_flake,
                "message_id": message_id,
                "mention_count": read.mention_count,
                "manual": false,
                "version": read.last_read_sequence,
            }),
        });
    }
}

// Updates from Relay's core

fn on_update(core: &mut Core, update: &Update) {
    match update {
        Update::MessageProtections {
            origin,
            protections,
        } => state(|state| {
            for (id, protection) in protections {
                state.protections.insert(
                    format!("{}/{id}", origin.server_id),
                    match protection {
                        crate::e2ee::MessageProtection::Protected => Protection::Protected,
                        crate::e2ee::MessageProtection::Recovered => Protection::Recovered,
                        crate::e2ee::MessageProtection::Legacy => Protection::Legacy,
                        crate::e2ee::MessageProtection::Unavailable(why) => {
                            Protection::Unavailable(why.clone())
                        }
                    },
                );
            }
        }),
        Update::History {
            page, request_id, ..
        }
        | Update::UnreadHistory {
            page, request_id, ..
        } => history_arrived(core, *request_id, &page.messages, page.next_before.is_none()),
        Update::SentRich {
            origin,
            target,
            client_id,
        } => {
            clip_sent(core, Some(client_id), None, None);
            sent(core, &origin.server_id, target, client_id)
        }
        Update::SendWaiting {
            target,
            origin,
            wait,
        } => send_waiting_for(core, &origin.server_id, target, *wait),
        Update::SendFailed {
            target,
            origin,
            error,
        } => {
            clip_sent(core, None, Some(target), Some(error));
            // The network's fault, not the message's: it is sent again.
            let again = crate::network::is_connection_error(error).then_some(3_000);
            if again.is_none() {
                log_line!("messages", "a message was not sent: {error}");
            }
            send_failed(
                core,
                origin.as_ref(),
                target,
                Response::error(400, "RELAY_SEND_FAILED", error),
                again,
            )
        }
        Update::ConnectionState {
            url,
            status: crate::network::ConnectionStatus::Connected,
        } => {
            if let Some(server_id) = server_by_url(core, url) {
                let now = core.now_ms();
                state(|state| state.outbox.hurry(&server_id, now));
            }
        }
        Update::SendRateLimited {
            target,
            origin,
            error,
            retry_after_ms,
            ..
        } => {
            clip_sent(core, None, Some(target), Some(error));
            let mut response = Response::error(429, "RATE_LIMITED", error);
            response.body["retry_after"] = json!(*retry_after_ms as f64 / 1000.0);
            send_failed(core, origin.as_ref(), target, response, None)
        }
        Update::Edited(message_id) => edited(core, message_id),
        // Other files wait until this one is through, so all get more time.
        Update::UploadProgress { .. } => {
            let mut tickets = saved::sending();
            tickets.extend(state(|state| {
                state.uploads.values().filter_map(|upload| upload.ticket).collect::<Vec<_>>()
            }));
            for ticket in tickets {
                wait_for_file(core, ticket);
            }
        }
        Update::AttachmentProgress { request_id } => {
            let ticket = state(|state| match state.waiting.get(request_id) {
                Some(Waiting::Media { ticket, .. }) => Some(*ticket),
                _ => None,
            });
            let ticket = ticket
                .or_else(|| saved::saving(*request_id))
                .or_else(|| forward::fetching(*request_id));
            if let Some(ticket) = ticket {
                wait_for_file(core, ticket);
            }
        }
        Update::AttachmentBytes {
            request_id, result, ..
        } => {
            let bytes = result
                .as_ref()
                .map(|b| b.as_slice())
                .map_err(String::as_str);
            if !saved::bytes_arrived(core, *request_id, bytes)
                && !forward::bytes_arrived(core, *request_id, bytes)
            {
                media_arrived(core, *request_id, result)
            }
        }
        Update::LinkPreview { url, link, result } => preview_arrived(core, url, link, result),
        Update::GifPage { request_id, result } => gifs_arrived(core, *request_id, result),
        Update::GifBytes { request_id, result } => gif_arrived(core, *request_id, result),
        Update::UploadFinished {
            operation_id,
            attachment,
            ..
        } => {
            let result = Ok(attachment.id.clone());
            if !clip_uploaded(core, operation_id, &result)
                && !saved::uploaded(core, operation_id, &result)
            {
                upload_done(core, operation_id, result)
            }
        }
        Update::UploadFailed {
            operation_id,
            error,
            ..
        } => {
            let result = Err(error.clone());
            if !clip_uploaded(core, operation_id, &result)
                && !saved::uploaded(core, operation_id, &result)
            {
                upload_done(core, operation_id, result)
            }
        }
        Update::EditFailed { message_id, error } => {
            if let Some((ticket, _)) = state(|state| state.edits.remove(message_id)) {
                core.complete(ticket, Response::error(400, "RELAY_EDIT_FAILED", error));
            }
        }
        Update::EditRateLimited {
            message_id,
            error,
            retry_after_ms,
            ..
        } => {
            if let Some((ticket, _)) = state(|state| state.edits.remove(message_id)) {
                let mut response = Response::error(429, "RATE_LIMITED", error);
                response.body["retry_after"] = json!(*retry_after_ms as f64 / 1000.0);
                core.complete(ticket, response);
            }
        }
        Update::ReactionFinished {
            request_id, error, ..
        } => {
            if let Some(Waiting::React { group }) = take_waiting(*request_id) {
                react_finished(core, group, error.clone());
            }
        }
        Update::ReactionSnapshot {
            url,
            target,
            message_id,
            rows,
            ..
        } => {
            if let Some(server_id) = server_by_url(core, url) {
                reactions_changed(core, &server_id, target, message_id, rows);
            }
        }
        Update::Changes { origin, changes } => {
            if !changes.is_empty() { state(|s| s.warm = None); }
            for change in changes {
                changed(core, &origin.server_id, change);
            }
        }
        Update::Typing { url, target, state } => {
            if let Some(server_id) = server_by_url(core, url) {
                typing(core, &server_id, target, &state.users);
            }
        }
        Update::PinsLoaded {
            url,
            target,
            pins,
            request_id,
        } => pins_loaded(core, url, target, pins, *request_id),
        Update::PinsChanged { url, channel_id } => {
            if let Some(server_id) = server_by_url(core, url) {
                let target = Target::Channel(channel_id.clone());
                let guild = guild_of(core, &server_id, &target);
                if let Some(channel) = conversation_channel(core, &server_id, &target) {
                    core.dispatch(events::pins_changed(&channel, guild.as_deref(), None));
                }
            }
        }
        Update::AdminResult { request_id, data } => admin_result(core, *request_id, data),
        Update::Preloaded { origin, target, page } => {
            kept::arrived(core, origin, target, page.as_ref())
        }
        Update::Bootstrap(bootstrap) | Update::CommunityBootstrap { bootstrap, .. } => {
            kept::seen(core, bootstrap);
            protection::sync(core, &bootstrap.server_id);
            send_pending_firsts(core, &bootstrap.server_id)
        }
        Update::Messages { target, messages } => {
            if let Some(server_id) = core.active_server().map(str::to_owned) {
                let had_cache = state(|s| {
                    s.cache
                        .get(&target_key(&server_id, target))
                        .is_some_and(|list| !list.is_empty())
                });
                messages_refreshed(core, &server_id, target, messages, had_cache);
            }
        }
        Update::Connected { bootstrap, .. } => {
            prefetch(core, bootstrap);
            kept::connected(core, &bootstrap.server_id);
            send_pending_firsts(core, &bootstrap.server_id);
            // READY asked only for the community that was open then.
            state(|s| {
                let loads = unread_unknown(s, bootstrap);
                if !loads.is_empty() {
                    schedule_unread(s, loads, std::time::Instant::now());
                }
            });
        }
        Update::Disconnected => state(|s| s.warm = None),
        Update::MentionInbox {
            request_id,
            messages,
            remaining,
            ..
        } => mentions_arrived(core, *request_id, messages, remaining),
        Update::CommunitySearch {
            request_id,
            messages,
            remaining,
            errors,
            ..
        } => search_arrived(core, *request_id, messages, remaining, errors),
        Update::RequestFailed { request_id, error } => {
            state(|s| {
                if s.warm.as_ref().is_some_and(|w| w.request == *request_id) { s.warm = None; }
            });
            if saved::bytes_arrived(core, *request_id, Err(error))
                || forward::bytes_arrived(core, *request_id, Err(error))
            {
                return;
            }
            let Some(waiting) = take_waiting(*request_id) else {
                return;
            };
            match waiting {
                Waiting::History { ticket, .. }
                | Waiting::GetMessage { ticket, .. }
                | Waiting::Pins { ticket, .. }
                | Waiting::Pin { ticket, .. }
                | Waiting::Search { ticket, .. } => core.complete(ticket, failed(error)),
                Waiting::React { group } => react_finished(core, group, Some(error.clone())),
                Waiting::SendLookup { .. } => {}
                Waiting::Media { ticket, .. } => core.complete_bytes(ticket, media_failed(404)),
                Waiting::Mentions { ticket, .. }
                | Waiting::CreateThread { ticket, .. }
                | Waiting::UpdateThread { ticket, .. } => core.complete(ticket, failed(error)),
                Waiting::PostFirst { group, thread, .. } => post_first(core, group, thread, None),
                Waiting::Newest { .. } => {}
                Waiting::SavedLoad { group, .. } => saved_loaded(core, group),
                Waiting::Gif { id, .. } => {
                    state(|state| state.gif_reads = state.gif_reads.saturating_sub(1));
                    gif_done(core, &id, media_failed(404));
                    pump_gifs(core);
                }
                Waiting::Gifs { ticket, query } => {
                    core.complete(ticket, inbox::gifs_response(core.origin(), &query, &[]))
                }
                Waiting::Size {
                    server_id,
                    attachment,
                    tries,
                } => size_arrived(core, &server_id, attachment, tries, &Err(error.clone())),
            }
        }
        _ => {}
    }
}

fn take_waiting(request_id: u64) -> Option<Waiting> {
    state(|state| state.waiting.remove(&request_id))
}

/// The Fluxer channel id of a conversation, for channels and direct messages.
fn conversation_channel(core: &mut Core, server_id: &str, target: &Target) -> Option<String> {
    let server = core.server(server_id)?.clone();
    let origin = core.origin().to_owned();
    let lookup = ServerLookup {
        server_id,
        server: &server,
        origin: &origin,
    };
    let scope = Scope {
        server_id,
        own_user_id: &server.user.id,
        now_ms: core.now_ms(),
    };
    let (channel, peer) = match target {
        Target::Channel(id) => (Some(id.as_str()), None),
        Target::Direct(peer) => (None, Some(peer.as_str())),
    };
    message::fluxer_channel(&scope, core.ids(), &lookup, channel, peer)
}

fn channel_snowflake(core: &mut Core, server_id: &str, channel_id: &str) -> String {
    let own = own_user_id(core, server_id);
    Scope {
        server_id,
        own_user_id: &own,
        now_ms: core.now_ms(),
    }
    .channel_id(core.ids(), channel_id)
}

/// The page around a message, from `list` with the oldest first. The window
/// takes a page with fewer than half its `limit` in newer messages for the
/// end of the conversation, so the newer half is never the short one.
fn around(list: Vec<Message>, id: &str, limit: usize) -> Vec<Message> {
    let middle = list.iter().position(|m| m.id == id).unwrap_or(0);
    let older = limit.saturating_sub(1 + limit / 2);
    list.into_iter().skip(middle.saturating_sub(older)).take(limit).collect()
}

/// The page's answer for `list`, which is in sequence order.
fn page_answer(core: &mut Core, server_id: &str, own: &str, list: &[Message]) -> Response {
    for message in list {
        told(server_id, &message.id);
    }
    let guild = list
        .first()
        .and_then(|m| guild_of(core, server_id, &message_target(m, own)));
    // The client wants the newest message first.
    let values: Vec<Value> = to_json(core, server_id, list)
        .into_iter()
        .rev()
        .map(|v| with_guild(v, guild.as_deref()))
        .collect();
    Response::ok(Value::Array(values))
}

/// `whole`: nothing comes before `messages`.
fn history_arrived(core: &mut Core, request_id: u64, messages: &[Message], whole: bool) {
    if state(|s| {
        let Some(warm) = s.warm.as_mut().filter(|w| w.request == request_id) else { return false };
        if messages.iter().all(|m| message_target(m, &warm.owner.user_id) == warm.target) {
            warm.messages = Some(messages.to_vec());
            warm.whole = whole;
        } else {
            s.warm = None;
        }
        true
    }) { return; }
    if forward::history_arrived(core, request_id, messages) {
        return;
    }
    let Some(waiting) = take_waiting(request_id) else {
        return;
    };
    match waiting {
        Waiting::Newest {
            server_id,
            user_id,
            channel_id,
        } => {
            // Access or identity can change while a background request is in flight.
            if !core.server(&server_id).is_some_and(|server| {
                server.user.id == user_id && server.channels.iter().any(|c| c.id == channel_id)
            }) {
                return;
            }
            remember_newest(&server_id, &user_id, &Target::Channel(channel_id.clone()), messages, whole);
            channel_newest_changed(core, &server_id, &channel_id);
        }
        Waiting::PostFirst {
            group,
            server_id,
            thread,
        } => {
            let own = own_user_id(core, &server_id);
            remember(&server_id, &own, messages);
            let first = messages.iter().min_by_key(|m| m.sequence).cloned();
            let value = first.and_then(|m| {
                let guild = guild_of(core, &server_id, &message_target(&m, &own));
                to_json(core, &server_id, &[m])
                    .pop()
                    .map(|v| with_guild(v, guild.as_deref()))
            });
            post_first(core, group, thread, value);
        }
        Waiting::SavedLoad { group, server_id } => {
            let own = own_user_id(core, &server_id);
            remember(&server_id, &own, messages);
            saved_loaded(core, group);
        }
        Waiting::History {
            ticket,
            warm_scope,
            server_id,
            page,
            kept_as,
            limit,
        } => {
            if let Some((owner, target)) = warm_scope {
                if origin(core, &server_id).as_ref() != Some(&owner)
                    || !core.server(&server_id).is_some_and(|b| allowed_chat(b, &owner, &target))
                    || messages.iter().any(|m| message_target(m, &owner.user_id) != target)
                {
                    core.complete(ticket, not_connected());
                    return;
                }
            }
            let own = own_user_id(core, &server_id);
            match kept_as.filter(|_| page == Page::Newest) {
                Some(target) => remember_newest(&server_id, &own, &target, messages, whole),
                None => {
                    remember(&server_id, &own, messages);
                }
            }
            let mut list: Vec<Message> = messages.to_vec();
            list.sort_by_key(|m| m.sequence);
            let limit = limit as usize;
            let list: Vec<Message> = match &page {
                // The newest `limit` before the mark.
                Page::Newest | Page::Before(_) => {
                    list.iter().rev().take(limit).rev().cloned().collect()
                }
                Page::After(_) | Page::Oldest => list.into_iter().take(limit).collect(),
                Page::Around(id) => around(list, id, limit),
            };
            let answer = page_answer(core, &server_id, &own, &list);
            core.complete(ticket, answer);
        }
        Waiting::GetMessage {
            ticket,
            server_id,
            message_id,
        } => {
            let own = own_user_id(core, &server_id);
            remember(&server_id, &own, messages);
            let Some(found) = messages.iter().find(|m| m.id == message_id) else {
                return core.complete(ticket, unknown_message());
            };
            let guild = guild_of(core, &server_id, &message_target(found, &own));
            let value = to_json(core, &server_id, std::slice::from_ref(found)).pop();
            core.complete(
                ticket,
                match value {
                    Some(value) => Response::ok(with_guild(value, guild.as_deref())),
                    None => unknown_message(),
                },
            );
        }
        Waiting::SendLookup { server_id } => {
            let own = own_user_id(core, &server_id);
            remember(&server_id, &own, messages);
            for message in messages {
                if let Some(client_id) = message.client_id.as_deref() {
                    complete_send(core, &server_id, client_id, message);
                }
            }
        }
        other => {
            // Not a history request: put it back.
            state(|state| state.waiting.insert(request_id, other));
        }
    }
}

fn complete_send(core: &mut Core, server_id: &str, client_id: &str, message: &Message) {
    let Some((ticket, target)) = state(|state| state.outbox.take(server_id, client_id)) else {
        return;
    };
    let guild = guild_of(core, server_id, &target);
    let news = told(server_id, &message.id);
    let Some(ticket) = ticket else {
        // From before a restart: the page did not ask, so it hears of it like
        // of anybody's message.
        if news {
            if let Some(value) = to_json(core, server_id, std::slice::from_ref(message)).pop() {
                core.dispatch(events::message_event("MESSAGE_CREATE", value, guild.as_deref()));
            }
        }
        return;
    };
    match to_json(core, server_id, std::slice::from_ref(message)).pop() {
        Some(value) => core.complete(
            ticket,
            Response::ok(with_guild(value, guild.as_deref())),
        ),
        None => core.complete(
            ticket,
            failed("The message was sent but cannot be shown."),
        ),
    }
}

fn sent(core: &mut Core, server_id: &str, target: &Target, client_id: &str) {
    // A message went out: the conversation no longer waits.
    if state(|state| state.waited.remove(&target_key(server_id, target))).is_some() {
        if let Some(channel) = conversation_channel(core, server_id, target) {
            core.deliver(&json!({
                "kind": "event",
                "topic": relay_fluxer_bridge::messaging::waits::TOPIC,
                "value": {"channel_id": channel},
            }));
        }
    }
    let now = core.now_ms();
    if !state(|state| state.outbox.delivered(server_id, client_id, now)) {
        return;
    }
    // Usually the change stream already brought the message. When it did
    // not, read the newest page to find it by its client id.
    let request_id = core.request_id();
    let command = Command::History {
        target: target.clone(),
        before: None,
        request_id,
    };
    if core.on_server(server_id, command).is_ok() {
        state(|state| {
            state.waiting.insert(
                request_id,
                Waiting::SendLookup {
                    server_id: server_id.to_owned(),
                },
            )
        });
    }
}

/// Relay held a send back until encryption is ready: the conversation gets a
/// `messaging.sendWait` event for its notice. What others finish by
/// themselves is waited for; otherwise the page's send is answered as failed
/// with the reason (it can be sent again).
fn send_waiting_for(
    core: &mut Core,
    server_id: &str,
    target: &Target,
    wait: crate::network::SendWait,
) {
    use crate::network::SendWait;
    use relay_fluxer_bridge::messaging::waits::Wait;
    let wait = match wait {
        SendWait::DeviceApproval => Wait::DeviceApproval,
        SendWait::KeyRotation => Wait::KeyRotation,
        SendWait::KeyUpdates => Wait::KeyUpdates,
        SendWait::PeerUnavailable => Wait::PeerUnavailable,
        SendWait::KeyChangeReview => Wait::KeyChangeReview,
    };
    let peer = match target {
        Target::Direct(peer) => core
            .server(server_id)
            .and_then(|s| s.members.iter().find(|m| m.id == *peer))
            .map(|m| m.username.clone()),
        _ => None,
    };
    let (headline, _) = wait.text(peer.as_deref());
    clip_sent(core, None, Some(target), Some(&headline));
    let origin = origin(core, server_id);
    if wait.passes() {
        // The page's request waits as long as the message does.
        if let Some(ticket) = state(|state| state.outbox.wait_for_keys(server_id, target)) {
            let until = core.now_ms() + outbox::PATIENT_MS + 60_000;
            core.engine().extend(ticket, until);
        }
    }
    let earlier: Vec<String> = state(|state| {
        let texts = state.outbox.from_before(server_id, target);
        texts.into_iter().map(shortened).collect()
    });
    send_failed(
        core,
        origin.as_ref(),
        target,
        wait.response(peer.as_deref()),
        // The page cannot send a message from before a restart again.
        (wait.passes() || !earlier.is_empty()).then_some(3_000),
    );
    if let Some(channel) = conversation_channel(core, server_id, target) {
        // Every new try finds the same wait: one notice is enough.
        let mut event = wait.event(&channel, peer.as_deref());
        if !earlier.is_empty() {
            // The page does not show these messages until they are sent.
            let next = event["value"]["next"].as_str().unwrap_or_default();
            let texts = earlier.join(", ");
            event["value"]["next"] =
                json!(format!("{next} Waiting since before Relay restarted: {texts}"));
        }
        let told = state(|state| {
            state
                .waited
                .insert(target_key(server_id, target), event.clone())
                .is_some_and(|before| before == event)
        });
        if !told {
            core.deliver(&event);
        }
    }
}

/// A message's text for a notice of one or two lines.
fn shortened(text: &str) -> String {
    const MOST: usize = 80;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(MOST) {
        Some((end, _)) => format!("“{}…”", &text[..end]),
        None if text.is_empty() => "a file".into(),
        None => format!("“{text}”"),
    }
}

/// The page opened a conversation. After a start it may have missed why
/// messages wait there: it listens only from now on.
fn tell_waits(core: &mut Core) {
    let events = state(|state| {
        state.listening = true;
        let mut events: Vec<Value> = state.waited.values().cloned().collect();
        events.append(&mut state.not_sent);
        events
    });
    for event in events {
        core.deliver(&event);
    }
}

/// Answers the page's request with why its message was not sent. For a
/// message from before a restart there is no request: the conversation gets
/// a notice with the text, which is nowhere else any more.
fn refuse(core: &mut Core, refused: outbox::Refused) {
    let outbox::Refused { ticket, draft, answer } = refused;
    if let Some(ticket) = ticket {
        return core.complete(ticket, answer);
    }
    let why = answer.body["message"].as_str().unwrap_or_default().to_owned();
    // The server took it just before Relay closed.
    if ["already sent and subsequently deleted", "outside the retained retry window"]
        .iter()
        .any(|sent| why.contains(sent))
    {
        return;
    }
    log_line!("messages", "a message from before the restart was not sent: {why}");
    let Some(channel) = conversation_channel(core, &draft.server_id, &draft.target) else {
        return;
    };
    let text = if draft.content.is_empty() { "(a file)" } else { &draft.content };
    let event = json!({
        "kind": "event",
        "topic": relay_fluxer_bridge::messaging::waits::TOPIC,
        "value": {
            "channel_id": channel,
            "wait": "not_sent",
            "headline": "A message from before Relay restarted was not sent.",
            "next": format!("{why} You wrote: {text}"),
        },
    });
    if state(|state| state.listening) {
        core.deliver(&event);
    } else {
        state(|state| state.not_sent.push(event));
    }
}

/// A community was removed from this PC, with what still waited for it.
pub(super) fn forget_waiting(core: &mut Core, url: &str, server_id: Option<&str>) {
    let gone = state(|state| {
        state.outbox.forget(
            |draft| {
                server_id == Some(draft.server_id.as_str())
                    || draft.origin.as_ref().is_some_and(|origin| origin.url == url)
            },
            &not_connected(),
        )
    });
    for refused in gone {
        if let Some(ticket) = refused.ticket {
            core.complete(ticket, refused.answer);
        }
    }
    store_outbox(core);
}

fn send_failed(
    core: &mut Core,
    origin: Option<&CommandOrigin>,
    target: &Target,
    response: Response,
    again_ms: Option<u64>,
) {
    let server_id = origin
        .map(|origin| origin.server_id.clone())
        .or_else(|| core.active_server().map(str::to_owned))
        .unwrap_or_default();
    let now = core.now_ms();
    if let Some(refused) = state(|state| {
        state
            .outbox
            .failed(&server_id, target, response, again_ms, now)
    }) {
        refuse(core, refused);
    }
}

/// Sends a message as soon as its server can take it. The page's request is
/// answered when the server has it.
/// Whether nobody but the people in this conversation can read it.
pub(super) fn is_private(core: &mut Core, channel: &str) -> bool {
    let view = View::of(core);
    let Some(here) = routes::conversation(core.ids(), &view, channel) else {
        return false;
    };
    view.bootstrap(&here.server_id).is_some_and(|server| {
        server.protection.level == relay_protocol::ProtectionLevel::Protected
            && server.capabilities.iter().any(|c| c == "e2ee_mls_v1")
    })
}

/// Sends a text another part of the window wrote; `ticket` is answered like
/// any sent message.
pub(super) fn send_text(core: &mut Core, ticket: Ticket, channel: &str, content: String) {
    let view = View::of(core);
    let Some(here) = routes::conversation(core.ids(), &view, channel) else {
        return core.complete(ticket, unknown_message());
    };
    let Some(origin) = origin(core, &here.server_id) else {
        return core.complete(ticket, not_connected());
    };
    let private = !protection::sends_plain(core, &origin.server_id);
    queue_send(
        core,
        outbox::Draft {
            private,
            server_id: origin.server_id.clone(),
            origin: Some(origin),
            target: target_of(&here),
            content,
            attachment_ids: Vec::new(),
            client_id: uuid::Uuid::new_v4().to_string(),
            reply_to_id: None,
            mentions: Vec::new(),
        },
        ticket,
    );
}

fn queue_send(core: &mut Core, draft: outbox::Draft, ticket: Ticket) {
    let now = core.now_ms();
    // It may wait for the server; the page's request waits with it.
    core.engine()
        .extend(ticket, now + outbox::LIMIT_MS + 60_000);
    state(|state| state.outbox.push(draft, ticket, now));
    send_outbox(core);
}

/// Sends what is due and answers what waited too long.
fn send_outbox(core: &mut Core) {
    let now = core.now_ms();
    let folder = core.data_dir().to_owned();
    for refused in state(|state| {
        state.outbox.open(&folder, now);
        state.outbox.expired(now)
    }) {
        refuse(core, refused);
    }
    // Agreeing to send unencrypted is about what one writes from then on.
    for server_id in state(|state| state.outbox.private_from_before()) {
        if protection::sends_plain(core, &server_id) {
            let answer = failed("Messages here are no longer encrypted, and this one was written while they were.");
            for refused in state(|state| state.outbox.withdraw_private(&server_id, &answer)) {
                refuse(core, refused);
            }
        }
    }
    let in_call = super::voice::call_server();
    let due = state(|state| {
        state.outbox.due(now, |server_id| {
            let away = core
                .server_url(server_id)
                .is_none_or(|url| core.keeper().problem(url).is_some());
            // Sending in another community than the one in use switches to
            // it, which would end a call.
            let free = core.active_server() == Some(server_id)
                || in_call.as_deref().is_none_or(|call| call == server_id);
            let origin = origin(core, server_id).filter(|_| !away && free)?;
            let in_use = core.active_server() == Some(server_id);
            Some(outbox::Open { origin, in_use })
        })
    });
    for (origin, target, command) in due {
        if let Err(response) = core.on_server(&origin.server_id, command) {
            // Busy, or switching to another community.
            send_failed(core, Some(&origin), &target, response, Some(500));
        }
    }
    store_outbox(core);
}

/// Writes down what waits. A server that has not answered in this run is
/// known by the login saved for it.
fn store_outbox(core: &Core) {
    let now = core.now_ms();
    state(|state| {
        state.outbox.store(now, |server_id| {
            let url = core.server_url(server_id)?;
            let login = crate::credential_vault::load(url).ok().flatten()?;
            let here = login.server_id.as_deref().is_none_or(|id| id == server_id);
            here.then(|| CommandOrigin {
                url: url.to_owned(),
                server_id: server_id.to_owned(),
                user_id: login.session.user.id.clone(),
            })
        })
    });
}

fn edited(core: &mut Core, message_id: &str) {
    let Some((ticket, server_and_text)) = state(|state| state.edits.remove(message_id)) else {
        return;
    };
    let (server_id, content) = server_and_text
        .split_once('\n')
        .map(|(s, c)| (s.to_owned(), c.to_owned()))
        .unwrap_or_default();
    let own = own_user_id(core, &server_id);
    let found = state(|state| {
        state
            .cache
            .iter()
            .filter(|(key, _)| key.starts_with(&format!("{server_id}/")))
            .find_map(|(_, list)| list.iter().find(|m| m.id == message_id).cloned())
    });
    let Some(mut message) = found else {
        return core.complete(ticket, Response::no_content());
    };
    message.content = content;
    message.edited_at = Some(iso_from_ms(core.now_ms()));
    remember(&server_id, &own, std::slice::from_ref(&message));
    let guild = guild_of(core, &server_id, &message_target(&message, &own));
    let response = match to_json(core, &server_id, std::slice::from_ref(&message)).pop() {
        Some(value) => Response::ok(with_guild(value, guild.as_deref())),
        None => Response::no_content(),
    };
    core.complete(ticket, response);
}

/// `had_cache`: the page may have this conversation open already.
fn messages_refreshed(
    core: &mut Core,
    server_id: &str,
    target: &Target,
    messages: &[Message],
    had_cache: bool,
) {
    let own = own_user_id(core, server_id);
    let previous = remember(server_id, &own, messages);
    let guild = guild_of(core, server_id, target);
    for (message, before) in messages.iter().zip(previous) {
        match before {
            Some(before) => {
                let body_changed = before.content != message.content
                    || before.edited_at != message.edited_at
                    || before.pinned_at != message.pinned_at
                    || before.attachments.len() != message.attachments.len();
                if body_changed {
                    if let Some(value) =
                        to_json(core, server_id, std::slice::from_ref(message)).pop()
                    {
                        core.dispatch(events::message_event(
                            "MESSAGE_UPDATE",
                            value,
                            guild.as_deref(),
                        ));
                    }
                } else if !same_reactions(&before.reactions, &message.reactions) {
                    reaction_events(
                        core,
                        server_id,
                        target,
                        &message.id,
                        &before.reactions,
                        &message.reactions,
                    );
                }
            }
            None if had_cache => {
                told(server_id, &message.id);
                if let Some(value) =
                    to_json(core, server_id, std::slice::from_ref(message)).pop()
                {
                    core.dispatch(events::message_event(
                        "MESSAGE_CREATE",
                        value,
                        guild.as_deref(),
                    ));
                }
            }
            None => {}
        }
    }
}

/// Takes a message out of the cache and off the page.
fn deleted(core: &mut Core, server_id: &str, target: &Target, message_id: &str) {
    forget(server_id, target, message_id);
    let own = own_user_id(core, server_id);
    let scope = Scope {
        server_id,
        own_user_id: &own,
        now_ms: core.now_ms(),
    };
    let Some(flake) = core.ids().existing(
        relay_fluxer_bridge::ids::Kind::Message,
        &scope.key(message_id),
    ) else {
        return;
    };
    let Some(channel) = conversation_channel(core, server_id, target) else {
        return;
    };
    let guild = guild_of(core, server_id, target);
    core.dispatch(events::deleted(
        &channel,
        guild.as_deref(),
        &flake.to_string(),
    ));
}

fn changed(core: &mut Core, server_id: &str, change: &relay_protocol::MessageChange) {
    let own = own_user_id(core, server_id);
    if change.deleted {
        let target = match &change.channel_id {
            Some(id) => Target::Channel(id.clone()),
            None if change.user_id == own => {
                Target::Direct(change.recipient_id.clone().unwrap_or_default())
            }
            None => Target::Direct(change.user_id.clone()),
        };
        state(|s| s.kept.changed(server_id, &target));
        deleted(core, server_id, &target, &change.message_id);
        return;
    }
    let Some(message) = &change.message else {
        return;
    };
    let target = message_target(message, &own);
    state(|s| s.kept.changed(server_id, &target));
    let before = remember(server_id, &own, std::slice::from_ref(message))
        .pop()
        .flatten();
    // Relay may have read a new message already, on its own way to another
    // one. For the page it is new all the same.
    let news = told(server_id, &message.id) && change.kind == "created";
    let before = before.filter(|_| !news);
    if let Some(client_id) = message.client_id.as_deref() {
        complete_send(core, server_id, client_id, message);
    }
    let guild = guild_of(core, server_id, &target);
    match before {
        // Only the reactions changed: reaction events, as Fluxer sends them.
        Some(before)
            if before.content == message.content
                && before.edited_at == message.edited_at
                && before.pinned_at == message.pinned_at
                && !same_reactions(&before.reactions, &message.reactions) =>
        {
            reaction_events(
                core,
                server_id,
                &target,
                &message.id,
                &before.reactions,
                &message.reactions,
            );
        }
        Some(_) => {
            if let Some(value) = to_json(core, server_id, std::slice::from_ref(message)).pop() {
                core.dispatch(events::message_event(
                    "MESSAGE_UPDATE",
                    value,
                    guild.as_deref(),
                ));
            }
        }
        None => {
            if let Some(value) = to_json(core, server_id, std::slice::from_ref(message)).pop() {
                core.dispatch(events::message_event(
                    "MESSAGE_CREATE",
                    value,
                    guild.as_deref(),
                ));
            }
        }
    }
}

fn same_reactions(a: &[Reaction], b: &[Reaction]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| x.emoji == y.emoji && x.user_ids == y.user_ids)
}

/// Reaction events for a `ReactionSnapshot`: the difference from the cached
/// rows, which then take the new ones.
fn reactions_changed(
    core: &mut Core,
    server_id: &str,
    target: &Target,
    message_id: &str,
    rows: &[Reaction],
) {
    let before = state(|state| {
        state.kept.changed(server_id, target);
        let list = state.cache.get_mut(&target_key(server_id, target))?;
        let message = list.iter_mut().find(|m| m.id == message_id)?;
        Some(std::mem::replace(&mut message.reactions, rows.to_vec()))
    });
    if let Some(before) = before {
        reaction_events(core, server_id, target, message_id, &before, rows);
    }
}

fn reaction_events(
    core: &mut Core,
    server_id: &str,
    target: &Target,
    message_id: &str,
    before: &[Reaction],
    after: &[Reaction],
) {
    let own = own_user_id(core, server_id);
    let scope = Scope {
        server_id,
        own_user_id: &own,
        now_ms: core.now_ms(),
    };
    let Some(flake) = core.ids().existing(
        relay_fluxer_bridge::ids::Kind::Message,
        &scope.key(message_id),
    ) else {
        return;
    };
    let Some(channel) = conversation_channel(core, server_id, target) else {
        return;
    };
    let place = Place {
        channel_id: channel,
        guild_id: guild_of(core, server_id, target),
        message_id: flake.to_string(),
    };
    let mut fluxer: HashMap<String, String> = HashMap::new();
    for row in after.iter().chain(before) {
        for id in &row.user_ids {
            if !fluxer.contains_key(id) {
                let flake = scope.user_id(core.ids(), id);
                fluxer.insert(id.clone(), flake);
            }
        }
    }
    let assets = core
        .server(server_id)
        .map(|server| server.assets.clone())
        .unwrap_or_default();
    let mut emoji: HashMap<String, Value> = HashMap::new();
    for row in after.iter().chain(before) {
        if !emoji.contains_key(&row.emoji) {
            let value = message::emoji_json(&scope, core.ids(), &assets, &row.emoji);
            emoji.insert(row.emoji.clone(), value);
        }
    }
    for dispatch in events::reaction_changes(
        &place,
        before,
        after,
        |id| fluxer.get(id).cloned().unwrap_or_default(),
        |name| emoji.get(name).cloned().unwrap_or_default(),
    ) {
        core.dispatch(dispatch);
    }
}

fn typing(core: &mut Core, server_id: &str, target: &Target, users: &[relay_protocol::TypingUser]) {
    let own = own_user_id(core, server_id);
    let scope = Scope {
        server_id,
        own_user_id: &own,
        now_ms: core.now_ms(),
    };
    let Some(channel) = conversation_channel(core, server_id, target) else {
        return;
    };
    let now: Vec<(String, Value)> = users
        .iter()
        .filter(|u| u.user.id != own)
        .map(|u| (scope.user_id(core.ids(), &u.user.id), Value::Null))
        .collect();
    let key = target_key(server_id, target);
    let before = state(|state| {
        state
            .typing
            .insert(key, now.iter().map(|(id, _)| id.clone()).collect())
            .unwrap_or_default()
    });
    let guild = guild_of(core, server_id, target);
    for dispatch in events::typing_started(
        &channel,
        guild.as_deref(),
        &before,
        &now,
        core.now_ms() / 1000,
    ) {
        core.dispatch(dispatch);
    }
}

fn pins_loaded(
    core: &mut Core,
    url: &str,
    target: &Target,
    pins: &[PinnedMessage],
    request_id: u64,
) {
    let Some(waiting) = take_waiting(request_id) else {
        return;
    };
    let server_id = server_by_url(core, url).unwrap_or_default();
    let own = own_user_id(core, &server_id);
    let messages: Vec<Message> = pins.iter().map(|p| p.message.clone()).collect();
    remember(&server_id, &own, &messages);
    let guild = guild_of(core, &server_id, target);
    match waiting {
        Waiting::Pins { ticket, .. } => {
            let values = to_json(core, &server_id, &messages);
            let items: Vec<Value> = values
                .into_iter()
                .zip(pins)
                .map(|(value, pin)| {
                    json!({"message": with_guild(value, guild.as_deref()), "pinned_at": pin.pinned_at})
                })
                .collect();
            core.complete(
                ticket,
                Response::ok(json!({"items": items, "has_more": false})),
            );
        }
        Waiting::Pin {
            ticket,
            conversation,
            message_id,
            pinned,
        } => {
            core.complete(ticket, Response::no_content());
            if let Some(mut message) = cached(&server_id, target, &message_id) {
                message.pinned_at = if pinned {
                    pins.iter()
                        .find(|p| p.message.id == message_id)
                        .map(|p| p.pinned_at.clone())
                        .or_else(|| Some(iso_from_ms(core.now_ms())))
                } else {
                    None
                };
                remember(&server_id, &own, std::slice::from_ref(&message));
                if let Some(value) = to_json(core, &server_id, std::slice::from_ref(&message)).pop()
                {
                    core.dispatch(events::message_event(
                        "MESSAGE_UPDATE",
                        value,
                        guild.as_deref(),
                    ));
                }
            }
            let newest = pins.iter().map(|p| p.pinned_at.as_str()).max();
            core.dispatch(events::pins_changed(
                &conversation.fluxer_id,
                guild.as_deref(),
                newest,
            ));
        }
        other => {
            state(|state| state.waiting.insert(request_id, other));
        }
    }
}

fn search_arrived(
    core: &mut Core,
    request_id: u64,
    messages: &[(Target, Message)],
    remaining: &[(Target, Option<u64>)],
    errors: &[String],
) {
    let Some(waiting) = take_waiting(request_id) else {
        return;
    };
    let Waiting::Search {
        ticket,
        server_id,
        query,
    } = waiting
    else {
        state(|state| state.waiting.insert(request_id, waiting));
        return;
    };
    if messages.is_empty() && !errors.is_empty() && remaining.is_empty() {
        return core.complete(ticket, failed(&errors.join(" ")));
    }
    let own = own_user_id(core, &server_id);
    let kept: Vec<(Target, Message)> = messages
        .iter()
        .filter(|(target, m)| search_found(core, &server_id, &query, m, target))
        .cloned()
        .collect();
    let plain: Vec<Message> = kept.iter().map(|(_, m)| m.clone()).collect();
    remember(&server_id, &own, &plain);
    let key = format!("{server_id}|{}", query.cache_key());
    let enough = state(|state| {
        let hits = state.searches.entry(key).or_insert(Hits {
            messages: Vec::new(),
            remaining: Vec::new(),
            done: false,
        });
        for hit in kept {
            if !hits.messages.iter().any(|(_, m)| m.id == hit.1.id) {
                hits.messages.push(hit);
            }
        }
        if query.oldest_first {
            hits.messages.sort_by_key(|(_, m)| m.created_at.clone());
        } else {
            hits.messages
                .sort_by(|(_, a), (_, b)| b.created_at.cmp(&a.created_at));
        }
        hits.remaining = remaining.to_vec();
        hits.done = remaining.is_empty();
        hits.done || hits.messages.len() >= query.hits_needed()
    });
    if enough {
        answer_search(core, ticket, &server_id, &query);
    } else {
        let _ = search_more(core, ticket, server_id, query, Some(remaining.to_vec()));
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;

    const SERVER: &str = "srv";

    fn core(dir: &std::path::Path) -> Core {
        Core::for_test(
            dir,
            serde_json::from_value(json!({
                "server_name": "Server",
                "server_id": SERVER,
                "server_presentation": {"name": "Server", "description": "", "accent": 1},
                "user": {"id": "me", "username": "benjamin", "role": "admin"},
                "members": [
                    {"id": "me", "username": "benjamin", "role": "admin"},
                    {"id": "friend", "username": "alice", "role": "member"}
                ],
                "channels": [{"id": "room", "name": "room", "kind": "text", "topic": "", "position": 1}],
                "roles": [], "member_roles": [], "voice_members": []
            }))
            .unwrap(),
        )
    }

    fn room() -> Target {
        Target::Channel("room".into())
    }

    fn row(sequence: u64, author: &str) -> Message {
        Message {
            id: format!("m{sequence}"),
            sequence,
            channel_id: Some("room".into()),
            author: User {
                id: author.into(),
                ..Default::default()
            },
            content: format!("line {sequence}"),
            created_at: "2026-12-22T23:08:39.094Z".into(),
            client_id: Some(format!("client-{sequence}")),
            ..Default::default()
        }
    }

    #[test]
    fn a_page_around_a_message_lets_the_window_scroll_on_both_ways() {
        let page = |id: &str| -> Vec<u64> {
            let list = (1..=101).map(|n| row(n, "friend")).collect();
            around(list, id, 50).iter().map(|m| m.sequence).collect()
        };
        // Fluxer's getAroundWindowCounts(50): 24 older and 25 newer.
        assert_eq!(page("m51"), (27..=76).collect::<Vec<_>>());
        assert_eq!(page("m3"), (1..=50).collect::<Vec<_>>());
        assert_eq!(page("m101"), (77..=101).collect::<Vec<_>>());
    }

    /// What Relay's core reports when it reads the server's list of changes.
    fn change(core: &mut Core, kind: &str, message: Message) {
        let update = Update::Changes {
            origin: CommandOrigin {
                url: "https://server.example".into(),
                server_id: SERVER.into(),
                user_id: "me".into(),
            },
            changes: vec![relay_protocol::MessageChange {
                sequence: message.sequence,
                kind: kind.into(),
                message_id: message.id.clone(),
                channel_id: message.channel_id.clone(),
                user_id: message.author.id.clone(),
                message: Some(message),
                ..Default::default()
            }],
        };
        on_update(core, &update);
    }

    fn page_opens_room(core: &mut Core, messages: &[Message]) {
        let ticket = core.defer();
        state(|s| {
            s.waiting.insert(
                1,
                Waiting::History {
                    kept_as: Some(room()),
                    ticket,
                    warm_scope: None,
                    server_id: SERVER.into(),
                    page: Page::Newest,
                    limit: 50,
                },
            )
        });
        history_arrived(core, 1, messages, true);
        core.events_for_test();
    }

    /// The message events since the last call, as event and text.
    fn shown(core: &mut Core) -> Vec<(String, String)> {
        core.events_for_test()
            .into_iter()
            .filter(|(name, _)| name.starts_with("MESSAGE_"))
            .map(|(name, data)| (name, data["content"].as_str().unwrap_or_default().to_owned()))
            .collect()
    }

    fn event(name: &str, text: &str) -> (String, String) {
        (name.into(), text.into())
    }

    #[test]
    fn the_window_gets_the_names_of_who_reacted() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        let mut message = row(1, "me");
        message.reactions = vec![Reaction {
            emoji: "👍".into(),
            user_ids: vec!["friend".into()],
        }];
        page_opens_room(&mut core, &[message]);
        let scope = Scope {
            server_id: SERVER,
            own_user_id: "me",
            now_ms: 1,
        };
        let channel = scope.channel_id(core.ids(), "room");
        let id = Ids::snowflake(core.ids(), Kind::Message, &scope.key("m1"), 1);
        let request = Request {
            method: "GET".into(),
            path: format!("/channels/{channel}/messages/{id}/reactions/%F0%9F%91%8D/users"),
            query: vec![("limit".into(), "100".into())],
            raw: Default::default(),
            body: Value::Null,
        };
        let Some(Outcome::Now(answer)) = rest(&mut core, &request) else {
            panic!("no answer at once")
        };
        assert_eq!(answer.status, 200, "{:?}", answer.body);
        assert_eq!(answer.body["items"][0]["username"], "alice");
        assert_eq!(answer.body["has_more"], false);
    }

    fn open(core: &Core, server_id: &str) -> Option<outbox::Open> {
        Some(outbox::Open { origin: origin(core, server_id)?, in_use: true })
    }

    /// What `POST /channels/<room>/messages` answers.
    fn write(core: &mut Core, text: &str, nonce: &str, in_line: bool) -> Outcome {
        let scope = Scope { server_id: SERVER, own_user_id: "me", now_ms: 1 };
        let channel = scope.channel_id(core.ids(), "room");
        let query = in_line.then(|| (routes::IN_LINE.to_owned(), "1".to_owned()));
        let request = Request {
            method: "POST".into(),
            path: format!("/channels/{channel}/messages"),
            query: query.into_iter().collect(),
            raw: Default::default(),
            body: json!({"content": text, "nonce": nonce}),
        };
        rest(core, &request).expect("a message is not for this area")
    }

    fn keys_missing(core: &mut Core) {
        let update = Update::SendWaiting {
            target: room(),
            origin: origin(core, SERVER).unwrap(),
            wait: crate::network::SendWait::DeviceApproval,
        };
        on_update(core, &update);
    }

    /// The same PC after Relay was closed and started.
    fn restarted(dir: &std::path::Path) -> Core {
        state(|s| *s = State::default());
        core(dir)
    }

    fn due(core: &Core) -> Vec<String> {
        state(|s| s.outbox.due(core.now_ms(), |id| open(core, id)))
            .into_iter()
            .map(|(_, _, command)| match command {
                Command::SendRich { client_id, content, .. } => format!("{client_id} {content}"),
                _ => panic!("not a message"),
            })
            .collect()
    }

    #[test]
    fn a_message_that_waits_for_its_keys_is_sent_once_after_a_restart() {
        // Outside Windows only the development key store can keep messages.
        if crate::e2ee::protect_waiting_messages(b"[]").is_err() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        assert!(matches!(write(&mut core, "first", "client-11", false), Outcome::Later(_)));
        keys_missing(&mut core);
        // The page holds this one back until the first has gone.
        assert!(matches!(write(&mut core, "second", "client-12", true), Outcome::Now(answer) if answer.status == 204));
        store_outbox(&core);

        let mut core = restarted(dir.path());
        page_opens_room(&mut core, &[row(9, "friend")]);
        let folder = core.data_dir().to_owned();
        state(|s| s.outbox.open(&folder, core.now_ms()));
        assert_eq!(due(&core), ["client-11 first"]);
        // Still no keys: the conversation says so, with the text.
        keys_missing(&mut core);
        let event = state(|s| s.waited.values().next().cloned()).unwrap();
        let next = event["value"]["next"].as_str().unwrap();
        assert!(next.contains("“first”, “second”"), "{next}");
        state(|s| s.outbox.hurry(SERVER, 0));
        assert_eq!(due(&core), ["client-11 first"]);
        sent(&mut core, SERVER, &room(), "client-11");
        change(&mut core, "created", row(11, "me"));
        assert_eq!(shown(&mut core), [event_of("line 11")]);
        assert_eq!(due(&core), ["client-12 second"]);
        // This one is found in the history first.
        sent(&mut core, SERVER, &room(), "client-12");
        state(|s| s.waiting.insert(2, Waiting::SendLookup { server_id: SERVER.into() }));
        history_arrived(&mut core, 2, &[row(11, "me"), row(12, "me")], true);
        assert_eq!(shown(&mut core), [event_of("line 12")]);
        store_outbox(&core);

        let core = restarted(dir.path());
        state(|s| s.outbox.open(&folder, core.now_ms()));
        assert!(due(&core).is_empty());
    }

    fn event_of(text: &str) -> (String, String) {
        event("MESSAGE_CREATE", text)
    }

    #[test]
    fn an_earlier_message_that_is_refused_gives_its_text_back() {
        if crate::e2ee::protect_waiting_messages(b"[]").is_err() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        write(&mut core, "first", "client-11", false);
        keys_missing(&mut core);
        store_outbox(&core);
        let mut core = restarted(dir.path());
        let folder = core.data_dir().to_owned();
        state(|s| s.outbox.open(&folder, core.now_ms()));
        assert_eq!(due(&core).len(), 1);
        let update = Update::SendFailed {
            target: room(),
            origin: origin(&core, SERVER),
            error: "Access denied".into(),
        };
        on_update(&mut core, &update);
        let told = state(|s| s.not_sent.clone());
        assert_eq!(told[0]["value"]["next"], "Access denied You wrote: first");
        assert!(due(&core).is_empty());
        // The page hears it once, when it opens a conversation.
        tell_waits(&mut core);
        assert!(state(|s| s.not_sent.is_empty()));
    }

    #[test]
    fn a_message_written_before_its_server_has_answered_waits_for_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        let scope = Scope { server_id: SERVER, own_user_id: "me", now_ms: 1 };
        let channel = scope.channel_id(core.ids(), "room");
        let request = Request {
            method: "POST".into(),
            path: format!("/channels/{channel}/messages"),
            query: Vec::new(),
            raw: Default::default(),
            body: json!({"content": "early", "nonce": "client-1"}),
        };
        let server = core.engine().remove_server(SERVER).unwrap();
        // Nobody is signed in there: nothing to wait for.
        assert!(matches!(rest(&mut core, &request), Some(Outcome::Now(answer)) if answer.status >= 400));
        core.keep("https://server.example", SERVER);
        assert!(matches!(rest(&mut core, &request), Some(Outcome::Later(_))));
        let due = |core: &Core| state(|s| s.outbox.due(u64::MAX, |id| open(core, id)).len());
        assert_eq!(due(&core), 0);
        core.engine().set_server(server);
        assert_eq!(due(&core), 1);
    }

    #[test]
    fn a_message_written_while_mine_was_sent_is_shown() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        page_opens_room(&mut core, &[row(9, "friend"), row(10, "me")]);
        let ticket = core.defer();
        let draft = outbox::Draft {
            server_id: SERVER.into(),
            origin: origin(&core, SERVER),
            target: room(),
            content: "line 12".into(),
            attachment_ids: Vec::new(),
            client_id: "client-12".into(),
            reply_to_id: None,
            mentions: Vec::new(),
            private: true,
        };
        state(|s| {
            s.outbox.push(draft, ticket, 0);
            assert_eq!(s.outbox.due(0, |_| open(&core, SERVER)).len(), 1);
            s.waiting.insert(2, Waiting::SendLookup { server_id: SERVER.into() });
        });
        // Reading my message back finds the friend's, which the page has not
        // heard of yet.
        history_arrived(
            &mut core,
            2,
            &[row(9, "friend"), row(10, "me"), row(11, "friend"), row(12, "me")],
            true,
        );
        assert!(shown(&mut core).is_empty());
        change(&mut core, "created", row(11, "friend"));
        assert_eq!(shown(&mut core), [event("MESSAGE_CREATE", "line 11")]);
        // The page got mine as the answer to its request.
        change(&mut core, "created", row(12, "me"));
        assert_eq!(shown(&mut core), [event("MESSAGE_UPDATE", "line 12")]);
        // Announced once: it makes a sound.
        change(&mut core, "created", row(11, "friend"));
        assert_eq!(shown(&mut core), [event("MESSAGE_UPDATE", "line 11")]);
    }

    #[test]
    fn the_first_message_of_an_empty_channel_is_shown() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        page_opens_room(&mut core, &[]);
        messages_refreshed(&mut core, SERVER, &room(), &[row(1, "friend")], false);
        change(&mut core, "created", row(1, "friend"));
        assert_eq!(shown(&mut core), [event("MESSAGE_CREATE", "line 1")]);
    }

    fn preloaded(core: &mut Core, messages: Vec<Message>, more: bool) {
        let origin = origin(core, SERVER).unwrap();
        let page = relay_protocol::HistoryPage {
            next_before: more.then(|| messages[0].sequence),
            messages,
            latest_sequence: 0,
        };
        on_update(core, &Update::Preloaded { origin, target: room(), page: Some(page) });
    }

    fn reading(core: &mut Core) {
        kept::connected(core, SERVER);
        let later = std::time::Instant::now() + std::time::Duration::from_secs(2);
        assert_eq!(state(|s| s.kept.next(later)).unwrap().1, room());
    }

    fn opened(core: &mut Core) -> Option<Vec<String>> {
        let answer = kept::open(core, SERVER, &room(), 50)?;
        let list = answer.body.as_array().unwrap();
        Some(list.iter().map(|m| m["content"].as_str().unwrap().to_owned()).collect())
    }

    #[test]
    fn a_chat_read_ahead_opens_from_memory_with_what_changed_since() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        assert!(opened(&mut core).is_none());
        reading(&mut core);
        preloaded(&mut core, vec![row(1, "friend"), row(2, "friend")], false);
        assert_eq!(opened(&mut core).unwrap(), ["line 2", "line 1"]);
        change(&mut core, "created", row(3, "friend"));
        let gone = Update::Changes {
            origin: origin(&core, SERVER).unwrap(),
            changes: vec![relay_protocol::MessageChange {
                sequence: 4,
                kind: "deleted".into(),
                deleted: true,
                message_id: "m1".into(),
                channel_id: Some("room".into()),
                user_id: "friend".into(),
                ..Default::default()
            }],
        };
        on_update(&mut core, &gone);
        assert_eq!(opened(&mut core).unwrap(), ["line 3", "line 2"]);
        state(|s| clear_history(s, SERVER));
        assert!(opened(&mut core).is_none());
    }

    #[test]
    fn an_empty_chat_opens_from_memory() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        page_opens_room(&mut core, &[]);
        assert_eq!(opened(&mut core).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn a_page_read_while_the_chat_changed_is_not_kept() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        reading(&mut core);
        change(&mut core, "created", row(3, "friend"));
        preloaded(&mut core, vec![row(1, "friend"), row(2, "friend")], false);
        assert!(opened(&mut core).is_none());
    }

    #[test]
    fn older_messages_that_are_missing_are_asked_for() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        reading(&mut core);
        preloaded(&mut core, vec![row(8, "friend"), row(9, "friend")], true);
        assert!(opened(&mut core).is_none());
        // A single old message from elsewhere does not close the gap.
        remember(SERVER, "me", &[row(1, "friend")]);
        preloaded_again(&mut core, (10..=70).map(|n| row(n, "friend")).collect());
        let list = opened(&mut core).unwrap();
        assert_eq!((list.len(), list[0].as_str(), list[49].as_str()), (50, "line 70", "line 21"));
    }

    fn preloaded_again(core: &mut Core, messages: Vec<Message>) {
        state(|s| s.kept.expect_for_test(SERVER, &room()));
        preloaded(core, messages, true);
    }

    #[test]
    fn a_kept_chat_is_corrected_by_the_server() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        page_opens_room(&mut core, &[row(1, "friend"), row(2, "friend"), row(3, "friend")]);
        state(|s| s.kept.expect_for_test(SERVER, &room()));
        let mut edited = row(3, "friend");
        edited.content = "new text".into();
        preloaded(&mut core, vec![row(1, "friend"), edited, row(4, "friend")], false);
        assert_eq!(
            shown(&mut core),
            [event("MESSAGE_DELETE", ""), event("MESSAGE_UPDATE", "new text"), event("MESSAGE_CREATE", "line 4")]
        );
        assert_eq!(opened(&mut core).unwrap(), ["line 4", "new text", "line 1"]);
    }

    #[test]
    fn what_the_page_already_has_is_not_announced_again() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        page_opens_room(&mut core, &[row(1, "friend")]);
        change(&mut core, "created", row(1, "friend"));
        assert_eq!(shown(&mut core), [event("MESSAGE_UPDATE", "line 1")]);
        messages_refreshed(&mut core, SERVER, &room(), &[row(1, "friend"), row(2, "friend")], true);
        assert_eq!(shown(&mut core), [event("MESSAGE_CREATE", "line 2")]);
        change(&mut core, "created", row(2, "friend"));
        assert_eq!(shown(&mut core), [event("MESSAGE_UPDATE", "line 2")]);
    }

    /// The Friends service with one group, and a community beside it.
    fn friends_core(dir: &std::path::Path) -> Core {
        let mut core = core(dir);
        let mut friends = core.server(SERVER).unwrap().clone();
        friends.server_id = "friends".into();
        friends.capabilities = vec![people::FRIENDS_SERVICE.into()];
        friends.channels[0].id = "g1".into();
        friends.channels[0].name = "Weekend".into();
        friends.conversations = vec![relay_protocol::ConversationInfo {
            channel_id: "g1".into(),
            kind: "group".into(),
            owner_id: "me".into(),
            member_ids: vec!["me".into(), "friend".into()],
            ..Default::default()
        }];
        core.connect_for_test(friends);
        core.events_for_test();
        core
    }

    fn group_id(core: &mut Core) -> String {
        let now = core.now_ms();
        Ids::snowflake(core.ids(), Kind::GroupDm, "g1", now)
    }

    fn in_group(sequence: u64, author: &str) -> Message {
        Message {
            channel_id: Some("g1".into()),
            ..row(sequence, author)
        }
    }

    fn ask(core: &mut Core, method: &str, path: String, body: Value) -> Option<Plan> {
        let view = View::of(core);
        let request = Request {
            method: method.into(),
            path,
            query: Vec::new(),
            body,
            raw: Vec::new(),
        };
        area::route(&request, core.ids(), &view)
    }

    #[test]
    fn a_group_is_read_and_written_on_the_friends_service() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = friends_core(dir.path());
        let id = group_id(&mut core);
        let here = Conversation {
            server_id: "friends".into(),
            kind: ConversationKind::Channel("g1".into()),
            fluxer_id: id.clone(),
        };
        let path = format!("/channels/{id}/messages");
        match ask(&mut core, "GET", path.clone(), Value::Null) {
            Some(Plan::History { conversation, .. }) => assert_eq!(conversation, here),
            other => panic!("the group's messages are not read: {other:?}"),
        }
        match ask(&mut core, "POST", path, json!({"content": "hello", "nonce": "1"})) {
            Some(Plan::Send { conversation, .. }) => assert_eq!(conversation, here),
            other => panic!("the message is not sent: {other:?}"),
        }
    }

    #[test]
    fn what_happens_in_a_group_is_told_under_the_groups_id() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = friends_core(dir.path());
        let id = group_id(&mut core);
        let origin = CommandOrigin {
            url: "https://friends.example".into(),
            server_id: "friends".into(),
            user_id: "me".into(),
        };
        let message = in_group(3, "friend");
        on_update(
            &mut core,
            &Update::Changes {
                origin: origin.clone(),
                changes: vec![relay_protocol::MessageChange {
                    sequence: 3,
                    kind: "created".into(),
                    message_id: message.id.clone(),
                    channel_id: message.channel_id.clone(),
                    user_id: "friend".into(),
                    message: Some(message),
                    ..Default::default()
                }],
            },
        );
        on_update(
            &mut core,
            &Update::PinsChanged {
                url: origin.url,
                channel_id: "g1".into(),
            },
        );
        channel_newest_changed(&mut core, "friends", "g1");
        let events = core.events_for_test();
        for (name, field) in [
            ("MESSAGE_CREATE", "channel_id"),
            ("CHANNEL_PINS_UPDATE", "channel_id"),
            ("CHANNEL_UPDATE", "id"),
        ] {
            let (_, data) = events
                .iter()
                .find(|(event, _)| event == name)
                .unwrap_or_else(|| panic!("no {name} in {events:?}"));
            assert_eq!(data[field], json!(id), "{name}");
            // With a guild the page looks for the channel in that guild.
            assert!(data.get("guild_id").is_none_or(Value::is_null), "{name}");
        }
        let (_, group) = events.iter().find(|(event, _)| event == "CHANNEL_UPDATE").unwrap();
        assert_eq!(group["type"], people::channels::GROUP_DM);
        assert!(group["last_message_id"].is_string());
        // The page keeps what an update leaves out.
        assert!(group.get("name").is_none());
    }

    #[test]
    fn a_reaction_names_the_encrypted_message_it_is_for() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = core(dir.path());
        page_opens_room(&mut core, &[row(1, "friend"), row(2, "friend"), row(3, "friend"), row(4, "friend")]);
        on_update(
            &mut core,
            &Update::MessageProtections {
                origin: CommandOrigin {
                    url: "https://server.example".into(),
                    server_id: SERVER.into(),
                    user_id: "me".into(),
                },
                protections: vec![
                    ("m1".into(), crate::e2ee::MessageProtection::Protected),
                    ("m2".into(), crate::e2ee::MessageProtection::Legacy),
                    ("m3".into(), crate::e2ee::MessageProtection::Recovered),
                ],
            },
        );
        let original = |id: &str| reacted_original(SERVER, &room(), id);
        assert_eq!(original("m1"), Ok(Some("client-1".into())));
        assert_eq!(original("m2"), Ok(None));
        // Sent as if it had worked, nobody would ever see it.
        assert!(original("m3").is_err());
        assert!(original("m4").is_err());
    }
}
