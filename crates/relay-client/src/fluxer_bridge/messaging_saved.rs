//! Saved media ("memes" in Fluxer's client): the same folder on this PC as
//! the classic window's saved media, `<data dir>/saved-media`. Files are
//! listed, served, saved from a message or a GIF, renamed, deleted and sent.
//! Nothing here goes to a server except a file the user sends, which goes
//! through Relay's normal (encrypted) upload.

use crate::fluxer_bridge::{Bytes, Core, Outcome};
use crate::network::{Command, Target};
use relay_fluxer_bridge::engine::Ticket;
use relay_fluxer_bridge::messaging::inbox::{self, MemeSource, SavedFile};
use relay_fluxer_bridge::messaging::media;
use relay_fluxer_bridge::messaging::routes::Conversation;
use relay_fluxer_bridge::Response;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The classic window's folder name, next to `preferences.json`.
const FOLDER: &str = "saved-media";
/// Larger files are not served or sent from the folder.
const MAX_FILE_BYTES: u64 = 100 * 1024 * 1024;

/// A file being saved: the page's request and the file name it gets.
struct Saving {
    ticket: Ticket,
    file: String,
    /// The Relay attachment saved, remembered so its message shows it saved.
    attachment_id: Option<String>,
}

/// A message waiting for files sent from memory to upload.
struct Sending {
    ticket: Ticket,
    server_id: String,
    target: Target,
    content: String,
    mentions: Vec<String>,
    reply_to: Option<String>,
    client_id: String,
    /// Files uploaded before, then one slot per file in order.
    attachment_ids: Vec<String>,
    slots: Vec<Option<String>>,
    left: usize,
    error: Option<String>,
}

/// A message to send with files that are only in memory.
pub(super) struct Outgoing {
    pub conversation: Conversation,
    pub content: String,
    pub mentions: Vec<String>,
    pub reply_to: Option<String>,
    pub client_id: String,
    pub attachment_ids: Vec<String>,
    pub files: Vec<(String, zeroize::Zeroizing<Vec<u8>>)>,
}

#[derive(Default)]
struct State {
    /// Attachment downloads for saves, by request id.
    saves: HashMap<u64, Saving>,
    /// GIF id to saves waiting for the GIF to load.
    gif_saves: HashMap<String, Vec<Saving>>,
    /// Messages waiting for their files' uploads, by group.
    sends: HashMap<u64, Sending>,
    /// Upload operation id -> its group and slot.
    operations: HashMap<String, (u64, usize)>,
    next_group: u64,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|state| f(&mut state.borrow_mut()))
}

fn folder(core: &Core) -> PathBuf {
    core.data_dir().join(FOLDER)
}

/// A folder entry as the pure layer's `SavedFile`; `None` for anything that
/// is not a picture or video file.
fn saved_file(path: &Path) -> Option<SavedFile> {
    let file = path.file_name()?.to_str()?.to_owned();
    let content_type = inbox::saved_content_type(&file)?;
    let meta = std::fs::metadata(path).ok().filter(|m| m.is_file())?;
    let modified_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64);
    // Only the header is read for the size.
    let size = content_type
        .starts_with("image/")
        .then(|| {
            image::io::Reader::open(path)
                .ok()?
                .with_guessed_format()
                .ok()?
                .into_dimensions()
                .ok()
        })
        .flatten();
    Some(SavedFile {
        file,
        size: meta.len(),
        content_type: content_type.to_owned(),
        modified_ms,
        width: size.map(|(w, _)| w),
        height: size.map(|(_, h)| h),
        attachment_id: None,
    })
}

fn meme(core: &mut Core, saved: &SavedFile) -> Value {
    let origin = core.origin().to_owned();
    let mut saved = saved.clone();
    saved.attachment_id =
        super::with_local(core, |local| local.saved_media.get(&saved.file).cloned());
    inbox::meme_json(core.ids(), &origin, &saved)
}

