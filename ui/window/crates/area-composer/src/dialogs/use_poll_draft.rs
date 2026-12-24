// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/usePollDraft.ts, with ui/fluxer-patches/messaging/0008

//! A Relay poll has no emojis at its answers, never ends and is not anonymous, so the draft has none of these.

use base::constants::poll_constants::{poll_layout_types, POLL_DEFAULT_DURATION_HOURS};
use base::wire::{Field, PollAnswer, PollMedia, PollRequest, PollText};
use base::Str;
use state::app::user_limits::{get_poll_limits, PollLimits};
use std::collections::HashSet;
use view::prelude::*;

/// A Relay poll needs two answers, and no two alike.
const INITIAL_ANSWER_COUNT: usize = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PollDraftErrors {
    pub question: bool,
    pub answers: bool,
}

#[derive(Clone, PartialEq)]
pub struct PollDraftAnswer {
    pub key: u32,
    pub text: Str,
}

#[derive(Clone, Copy)]
pub struct PollDraft {
    pub question: State<Str>,
    pub answers: State<Vec<PollDraftAnswer>>,
    pub allow_multiselect: State<bool>,
    pub errors: State<PollDraftErrors>,
}

pub fn use_poll_draft() -> PollDraft {
    let empty = || (0..INITIAL_ANSWER_COUNT as u32).map(|key| PollDraftAnswer { key, text: Str::default() }).collect();
    PollDraft {
        question: use_state(Str::default),
        answers: use_state(empty),
        allow_multiselect: use_state(|| false),
        errors: use_state(PollDraftErrors::default),
    }
}

impl PollDraft {
    pub fn limits(&self) -> PollLimits {
        rx::untracked(get_poll_limits)
    }

    pub fn set_question(&self, text: Str) {
        self.question.set(text);
        self.errors.update(|errors| errors.question = false);
    }

    pub fn update_answer(&self, key: u32, text: Str) {
        self.answers.update(|answers| {
            if let Some(answer) = answers.iter_mut().find(|answer| answer.key == key) {
                answer.text = text;
            }
        });
        self.errors.update(|errors| errors.answers = false);
    }

    pub fn add_answer(&self) {
        let most = self.limits().answers;
        self.answers.update(|answers| {
            if (answers.len() as f64) < most {
                let key = answers.iter().map(|answer| answer.key + 1).max().unwrap_or(0);
                answers.push(PollDraftAnswer { key, text: Str::default() });
            }
        });
    }

    pub fn can_remove(&self) -> bool {
        self.answers.get().len() > INITIAL_ANSWER_COUNT
    }

    pub fn remove_answer(&self, key: u32) {
        if self.can_remove() {
            self.answers.update(|answers| answers.retain(|answer| answer.key != key));
        }
    }

    /// The poll, or nothing and what is missing is shown.
    pub fn build_request(&self) -> Option<PollRequest> {
        let question = self.question.get();
        let (request, errors) = build_request(&question, &self.answers.get(), self.allow_multiselect.get());
        self.errors.set(errors);
        request
    }
}

fn build_request(question: &str, answers: &[PollDraftAnswer], allow_multiselect: bool) -> (Option<PollRequest>, PollDraftErrors) {
    let question = question.trim();
    let filled: Vec<&str> = answers.iter().map(|answer| answer.text.trim()).filter(|text| !text.is_empty()).collect();
    let different: HashSet<String> = filled.iter().map(|text| text.to_lowercase()).collect();
    let errors = PollDraftErrors {
        question: question.is_empty(),
        answers: filled.len() < INITIAL_ANSWER_COUNT || different.len() < filled.len(),
    };
    if errors != PollDraftErrors::default() {
        return (None, errors);
    }
    let answer = |text: &&str| PollAnswer { poll_media: PollMedia { text: (*text).to_owned().into(), ..Default::default() }, ..Default::default() };
    let request = PollRequest {
        question: PollText { text: question.to_owned().into() },
        answers: filled.iter().map(answer).collect(),
        duration: Field::Is(POLL_DEFAULT_DURATION_HOURS),
        allow_multiselect: Field::Is(allow_multiselect),
        anonymous_voting: Field::Is(false),
        layout_type: Field::Is(poll_layout_types::DEFAULT),
    };
    (Some(request), errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(question: &str, answers: &[&str]) -> (Option<PollRequest>, PollDraftErrors) {
        let answers: Vec<_> = answers.iter().enumerate().map(|(key, text)| PollDraftAnswer { key: key as u32, text: text.to_string().into() }).collect();
        build_request(question, &answers, true)
    }

    #[test]
    fn a_poll_needs_a_question_and_two_answers_that_differ() {
        assert_eq!(asked(" ", &["a", "b"]).1, PollDraftErrors { question: true, answers: false });
        assert_eq!(asked("q", &["a", " "]).1, PollDraftErrors { question: false, answers: true });
        assert_eq!(asked("q", &["Yes", "yes ", "no"]).1, PollDraftErrors { question: false, answers: true });
    }

    #[test]
    fn it_is_sent_without_the_empty_answers() {
        let request = serde_json::to_value(asked(" q ", &["a", "", " b"]).0).unwrap_or_default();
        let answer = |text| serde_json::json!({"poll_media": {"text": text}});
        let whole = serde_json::json!({"question": {"text": "q"}, "answers": [answer("a"), answer("b")], "duration": 24,
            "allow_multiselect": true, "anonymous_voting": false, "layout_type": 1});
        assert_eq!(request, whole);
    }
}
