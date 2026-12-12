//! Messaging routes outside one channel: previews of several conversations,
//! message search, the mention inbox, read marks, saved messages, saved
//! media ("memes"), favourite GIFs and GIF search.
//!
//! Like `routes`, this only plans; the wiring runs the plan and builds the
//! answer with the `*_response` helpers here.
use super::media;
use super::routes::{self, Conversation, Directory, Page, Plan};
use crate::ids::{Kind, EPOCH_MS, TIMESTAMP_SHIFT};
use crate::world::OWN_USER_KEY;
use crate::{Ids, Request, Response};
use serde_json::{json, Map, Value};

/// How many conversations one preview request may ask for.
pub const MAX_PREVIEWS: usize = 100;
/// Prefix of saved-media keys in the id map (`Kind::Other`).
pub const SAVED_MEDIA_KEY: &str = "messaging/saved-media/";

/// The last messages of one conversation, for the unread list and DM list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    pub conversation: Conversation,
    pub page: Page,
    pub limit: u32,
}

/// Which answer shape the preview request expects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewShape {
    /// `POST /channels/messages/bulk`: `{channels: [{channel_id, messages}]}`.
    Bulk,
    /// `POST /users/@me/preload-messages`: `{<channel id>: newest message}`.
    Preload,
}

/// Where a search looks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchArea {
    /// These conversations only.
    Conversations(Vec<Conversation>),
    /// Every conversation of these servers that the flags allow.
    Servers {
        server_ids: Vec<String>,
        channels: bool,
        directs: bool,
    },
    /// Every server this PC is signed in to.
    Everywhere { channels: bool, directs: bool },
}

/// Relay's `ContentKind` without the dependency on the client.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Content {
    #[default]
    Any,
    File,
    Image,
    Video,
    Link,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Author {
    /// The signed-in user, on whichever server is searched.
    Own,
    Member {
        server_id: String,
        user_id: String,
    },
}

/// A search Relay runs over what this PC can decrypt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchQuery {
    /// Lower-cased words to look for; empty finds everything the filters let
    /// through.
    pub text: String,
    pub area: SearchArea,
    pub author: Option<Author>,
    pub content: Content,
    pub since_ms: Option<u64>,
    pub until_ms: Option<u64>,
    /// From 1.
    pub page: u32,
    pub per_page: u32,
    pub oldest_first: bool,
}

impl SearchQuery {
    /// Hits needed before the asked page can be answered.
    pub fn hits_needed(&self) -> usize {
        self.page as usize * self.per_page as usize
    }

    /// The same search on any page, so the wiring can keep its cursors
    /// between pages.
    pub fn cache_key(&self) -> String {
        format!(
            "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{}",
            self.text,
            self.area,
            self.author,
            self.content,
            self.since_ms,
            self.until_ms,
            self.oldest_first
        )
    }
}

