//! The `/channels` REST routes, as plans for the wiring to carry out.
//!
//! `route` reads a request and says what Relay should do; it never names a
//! `network::Command`. Ids are turned back into Relay ids here, so the
//! wiring receives Relay's own ids and the server they belong to.
use super::expressions;
use super::inbox;
use super::message::UserPage;
use super::mentions;
use super::multipart::{self, FilePart};
use super::polls::{self, RelayPoll};
use super::threads;
use crate::ids::Kind;
use crate::world::{Scope, OWN_USER_KEY};
use crate::{Ids, Request, Response};
use relay_protocol::{Bootstrap, MediaAsset, User};
use serde_json::{json, Value};

/// Query name on `POST /channels/<id>/messages`: the page still holds this
/// message in line behind another one and will send it later.
pub const IN_LINE: &str = "relay_in_line";

/// A Relay conversation: a channel (also a thread or forum post) or the
/// direct conversation with one person, on one server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conversation {
    pub server_id: String,
    pub kind: ConversationKind,
    /// The Fluxer channel id the client used.
    pub fluxer_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConversationKind {
    Channel(String),
    Direct(String),
}

/// What the routes need to know beyond the id map.
pub trait Directory {
    /// The signed-in user's Relay id on a server.
    fn own_user_id(&self, server_id: &str) -> Option<String>;
    fn member(&self, server_id: &str, user_id: &str) -> Option<User>;
    fn channel_name(&self, server_id: &str, channel_id: &str) -> Option<String>;
    /// The most a file may be before encryption, from the server's limits
    /// (`network::upload_plain_limit`).
    fn upload_limit(&self, server_id: &str) -> Option<u64>;
    /// The server of the Friends service, which holds group conversations.
    fn friends_server_id(&self) -> Option<String>;
    /// The last bootstrap of a server, for threads and channel kinds.
    fn bootstrap(&self, server_id: &str) -> Option<&Bootstrap>;
    fn now_ms(&self) -> u64;
    /// The page's own origin, for media URLs (see `media`).
    fn media_origin(&self) -> String;
}

/// The first message of a new thread or forum post.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirstMessage {
    pub content: String,
    pub mentions: Vec<String>,
    pub nonce: String,
    /// Uploads planned before (presigned flow).
    pub uploads: Vec<String>,
    /// Files that came in the same request (multipart flow).
    pub files: Vec<FilePart>,
}

/// Where history paging starts, as Relay message ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    Newest,
    /// From the start: a forum post's starter message, which Fluxer asks
    /// for by the post's own id.
    Oldest,
    Before(String),
    After(String),
    Around(String),
}

/// One file the client wants to upload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadSlot {
    /// Also the `upload_filename` the client sends back with the message.
    pub operation_id: String,
    /// The client's own id for the attachment in this message.
    pub client_id: String,
    pub filename: String,
    pub size: u64,
    pub content_type: String,
}