/// Remembers (or forgets) which attachment a file was saved from.
fn remember(core: &mut Core, file: &str, attachment_id: Option<String>) {
    super::with_local(core, |local| match attachment_id {
        Some(id) => local.saved_media.insert(file.to_owned(), id),
        None => local.saved_media.remove(file),
    });
    super::store_local(core);
}

fn meme_of(core: &mut Core, file: &str) -> Option<Value> {
    let saved = saved_file(&folder(core).join(file))?;
    Some(meme(core, &saved))
}

/// `GET /users/@me/memes`: the folder, newest first.
pub(super) fn list(core: &mut Core) -> Outcome {
    Outcome::Now(Response::ok(Value::Array(values(core))))
}

/// The folder as READY's `favorite_memes`, which the picker shows.
pub(super) fn ready(core: &mut Core, ready: &mut Value) {
    if let Some(ready) = ready.as_object_mut() {
        ready.insert("favorite_memes".into(), Value::Array(values(core)));
    }
}

fn values(core: &mut Core) -> Vec<Value> {
    let mut files: Vec<SavedFile> = std::fs::read_dir(folder(core))
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|entry| saved_file(&entry.path()))
                .collect()
        })
        .unwrap_or_default();
    files.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms).then(a.file.cmp(&b.file)));
    files.truncate(inbox::MAX_SAVED_MEDIA);
    files.iter().map(|saved| meme(core, saved)).collect()
}

/// Reads a saved file, `None` when it is missing, too large or not media.
fn read(core: &Core, file: &str) -> Option<(String, Vec<u8>)> {
    let path = folder(core).join(file);
    let content_type = inbox::saved_content_type(file)?;
    let meta = std::fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
        return None;
    }
    Some((content_type.to_owned(), std::fs::read(&path).ok()?))
}

/// `/media/saved/<snowflake>`.
pub(super) fn serve(core: &mut Core, snowflake: &str) -> Bytes {
    let file = inbox::saved_file(&*core.ids(), snowflake);
    match file.and_then(|file| read(core, &file)) {
        Some((content_type, bytes)) => Bytes {
            status: 200,
            content_type,
            bytes: zeroize::Zeroizing::new(bytes),
        },
        None => super::media_failed(404),
    }
}

/// Writes `bytes` as `file` (through a temporary file) and tells the page.
fn write(core: &mut Core, file: &str, attachment_id: Option<String>, bytes: &[u8]) -> Response {
    let root = folder(core);
    let path = root.join(file);
    let temporary = root.join(format!(".{file}.tmp"));
    let written = std::fs::create_dir_all(&root)
        .and_then(|()| std::fs::write(&temporary, bytes))
        .and_then(|()| std::fs::rename(&temporary, &path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
        return Response::error(500, "SAVE_FAILED", "Relay could not keep the file.");
    }
    remember(core, file, attachment_id);
    match meme_of(core, file) {
        Some(value) => {
            core.dispatch(inbox::meme_event("FAVORITE_MEME_CREATE", value.clone()));
            Response::ok(value)
        }
        None => Response::error(500, "SAVE_FAILED", "Relay could not keep the file."),
    }
}

/// A file already in the folder is answered as it is.
fn already_saved(core: &mut Core, file: &str) -> Option<Response> {
    folder(core)
        .join(file)
        .is_file()
        .then(|| meme_of(core, file).map(Response::ok))
        .flatten()
}

fn not_media() -> Response {
    Response::error(
        400,
        "INVALID_FORM_BODY",
        "Only pictures and videos can be kept in saved media.",
    )
}

/// `POST .../memes`: from a message's file or from a GIF.
pub(super) fn save(core: &mut Core, source: MemeSource, name: Option<String>) -> Outcome {
    match source {
        MemeSource::Attachment {
            conversation,
            message_id,
            attachment_id,
        } => save_attachment(core, conversation, &message_id, attachment_id, name),
        MemeSource::Url(link) => save_gif(core, &link, name),
        MemeSource::Embed {
            conversation,
            message_id,
            index,
        } => save_embed(core, conversation, &message_id, index, name),
    }
}

/// A message's one embed: the GIF its link shows, or the link preview's
/// picture, which is still in memory from being shown.
fn save_embed(
    core: &mut Core,
    conversation: Conversation,
    message_id: &str,
    index: u64,
    name: Option<String>,
) -> Outcome {
    let target = super::target_of(&conversation);
    let Some(message) = super::cached(&conversation.server_id, &target, message_id) else {
        return Outcome::Now(super::unknown_message());
    };
    let Some(link) = super::first_link(&message.content).filter(|_| index == 0) else {
        return Outcome::Now(not_media());
    };
    if inbox::gif_id(&link).is_some() {
        return save_gif(core, &link, name);
    }
    let key = relay_fluxer_bridge::messaging::embeds::preview_key(&link);
    let Some(picture) = super::preview_picture(&key).filter(|p| p.status == 200) else {
        return Outcome::Now(Response::error(
            404,
            "UNKNOWN_EMBED",
            "The preview picture is no longer loaded. Open the message again and retry.",
        ));
    };
    let file = match name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
        Some(name) => inbox::renamed("x.png", name),
        None => inbox::saved_preview_name(&link, &key),
    };
    if let Some(answer) = already_saved(core, &file) {
        return Outcome::Now(answer);
    }
    Outcome::Now(write(core, &file, None, &picture.bytes))
}