/// Where a saved-media file comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MemeSource {
    /// A decrypted attachment of a message. `None` takes the first image or
    /// video of the message.
    Attachment {
        conversation: Conversation,
        message_id: String,
        attachment_id: Option<String>,
    },
    /// A GIF link (Relay saves GIFs from its GIF backend).
    Url(String),
    /// The picture of a message's embed: its GIF, or its link preview's
    /// picture that Relay's core fetched through the community's host.
    Embed {
        conversation: Conversation,
        message_id: String,
        index: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GifQuery {
    Search(String),
    Trending,
    Featured,
    Suggest(String),
}

/// `None` when the path is not one of these routes.
pub fn route(request: &Request, ids: &mut dyn Ids, directory: &dyn Directory) -> Option<Plan> {
    let segments = request.segments();
    let method = request.method.as_str();
    let plan = match (method, segments.as_slice()) {
        ("POST", ["channels", "messages", "bulk"]) => bulk(request, ids, directory),
        ("POST", ["users", "@me", "preload-messages"]) => preload(request, ids, directory),
        ("POST", ["search", "messages"]) => search(request, ids, directory),
        ("GET", ["users", "@me", "mentions"]) => mentions(request, ids),
        ("DELETE", ["users", "@me", "mentions", id]) => match message_key(ids, id) {
            Some(key) => Plan::ForgetMentions {
                keys: vec![key],
                dismiss: true,
            },
            None => Plan::Now(Response::no_content()),
        },
        ("POST", ["users", "@me", "mentions", "read"]) => Plan::ForgetMentions {
            keys: id_list(&request.body["message_ids"])
                .filter_map(|id| message_key(ids, id))
                .collect(),
            dismiss: false,
        },
        ("POST", ["read-states", "ack"]) => ack(request, ids, directory),
        ("GET", ["users", "@me", "saved-messages"]) => Plan::SavedMessages {
            before: request
                .query_value("before")
                .and_then(|id| message_key(ids, id)),
            limit: limit(request, 25, 100),
        },
        ("POST", ["users", "@me", "saved-messages"]) => save_message(request, ids, directory),
        ("DELETE", ["users", "@me", "saved-messages", id]) => match message_key(ids, id) {
            Some(key) => Plan::UnsaveMessage { key },
            None => Plan::Now(Response::no_content()),
        },
        ("GET", ["users", "@me", "memes"]) => Plan::Memes,
        ("POST", ["users", "@me", "memes"]) => match request.body["url"].as_str() {
            Some(url) if !url.trim().is_empty() => Plan::SaveMeme {
                source: MemeSource::Url(url.trim().to_owned()),
                name: name(&request.body),
            },
            _ => Plan::Now(routes::invalid("url", "A link is needed.")),
        },
        ("POST", ["channels", channel, "messages", message, "memes"]) => {
            save_meme_from_message(request, ids, directory, channel, message)
        }
        ("PATCH", ["users", "@me", "memes", id]) => {
            match (saved_file(ids, id), name(&request.body)) {
                (Some(file), Some(name)) => Plan::RenameMeme { file, name },
                (None, _) => Plan::Now(unknown_meme()),
                (_, None) => Plan::Now(routes::invalid("name", "A name is needed.")),
            }
        }
        ("DELETE", ["users", "@me", "memes", id]) => match saved_file(ids, id) {
            Some(file) => Plan::DeleteMeme { file },
            None => Plan::Now(unknown_meme()),
        },
        ("POST", ["users", "@me", "favorite-gifs", "resolve"]) => Plan::Now(Response::ok(
            resolve_favorite_gifs(&directory.media_origin(), &request.body["urls"]),
        )),
        ("GET", ["gifs", kind]) => {
            let q = request.query_value("q").unwrap_or("").trim().to_owned();
            match *kind {
                "search" if q.is_empty() => Plan::Now(Response::ok(json!([]))),
                "search" => Plan::Gifs(GifQuery::Search(q)),
                "trending" => Plan::Gifs(GifQuery::Trending),
                "featured" => Plan::Gifs(GifQuery::Featured),
                "suggest" if q.is_empty() => Plan::Now(Response::ok(json!([]))),
                "suggest" => Plan::Gifs(GifQuery::Suggest(q)),
                _ => return None,
            }
        }
        // GIPHY's share counter: Relay never tells GIPHY what was sent.
        ("POST", ["gifs", "register-share"]) => Plan::Now(Response::no_content()),
        _ => return None,
    };
    Some(plan)
}

fn limit(request: &Request, default: u32, most: u32) -> u32 {
    request
        .query_value("limit")
        .and_then(|limit| limit.parse::<u32>().ok())
        .unwrap_or(default)
        .clamp(1, most)
}

fn id_list(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .map(|list| list.as_slice())
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str)
}

fn name(body: &Value) -> Option<String> {
    body["name"]
        .as_str()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| name.chars().take(100).collect())
}

/// A message snowflake as the Relay key `<server id>/<message id>`.
pub fn message_key(ids: &dyn Ids, snowflake: &str) -> Option<String> {
    ids.relay_id(Kind::Message, snowflake)
        .filter(|key| key.contains('/'))
}

/// When a snowflake was made, in ms since 1970.
pub fn snowflake_ms(snowflake: &str) -> Option<u64> {
    let number: u64 = snowflake.parse().ok()?;
    Some((number >> TIMESTAMP_SHIFT) + EPOCH_MS)
}