/// What of a message is forwarded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ForwardPart {
    Whole,
    /// Only these files (Relay attachment ids), without the text.
    Files(Vec<String>),
    /// Only the link its preview or GIF is made from.
    Link,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    /// Answer at once.
    Now(Response),
    History {
        conversation: Conversation,
        page: Page,
        limit: u32,
    },
    GetMessage {
        conversation: Conversation,
        message_id: String,
    },
    Send {
        conversation: Conversation,
        content: String,
        mentions: Vec<String>,
        reply_to: Option<String>,
        nonce: String,
        /// Operation ids from the upload plan, in message order.
        uploads: Vec<String>,
        /// A file of the saved-media folder sent with the message
        /// (`favorite_meme_id`); the wiring uploads it first.
        saved: Option<String>,
    },
    /// A copy of another message, with its files, in this conversation.
    Forward {
        conversation: Conversation,
        source: Conversation,
        message_id: String,
        part: ForwardPart,
        nonce: String,
    },
    Edit {
        conversation: Conversation,
        message_id: String,
        content: String,
    },
    Delete {
        conversation: Conversation,
        message_id: String,
    },
    React {
        conversation: Conversation,
        message_id: String,
        emoji: String,
        active: bool,
    },
    /// Answer with `message::reaction_users`.
    ReactionUsers {
        conversation: Conversation,
        message_id: String,
        emoji: String,
        page: UserPage,
    },
    Vote {
        conversation: Conversation,
        message_id: String,
        answer_ids: Vec<i64>,
    },
    /// Answer with `message::poll_voters`.
    PollVoters {
        conversation: Conversation,
        message_id: String,
        answer_id: i64,
        page: UserPage,
    },
    Pins {
        conversation: Conversation,
    },
    Pin {
        conversation: Conversation,
        message_id: String,
        pinned: bool,
    },
    Typing {
        conversation: Conversation,
    },
    /// Remember these slots and answer with `upload_plan_response`.
    PrepareUploads {
        conversation: Conversation,
        slots: Vec<UploadSlot>,
    },
    /// The bytes of one planned upload. Answer when Relay finished it.
    UploadBytes {
        operation_id: String,
        bytes: Vec<u8>,
    },
    CancelUploads {
        operation_ids: Vec<String>,
    },
    /// `POST /api/conversations {kind: "thread", parent_id, name}`, then the
    /// first message, if any, in the new thread. `from_message` is the
    /// message the thread was started from (remembered on this PC).
    DirectThread {
        conversation: Conversation,
        root: String,
        before: Option<String>,
    },
    CreateThread {
        parent: Conversation,
        name: String,
        from_message: Option<String>,
        first: Option<FirstMessage>,
    },
    /// `PATCH /api/conversations/{id}`.
    UpdateThread {
        thread: Conversation,
        name: Option<String>,
        archived: Option<bool>,
    },
    /// Follow or stop following a thread; kept on this PC.
    FollowThread {
        thread: Conversation,
        follow: bool,
    },
    /// Mute a followed thread or change what it notifies about; kept on this
    /// PC. Answer with the membership.
    ThreadSettings {
        thread: Conversation,
        body: Value,
    },
    /// The first message of each forum post.
    PostData {
        forum: Conversation,
        threads: Vec<Conversation>,
    },
    /// The last messages of several conversations; answer with
    /// `inbox::previews_response`.
    Previews {
        wants: Vec<inbox::Preview>,
        shape: inbox::PreviewShape,
    },
    /// Answer with `inbox::search_response`.
    Search(Box<inbox::SearchQuery>),
    /// `Command::MentionInbox`, without mentions dismissed on this PC.
    Mentions {
        /// Only this server, when the inbox is filtered to one community.
        server_id: Option<String>,
        before_ms: Option<u64>,
        limit: u32,
    },
    /// Kept on this PC (`local::Local`). `dismiss` removes them from the
    /// inbox (and sends `RECENT_MENTION_DELETE`); otherwise only marks them
    /// read. Answer 204.
    ForgetMentions {
        keys: Vec<String>,
        dismiss: bool,
    },
    /// `Command::MarkRead` per entry, with the message's sequence. Answer
    /// at once with `inbox::ack_response`: the marks are kept on this PC.
    Ack {
        entries: Vec<inbox::Acked>,
    },
    /// Saved messages from `local::Local`, loaded and decrypted; answer with
    /// a list of `inbox::saved_entry`.
    SavedMessages {
        before: Option<String>,
        limit: u32,
    },
    SaveMessage {
        conversation: Conversation,
        message_id: String,
    },
    UnsaveMessage {
        key: String,
    },
    /// The saved-media folder as `inbox::meme_json` list.
    Memes,
    SaveMeme {
        source: inbox::MemeSource,
        name: Option<String>,
    },
    RenameMeme {
        file: String,
        name: String,
    },
    DeleteMeme {
        file: String,
    },
    /// Relay's GIF backend; answer with `inbox::gifs_response`.
    Gifs(inbox::GifQuery),
}

const UPLOAD_PATH: &str = "uploads";
const MAX_MESSAGE_CHARS: usize = 4000;

