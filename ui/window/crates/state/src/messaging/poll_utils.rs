// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/PollUtils.ts (readPollResult)

use base::constants::poll_constants::POLL_RESULT_EMBED_TYPE;
use base::wire::Embed;
use base::{Id, Str};

#[derive(Clone, Debug, PartialEq)]
pub struct PollVictorEmoji {
    pub id: Option<Id>,
    pub name: Str,
    pub animated: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct PollVictor {
    pub answer_id: u32,
    pub text: Str,
    pub emoji: Option<PollVictorEmoji>,
}
/// How a poll ended, from the message that says so.
#[derive(Clone, Debug, PartialEq)]
pub struct PollResultSummary {
    pub question: Str,
    pub total: u32,
    pub victor_votes: u32,
    pub victor: Option<PollVictor>,
}

pub fn read_poll_result(embeds: &[Embed]) -> Option<PollResultSummary> {
    let embed = embeds.iter().find(|embed| &*embed.r#type == POLL_RESULT_EMBED_TYPE)?;
    let fields = embed.fields.value()?;
    let get = |name: &str| fields.iter().rev().find(|field| &*field.name == name).map(|field| field.value.clone());
    let number = |name: &str| get(name).and_then(|value| value.parse().ok()).unwrap_or(0);
    Some(PollResultSummary {
        question: get("poll_question_text").unwrap_or_default(),
        total: number("total_votes"),
        victor_votes: number("victor_answer_votes"),
        victor: get("victor_answer_id").map(|_| PollVictor {
            answer_id: number("victor_answer_id"),
            text: get("victor_answer_text").unwrap_or_default(),
            emoji: get("victor_answer_emoji_name").filter(|name| !name.is_empty()).map(|name| PollVictorEmoji {
                id: get("victor_answer_emoji_id").and_then(|id| Id::parse(&id)),
                name,
                animated: get("victor_answer_emoji_animated").as_deref() == Some("true"),
            }),
        }),
    })
}