fn bulk(request: &Request, ids: &mut dyn Ids, directory: &dyn Directory) -> Plan {
    let mut wants = Vec::new();
    for entry in request.body["requests"]
        .as_array()
        .map(|list| list.as_slice())
        .unwrap_or_default()
        .iter()
        .take(MAX_PREVIEWS)
    {
        let Some(conversation) = entry["channel_id"]
            .as_str()
            .and_then(|channel| routes::conversation(&*ids, directory, channel))
        else {
            continue;
        };
        let anchor = |name: &str| {
            entry[name]
                .as_str()
                .and_then(|id| routes::message(&*ids, &conversation, id))
        };
        let page = match (anchor("around"), anchor("after")) {
            (Some(id), _) => Page::Around(id),
            (None, Some(id)) => Page::After(id),
            // An anchor the bridge never handed out: Fluxer retries without
            // one when the answer is empty, so answering empty is right.
            _ if entry["around"].is_string() || entry["after"].is_string() => continue,
            _ => Page::Newest,
        };
        let limit = entry["limit"].as_u64().unwrap_or(10).clamp(1, 50) as u32;
        wants.push(Preview {
            conversation,
            page,
            limit,
        });
    }
    if wants.is_empty() {
        return Plan::Now(Response::ok(json!({"channels": []})));
    }
    Plan::Previews {
        wants,
        shape: PreviewShape::Bulk,
    }
}

fn preload(request: &Request, ids: &mut dyn Ids, directory: &dyn Directory) -> Plan {
    let wants: Vec<Preview> = id_list(&request.body["channels"])
        .take(MAX_PREVIEWS)
        .filter_map(|channel| routes::conversation(&*ids, directory, channel))
        .map(|conversation| Preview {
            conversation,
            page: Page::Newest,
            limit: 1,
        })
        .collect();
    if wants.is_empty() {
        return Plan::Now(Response::ok(json!({})));
    }
    Plan::Previews {
        wants,
        shape: PreviewShape::Preload,
    }
}

/// The answer to a preview plan. `found` holds, per asked conversation, its
/// messages in Fluxer JSON, newest first (Fluxer's history order).
pub fn previews_response(shape: PreviewShape, found: Vec<(Conversation, Vec<Value>)>) -> Response {
    match shape {
        PreviewShape::Bulk => Response::ok(json!({
            "channels": found
                .into_iter()
                .map(|(conversation, messages)| json!({
                    "channel_id": conversation.fluxer_id,
                    "messages": messages,
                }))
                .collect::<Vec<_>>(),
        })),
        PreviewShape::Preload => {
            let mut map = Map::new();
            for (conversation, messages) in found {
                if let Some(newest) = messages.into_iter().next() {
                    map.insert(conversation.fluxer_id, newest);
                }
            }
            Response::ok(Value::Object(map))
        }
    }
}

/// Filters Relay cannot apply. A search that uses one is refused rather than
/// answered with results that ignore it.
const UNSUPPORTED_FILTERS: [&str; 20] = [
    "exclude_channel_id",
    "author_type",
    "exclude_author_type",
    "exclude_author_id",
    "mentions",
    "exclude_mentions",
    "pinned",
    "exclude_has",
    "embed_type",
    "exclude_embed_type",
    "embed_provider",
    "exclude_embed_provider",
    "link_hostname",
    "exclude_link_hostname",
    "attachment_filename",
    "exclude_attachment_filename",
    "attachment_extension",
    "exclude_attachment_extension",
    "contents",
    "mention_everyone",
];

fn is_set(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => false,
        Value::Array(list) => !list.is_empty(),
        Value::String(text) => !text.is_empty(),
        _ => true,
    }
}

fn strings(value: &Value) -> Vec<&str> {
    match value {
        Value::String(one) => vec![one.as_str()],
        other => id_list(other).collect(),
    }
}