/// `None` when the path is not under `/channels`.
pub fn route(request: &Request, ids: &mut dyn Ids, directory: &dyn Directory) -> Option<Plan> {
    let segments = request.segments();
    if segments.first() != Some(&"channels") {
        return None;
    }
    let method = request.method.as_str();
    let channel = segments.get(1)?;
    // Other parts of a channel (settings, invites, webhooks, calls, threads,
    // recipients) belong to other areas.
    let ours = matches!(
        segments.get(2),
        Some(
            &("messages"
                | "pins"
                | "typing"
                | "polls"
                | "attachments"
                | "threads"
                | "thread-members"
                | "post-data"
                | "tags"
                | "users")
        )
    ) || (segments.len() == 2 && is_thread_id(ids, directory, channel));
    if !ours {
        return None;
    }
    let conversation = match conversation(ids, directory, channel) {
        Some(conversation) => conversation,
        None => return Some(Plan::Now(unknown_channel())),
    };
    let rest = &segments[2..];
    if let Some(plan) = thread_route(request, ids, directory, &conversation, rest) {
        return Some(plan);
    }
    let plan = match (method, rest) {
        // A voice channel without a companion text channel has no messages;
        // Relay's server would refuse, and the client would keep retrying.
        ("GET", ["messages"]) if !has_text(directory, &conversation) => {
            Plan::Now(Response::ok(json!([])))
        }
        ("POST", ["messages"]) if !has_text(directory, &conversation) => {
            Plan::Now(invalid("content", "This channel has no text chat."))
        }
        ("GET", ["messages"]) => history(request, ids, conversation),
        ("POST", ["messages"]) => send(request, ids, directory, conversation),
        ("GET", ["messages", id, "thread"]) if matches!(conversation.kind, ConversationKind::Direct(_)) => {
            let before = match request.query_value("before") {
                Some(cursor) => match message(ids, &conversation, cursor) {
                    Some(value) => Some(value),
                    None => return Some(Plan::Now(unknown_message())),
                },
                None => None,
            };
            with_message(ids, &conversation, id, |root| Plan::DirectThread {
                conversation: conversation.clone(), root, before,
            })
        }
        ("GET", ["messages", "pins"]) => Plan::Pins { conversation },
        ("GET", ["messages", id]) => {
            with_message(ids, &conversation, id, |message_id| Plan::GetMessage {
                conversation: conversation.clone(),
                message_id,
            })
        }
        ("PATCH", ["messages", id]) => edit(request, ids, directory, conversation, id),
        ("DELETE", ["messages", id]) => {
            with_message(ids, &conversation, id, |message_id| Plan::Delete {
                conversation: conversation.clone(),
                message_id,
            })
        }
        (method @ ("PUT" | "DELETE"), ["messages", id, "reactions", emoji, "@me"]) => {
            react(ids, directory, conversation, id, emoji, method == "PUT")
        }
        ("GET", ["messages", id, "reactions", emoji] | ["messages", id, "reactions", emoji, "users"]) => {
            match (
                message(ids, &conversation, id),
                decode_emoji(ids, directory, &conversation, emoji),
            ) {
                (Some(message_id), Some(emoji)) => Plan::ReactionUsers {
                    conversation,
                    message_id,
                    emoji,
                    page: UserPage::of(request),
                },
                (None, _) => Plan::Now(unknown_message()),
                (_, None) => Plan::Now(bad_emoji()),
            }
        }
        ("DELETE", ["messages", _, "reactions", ..]) => {
            Plan::Now(Response::unsupported("removing other people's reactions"))
        }
        ("PUT", ["polls", id, "answers", "@me"]) => vote(request, ids, conversation, id),
        ("GET", ["polls", id, "answers", answer]) => {
            match (message(ids, &conversation, id), answer.parse::<i64>()) {
                (Some(message_id), Ok(answer_id)) => Plan::PollVoters {
                    conversation,
                    message_id,
                    answer_id,
                    page: UserPage::of(request),
                },
                _ => Plan::Now(unknown_message()),
            }
        }
        ("POST", ["polls", _, "expire"]) => Plan::Now(Response::unsupported("ending polls")),
        ("PUT" | "DELETE", ["pins", id]) => {
            let pinned = method == "PUT";
            with_message(ids, &conversation, id, |message_id| Plan::Pin {
                conversation: conversation.clone(),
                message_id,
                pinned,
            })
        }
        ("POST", ["pins", "ack"]) => Plan::Now(Response::no_content()),
        ("POST", ["typing"]) => Plan::Typing { conversation },
        ("POST", ["attachments"]) => prepare_uploads(request, directory, conversation),
        ("PUT", ["attachments", UPLOAD_PATH, operation]) => Plan::UploadBytes {
            operation_id: operation.to_string(),
            bytes: request.raw.clone(),
        },
        ("POST", ["attachments", "complete"]) => Plan::Now(complete_uploads(request)),
        ("POST", ["attachments", "abort"]) => Plan::CancelUploads {
            operation_ids: upload_names(&request.body),
        },
        ("POST", ["messages", "purge" | "bulk-delete-mine"]) => {
            Plan::Now(Response::unsupported("deleting many messages at once"))
        }
        ("POST" | "GET", ["messages", _, "crosspost" | "crosspost-source"]) => {
            Plan::Now(Response::unsupported("following announcement channels"))
        }
        ("DELETE", ["messages", _, "attachments", _]) => {
            Plan::Now(Response::unsupported("removing a file from a sent message"))
        }
        _ => return None,
    };
    Some(plan)
}

fn is_thread_id(ids: &dyn Ids, directory: &dyn Directory, channel: &str) -> bool {
    conversation(ids, directory, channel).is_some_and(|c| match &c.kind {
        ConversationKind::Channel(id) => directory
            .bootstrap(&c.server_id)
            .is_some_and(|b| threads::is_thread(b, id)),
        ConversationKind::Direct(_) => false,
    })
}

const THREAD_PARTS: [&str; 5] = ["threads", "thread-members", "post-data", "tags", "users"];

