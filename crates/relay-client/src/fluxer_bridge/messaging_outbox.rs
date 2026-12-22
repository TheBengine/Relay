//! Messages on their way out. A message that could not leave because its
//! server is away, or because its keys are not ready yet, waits here and is
//! sent again by itself, in the order it was written. The server knows a
//! message by its client id, so one that did arrive is never shown twice.

use crate::network::{Command, CommandOrigin, Target};
use relay_fluxer_bridge::engine::Ticket;
use relay_fluxer_bridge::Response;

/// How long a message waits before the page is told that it failed.
pub(super) const LIMIT_MS: u64 = 5 * 60_000;
/// Relay's core answers every send well before this. Without an answer the
/// send was dropped on the way, with a switch that failed.
const LOST_MS: u64 = 25_000;
/// A message that was sent but does not come back in the history.
const LOOKUP_MS: u64 = 30_000;

pub(super) struct Draft {
    pub(super) origin: CommandOrigin,
    pub(super) target: Target,
    pub(super) content: String,
    pub(super) attachment_ids: Vec<String>,
    pub(super) client_id: String,
    pub(super) reply_to_id: Option<String>,
    pub(super) mentions: Vec<String>,
}

impl Draft {
    pub(super) fn command(&self) -> Command {
        Command::SendRich {
            origin: self.origin.clone(),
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
        self.origin.server_id == other.origin.server_id && self.target == other.target
    }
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
    ticket: Ticket,
    written: u64,
    step: Step,
    /// Why it did not leave the last time.
    answer: Option<Response>,
}

#[derive(Default)]
pub(super) struct Outbox {
    items: Vec<Item>,
}

impl Outbox {
    pub(super) fn push(&mut self, draft: Draft, ticket: Ticket, now: u64) {
        self.items.push(Item {
            draft,
            ticket,
            written: now,
            step: Step::Held { at: now },
            answer: None,
        });
    }

    /// The next message of each conversation that may go now. The caller
    /// sends it, or puts it back with `failed`.
    pub(super) fn due(
        &mut self,
        now: u64,
        open: impl Fn(&str) -> bool,
    ) -> Vec<(CommandOrigin, Target, Command)> {
        let mut out = Vec::new();
        for index in 0..self.items.len() {
            let (earlier, rest) = self.items.split_at_mut(index);
            let item = &mut rest[0];
            let first = !earlier.iter().any(|e| {
                e.draft.same_conversation(&item.draft) && !matches!(e.step, Step::Delivered { .. })
            });
            if first
                && matches!(item.step, Step::Held { at } if at <= now)
                && open(&item.draft.origin.server_id)
            {
                item.step = Step::Sending { since: now };
                out.push((
                    item.draft.origin.clone(),
                    item.draft.target.clone(),
                    item.draft.command(),
                ));
            }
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
    ) -> Option<(Ticket, Response)> {
        let index = self.items.iter().position(|item| {
            item.draft.origin.server_id == server_id
                && item.draft.target == *target
                && matches!(item.step, Step::Sending { .. })
        })?;
        if let Some(pause) = again_ms {
            let item = &mut self.items[index];
            item.step = Step::Held { at: now + pause };
            item.answer = Some(answer);
            return None;
        }
        Some((self.items.remove(index).ticket, answer))
    }

    /// The server is back: nothing waits for its pause.
    pub(super) fn hurry(&mut self, server_id: &str, now: u64) {
        for item in &mut self.items {
            if item.draft.origin.server_id == server_id {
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
    pub(super) fn take(&mut self, server_id: &str, client_id: &str) -> Option<(Ticket, Target)> {
        let item = self.items.remove(self.find(server_id, client_id)?);
        Some((item.ticket, item.draft.target))
    }

    fn find(&self, server_id: &str, client_id: &str) -> Option<usize> {
        self.items.iter().position(|item| {
            item.draft.client_id == client_id && item.draft.origin.server_id == server_id
        })
    }

    /// Messages that waited too long, with what the page is told. Sends that
    /// were lost on the way wait again.
    pub(super) fn expired(&mut self, now: u64) -> Vec<(Ticket, Response)> {
        let mut out = Vec::new();
        self.items.retain_mut(|item| {
            if matches!(item.step, Step::Sending { since } if now.saturating_sub(since) > LOST_MS) {
                item.step = Step::Held { at: now };
            }
            let late = match item.step {
                Step::Held { .. } => now.saturating_sub(item.written) > LIMIT_MS,
                Step::Sending { .. } => false,
                Step::Delivered { since } => now.saturating_sub(since) > LOOKUP_MS,
            };
            if late {
                let answer = item.answer.take().unwrap_or_else(|| {
                    Response::error(504, "RELAY_TIMEOUT", "Relay did not answer in time.")
                });
                out.push((item.ticket, answer));
            }
            !late
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(server: &str, channel: &str, id: &str) -> Draft {
        Draft {
            origin: CommandOrigin {
                url: format!("https://{server}.example"),
                server_id: server.into(),
                user_id: "me".into(),
            },
            target: Target::Channel(channel.into()),
            content: id.into(),
            attachment_ids: Vec::new(),
            client_id: id.into(),
            reply_to_id: None,
            mentions: Vec::new(),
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
        assert_eq!(sent(outbox.due(0, |_| true)), ["one", "other"]);
        assert!(outbox
            .failed("a", &room, away(), Some(3_000), 100)
            .is_none());
        assert!(outbox.due(200, |_| true).is_empty());
        // Still away: not even after the pause.
        assert!(outbox.due(60_000, |server| server != "a").is_empty());
        outbox.hurry("a", 60_100);
        assert_eq!(sent(outbox.due(60_100, |_| true)), ["one"]);
        assert!(outbox.due(60_200, |_| true).is_empty());
        assert!(outbox.delivered("a", "one", 60_300));
        assert_eq!(sent(outbox.due(60_300, |_| true)), ["two"]);
        assert_eq!(outbox.take("a", "one").unwrap().0, Ticket(0));
        assert!(outbox.take("a", "one").is_none());
    }

    #[test]
    fn a_refused_message_fails_at_once_and_a_waiting_one_after_its_time() {
        let mut outbox = Outbox::default();
        let room = Target::Channel("room".into());
        outbox.push(draft("a", "room", "one"), Ticket(1), 0);
        outbox.due(0, |_| true);
        let refused = Response::error(400, "RELAY_SEND_FAILED", "Access denied");
        let (ticket, answer) = outbox
            .failed("a", &room, refused.clone(), None, 10)
            .unwrap();
        assert_eq!((ticket, answer), (Ticket(1), refused));
        outbox.push(draft("a", "room", "two"), Ticket(2), 0);
        outbox.due(0, |_| true);
        outbox.failed("a", &room, away(), Some(1_000), 10);
        assert!(outbox.expired(LIMIT_MS).is_empty());
        assert_eq!(outbox.expired(LIMIT_MS + 1), [(Ticket(2), away())]);
        assert!(outbox.expired(u64::MAX).is_empty());
    }

    #[test]
    fn a_send_that_got_lost_with_a_failed_switch_is_sent_again() {
        let mut outbox = Outbox::default();
        outbox.push(draft("a", "room", "one"), Ticket(1), 0);
        assert_eq!(sent(outbox.due(0, |_| true)), ["one"]);
        assert!(outbox.expired(LOST_MS + 1).is_empty());
        assert_eq!(sent(outbox.due(LOST_MS + 1, |_| true)), ["one"]);
    }
}