fn search(request: &Request, ids: &mut dyn Ids, directory: &dyn Directory) -> Plan {
    let body = &request.body;
    for filter in UNSUPPORTED_FILTERS {
        // Fluxer sends one search term in `contents` when there is only one.
        if filter == "contents" && strings(&body[filter]).len() <= 1 {
            continue;
        }
        if is_set(&body[filter]) {
            return Plan::Now(routes::invalid(
                filter,
                "Relay cannot search with this filter yet.",
            ));
        }
    }
    let mut words: Vec<&str> = strings(&body["content"]);
    words.extend(strings(&body["contents"]));
    words.extend(strings(&body["exact_phrases"]));
    let text = words
        .iter()
        .map(|word| word.trim())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();

    let mut content = Content::Any;
    let has = strings(&body["has"]);
    if has.len() > 1 {
        return Plan::Now(routes::invalid(
            "has",
            "Relay can search for one kind of content at a time.",
        ));
    }
    if let Some(kind) = has.first() {
        content = match *kind {
            "image" => Content::Image,
            "video" => Content::Video,
            "link" => Content::Link,
            "file" => Content::File,
            _ => {
                return Plan::Now(routes::invalid(
                    "has",
                    "Relay cannot search for this kind of content yet.",
                ))
            }
        };
    }

    let authors = strings(&body["author_id"]);
    let author = match authors.as_slice() {
        [] => None,
        [one] => match ids.relay_id(Kind::User, one) {
            Some(key) if key == OWN_USER_KEY => Some(Author::Own),
            Some(key) => key.split_once('/').map(|(server, user)| Author::Member {
                server_id: server.to_owned(),
                user_id: user.to_owned(),
            }),
            // Nobody this PC knows: nothing can match.
            None => return Plan::Now(search_response(Vec::new(), Vec::new(), 0, 1, 25)),
        },
        _ => {
            return Plan::Now(routes::invalid(
                "author_id",
                "Relay can search for one author at a time.",
            ))
        }
    };

    let area = match search_area(body, ids, directory) {
        Ok(area) => area,
        Err(response) => return Plan::Now(response),
    };
    let per_page = body["hits_per_page"].as_u64().unwrap_or(25).clamp(1, 100) as u32;
    let page = body["page"].as_u64().unwrap_or(1).clamp(1, 1000) as u32;
    let bound = |name: &str| body[name].as_str().and_then(snowflake_ms);
    Plan::Search(Box::new(SearchQuery {
        text,
        area,
        author,
        content,
        since_ms: bound("min_id"),
        until_ms: bound("max_id"),
        page,
        per_page,
        oldest_first: body["sort_order"].as_str() == Some("asc"),
    }))
}

fn search_area(
    body: &Value,
    ids: &mut dyn Ids,
    directory: &dyn Directory,
) -> Result<SearchArea, Response> {
    let mut channels = strings(&body["channel_ids"]);
    channels.extend(strings(&body["channel_id"]));
    channels.sort_unstable();
    channels.dedup();
    if !channels.is_empty() {
        let found: Vec<Conversation> = channels
            .iter()
            .filter_map(|channel| routes::conversation(&*ids, directory, channel))
            .collect();
        if found.is_empty() {
            return Err(Response::error(404, "UNKNOWN_CHANNEL", "Unknown channel"));
        }
        return Ok(SearchArea::Conversations(found));
    }
    let scope = body["scope"].as_str().unwrap_or("current");
    let everywhere = |channels, directs| Ok(SearchArea::Everywhere { channels, directs });
    match scope {
        "all_dms" | "open_dms" => everywhere(false, true),
        "all_guilds" => everywhere(true, false),
        "all" | "open_dms_and_all_guilds" => everywhere(true, true),
        _ => {
            if let Some(server) = body["context_guild_id"]
                .as_str()
                .and_then(|guild| ids.relay_id(Kind::Community, guild))
            {
                return Ok(SearchArea::Servers {
                    server_ids: vec![server],
                    channels: true,
                    directs: false,
                });
            }
            if let Some(conversation) = body["context_channel_id"]
                .as_str()
                .and_then(|channel| routes::conversation(&*ids, directory, channel))
            {
                return Ok(SearchArea::Conversations(vec![conversation]));
            }
            everywhere(true, true)
        }
    }
}

/// The answer to a search: one page of hits in Fluxer JSON and the channels
/// they are in.
pub fn search_response(
    messages: Vec<Value>,
    channels: Vec<Value>,
    total: usize,
    page: u32,
    per_page: u32,
) -> Response {
    Response::ok(json!({
        "messages": messages,
        "channels": channels,
        "total": total,
        "hits_per_page": per_page,
        "page": page,
    }))
}

fn mentions(request: &Request, ids: &mut dyn Ids) -> Plan {
    Plan::Mentions {
        server_id: request
            .query_value("guild_id")
            .and_then(|guild| ids.relay_id(Kind::Community, guild)),
        before_ms: request.query_value("before").and_then(snowflake_ms),
        limit: limit(request, 25, 100),
    }
}