fn thread_route(
    request: &Request,
    ids: &mut dyn Ids,
    directory: &dyn Directory,
    conversation: &Conversation,
    rest: &[&str],
) -> Option<Plan> {
    let ConversationKind::Channel(channel_id) = &conversation.kind else {
        return rest
            .first()
            .is_some_and(|part| THREAD_PARTS.contains(part))
            .then(|| Plan::Now(Response::unsupported("threads in direct messages")));
    };
    let bootstrap = directory.bootstrap(&conversation.server_id);
    let own = directory
        .own_user_id(&conversation.server_id)
        .unwrap_or_default();
    let now_ms = directory.now_ms();
    let scope = Scope {
        server_id: &conversation.server_id,
        own_user_id: &own,
        now_ms,
    };
    let is_thread = bootstrap.is_some_and(|b| threads::is_thread(b, channel_id));
    let number = |name: &str, default: usize| {
        request
            .query_value(name)
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let mut listing =
        |name: Option<&str>, archived: Option<bool>, offset: usize, limit: usize| match bootstrap {
            Some(b) => {
                let filter = threads::Filter {
                    name: name.map(str::to_owned),
                    archived,
                    offset,
                    limit,
                };
                Response::ok(threads::list(&scope, ids, b, channel_id, &filter))
            }
            None => Response::ok(
                json!({"threads": [], "members": [], "has_more": false, "total_results": 0}),
            ),
        };
    let plan = match (request.method.as_str(), rest) {
        ("GET", ["threads", "archived", "public"]) => Plan::Now(listing(
            None,
            Some(true),
            0,
            number("limit", 50).clamp(1, 100),
        )),
        ("GET", ["threads", "search"]) => {
            let archived = request
                .query_value("archived")
                .and_then(|v| v.parse::<bool>().ok());
            Plan::Now(listing(
                request.query_value("name"),
                archived,
                number("offset", 0),
                number("limit", 25).clamp(1, 100),
            ))
        }
        (
            "GET",
            ["threads", "archived", "private"] | ["users", "@me", "threads", "archived", "private"],
        ) => Plan::Now(Response::ok(
            json!({"threads": [], "members": [], "has_more": false}),
        )),
        ("GET", []) if is_thread => {
            let bootstrap = bootstrap?;
            let info = threads::conversation(bootstrap, channel_id)?;
            match threads::thread_json(&scope, ids, bootstrap, info) {
                Some(thread) => Plan::Now(Response::ok(thread)),
                None => Plan::Now(unknown_channel()),
            }
        }
        ("PATCH", []) if is_thread => {
            let name = request
                .body
                .get("name")
                .and_then(Value::as_str)
                .map(|n| n.trim().to_owned());
            if name
                .as_deref()
                .is_some_and(|n| n.is_empty() || n.chars().count() > 64)
            {
                return Some(Plan::Now(invalid(
                    "name",
                    "A thread name is 1 to 64 characters.",
                )));
            }
            if request.body.get("locked").and_then(Value::as_bool) == Some(true) {
                return Some(Plan::Now(Response::unsupported("locking threads")));
            }
            let archived = request.body.get("archived").and_then(Value::as_bool);
            Plan::UpdateThread {
                thread: conversation.clone(),
                name,
                archived,
            }
        }
        ("DELETE", []) if is_thread => Plan::Now(Response::unsupported("deleting threads")),
        ("POST", ["threads"]) => create_thread(request, ids, directory, conversation, None),
        ("POST", ["messages", id, "threads"]) => match message(ids, conversation, id) {
            Some(message_id) => {
                create_thread(request, ids, directory, conversation, Some(message_id))
            }
            None => Plan::Now(unknown_message()),
        },
        ("PUT", ["thread-members", "@me"]) => Plan::FollowThread {
            thread: conversation.clone(),
            follow: true,
        },
        ("DELETE", ["thread-members", "@me"]) => Plan::FollowThread {
            thread: conversation.clone(),
            follow: false,
        },
        ("PATCH", ["thread-members", "@me", "settings"]) => Plan::ThreadSettings {
            thread: conversation.clone(),
            body: request.body.clone(),
        },
        (_, ["thread-members", ..]) => {
            Plan::Now(Response::unsupported("managing other people in a thread"))
        }
        ("POST", ["post-data"]) => {
            let threads: Vec<Conversation> = request
                .body
                .get("thread_ids")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter_map(|id| self::conversation(&*ids, directory, id))
                .filter(|thread| thread.server_id == conversation.server_id)
                .collect();
            Plan::PostData {
                forum: conversation.clone(),
                threads,
            }
        }
        (_, ["tags", ..]) => Plan::Now(Response::unsupported("forum tags")),
        _ => return None,
    };
    Some(plan)
}

fn create_thread(
    request: &Request,
    ids: &mut dyn Ids,
    directory: &dyn Directory,
    parent: &Conversation,
    from_message: Option<String>,
) -> Plan {
    let (payload, files) = if request.body.is_null() && !request.raw.is_empty() {
        match multipart::parse(&request.raw) {
            Some(form) => (form.payload, form.files),
            None => return Plan::Now(invalid("payload_json", "The form could not be read.")),
        }
    } else {
        (request.body.clone(), Vec::new())
    };
    let name = payload
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned();
    if name.is_empty() || name.chars().count() > 64 {
        return Plan::Now(invalid("name", "A thread name is 1 to 64 characters."));
    }
    if payload.get("type").and_then(Value::as_u64) == Some(12) {
        return Plan::Now(Response::unsupported(
            "private threads; Relay threads follow the channel's access",
        ));
    }
    if payload
        .get("applied_tags")
        .and_then(Value::as_array)
        .is_some_and(|t| !t.is_empty())
    {
        return Plan::Now(Response::unsupported("forum tags"));
    }
    let message = payload
        .get("message")
        .filter(|m| !m.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));
    let text = message
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let (content, mentions) = relay_text(text, ids, directory, parent);
    let uploads = upload_names(
        &json!({"uploads": message.get("attachments").cloned().unwrap_or(Value::Null)}),
    );
    if content.chars().count() > MAX_MESSAGE_CHARS {
        return Plan::Now(invalid(
            "message.content",
            "A message can be up to 4000 characters.",
        ));
    }
    if content.starts_with(polls::PREFIX) {
        return Plan::Now(invalid(
            "message.content",
            "That text is reserved for polls.",
        ));
    }
    let first = if content.trim().is_empty() && uploads.is_empty() && files.is_empty() {
        None
    } else {
        let nonce = message
            .get("nonce")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        Some(FirstMessage {
            content,
            mentions,
            nonce,
            uploads,
            files,
        })
    };
    Plan::CreateThread {
        parent: parent.clone(),
        name,
        from_message,
        first,
    }
}

