//! Messages on their way out. A message that could not leave because its
//! server is away, or because its keys are not ready yet, waits here and is
//! sent again by itself, in the order it was written. The server knows a
//! message by its client id, so one that did arrive is never shown twice.
//!
//! What waits longer than a moment is also kept on this PC (`store`), so a
//! restart or an update does not lose it.

use crate::network::{Command, CommandOrigin, Target};
use relay_fluxer_bridge::engine::Ticket;
use relay_fluxer_bridge::Response;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

/// How long a message waits before the page is told that it failed.
pub(super) const LIMIT_MS: u64 = 5 * 60_000;
/// How long a message waits for its keys, or from an earlier run. Whoever
/// manages the keys may not open Relay for days.
pub(super) const PATIENT_MS: u64 = 7 * 24 * 60 * 60_000;
/// Between tries once such a wait has lasted `LIMIT_MS`: in the community in
/// use, and in another one, which each try switches to.
const SLOW_MS: u64 = 30_000;
const SLOW_ELSEWHERE_MS: u64 = 5 * 60_000;
/// Most messages leave at once and never touch the disk.
const STORE_AFTER_MS: u64 = 1_000;
/// Far more than the window lets anybody line up.
const STORED: usize = 1_000;
/// Relay's core answers every send well before this. Without an answer the
/// send was dropped on the way, with a switch that failed.
const LOST_MS: u64 = 25_000;
/// A message that was sent but does not come back in the history.
const LOOKUP_MS: u64 = 30_000;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Draft {
    pub(super) server_id: String,
    /// Whose message this is. `None` until its server has answered for the
    /// first time in this run: the page shows the server from its own memory
    /// before that, and one can write there. Never changes once it is known.
    pub(super) origin: Option<CommandOrigin>,
    pub(super) target: Target,
    pub(super) content: String,
    pub(super) attachment_ids: Vec<String>,
    pub(super) client_id: String,
    pub(super) reply_to_id: Option<String>,
    pub(super) mentions: Vec<String>,
    /// It was written while messages here were encrypted.
    pub(super) private: bool,
}

impl Draft {
    fn command(&self, origin: CommandOrigin) -> Command {
        Command::SendRich {
            origin,
            binding: None,
            target: self.target.clone(),
            content: self.content.clone(),
            attachment_ids: self.attachment_ids.clone(),
            client_id: self.client_id.clone(),
            reply_to_id: self.reply_to_id.clone(),
            mentions: self.mentions.clone(),
        }
    }

    fn same_conversation(&self, other: &Draft) -> bool {
        let another_person = matches!(
            (&self.origin, &other.origin),
            (Some(a), Some(b)) if a.user_id != b.user_id
        );
        self.server_id == other.server_id && self.target == other.target && !another_person
    }
}

/// A server that can take messages now.
pub(super) struct Open {
    /// Who is signed in there.
    pub(super) origin: CommandOrigin,
    /// It is the community in use.
    pub(super) in_use: bool,
}

/// A message that will not be sent. Without a ticket no request of the page
/// waits for it: it is from before a restart.
pub(super) struct Refused {
    pub(super) ticket: Option<Ticket>,
    pub(super) draft: Draft,
    pub(super) answer: Response,
}

#[derive(Clone, Serialize, Deserialize)]
struct Stored {
    draft: Draft,
    written: u64,
}

const FILE: &str = "waiting-messages.bin";

