//! Forwarding a message: its text and files are sent again as a message of
//! one's own. The files are fetched and decrypted here, then uploaded like
//! any other to the new conversation, so everything is protected there the
//! way the rest of that conversation is.

use crate::fluxer_bridge::{Core, Outcome};
use crate::network::Command;
use relay_fluxer_bridge::engine::Ticket;
use relay_fluxer_bridge::messaging::forwards;
use relay_fluxer_bridge::messaging::message::Protection;
use relay_fluxer_bridge::messaging::routes::{Conversation, Directory, ForwardPart};
use relay_fluxer_bridge::Response;
use relay_protocol::{Attachment, Message};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use zeroize::Zeroizing;

struct Job {
    ticket: Ticket,
    target: Conversation,
    source: Conversation,
    message_id: String,
    part: ForwardPart,
    client_id: String,
    /// Known once the message is read.
    content: String,
    wanted: VecDeque<Attachment>,
    files: Vec<(String, Zeroizing<Vec<u8>>)>,
}

thread_local! {
    /// Forwards waiting for the message or for one of its files, by request id.
    static JOBS: RefCell<HashMap<u64, Job>> = RefCell::new(HashMap::new());
}

fn take(request_id: u64) -> Option<Job> {
    JOBS.with(|jobs| jobs.borrow_mut().remove(&request_id))
}

pub(super) fn start(
    core: &mut Core,
    target: Conversation,
    source: Conversation,
    message_id: String,
    part: ForwardPart,
    client_id: String,
) -> Outcome {
    let ticket = core.defer();
    let found = super::cached(&source.server_id, &super::target_of(&source), &message_id);
    let job = Job {
        ticket,
        target,
        source,
        message_id,
        part,
        client_id,
        content: String::new(),
        wanted: VecDeque::new(),
        files: Vec::new(),
    };
    match found {
        Some(message) => read(core, job, &message),
        None => {
            let request_id = core.request_id();
            let command = Command::AroundMessage {
                target: super::target_of(&job.source),
                message_id: job.message_id.clone(),
                request_id,
            };
            ask(core, job, request_id, command);
        }
    }
    Outcome::Later(ticket)
}

fn ask(core: &mut Core, job: Job, request_id: u64, command: Command) {
    match core.on_server(&job.source.server_id, command) {
        Ok(()) => JOBS.with(|jobs| {
            jobs.borrow_mut().insert(request_id, job);
        }),
        Err(response) => core.complete(job.ticket, response),
    }
}

fn refuse(core: &mut Core, job: Job, why: &str) {
    core.complete(job.ticket, Response::error(400, "RELAY_FORWARD_FAILED", why));
}

/// What of `message` is sent on: its text (`None` for a poll) and files.
fn chosen(message: &Message, part: &ForwardPart, same_server: bool) -> Option<(String, Vec<Attachment>)> {
    let text = forwards::text_of(&message.content, same_server)?;
    Some(match part {
        ForwardPart::Whole => (text, message.attachments.clone()),
        ForwardPart::Files(ids) => (
            String::new(),
            message.attachments.iter().filter(|a| ids.contains(&a.id)).cloned().collect(),
        ),
        ForwardPart::Link => (super::first_link(&text).unwrap_or(text), Vec::new()),
    })
}

fn read(core: &mut Core, mut job: Job, message: &Message) {
    let server_id = job.source.server_id.clone();
    let unreadable = super::state(|state| {
        matches!(state.protections.get(&format!("{server_id}/{}", message.id)), Some(Protection::Unavailable(_)))
    });
    if unreadable {
        return refuse(core, job, "Relay can't read this message on this PC, so it can't forward it.");
    }
    let Some((text, files)) = chosen(message, &job.part, server_id == job.target.server_id) else {
        return refuse(core, job, "A poll can't be forwarded. Its votes stay in the conversation it was made in.");
    };
    if text.trim().is_empty() && files.is_empty() {
        return refuse(core, job, "There is nothing in this message to forward.");
    }
    let limit = super::View::of(core).upload_limit(&job.target.server_id);
    if let Some(large) = limit.and_then(|limit| files.iter().find(|file| file.size > limit)) {
        let why = format!("\"{}\" is larger than the files allowed there.", large.name);
        return refuse(core, job, &why);
    }
    job.content = forwards::wrap(&text);
    job.wanted = files.into();
    next(core, job);
}