/// A Fluxer channel id as a Relay conversation.
pub fn conversation(
    ids: &dyn Ids,
    directory: &dyn Directory,
    channel: &str,
) -> Option<Conversation> {
    if let Some(group) = ids.relay_id(Kind::GroupDm, channel) {
        let server_id = directory.friends_server_id()?;
        return Some(Conversation {
            server_id,
            kind: ConversationKind::Channel(group),
            fluxer_id: channel.to_owned(),
        });
    }
    let split = |key: String| -> Option<(String, String)> {
        let (server, id) = key.split_once('/')?;
        Some((server.to_owned(), id.to_owned()))
    };
    if let Some((server_id, id)) = ids.relay_id(Kind::Channel, channel).and_then(split) {
        // A voice channel's text lives in its companion text channel.
        let id = directory
            .bootstrap(&server_id)
            .and_then(|server| {
                server
                    .channels
                    .iter()
                    .find(|c| c.voice_parent_id.as_deref() == Some(id.as_str()))
            })
            .map(|companion| companion.id.clone())
            .unwrap_or(id);
        return Some(Conversation {
            server_id,
            kind: ConversationKind::Channel(id),
            fluxer_id: channel.to_owned(),
        });
    }
    let (server_id, peer) = ids.relay_id(Kind::DmChannel, channel).and_then(split)?;
    Some(Conversation {
        server_id,
        kind: ConversationKind::Direct(peer),
        fluxer_id: channel.to_owned(),
    })
}

/// False for a channel Relay keeps no messages in (a voice channel without
/// a companion text channel). Unknown channels are left to the server.
fn has_text(directory: &dyn Directory, conversation: &Conversation) -> bool {
    let ConversationKind::Channel(id) = &conversation.kind else {
        return true;
    };
    directory
        .bootstrap(&conversation.server_id)
        .and_then(|server| server.channels.iter().find(|c| c.id == *id))
        .is_none_or(|channel| channel.kind == "text")
}

/// A Fluxer message id as the Relay message id, if it is on this server.
pub fn message(ids: &dyn Ids, conversation: &Conversation, id: &str) -> Option<String> {
    let key = ids.relay_id(Kind::Message, id)?;
    let (server, message) = key.split_once('/')?;
    (server == conversation.server_id).then(|| message.to_owned())
}

fn with_message(
    ids: &dyn Ids,
    conversation: &Conversation,
    id: &str,
    plan: impl FnOnce(String) -> Plan,
) -> Plan {
    match message(ids, conversation, id) {
        Some(message_id) => plan(message_id),
        None => Plan::Now(unknown_message()),
    }
}