fn ack(request: &Request, ids: &mut dyn Ids, directory: &dyn Directory) -> Plan {
    let mut entries = Vec::new();
    for entry in request.body["read_states"]
        .as_array()
        .map(|list| list.as_slice())
        .unwrap_or_default()
    {
        let Some(conversation) = entry["channel_id"]
            .as_str()
            .and_then(|channel| routes::conversation(&*ids, directory, channel))
        else {
            continue;
        };
        let Some((message, message_id)) = entry["message_id"].as_str().and_then(|id| {
            routes::message(&*ids, &conversation, id).map(|relay| (id.to_owned(), relay))
        }) else {
            continue;
        };
        let channel = entry["channel_id"].as_str().unwrap_or_default().to_owned();
        entries.push(Acked {
            conversation,
            message_id,
            channel,
            message,
        });
    }
    if entries.is_empty() {
        return Plan::Now(ack_response(&[]));
    }
    Plan::Ack { entries }
}

/// One read mark from `POST /read-states/ack`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acked {
    pub conversation: Conversation,
    /// Relay's message id.
    pub message_id: String,
    /// Fluxer's channel and message ids, as the client sent them.
    pub channel: String,
    pub message: String,
}

/// The answer to `POST /read-states/ack`: the client reads `read_states`
/// back as the authoritative marks. Mentions up to the mark are read.
pub fn ack_response(entries: &[Acked]) -> Response {
    let read_states: Vec<Value> = entries
        .iter()
        .map(|entry| {
            json!({
                "id": entry.channel,
                "mention_count": 0,
                "last_message_id": entry.message,
                "last_pin_timestamp": null,
            })
        })
        .collect();
    Response::ok(json!({ "read_states": read_states }))
}

fn save_message(request: &Request, ids: &mut dyn Ids, directory: &dyn Directory) -> Plan {
    let Some(conversation) = request.body["channel_id"]
        .as_str()
        .and_then(|channel| routes::conversation(&*ids, directory, channel))
    else {
        return Plan::Now(Response::error(404, "UNKNOWN_CHANNEL", "Unknown channel"));
    };
    match request.body["message_id"]
        .as_str()
        .and_then(|id| routes::message(&*ids, &conversation, id))
    {
        Some(message_id) => Plan::SaveMessage {
            conversation,
            message_id,
        },
        None => Plan::Now(Response::error(404, "UNKNOWN_MESSAGE", "Unknown message")),
    }
}

/// One saved-messages entry. `message` is `None` when Relay could not load
/// or decrypt it any more.
pub fn saved_entry(message_snowflake: &str, channel_id: &str, message: Option<Value>) -> Value {
    json!({
        "id": message_snowflake,
        "channel_id": channel_id,
        "message_id": message_snowflake,
        "status": if message.is_some() { "available" } else { "missing_permissions" },
        "message": message,
    })
}

fn save_meme_from_message(
    request: &Request,
    ids: &mut dyn Ids,
    directory: &dyn Directory,
    channel: &str,
    message: &str,
) -> Plan {
    let Some(conversation) = routes::conversation(&*ids, directory, channel) else {
        return Plan::Now(Response::error(404, "UNKNOWN_CHANNEL", "Unknown channel"));
    };
    let Some(message_id) = routes::message(&*ids, &conversation, message) else {
        return Plan::Now(Response::error(404, "UNKNOWN_MESSAGE", "Unknown message"));
    };
    let attachment_id = match request.body["attachment_id"].as_str() {
        Some(id) => match ids
            .relay_id(Kind::Attachment, id)
            .as_deref()
            .and_then(|key| key.split_once('/'))
            .filter(|(server, _)| *server == conversation.server_id)
        {
            Some((_, attachment)) => Some(attachment.to_owned()),
            None => return Plan::Now(routes::invalid("attachment_id", "Unknown file.")),
        },
        None => match request.body["embed_index"].as_u64() {
            Some(index) => {
                return Plan::SaveMeme {
                    source: MemeSource::Embed {
                        conversation,
                        message_id,
                        index,
                    },
                    name: name(&request.body),
                }
            }
            None => None,
        },
    };
    Plan::SaveMeme {
        source: MemeSource::Attachment {
            conversation,
            message_id,
            attachment_id,
        },
        name: name(&request.body),
    }
}

/// The saved-media file behind a meme id.
pub fn saved_file(ids: &dyn Ids, snowflake: &str) -> Option<String> {
    ids.relay_id(Kind::Other, snowflake)?
        .strip_prefix(SAVED_MEDIA_KEY)
        .map(str::to_owned)
}