/// Fetches the next file, one at a time, or sends when all are here.
fn next(core: &mut Core, mut job: Job) {
    let server_id = job.source.server_id.clone();
    while let Some(file) = job.wanted.front().cloned() {
        // A picture may still be in memory from being shown.
        if let Some(kept) = super::kept_picture(&format!("{server_id}/{}", file.id)) {
            job.files.push((file.name, kept.bytes));
            job.wanted.pop_front();
            continue;
        }
        let Some(origin) = super::origin(core, &server_id) else {
            return core.complete(job.ticket, super::not_connected());
        };
        let request_id = core.request_id();
        let command = Command::FetchAttachmentBytes { origin, attachment: file, request_id };
        return ask(core, job, request_id, command);
    }
    super::saved::send_files(
        core,
        job.ticket,
        super::saved::Outgoing {
            conversation: job.target,
            content: job.content,
            // The people named in the original are not called again.
            mentions: Vec::new(),
            reply_to: None,
            client_id: job.client_id,
            attachment_ids: Vec::new(),
            files: job.files,
        },
    );
}

/// The page around the message arrived; `false` when it was not for a forward.
pub(super) fn history_arrived(core: &mut Core, request_id: u64, messages: &[Message]) -> bool {
    let Some(job) = take(request_id) else {
        return false;
    };
    match messages.iter().find(|m| m.id == job.message_id) {
        Some(message) => read(core, job, message),
        None => core.complete(job.ticket, super::unknown_message()),
    }
    true
}

/// Who waits for a file that is being fetched for a forward.
pub(super) fn fetching(request_id: u64) -> Option<Ticket> {
    JOBS.with(|jobs| jobs.borrow().get(&request_id).map(|job| job.ticket))
}

/// A file arrived, or a request failed; `false` when it was not for a forward.
pub(super) fn bytes_arrived(core: &mut Core, request_id: u64, result: Result<&[u8], &str>) -> bool {
    let Some(mut job) = take(request_id) else {
        return false;
    };
    match result {
        Ok(bytes) => {
            if let Some(file) = job.wanted.pop_front() {
                job.files.push((file.name, Zeroizing::new(bytes.to_vec())));
            }
            next(core, job);
        }
        Err(error) => core.complete(job.ticket, super::failed(error)),
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_message_one_file_or_only_the_link_is_sent_on() {
        let file = |id: &str| Attachment { id: id.into(), name: format!("{id}.png"), ..Default::default() };
        let message = Message {
            content: "look https://example.org/a now".into(),
            attachments: vec![file("a"), file("b")],
            ..Default::default()
        };
        let ids = |files: Vec<Attachment>| files.into_iter().map(|f| f.id).collect::<Vec<_>>();
        let (text, files) = chosen(&message, &ForwardPart::Whole, true).unwrap();
        assert_eq!((text.as_str(), ids(files)), (message.content.as_str(), vec!["a".to_owned(), "b".into()]));
        let (text, files) = chosen(&message, &ForwardPart::Files(vec!["b".into()]), true).unwrap();
        assert_eq!((text.as_str(), ids(files)), ("", vec!["b".to_owned()]));
        let (text, files) = chosen(&message, &ForwardPart::Link, true).unwrap();
        assert_eq!((text.as_str(), files.len()), ("https://example.org/a", 0));
        let poll = Message { content: "relay-poll:v1:{}".into(), ..Default::default() };
        assert!(chosen(&poll, &ForwardPart::Whole, true).is_none());
    }
}