fn history(request: &Request, ids: &mut dyn Ids, conversation: Conversation) -> Plan {
    let limit = request
        .query_value("limit")
        .and_then(|limit| limit.parse::<u32>().ok())
        .unwrap_or(50)
        .clamp(1, 100);
    let anchor = |name: &str| request.query_value(name).filter(|v| !v.is_empty());
    let page = if let Some(id) = anchor("around") {
        if id == conversation.fluxer_id {
            Some(Page::Oldest)
        } else {
            message(ids, &conversation, id).map(Page::Around)
        }
    } else if let Some(id) = anchor("before") {
        message(ids, &conversation, id).map(Page::Before)
    } else if let Some(id) = anchor("after") {
        message(ids, &conversation, id).map(Page::After)
    } else {
        Some(Page::Newest)
    };
    match page {
        Some(page) => Plan::History {
            conversation,
            page,
            limit,
        },
        // A cursor the bridge never handed out: nothing older or newer to show.
        None => Plan::Now(Response::ok(json!([]))),
    }
}

/// Fluxer's text to Relay's, with the mentioned Relay user ids.
fn relay_text(
    text: &str,
    ids: &dyn Ids,
    directory: &dyn Directory,
    conversation: &Conversation,
) -> (String, Vec<String>) {
    let server = conversation.server_id.as_str();
    let text = expressions::to_relay(text, ids, server, assets(directory, server));
    mentions::to_relay(
        &text,
        |flake| {
            let key = ids.relay_id(Kind::User, flake)?;
            let user_id = if key == OWN_USER_KEY {
                directory.own_user_id(server)?
            } else {
                let (owner, user) = key.split_once('/')?;
                if owner != server {
                    return None;
                }
                user.to_owned()
            };
            let member = directory.member(server, &user_id)?;
            Some((user_id, member.username))
        },
        |flake| {
            let key = ids.relay_id(Kind::Channel, flake)?;
            let (owner, channel) = key.split_once('/')?;
            if owner != server {
                return None;
            }
            directory.channel_name(server, channel)
        },
    )
}

/// The community's own emoji, stickers and other images.
fn assets<'a>(directory: &'a dyn Directory, server_id: &str) -> &'a [MediaAsset] {
    directory
        .bootstrap(server_id)
        .map_or(&[], |b| b.assets.as_slice())
}

fn send(
    request: &Request,
    ids: &dyn Ids,
    directory: &dyn Directory,
    conversation: Conversation,
) -> Plan {
    let body = &request.body;
    if body.is_null() && !request.raw.is_empty() {
        return Plan::Now(invalid(
            "attachments",
            "Files are uploaded first, then sent with the message.",
        ));
    }
    if body.get("tts").and_then(Value::as_bool) == Some(true) {
        return Plan::Now(invalid("tts", "Relay does not read messages aloud."));
    }
    let stickers: Vec<&str> = body
        .get("sticker_ids")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let saved = match body.get("favorite_meme_id").filter(|m| !m.is_null()) {
        Some(id) => match id.as_str().and_then(|id| inbox::saved_file(ids, id)) {
            Some(file) => Some(file),
            None => return Plan::Now(inbox::unknown_meme()),
        },
        None => None,
    };
    let nonce = body
        .get("nonce")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    // Fluxer's reference type 1 is a forward; a reply is 0 or left out.
    if body.pointer("/message_reference/type").and_then(Value::as_u64) == Some(1) {
        return forward(body, ids, directory, conversation, nonce);
    }
    let reply_to = match body
        .pointer("/message_reference/message_id")
        .and_then(Value::as_str)
    {
        Some(id) => match message(ids, &conversation, id) {
            Some(id) => Some(id),
            None => {
                return Plan::Now(invalid(
                    "message_reference",
                    "That message is not in this conversation.",
                ))
            }
        },
        None => None,
    };
    let uploads =
        upload_names(&json!({"uploads": body.get("attachments").cloned().unwrap_or(Value::Null)}));
    let (content, mentions) = if let Some(poll) = body.get("poll").filter(|p| !p.is_null()) {
        match RelayPoll::from_fluxer(poll) {
            Ok(poll) => (poll.content(), Vec::new()),
            Err(error) => return Plan::Now(invalid(error.path, error.message)),
        }
    } else {
        let text = body
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let (content, mentions) = relay_text(text, ids, directory, &conversation);
        let server = conversation.server_id.as_str();
        let own = assets(directory, server);
        let Some(content) = expressions::with_stickers(&content, &stickers, ids, server, own)
        else {
            return Plan::Now(invalid(
                "sticker_ids",
                "That sticker is not in this community.",
            ));
        };
        if content.trim().is_empty() && uploads.is_empty() && saved.is_none() {
            return Plan::Now(invalid("content", "The message is empty."));
        }
        if content.starts_with(polls::PREFIX) {
            return Plan::Now(invalid("content", "That text is reserved for polls."));
        }
        (content, mentions)
    };
    if content.chars().count() > MAX_MESSAGE_CHARS && !content.starts_with(polls::PREFIX) {
        return Plan::Now(invalid(
            "content",
            "A message can be up to 4000 characters.",
        ));
    }
    Plan::Send {
        conversation,
        content,
        mentions,
        reply_to,
        nonce,
        uploads,
        saved,
    }
}