fn save_attachment(
    core: &mut Core,
    conversation: Conversation,
    message_id: &str,
    attachment_id: Option<String>,
    name: Option<String>,
) -> Outcome {
    let target = super::target_of(&conversation);
    let Some(message) = super::cached(&conversation.server_id, &target, message_id) else {
        return Outcome::Now(super::unknown_message());
    };
    let attachment = message
        .attachments
        .into_iter()
        .find(|a| match &attachment_id {
            Some(id) => a.id == *id,
            None => !media::is_voice(a) && inbox::saved_content_type(&a.name).is_some(),
        });
    let Some(attachment) = attachment else {
        return Outcome::Now(not_media());
    };
    if media::is_voice(&attachment) || inbox::saved_content_type(&attachment.name).is_none() {
        return Outcome::Now(not_media());
    }
    let file = inbox::saved_name(&attachment.id, &attachment.name, name.as_deref());
    if let Some(answer) = already_saved(core, &file) {
        return Outcome::Now(answer);
    }
    let server_id = conversation.server_id.clone();
    // The picture may still be in memory from being shown.
    if let Some(kept) = super::kept_picture(&format!("{server_id}/{}", attachment.id)) {
        return Outcome::Now(write(core, &file, Some(attachment.id), &kept.bytes));
    }
    let Some(origin) = super::origin(core, &server_id) else {
        return Outcome::Now(super::not_connected());
    };
    let request_id = core.request_id();
    let ticket = core.defer();
    let attachment_id = Some(attachment.id.clone());
    let command = Command::FetchAttachmentBytes {
        origin,
        attachment,
        request_id,
    };
    if let Err(response) = core.on_server(&server_id, command) {
        core.complete(ticket, response);
        return Outcome::Later(ticket);
    }
    state(|state| {
        state.saves.insert(
            request_id,
            Saving {
                ticket,
                file,
                attachment_id,
            },
        )
    });
    Outcome::Later(ticket)
}

fn save_gif(core: &mut Core, link: &str, name: Option<String>) -> Outcome {
    let Some(id) = inbox::gif_id(link) else {
        return Outcome::Now(Response::unsupported("saving media from this link"));
    };
    let file = match name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
        Some(name) => inbox::renamed("x.gif", name),
        None => inbox::saved_gif_name(&id),
    };
    if let Some(answer) = already_saved(core, &file) {
        return Outcome::Now(answer);
    }
    if let Some(kept) = super::kept_picture(&format!("gif/{id}")) {
        return Outcome::Now(write(core, &file, None, &kept.bytes));
    }
    // Loaded like a GIF the page shows; `gif_loaded` finishes the save.
    let ticket = core.defer();
    super::queue_gif(&id);
    state(|state| {
        state.gif_saves.entry(id.clone()).or_default().push(Saving {
            ticket,
            file,
            attachment_id: None,
        })
    });
    super::pump_gifs(core);
    Outcome::Later(ticket)
}

