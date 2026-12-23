//! Relay polls in Fluxer's poll shape.
//!
//! Relay's poll is a message whose content is `relay-poll:v1:` followed by
//! `{"question","options","multiple"}`; a vote is a reaction named
//! `relay-poll-vote:<index>`. With `multiple = false` only a person's first
//! vote (lowest index) counts. This is the format the egui client writes and
//! reads (`crates/relay-client/src/polls_ui.rs`), and it stays the format, so
//! both clients see the same polls. Fluxer numbers answers from 1.
use relay_protocol::Reaction;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;

pub const PREFIX: &str = "relay-poll:v1:";
pub const VOTE_PREFIX: &str = "relay-poll-vote:";
/// Relay polls do not end. Fluxer requires an `expiry`; this far-off time
/// means "no end", and the poll view hides the time left for it
/// (`// relay-patch` in `Poll.tsx`).
pub const NO_EXPIRY: &str = "9999-12-31T23:59:59.000Z";

const MAX_CONTENT: usize = 8192;
const MAX_QUESTION: usize = 300;
const MAX_OPTION: usize = 100;
const MIN_OPTIONS: usize = 2;
pub const MAX_OPTIONS: usize = 10;

/// Field order matters: it is the JSON the egui client writes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelayPoll {
    pub question: String,
    pub options: Vec<String>,
    pub multiple: bool,
}

/// Why a poll from the client was refused, with the field it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invalid {
    pub path: &'static str,
    pub message: &'static str,
}

impl RelayPoll {
    pub fn parse(content: &str) -> Option<Self> {
        if content.len() > MAX_CONTENT {
            return None;
        }
        let poll: Self = serde_json::from_str(content.strip_prefix(PREFIX)?).ok()?;
        poll.check().is_ok().then_some(poll)
    }

    pub fn content(&self) -> String {
        format!(
            "{PREFIX}{}",
            serde_json::to_string(self).expect("strings and a bool")
        )
    }

    /// The same rules as the egui client's `PollContent::valid`.
    pub fn check(&self) -> Result<(), Invalid> {
        let question = self.question.trim();
        if question.is_empty() || self.question.chars().count() > MAX_QUESTION {
            return Err(Invalid {
                path: "poll.question.text",
                message: "The question must be 1 to 300 characters.",
            });
        }
        if !(MIN_OPTIONS..=MAX_OPTIONS).contains(&self.options.len()) {
            return Err(Invalid {
                path: "poll.answers",
                message: "A poll needs 2 to 10 answers.",
            });
        }
        if self
            .options
            .iter()
            .any(|o| o.trim().is_empty() || o.chars().count() > MAX_OPTION)
        {
            return Err(Invalid {
                path: "poll.answers",
                message: "Each answer must be 1 to 100 characters.",
            });
        }
        let mut seen = HashSet::new();
        if !self
            .options
            .iter()
            .all(|o| seen.insert(o.trim().to_lowercase()))
        {
            return Err(Invalid {
                path: "poll.answers",
                message: "Two answers are the same.",
            });
        }
        if self.content().len() > MAX_CONTENT {
            return Err(Invalid {
                path: "poll",
                message: "The poll is too long.",
            });
        }
        Ok(())
    }