fn forward(
    body: &Value,
    ids: &dyn Ids,
    directory: &dyn Directory,
    target: Conversation,
    nonce: String,
) -> Plan {
    let reference = &body["message_reference"];
    let text = |key: &str| reference.get(key).and_then(Value::as_str);
    let source = text("channel_id").and_then(|id| conversation(ids, directory, id));
    let Some(source) = source else {
        return Plan::Now(unknown_channel());
    };
    let Some(message_id) = text("message_id").and_then(|id| message(ids, &source, id)) else {
        return Plan::Now(unknown_message());
    };
    let list = |key: &str| reference.get(key).and_then(Value::as_array);
    let part = if let Some(files) = list("attachment_ids") {
        let files = files
            .iter()
            .map(|id| {
                let key = ids.relay_id(Kind::Attachment, id.as_str()?)?;
                let (server, id) = key.split_once('/')?;
                (server == source.server_id).then(|| id.to_owned())
            })
            .collect::<Option<Vec<_>>>();
        match files {
            Some(files) if !files.is_empty() => ForwardPart::Files(files),
            _ => return Plan::Now(invalid("message_reference", "That file is not in the message.")),
        }
    } else if list("embed_indices").is_some() {
        ForwardPart::Link
    } else {
        ForwardPart::Whole
    };
    Plan::Forward {
        conversation: target,
        source,
        message_id,
        part,
        nonce,
    }
}

fn edit(
    request: &Request,
    ids: &dyn Ids,
    directory: &dyn Directory,
    conversation: Conversation,
    id: &str,
) -> Plan {
    let Some(message_id) = message(ids, &conversation, id) else {
        return Plan::Now(unknown_message());
    };
    if request.body.get("attachments").is_some() && request.body.get("content").is_none() {
        return Plan::Now(Response::unsupported("changing files on a sent message"));
    }
    let Some(text) = request.body.get("content").and_then(Value::as_str) else {
        return Plan::Now(invalid("content", "The new text is missing."));
    };
    let (content, _mentions) = relay_text(text, ids, directory, &conversation);
    if content.trim().is_empty() {
        return Plan::Now(invalid("content", "The message is empty."));
    }
    if content.chars().count() > MAX_MESSAGE_CHARS {
        return Plan::Now(invalid(
            "content",
            "A message can be up to 4000 characters.",
        ));
    }
    if content.starts_with(polls::PREFIX) {
        return Plan::Now(invalid("content", "That text is reserved for polls."));
    }
    Plan::Edit {
        conversation,
        message_id,
        content,
    }
}

fn react(
    ids: &mut dyn Ids,
    directory: &dyn Directory,
    conversation: Conversation,
    id: &str,
    emoji: &str,
    active: bool,
) -> Plan {
    let Some(message_id) = message(ids, &conversation, id) else {
        return Plan::Now(unknown_message());
    };
    match decode_emoji(ids, directory, &conversation, emoji) {
        Some(emoji) => Plan::React {
            conversation,
            message_id,
            emoji,
            active,
        },
        None => Plan::Now(bad_emoji()),
    }
}

fn vote(request: &Request, ids: &mut dyn Ids, conversation: Conversation, id: &str) -> Plan {
    let Some(message_id) = message(ids, &conversation, id) else {
        return Plan::Now(unknown_message());
    };
    let Some(list) = request.body.get("answer_ids").and_then(Value::as_array) else {
        return Plan::Now(invalid("answer_ids", "The answers are missing."));
    };
    let mut answer_ids = Vec::new();
    for value in list {
        let number = value
            .as_i64()
            .or_else(|| value.as_str().and_then(|s| s.parse().ok()));
        match number {
            Some(number) => answer_ids.push(number),
            None => return Plan::Now(invalid("answer_ids", "An answer id is not a number.")),
        }
    }
    Plan::Vote {
        conversation,
        message_id,
        answer_ids,
    }
}

fn too_large(name: &str, size: u64, limit: u64) -> String {
    if limit == 0 {
        return "This server does not let you send files.".into();
    }
    // Rounded up and down, so that the two never read the same.
    let mb = |bytes: u64, up: bool| {
        let tenths = bytes as f64 * 10.0 / 1_048_576.0;
        (if up { tenths.ceil() } else { tenths.floor() }) / 10.0
    };
    // The limit is a little below a round number, since encryption adds bytes.
    let allowed = mb(limit + 64 * 1024, false);
    let size = mb(size, true).max(allowed + 0.1);
    format!("\"{name}\" is too large: it is {size:.1} MB, and this server takes files of up to {allowed} MB.")
}