fn read(path: &Path) -> Result<Vec<Stored>, String> {
    let wire = match std::fs::read(path) {
        Ok(wire) => wire,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    let plain = crate::e2ee::unprotect_waiting_messages(&wire)?;
    serde_json::from_slice(&plain).map_err(|_| "The file is damaged.".into())
}

enum Step {
    /// Waiting to be sent, not before this time.
    Held {
        at: u64,
    },
    Sending {
        since: u64,
    },
    /// The server has it; the page gets it from the history.
    Delivered {
        since: u64,
    },
}

struct Item {
    draft: Draft,
    /// The page's request. `None` for a message from before a restart.
    ticket: Option<Ticket>,
    written: u64,
    /// When this run began to wait with it.
    since: u64,
    /// It waits for its keys, which can take days.
    patient: bool,
    step: Step,
    /// Why it did not leave the last time.
    answer: Option<Response>,
}

impl Item {
    fn slow(&self, now: u64) -> bool {
        (self.patient || self.ticket.is_none()) && now.saturating_sub(self.since) > LIMIT_MS
    }
}

#[derive(Default)]
pub(super) struct Outbox {
    items: Vec<Item>,
    /// Messages the page still holds in line behind one that waits. The page
    /// sends them itself; here they are only stored.
    lined_up: Vec<Stored>,
    /// Where they are kept, once `open` has read it.
    file: Option<PathBuf>,
    /// The client ids in the file.
    stored: Vec<String>,
    /// Servers `store` knows nobody at, asked once.
    strangers: Vec<String>,
    /// Not before this time, after a write that failed.
    store_at: u64,
}

impl Outbox {
    pub(super) fn push(&mut self, draft: Draft, ticket: Ticket, now: u64) {
        let lined_up = self.lined_up.iter().position(|s| s.draft.client_id == draft.client_id);
        if let Some(index) = lined_up {
            self.lined_up.remove(index);
        }
        self.items.push(Item {
            draft,
            ticket: Some(ticket),
            written: now,
            since: now,
            patient: false,
            step: Step::Held { at: now },
            answer: None,
        });
    }

    /// The page will send this message itself when its turn comes.
    pub(super) fn line_up(&mut self, draft: Draft, now: u64) {
        let known = self.items.iter().map(|item| &item.draft)
            .chain(self.lined_up.iter().map(|s| &s.draft))
            .any(|other| other.client_id == draft.client_id);
        if !known {
            self.lined_up.push(Stored { draft, written: now });
        }
    }

    /// Takes up what an earlier run left behind. Does nothing the second time.
    pub(super) fn open(&mut self, folder: &Path, now: u64) {
        if self.file.is_some() {
            return;
        }
        let path = folder.join(FILE);
        match read(&path) {
            Ok(messages) => {
                self.stored = messages.iter().map(|s| s.draft.client_id.clone()).collect();
                let old = messages.into_iter().map(|Stored { draft, written }| Item {
                    draft,
                    ticket: None,
                    written,
                    since: now,
                    patient: false,
                    step: Step::Held { at: now },
                    answer: None,
                });
                self.items.splice(0..0, old);
            }
            Err(error) => {
                log_line!("messages", "waiting messages could not be read: {error}");
                let _ = std::fs::rename(&path, path.with_extension("unreadable"));
            }
        }
        self.file = Some(path);
    }

    /// Writes down what waits, when that has changed. `person` tells who is
    /// signed in to a server that has not answered in this run.
    pub(super) fn store(&mut self, now: u64, person: impl Fn(&str) -> Option<CommandOrigin>) {
        let Some(path) = self.file.clone() else { return };
        if now < self.store_at {
            return;
        }
        for draft in self.items.iter_mut().map(|item| &mut item.draft)
            .chain(self.lined_up.iter_mut().map(|s| &mut s.draft))
        {
            if draft.origin.is_none() && !self.strangers.contains(&draft.server_id) {
                draft.origin = person(&draft.server_id);
                if draft.origin.is_none() {
                    self.strangers.push(draft.server_id.clone());
                }
            }
        }
        let waiting = self.items.iter()
            .filter(|item| !matches!(item.step, Step::Delivered { .. }))
            .filter(|item| {
                item.ticket.is_none()
                    || item.answer.is_some()
                    || now.saturating_sub(item.written) > STORE_AFTER_MS
            })
            .map(|item| (&item.draft, item.written))
            .chain(self.lined_up.iter().map(|s| (&s.draft, s.written)))
            // Without a name it could go out as somebody else's.
            .filter(|(draft, _)| draft.origin.is_some())
            .take(STORED)
            .collect::<Vec<_>>();
        if waiting.iter().map(|(draft, _)| &draft.client_id).eq(&self.stored) {
            return;
        }
        let ids = waiting.iter().map(|(draft, _)| draft.client_id.clone()).collect();
        let written = if waiting.is_empty() {
            std::fs::remove_file(&path)
                .or_else(|error| match error.kind() {
                    std::io::ErrorKind::NotFound => Ok(()),
                    _ => Err(error),
                })
                .map_err(|error| error.to_string())
        } else {
            let messages: Vec<_> = waiting
                .into_iter()
                .map(|(draft, written)| Stored { draft: draft.clone(), written })
                .collect();
            serde_json::to_vec(&messages)
                .map(Zeroizing::new)
                .map_err(|error| error.to_string())
                .and_then(|plain| {
                    crate::preference_writer::commit_with(
                        &path,
                        &plain,
                        crate::e2ee::protect_waiting_messages,
                    )
                })
        };
        match written {
            Ok(()) => self.stored = ids,
            Err(error) => {
                log_line!("messages", "waiting messages could not be kept: {error}");
                self.store_at = now + 60_000;
            }
        }
    }

    /// Takes these out, whoever waits for them; each gets `answer`.
    pub(super) fn forget(&mut self, which: impl Fn(&Draft) -> bool, answer: &Response) -> Vec<Refused> {
        self.lined_up.retain(|s| !which(&s.draft));
        self.take_out(|item| which(&item.draft), answer)
    }

    /// Servers with messages from before a restart that were to be encrypted.
    pub(super) fn private_from_before(&self) -> Vec<String> {
        let mut servers: Vec<String> = self.items.iter()
            .filter(|item| item.ticket.is_none() && item.draft.private)
            .map(|item| item.draft.server_id.clone())
            .collect();
        servers.dedup();
        servers
    }

    /// The person now sends unencrypted there; these were not written for that.
    pub(super) fn withdraw_private(&mut self, server_id: &str, answer: &Response) -> Vec<Refused> {
        self.take_out(
            |item| {
                item.ticket.is_none()
                    && item.draft.private
                    && item.draft.server_id == server_id
                    && matches!(item.step, Step::Held { .. })
            },
            answer,
        )
    }

    fn take_out(&mut self, which: impl Fn(&Item) -> bool, answer: &Response) -> Vec<Refused> {
        let (out, left) = std::mem::take(&mut self.items).into_iter().partition(|item| which(item));
        self.items = left;
        let out: Vec<Item> = out;
        out.into_iter()
            .map(|Item { ticket, draft, .. }| Refused { ticket, draft, answer: answer.clone() })
            .collect()
    }

    /// Texts from before a restart that wait in this conversation.
    pub(super) fn from_before(&self, server_id: &str, target: &Target) -> Vec<&str> {
        self.items.iter()
            .filter(|item| {
                item.ticket.is_none()
                    && item.draft.server_id == server_id
                    && item.draft.target == *target
                    && !matches!(item.step, Step::Delivered { .. })
            })
            .map(|item| item.draft.content.as_str())
            .collect()
    }

    /// Others finish what the message on its way in this conversation waits
    /// for, however long that takes. Returns its request, if the page waits.
    pub(super) fn wait_for_keys(&mut self, server_id: &str, target: &Target) -> Option<Ticket> {
        let item = self.items.iter_mut().find(|item| {
            item.draft.server_id == server_id
                && item.draft.target == *target
                && matches!(item.step, Step::Sending { .. })
        })?;
        item.patient = true;
        item.ticket
    }

    /// The next message of each conversation that may go now. The caller
    /// sends it, or puts it back with `failed`. `open` tells who is signed in
    /// to a server that can take messages now.
    pub(super) fn due(
        &mut self,
        now: u64,
        open: impl Fn(&str) -> Option<Open>,
    ) -> Vec<(CommandOrigin, Target, Command)> {
        let mut out = Vec::new();
        for index in 0..self.items.len() {
            let (earlier, rest) = self.items.split_at_mut(index);
            let item = &mut rest[0];
            let first = !earlier.iter().any(|e| {
                e.draft.same_conversation(&item.draft) && !matches!(e.step, Step::Delivered { .. })
            });
            if !first || !matches!(item.step, Step::Held { at } if at <= now) {
                continue;
            }
            let Some(Open { origin: signed_in, in_use }) = open(&item.draft.server_id) else {
                continue;
            };
            if matches!(item.step, Step::Held { at }
                if !in_use && item.slow(now) && now < at + SLOW_ELSEWHERE_MS)
            {
                continue;
            }
            if item.ticket.is_none() {
                // The address may be new since then, the person may not.
                match &mut item.draft.origin {
                    Some(origin) if origin.user_id != signed_in.user_id => continue,
                    origin => *origin = Some(signed_in.clone()),
                }
            }
            let origin = item.draft.origin.get_or_insert(signed_in).clone();
            item.step = Step::Sending { since: now };
            out.push((
                origin.clone(),
                item.draft.target.clone(),
                item.draft.command(origin),
            ));
        }
        out
    }

    /// The message on its way in this conversation did not leave. With
    /// `again_ms` it waits that long; otherwise the page gets `answer`.
    pub(super) fn failed(
        &mut self,
        server_id: &str,
        target: &Target,
        answer: Response,
        again_ms: Option<u64>,
        now: u64,
    ) -> Option<Refused> {
        let index = self.items.iter().position(|item| {
            item.draft.server_id == server_id
                && item.draft.target == *target
                && matches!(item.step, Step::Sending { .. })
        })?;
        let item = &mut self.items[index];
        // Nobody could send a message from before a restart again by hand.
        let slow_mode = answer.body["retry_after"].as_f64().filter(|_| item.ticket.is_none());
        let again_ms = again_ms.or(slow_mode.map(|seconds| (seconds * 1000.0) as u64 + 500));
        if let Some(pause) = again_ms {
            let pause = if item.slow(now) { pause.max(SLOW_MS) } else { pause };
            item.step = Step::Held { at: now + pause };
            item.answer = Some(answer);
            return None;
        }
        let Item { ticket, draft, .. } = self.items.remove(index);
        Some(Refused { ticket, draft, answer })
    }

    /// The server is back: nothing waits for its pause.
    pub(super) fn hurry(&mut self, server_id: &str, now: u64) {
        for item in &mut self.items {
            if item.draft.server_id == server_id {
                if let Step::Held { at } = &mut item.step {
                    *at = (*at).min(now);
                }
            }
        }
    }

    /// The server has this message. False when it is not one of these.
    pub(super) fn delivered(&mut self, server_id: &str, client_id: &str, now: u64) -> bool {
        self.find(server_id, client_id)
            .map(|index| self.items[index].step = Step::Delivered { since: now })
            .is_some()
    }

    /// Takes a message out once the page can be answered with it.
    pub(super) fn take(&mut self, server_id: &str, client_id: &str) -> Option<(Option<Ticket>, Target)> {
        let item = self.items.remove(self.find(server_id, client_id)?);
        Some((item.ticket, item.draft.target))
    }

    fn find(&self, server_id: &str, client_id: &str) -> Option<usize> {
        self.items.iter().position(|item| {
            item.draft.client_id == client_id && item.draft.server_id == server_id
        })
    }

    /// Messages that waited too long, with what the page is told. Sends that
    /// were lost on the way wait again.
    pub(super) fn expired(&mut self, now: u64) -> Vec<Refused> {
        let mut out = Vec::new();
        self.items.retain_mut(|item| {
            if matches!(item.step, Step::Sending { since } if now.saturating_sub(since) > LOST_MS) {
                item.step = Step::Held { at: now };
            }
            let late = match item.step {
                Step::Held { .. } => {
                    let patient = item.patient || item.ticket.is_none();
                    let limit = if patient { PATIENT_MS } else { LIMIT_MS };
                    now.saturating_sub(item.written) > limit
                }
                Step::Sending { .. } => false,
                Step::Delivered { since } => now.saturating_sub(since) > LOOKUP_MS,
            };
            if late {
                let answer = item.answer.take().unwrap_or_else(|| {
                    Response::error(504, "RELAY_TIMEOUT", "Relay did not answer in time.")
                });
                // One that was delivered is no failure to somebody who has not
                // asked: it only did not show up in the history yet.
                if item.ticket.is_some() || matches!(item.step, Step::Held { .. }) {
                    out.push(Refused { ticket: item.ticket, draft: item.draft.clone(), answer });
                }
            }
            !late
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(server: &str, user_id: &str) -> CommandOrigin {
        CommandOrigin {
            url: format!("https://{server}.example"),
            server_id: server.into(),
            user_id: user_id.into(),
        }
    }

    fn signed_in(server: &str) -> Option<Open> {
        Some(Open { origin: person(server, "me"), in_use: true })
    }

    fn draft(server: &str, channel: &str, id: &str) -> Draft {
        Draft {
            server_id: server.into(),
            origin: Some(person(server, "me")),
            target: Target::Channel(channel.into()),
            content: id.into(),
            attachment_ids: Vec::new(),
            client_id: id.into(),
            reply_to_id: None,
            mentions: Vec::new(),
            private: true,
        }
    }

    fn sent(out: Vec<(CommandOrigin, Target, Command)>) -> Vec<String> {
        out.into_iter()
            .map(|(_, _, command)| match command {
                Command::SendRich { client_id, .. } => client_id,
                _ => panic!("not a message"),
            })
            .collect()
    }

    fn away() -> Response {
        Response::error(400, "RELAY_SEND_FAILED", "Unable to reach the server.")
    }

    #[test]
    fn messages_wait_for_the_server_and_leave_in_the_order_they_were_written() {
        let mut outbox = Outbox::default();
        let room = Target::Channel("room".into());
        for (n, id) in ["one", "two", "three"].into_iter().enumerate() {
            outbox.push(draft("a", "room", id), Ticket(n as u64), 0);
        }
        outbox.push(draft("b", "hall", "other"), Ticket(9), 0);
        // Another server's message does not wait for this one.
        assert_eq!(sent(outbox.due(0, signed_in)), ["one", "other"]);
        assert!(outbox
            .failed("a", &room, away(), Some(3_000), 100)
            .is_none());
        assert!(outbox.due(200, signed_in).is_empty());
        // Still away: not even after the pause.
        assert!(outbox.due(60_000, |server| signed_in(server).filter(|_| server != "a")).is_empty());
        outbox.hurry("a", 60_100);
        assert_eq!(sent(outbox.due(60_100, signed_in)), ["one"]);
        assert!(outbox.due(60_200, signed_in).is_empty());
        assert!(outbox.delivered("a", "one", 60_300));
        assert_eq!(sent(outbox.due(60_300, signed_in)), ["two"]);
        assert_eq!(outbox.take("a", "one").unwrap().0, Some(Ticket(0)));
        assert!(outbox.take("a", "one").is_none());
    }

    #[test]
    fn a_message_for_a_server_that_has_not_answered_yet_waits_for_it() {
        let mut outbox = Outbox::default();
        let mut early = draft("a", "room", "one");
        early.origin = None;
        outbox.push(early, Ticket(1), 0);
        assert!(outbox.due(0, |_| None).is_empty());
        let out = outbox.due(3_000, signed_in);
        assert_eq!(out[0].0.user_id, "me");
        assert_eq!(sent(out), ["one"]);
        // It stays that person's message, whoever signs in there later.
        outbox.failed("a", &Target::Channel("room".into()), away(), Some(0), 3_000);
        let other = |server: &str| Some(Open { origin: person(server, "other"), in_use: true });
        assert_eq!(outbox.due(3_000, other)[0].0.user_id, "me");
    }

    #[test]
    fn a_refused_message_fails_at_once_and_a_waiting_one_after_its_time() {
        let mut outbox = Outbox::default();
        let room = Target::Channel("room".into());
        outbox.push(draft("a", "room", "one"), Ticket(1), 0);
        outbox.due(0, signed_in);
        let refused = Response::error(400, "RELAY_SEND_FAILED", "Access denied");
        let told = outbox.failed("a", &room, refused.clone(), None, 10).unwrap();
        assert_eq!((told.ticket, told.answer), (Some(Ticket(1)), refused));
        outbox.push(draft("a", "room", "two"), Ticket(2), 0);
        outbox.due(0, signed_in);
        outbox.failed("a", &room, away(), Some(1_000), 10);
        assert!(outbox.expired(LIMIT_MS).is_empty());
        let late = outbox.expired(LIMIT_MS + 1).pop().unwrap();
        assert_eq!((late.ticket, late.answer), (Some(Ticket(2)), away()));
        assert!(outbox.expired(u64::MAX).is_empty());
    }

    #[test]
    fn a_send_that_got_lost_with_a_failed_switch_is_sent_again() {
        let mut outbox = Outbox::default();
        outbox.push(draft("a", "room", "one"), Ticket(1), 0);
        assert_eq!(sent(outbox.due(0, signed_in)), ["one"]);
        assert!(outbox.expired(LOST_MS + 1).is_empty());
        assert_eq!(sent(outbox.due(LOST_MS + 1, signed_in)), ["one"]);
    }

    fn restarted(folder: &Path, now: u64) -> Outbox {
        let mut outbox = Outbox::default();
        outbox.open(folder, now);
        outbox
    }

    #[test]
    fn a_message_that_waits_for_its_keys_waits_for_days_with_fewer_tries() {
        let room = Target::Channel("room".into());
        let mut outbox = Outbox::default();
        outbox.push(draft("a", "room", "one"), Ticket(1), 0);
        outbox.due(0, signed_in);
        assert_eq!(outbox.wait_for_keys("a", &room), Some(Ticket(1)));
        outbox.failed("a", &room, away(), Some(3_000), 0);
        let later = LIMIT_MS + 1;
        assert!(outbox.expired(later).is_empty());
        let elsewhere = |server: &str| signed_in(server).map(|open| Open { in_use: false, ..open });
        assert!(outbox.due(later, elsewhere).is_empty());
        assert_eq!(sent(outbox.due(later, signed_in)), ["one"]);
        outbox.failed("a", &room, away(), Some(3_000), later);
        assert!(outbox.due(later + 3_000, signed_in).is_empty());
        assert_eq!(sent(outbox.due(later + SLOW_MS, signed_in)), ["one"]);
        outbox.failed("a", &room, away(), Some(3_000), later + SLOW_MS);
        assert_eq!(outbox.expired(PATIENT_MS + 1).len(), 1);
    }

    #[test]
    fn a_removed_community_takes_its_waiting_messages_along() {
        let mut outbox = Outbox::default();
        outbox.push(draft("a", "room", "one"), Ticket(1), 0);
        outbox.push(draft("b", "room", "two"), Ticket(2), 0);
        let gone = outbox.forget(|draft| draft.server_id == "a", &away());
        assert_eq!(gone.len(), 1);
        assert_eq!(gone[0].ticket, Some(Ticket(1)));
        assert_eq!(sent(outbox.due(0, signed_in)), ["two"]);
    }

    // Outside Windows only the development key store can keep messages.
    fn can_store() -> bool {
        crate::e2ee::protect_waiting_messages(b"[]").is_ok()
    }

    #[test]
    fn waiting_messages_survive_a_restart_in_order_and_leave_the_disk_when_sent() {
        if !can_store() {
            return;
        }
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let room = Target::Channel("room".into());
        let mut outbox = restarted(folder.path(), 0);
        outbox.push(draft("a", "room", "one"), Ticket(1), 0);
        outbox.due(0, signed_in);
        outbox.store(0, |_| None);
        assert!(!file.exists(), "a message that leaves at once is not written down");
        outbox.failed("a", &room, away(), Some(3_000), 10);
        outbox.line_up(draft("a", "room", "two"), 20);
        outbox.line_up(draft("a", "room", "two"), 30);
        outbox.store(30, |_| None);
        #[cfg(windows)]
        assert!(!String::from_utf8_lossy(&std::fs::read(&file).unwrap()).contains("one"));

        let mut outbox = restarted(folder.path(), 1_000);
        assert_eq!(outbox.from_before("a", &room), ["one", "two"]);
        // Somebody else at the same address: neither sent nor in the way.
        let other = |server: &str| Some(Open { origin: person(server, "other"), in_use: true });
        let mut theirs = draft("a", "room", "theirs");
        theirs.origin = Some(person("a", "other"));
        outbox.push(theirs, Ticket(1), 1_000);
        assert_eq!(sent(outbox.due(1_000, other)), ["theirs"]);
        assert!(outbox.delivered("a", "theirs", 1_000));
        // The server has moved in the meantime.
        let moved = |_: &str| {
            let mut origin = person("a", "me");
            origin.url = "https://new.example".into();
            Some(Open { origin, in_use: true })
        };
        let due = outbox.due(1_000, moved);
        assert_eq!(due[0].0.url, "https://new.example");
        assert_eq!(sent(due), ["one"]);
        assert!(outbox.delivered("a", "one", 1_100));
        outbox.store(1_100, |_| None);

        let mut outbox = restarted(folder.path(), 2_000);
        assert_eq!(sent(outbox.due(2_000, signed_in)), ["two"]);
        assert_eq!(outbox.take("a", "two").unwrap().0, None);
        outbox.store(2_000, |_| None);
        assert!(!file.exists());
    }

    #[test]
    fn a_message_is_kept_only_under_the_name_of_who_wrote_it() {
        if !can_store() {
            return;
        }
        let folder = tempfile::tempdir().unwrap();
        let mut outbox = restarted(folder.path(), 0);
        let mut early = draft("a", "room", "one");
        early.origin = None;
        outbox.push(early, Ticket(1), 0);
        outbox.store(5_000, |_| None);
        assert!(!folder.path().join(FILE).exists());
        // The server has answered since.
        outbox.due(5_000, signed_in);
        outbox.store(5_000, |_| None);
        let again = restarted(folder.path(), 6_000);
        assert_eq!(again.items[0].draft.origin, Some(person("a", "me")));
    }

    #[test]
    fn a_file_that_cannot_be_read_is_put_aside() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join(FILE), b"something else").unwrap();
        let outbox = restarted(folder.path(), 0);
        assert!(outbox.items.is_empty());
        assert!(folder.path().join("waiting-messages.unreadable").exists());
    }
}