pub(crate) fn unknown_meme() -> Response {
    Response::error(404, "UNKNOWN_FAVORITE_MEME", "Unknown saved media")
}

/// A file in the saved-media folder, as the wiring reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedFile {
    /// The file name in the folder; also its key.
    pub file: String,
    pub size: u64,
    pub content_type: String,
    pub modified_ms: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// The Relay attachment it was saved from, when known.
    pub attachment_id: Option<String>,
}

/// Most saved-media files listed (newest first).
pub const MAX_SAVED_MEDIA: usize = 500;

/// The type of a saved-media file by its extension. `None` for files that
/// are not pictures or videos; those are not listed.
pub fn saved_content_type(file: &str) -> Option<&'static str> {
    let extension = file.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        _ => return None,
    })
}

/// A file name that is safe in any folder, the same rule as the classic
/// window's saved media (`host_chat_ui::safe_file_name`).
pub fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .take(80)
        .collect();
    let cleaned = cleaned.trim_matches(|c| c == '.' || c == ' ').to_owned();
    if cleaned.is_empty() {
        "media".into()
    } else {
        cleaned
    }
}

/// The file a saved attachment gets. Without a name it is the classic
/// window's name, so both windows see the same file as already saved.
pub fn saved_name(attachment_id: &str, attachment_name: &str, wanted: Option<&str>) -> String {
    match wanted.map(str::trim).filter(|n| !n.is_empty()) {
        Some(name) => with_extension_of(attachment_name, name),
        None => {
            let short: String = attachment_id
                .chars()
                .filter(char::is_ascii_alphanumeric)
                .take(8)
                .collect();
            format!("{short}-{}", safe_file_name(attachment_name))
        }
    }
}

/// The classic window's name for a kept GIPHY GIF.
pub fn saved_gif_name(gif_id: &str) -> String {
    format!("giphy-{}.gif", safe_file_name(gif_id))
}