fn prepare_uploads(
    request: &Request,
    directory: &dyn Directory,
    conversation: Conversation,
) -> Plan {
    let Some(files) = request.body.get("attachments").and_then(Value::as_array) else {
        return Plan::Now(invalid("attachments", "No files were named."));
    };
    let limit = directory.upload_limit(&conversation.server_id);
    let mut slots = Vec::new();
    for file in files {
        let text = |name: &str| {
            file.get(name)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let size = file.get("file_size").and_then(Value::as_u64).unwrap_or(0);
        if let Some(limit) = limit.filter(|limit| size > *limit) {
            // The page shows the words of a code that starts with RELAY_. Its
            // own text for this names Fluxer's limit, not this server's.
            return Plan::Now(Response::error(
                413,
                "RELAY_FILE_TOO_LARGE",
                &too_large(&text("filename"), size, limit),
            ));
        }
        let filename = text("filename");
        if filename.is_empty() {
            return Plan::Now(invalid("attachments", "A file has no name."));
        }
        let content_type = Some(text("content_type"))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "application/octet-stream".into());
        let client_id = match file.get("id") {
            Some(Value::String(id)) => id.clone(),
            Some(Value::Number(id)) => id.to_string(),
            _ => String::new(),
        };
        slots.push(UploadSlot {
            operation_id: uuid::Uuid::new_v4().to_string(),
            client_id,
            filename,
            size,
            content_type,
        });
    }
    Plan::PrepareUploads {
        conversation,
        slots,
    }
}

/// Fluxer's `PresignedAttachmentUploadResponseBody`: one single-part upload
/// per file, to a URL on the bridge. The path is relative to the API base:
/// the client's HTTP layer (`ChunkedAttachmentUploader.ts`) puts `/api/v1` in
/// front.
pub fn upload_plan_response(conversation: &Conversation, slots: &[UploadSlot]) -> Response {
    let attachments: Vec<Value> = slots
        .iter()
        .map(|slot| {
            json!({
                "upload_mode": "singlepart",
                "id": slot.client_id,
                "filename": slot.filename,
                "upload_filename": slot.operation_id,
                "upload_url": format!("/channels/{}/attachments/{UPLOAD_PATH}/{}", conversation.fluxer_id, slot.operation_id),
                "file_size": slot.size,
                "content_type": slot.content_type,
            })
        })
        .collect();
    Response::ok(json!({ "attachments": attachments }))
}

fn complete_uploads(request: &Request) -> Response {
    let uploads: Vec<Value> = upload_names(&request.body)
        .into_iter()
        .map(|name| json!({"upload_filename": name}))
        .collect();
    Response::ok(json!({ "uploads": uploads }))
}

/// `upload_filename`s under `uploads` (complete/abort) or a message's
/// `attachments`.
fn upload_names(body: &Value) -> Vec<String> {
    body.get("uploads")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.get("upload_filename").and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}

/// A reaction emoji from the path. Unicode emoji only for now: custom emoji
/// (`name:id`) wait for the expressions mapping, and poll votes go through
/// the poll route.
fn decode_emoji(
    ids: &dyn Ids,
    directory: &dyn Directory,
    conversation: &Conversation,
    segment: &str,
) -> Option<String> {
    let emoji = percent_decode(segment)?;
    if emoji.contains(':') {
        let server = conversation.server_id.as_str();
        return expressions::reaction_to_relay(&emoji, ids, server, assets(directory, server));
    }
    if emoji.is_empty()
        || emoji.len() > 64
        || polls::is_vote(&emoji)
        || emoji.chars().any(char::is_whitespace)
    {
        return None;
    }
    Some(emoji)
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = text.get(index + 1..index + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Fluxer's validation error shape, with the field it is about.
pub fn invalid(path: &str, message: &str) -> Response {
    Response {
        status: 400,
        body: json!({
            "code": "INVALID_FORM_BODY",
            "message": message,
            "errors": [{"path": path, "code": "INVALID", "message": message}],
        }),
    }
}

fn unknown_channel() -> Response {
    Response::error(
        404,
        "UNKNOWN_CHANNEL",
        "Relay does not know this conversation.",
    )
}

fn unknown_message() -> Response {
    Response::error(404, "UNKNOWN_MESSAGE", "Relay does not know this message.")
}

fn bad_emoji() -> Response {
    Response::error(400, "UNKNOWN_EMOJI", "Relay reactions are Unicode emoji.")
}

#[cfg(test)]
#[path = "routes_tests.rs"]
pub(crate) mod tests;