    /// From Fluxer's `poll` field on a new message. Answer emoji, duration
    /// and anonymous voting have no Relay counterpart: emoji are dropped,
    /// the other two are hidden in the composer.
    pub fn from_fluxer(poll: &Value) -> Result<Self, Invalid> {
        let question = poll
            .pointer("/question/text")
            .and_then(Value::as_str)
            .ok_or(Invalid {
                path: "poll.question.text",
                message: "The question is missing.",
            })?;
        let answers = poll
            .get("answers")
            .and_then(Value::as_array)
            .ok_or(Invalid {
                path: "poll.answers",
                message: "The answers are missing.",
            })?;
        let options = answers
            .iter()
            .map(|answer| {
                answer
                    .pointer("/poll_media/text")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .ok_or(Invalid {
                        path: "poll.answers",
                        message: "An answer has no text.",
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        if poll.get("anonymous_voting").and_then(Value::as_bool) == Some(true) {
            return Err(Invalid {
                path: "poll.anonymous_voting",
                message: "Relay polls show who voted.",
            });
        }
        let poll = Self {
            question: question.to_owned(),
            options,
            multiple: poll
                .get("allow_multiselect")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        };
        poll.check()?;
        Ok(poll)
    }

    /// Voters per option, in order, with Relay's one-vote rule applied.
    pub fn voters(&self, reactions: &[Reaction]) -> Vec<Vec<String>> {
        let mut counted = HashSet::new();
        (0..self.options.len())
            .map(|index| {
                let emoji = vote_emoji(index);
                let mut voters = Vec::new();
                for reaction in reactions.iter().filter(|r| r.emoji == emoji) {
                    for user in &reaction.user_ids {
                        if user.is_empty() || voters.contains(user) {
                            continue;
                        }
                        if self.multiple || counted.insert(user.clone()) {
                            voters.push(user.clone());
                        }
                    }
                }
                voters
            })
            .collect()
    }

    /// Fluxer's `MessagePollResponse`. `own` is the viewer's Relay user id on
    /// this server, for `me_voted`.
    pub fn to_fluxer(&self, reactions: &[Reaction], own: &str) -> Value {
        let voters = self.voters(reactions);
        let answers: Vec<Value> = self
            .options
            .iter()
            .enumerate()
            .map(|(index, text)| json!({"answer_id": index + 1, "poll_media": {"text": text}}))
            .collect();
        let counts: Vec<Value> = voters
            .iter()
            .enumerate()
            .filter(|(_, users)| !users.is_empty())
            .map(|(index, users)| {
                json!({"id": index + 1, "count": users.len(), "me_voted": users.iter().any(|u| u == own)})
            })
            .collect();
        json!({
            "question": {"text": self.question},
            "answers": answers,
            "expiry": NO_EXPIRY,
            "allow_multiselect": self.multiple,
            "anonymous_voting": false,
            "layout_type": 1,
            "results": {"is_finalized": false, "answer_counts": counts},
        })
    }

    /// The reactions to add (`true`) or remove (`false`) so that `own`'s votes
    /// become `answer_ids` (Fluxer's numbering, from 1; empty clears).
    pub fn vote_changes(
        &self,
        reactions: &[Reaction],
        own: &str,
        answer_ids: &[i64],
    ) -> Result<Vec<(String, bool)>, Invalid> {
        let mut wanted = Vec::new();
        for &id in answer_ids {
            let index = usize::try_from(id - 1)
                .ok()
                .filter(|&i| i < self.options.len())
                .ok_or(Invalid {
                    path: "answer_ids",
                    message: "That answer is not in this poll.",
                })?;
            if !wanted.contains(&index) {
                wanted.push(index);
            }
        }
        if !self.multiple && wanted.len() > 1 {
            return Err(Invalid {
                path: "answer_ids",
                message: "This poll takes one answer.",
            });
        }
        let mut changes = Vec::new();
        for reaction in reactions {
            if let Some(index) = vote_index(&reaction.emoji) {
                if reaction.user_ids.iter().any(|u| u == own) && !wanted.contains(&index) {
                    changes.push((reaction.emoji.clone(), false));
                }
            }
        }
        for index in wanted {
            let emoji = vote_emoji(index);
            let has = reactions
                .iter()
                .any(|r| r.emoji == emoji && r.user_ids.iter().any(|u| u == own));
            if !has {
                changes.push((emoji, true));
            }
        }
        Ok(changes)
    }
}

/// The answer to `GET /experiments`. Fluxer turns polls on for a part of its
/// users at a time, and offers "Create poll" only to those named here. Its
/// other experiments are left out, which means off.
pub fn rollout() -> Value {
    json!({
        // The longest pause Fluxer accepts between two of these questions.
        "poll_interval_seconds": 86_400,
        "poll_jitter_percent": 0,
        "assignments": {"polls": {"enabled": true, "experiment_enabled": true}},
    })
}

pub fn vote_emoji(index: usize) -> String {
    format!("{VOTE_PREFIX}{index}")
}

/// The option index of a vote reaction; `None` for ordinary reactions.
pub fn vote_index(emoji: &str) -> Option<usize> {
    let digits = emoji.strip_prefix(VOTE_PREFIX)?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) || digits.len() > 3 {
        return None;
    }
    digits.parse().ok()
}

/// True for reactions that are poll machinery, never shown as reactions.
pub fn is_vote(emoji: &str) -> bool {
    emoji.starts_with(VOTE_PREFIX)
}

#[cfg(test)]
#[path = "polls_tests.rs"]
mod tests;