/// The name for a kept link-preview picture (always PNG, as the bridge
/// serves it), from the page's host when there is one.
pub fn saved_preview_name(link: &str, key: &str) -> String {
    let rest = link.split_once("://").map_or("", |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    let host = host.split(':').next().unwrap_or_default();
    let host = host.trim_start_matches("www.");
    let short: String = key.chars().take(6).collect();
    if host.is_empty() {
        format!("preview-{short}.png")
    } else {
        format!("{}-{short}.png", safe_file_name(host))
    }
}

/// `file` renamed to `name`, keeping its extension.
pub fn renamed(file: &str, name: &str) -> String {
    with_extension_of(file, name)
}

fn with_extension_of(file: &str, name: &str) -> String {
    let stem = safe_file_name(name);
    match file.rsplit_once('.') {
        Some((_, extension)) if !extension.is_empty() => {
            let extension = safe_file_name(extension);
            let suffix = format!(".{}", extension.to_ascii_lowercase());
            if stem.to_ascii_lowercase().ends_with(&suffix) {
                stem
            } else {
                format!("{stem}.{extension}")
            }
        }
        _ => stem,
    }
}

/// A saved-media file as Fluxer's `FavoriteMemeResponse`.
pub fn meme_json(ids: &mut dyn Ids, origin: &str, saved: &SavedFile) -> Value {
    let id = ids.snowflake(
        Kind::Other,
        &format!("{SAVED_MEDIA_KEY}{}", saved.file),
        saved.modified_ms,
    );
    let own = ids.snowflake(Kind::User, OWN_USER_KEY, saved.modified_ms);
    let name = saved
        .file
        .rsplit_once('.')
        .map_or(saved.file.as_str(), |(stem, _)| stem);
    json!({
        "id": id,
        "user_id": own,
        "name": name,
        "alt_text": null,
        "tags": [],
        "attachment_id": id,
        "filename": saved.file,
        "content_type": saved.content_type,
        "content_hash": saved.attachment_id.as_deref().map(media::content_hash),
        "size": saved.size,
        "width": saved.width,
        "height": saved.height,
        "duration": null,
        "url": media::saved_url(origin, &id),
        "is_gifv": false,
        "gif_slug": null,
        "gif_provider": null,
        "media": null,
        "placeholder": null,
        "nsfw": false,
    })
}

/// A GIF from Relay's GIF backend (`online_gifs::Gif`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GifItem {
    pub id: String,
    pub title: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// GIPHY's `fixed_width` size, which Relay's backend loads.
const GIF_WIDTH: u32 = 200;

/// The link a sent GIF carries, the same as the egui client sends
/// (`online_gifs::Gif::link`).
pub fn gif_link(id: &str) -> String {
    format!("https://giphy.com/gifs/{id}")
}

/// A GIPHY link as its GIF id (`online_gifs::message_id`).
pub fn gif_id(link: &str) -> Option<String> {
    let rest = link.trim().strip_prefix("https://giphy.com/gifs/")?;
    let rest = rest.split(['?', '#']).next()?;
    if rest.is_empty() || rest.contains('/') {
        return None;
    }
    let id = rest.rsplit('-').next()?;
    (!id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| id.to_owned())
}

/// A GIF as Fluxer's `Gif`. Every picture URL is on the bridge's origin, so
/// the WebView never contacts GIPHY.
pub fn gif_json(origin: &str, gif: &GifItem) -> Value {
    let width = gif.width.unwrap_or(GIF_WIDTH);
    let height = gif.height.unwrap_or(GIF_WIDTH);
    let src = media::gif_url(origin, &gif.id);
    let format = json!({"src": src, "proxy_src": src, "width": width, "height": height});
    json!({
        "id": gif.id,
        "slug": gif.id,
        "provider": "giphy",
        "title": gif.title,
        "url": gif_link(&gif.id),
        "src": src,
        "proxy_src": src,
        "width": width,
        "height": height,
        "media": {"gif": format.clone(), "tinygif": format},
        "placeholder": null,
    })
}

/// The answer to a GIF plan.
pub fn gifs_response(origin: &str, query: &GifQuery, gifs: &[GifItem]) -> Response {
    let list: Vec<Value> = gifs.iter().map(|gif| gif_json(origin, gif)).collect();
    match query {
        GifQuery::Featured => Response::ok(json!({"categories": [], "gifs": list})),
        GifQuery::Suggest(_) => Response::ok(json!(gifs
            .iter()
            .map(|gif| gif.title.clone())
            .filter(|title| !title.is_empty())
            .collect::<Vec<_>>())),
        _ => Response::ok(Value::Array(list)),
    }
}

/// Favourite GIFs live in the client's own settings; resolving only turns
/// GIPHY links into the bridge's picture URLs. Other links are left out.
pub fn resolve_favorite_gifs(origin: &str, urls: &Value) -> Value {
    let entries: Vec<Value> = id_list(urls)
        .take(500)
        .filter_map(|url| {
            let id = gif_id(url)?;
            let src = media::gif_url(origin, &id);
            let format =
                json!({"src": src, "proxy_src": src, "width": GIF_WIDTH, "height": GIF_WIDTH});
            Some(json!({
                "url": url,
                "proxy_url": src,
                "width": GIF_WIDTH,
                "height": GIF_WIDTH,
                "media": {"gif": format},
                "content_type": "image/gif",
                "placeholder": null,
            }))
        })
        .collect();
    json!({ "entries": entries })
}

/// `RECENT_MENTION_DELETE` after a mention was dismissed.
pub fn mention_deleted(message_snowflake: &str) -> crate::Dispatch {
    crate::Dispatch {
        event: "RECENT_MENTION_DELETE",
        data: json!({"message_id": message_snowflake}),
    }
}

/// `SAVED_MESSAGE_CREATE` after a save. Fluxer sends the message itself
/// (`messaging/events/SavedMessageCreate.ts`), not the list entry.
pub fn saved_created(message: Value) -> crate::Dispatch {
    crate::Dispatch {
        event: "SAVED_MESSAGE_CREATE",
        data: message,
    }
}

/// `SAVED_MESSAGE_DELETE` after a save was removed.
pub fn saved_deleted(message_snowflake: &str) -> crate::Dispatch {
    crate::Dispatch {
        event: "SAVED_MESSAGE_DELETE",
        data: json!({"message_id": message_snowflake}),
    }
}

/// `FAVORITE_MEME_CREATE`/`_UPDATE`/`_DELETE`.
pub fn meme_event(event: &'static str, meme: Value) -> crate::Dispatch {
    crate::Dispatch { event, data: meme }
}

#[cfg(test)]
#[path = "inbox_tests.rs"]
mod tests;