/// A GIF finished loading (or failed): finishes saves waiting for it.
pub(super) fn gif_loaded(core: &mut Core, id: &str, answer: &Bytes) {
    let saves = state(|state| state.gif_saves.remove(id)).unwrap_or_default();
    for saving in saves {
        let response = if answer.status == 200 {
            write(core, &saving.file, None, &answer.bytes)
        } else {
            Response::error(502, "GIF_UNAVAILABLE", "The GIF could not be loaded.")
        };
        core.complete(saving.ticket, response);
    }
}

/// Whether the GIF is wanted only by saves (nobody shows it).
pub(super) fn wants_gif(id: &str) -> bool {
    state(|state| state.gif_saves.contains_key(id))
}

/// Who waits for files that are being uploaded for a message.
pub(super) fn sending() -> Vec<Ticket> {
    state(|state| state.sends.values().map(|sending| sending.ticket).collect())
}

/// Who waits for a file that is being fetched for a save.
pub(super) fn saving(request_id: u64) -> Option<Ticket> {
    state(|state| state.saves.get(&request_id).map(|saving| saving.ticket))
}

/// An attachment download for a save arrived; `false` when it is not one.
pub(super) fn bytes_arrived(core: &mut Core, request_id: u64, result: Result<&[u8], &str>) -> bool {
    let Some(saving) = state(|state| state.saves.remove(&request_id)) else {
        return false;
    };
    let response = match result {
        Ok(bytes) => write(core, &saving.file, saving.attachment_id, bytes),
        Err(error) => super::failed(error),
    };
    core.complete(saving.ticket, response);
    true
}

/// `PATCH /users/@me/memes/<id>`: renames the file. Its id follows the file
/// name, so the page is told the old one went and the new one came.
pub(super) fn rename(core: &mut Core, file: &str, name: &str) -> Outcome {
    let new = inbox::renamed(file, name);
    if new == file {
        return Outcome::Now(match meme_of(core, file) {
            Some(value) => Response::ok(value),
            None => unknown(),
        });
    }
    let root = folder(core);
    let Some(old) = meme_of(core, file) else {
        return Outcome::Now(unknown());
    };
    if root.join(&new).exists() {
        return Outcome::Now(Response::error(
            400,
            "INVALID_FORM_BODY",
            "Saved media with that name already exists.",
        ));
    }
    if std::fs::rename(root.join(file), root.join(&new)).is_err() {
        return Outcome::Now(Response::error(
            500,
            "SAVE_FAILED",
            "Relay could not rename the file.",
        ));
    }
    let source = super::with_local(core, |local| local.saved_media.remove(file));
    remember(core, &new, source);
    core.dispatch(inbox::meme_event(
        "FAVORITE_MEME_DELETE",
        json!({"id": old["id"]}),
    ));
    Outcome::Now(match meme_of(core, &new) {
        Some(value) => {
            core.dispatch(inbox::meme_event("FAVORITE_MEME_CREATE", value.clone()));
            Response::ok(value)
        }
        None => unknown(),
    })
}

/// `DELETE /users/@me/memes/<id>`.
pub(super) fn delete(core: &mut Core, file: &str) -> Outcome {
    let Some(old) = meme_of(core, file) else {
        return Outcome::Now(unknown());
    };
    if std::fs::remove_file(folder(core).join(file)).is_err() {
        return Outcome::Now(Response::error(
            500,
            "SAVE_FAILED",
            "Relay could not remove the file.",
        ));
    }
    remember(core, file, None);
    core.dispatch(inbox::meme_event(
        "FAVORITE_MEME_DELETE",
        json!({"id": old["id"]}),
    ));
    Outcome::Now(Response::no_content())
}

fn unknown() -> Response {
    Response::error(404, "UNKNOWN_FAVORITE_MEME", "Unknown saved media")
}

/// A message with a saved file: the file is uploaded like any other first
/// (encrypted by Relay's core), then the message is sent with it.
#[allow(clippy::too_many_arguments)]
pub(super) fn send(
    core: &mut Core,
    conversation: &Conversation,
    file: &str,
    content: String,
    mentions: Vec<String>,
    reply_to: Option<String>,
    client_id: String,
    attachment_ids: Vec<String>,
) -> Outcome {
    let Some((_, bytes)) = read(core, file) else {
        return Outcome::Now(unknown());
    };
    let ticket = core.defer();
    send_files(
        core,
        ticket,
        Outgoing {
            conversation: conversation.clone(),
            content,
            mentions,
            reply_to,
            client_id,
            attachment_ids,
            files: vec![(file.to_owned(), zeroize::Zeroizing::new(bytes))],
        },
    );
    Outcome::Later(ticket)
}

/// Uploads files from memory to the message's conversation (Relay's core
/// encrypts them for it), then sends the message. `ticket` is answered like
/// any sent message.
pub(super) fn send_files(core: &mut Core, ticket: Ticket, out: Outgoing) {
    let server_id = out.conversation.server_id.clone();
    let Some(origin) = super::origin(core, &server_id) else {
        core.complete(ticket, super::not_connected());
        return;
    };
    let target = super::target_of(&out.conversation);
    let group = state(|state| {
        state.next_group += 1;
        state.next_group
    });
    let count = out.files.len();
    state(|state| {
        state.sends.insert(
            group,
            Sending {
                ticket,
                server_id: server_id.clone(),
                target: target.clone(),
                content: out.content,
                mentions: out.mentions,
                reply_to: out.reply_to,
                client_id: out.client_id,
                attachment_ids: out.attachment_ids,
                slots: vec![None; count],
                left: count,
                error: None,
            },
        )
    });
    if count == 0 {
        finish(core, group);
        return;
    }
    super::wait_for_file(core, ticket);
    for (slot, (name, bytes)) in out.files.into_iter().enumerate() {
        let operation_id = uuid::Uuid::new_v4().to_string();
        state(|state| state.operations.insert(operation_id.clone(), (group, slot)));
        let command = Command::StartUploadBytes {
            origin: origin.clone(),
            target: target.clone(),
            name,
            bytes,
            operation_id: operation_id.clone(),
        };
        if core.on_server(&server_id, command).is_err() {
            uploaded(
                core,
                &operation_id,
                &Err("Relay is not signed in to that server.".into()),
            );
        }
    }
}

/// An upload finished or failed; `false` when it is not one of these.
pub(super) fn uploaded(
    core: &mut Core,
    operation_id: &str,
    result: &Result<String, String>,
) -> bool {
    let Some((group, slot)) = state(|state| state.operations.remove(operation_id)) else {
        return false;
    };
    let done = state(|state| {
        let sending = state.sends.get_mut(&group)?;
        match result {
            Ok(id) => sending.slots[slot] = Some(id.clone()),
            Err(error) => sending.error = Some(error.clone()),
        }
        sending.left -= 1;
        Some(sending.left == 0)
    });
    if done == Some(true) {
        finish(core, group);
    }
    true
}

/// Every file of a message is uploaded (or one failed): send it.
fn finish(core: &mut Core, group: u64) {
    let Some(sending) = state(|state| state.sends.remove(&group)) else {
        return;
    };
    if let Some(error) = sending.error {
        core.complete(sending.ticket, super::failed(&error));
        return;
    }
    let Some(origin) = super::origin(core, &sending.server_id) else {
        core.complete(sending.ticket, super::not_connected());
        return;
    };
    let mut attachment_ids = sending.attachment_ids;
    attachment_ids.extend(sending.slots.into_iter().flatten());
    // Answered like any sent message, when Relay confirms it.
    let private = !super::protection::sends_plain(core, &origin.server_id);
    super::queue_send(
        core,
        super::outbox::Draft {
            private,
            server_id: origin.server_id.clone(),
            origin: Some(origin),
            target: sending.target,
            content: sending.content,
            attachment_ids,
            client_id: sending.client_id,
            reply_to_id: sending.reply_to,
            mentions: sending.mentions,
        },
        sending.ticket,
    );
}
