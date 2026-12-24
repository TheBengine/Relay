// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/usePollDraft.ts

use base::constants::poll_constants::{poll_layout_types, POLL_DEFAULT_DURATION_HOURS};
use base::wire::{Field, PollAnswer, PollMedia, PollRequest, PollText};
use base::Str;
use state::app::user_limits::{get_poll_limits, PollLimits};
use std::collections::HashSet;
use view::prelude::*;

const INITIAL_ANSWER_COUNT: usize = 2;
const POLL_DURATION_PRESETS_HOURS: [u32; 6] = [1, 4, 8, 24, 72, 168];

#[derive(Clone, Debug, PartialEq)]
pub struct PollDraftAnswer {
    pub key: u64,
    pub text: Str,
}

/// What has been written. Relay's polls have no emoji in the answers, no end and no anonymous votes
/// (`relay-patch` in `PollForm.tsx`), so the source's fields for them are left out.
#[derive(Clone, Debug, PartialEq)]
pub struct PollDraftState {
    pub question: Str,
    pub answers: Vec<PollDraftAnswer>,
    next_key: u64,
    pub allow_multiselect: bool,
    pub question_missing: bool,
    pub answers_missing: bool,
}

impl Default for PollDraftState {
    fn default() -> Self {
        let mut draft = PollDraftState {
            question: Str::EMPTY,
            answers: Vec::new(),
            next_key: 0,
            allow_multiselect: false,
            question_missing: false,
            answers_missing: false,
        };
        (0..INITIAL_ANSWER_COUNT).for_each(|_| draft.push_answer());
        draft
    }
}

impl PollDraftState {
    fn push_answer(&mut self) {
        self.answers.push(PollDraftAnswer { key: self.next_key, text: Str::EMPTY });
        self.next_key += 1;
    }

    pub fn can_remove(&self) -> bool {
        self.answers.len() > INITIAL_ANSWER_COUNT
    }

    fn remove_answer(&mut self, key: u64) {
        if self.can_remove() {
            self.answers.retain(|answer| answer.key != key);
        }
    }

    /// `None` when something is missing, which is then marked. A Relay poll needs two answers, and no two alike.
    fn build_request(&mut self, duration: u32) -> Option<PollRequest> {
        let question = self.question.trim();
        let filled: Vec<&str> = self.answers.iter().map(|answer| answer.text.trim()).filter(|text| !text.is_empty()).collect();
        let different: HashSet<String> = filled.iter().map(|text| text.to_lowercase()).collect();
        let answers_missing = filled.len() < INITIAL_ANSWER_COUNT || different.len() < filled.len();
        let answer = |text: &str| PollAnswer {
            answer_id: Field::Absent,
            poll_media: PollMedia { text: text.to_owned().into(), emoji: Field::Absent },
        };
        let request = (!question.is_empty() && !answers_missing).then(|| PollRequest {
            question: PollText { text: question.to_owned().into() },
            answers: filled.iter().map(|text| answer(text)).collect(),
            duration: Field::Is(duration),
            allow_multiselect: Field::Is(self.allow_multiselect),
            anonymous_voting: Field::Is(false),
            layout_type: Field::Is(poll_layout_types::DEFAULT),
        });
        self.question_missing = question.is_empty();
        self.answers_missing = answers_missing;
        request
    }
}

fn default_duration(longest: f64) -> u32 {
    let offered = || POLL_DURATION_PRESETS_HOURS.into_iter().filter(|hours| f64::from(*hours) <= longest);
    if offered().any(|hours| hours == POLL_DEFAULT_DURATION_HOURS) {
        return POLL_DEFAULT_DURATION_HOURS;
    }
    offered().last().unwrap_or(1)
}

#[derive(Clone, Copy, PartialEq)]
pub struct PollDraft {
    pub limits: PollLimits,
    pub state: State<PollDraftState>,
}

impl PollDraft {
    pub fn set_question(&self, text: Str) {
        self.state.update(|draft| {
            draft.question = text;
            draft.question_missing = false;
        });
    }
    pub fn set_answer(&self, key: u64, text: Str) {
        self.state.update(|draft| {
            draft.answers.iter_mut().filter(|answer| answer.key == key).for_each(|answer| answer.text = text.clone());
            draft.answers_missing = false;
        });
    }
    pub fn can_add(&self) -> bool {
        self.state.with(|draft| (draft.answers.len() as f64) < self.limits.answers)
    }
    pub fn add_answer(&self) {
        if self.can_add() {
            self.state.update(PollDraftState::push_answer);
        }
    }
    pub fn remove_answer(&self, key: u64) {
        self.state.update(|draft| draft.remove_answer(key));
    }
    pub fn set_allow_multiselect(&self, on: bool) {
        self.state.update(|draft| draft.allow_multiselect = on);
    }
    pub fn build_request(&self) -> Option<PollRequest> {
        let mut request = None;
        self.state.update(|draft| request = draft.build_request(default_duration(self.limits.duration_hours)));
        request
    }
}

pub fn use_poll_draft() -> PollDraft {
    let limits = use_memo((), get_poll_limits);
    PollDraft { limits, state: use_state(PollDraftState::default) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(question: &str, answers: &[&str]) -> PollDraftState {
        let mut draft = PollDraftState { question: question.to_owned().into(), ..Default::default() };
        while draft.answers.len() < answers.len() {
            draft.push_answer();
        }
        draft.answers.iter_mut().zip(answers).for_each(|(answer, text)| answer.text = (*text).to_owned().into());
        draft
    }

    #[test]
    fn a_poll_needs_a_question_and_two_different_answers() {
        let missing = |question, answers: &[&str]| {
            let mut draft = draft(question, answers);
            assert!(draft.build_request(24).is_none());
            (draft.question_missing, draft.answers_missing)
        };
        assert_eq!(missing(" ", &["a", "b"]), (true, false));
        assert_eq!(missing("Lunch?", &["a", " "]), (false, true));
        assert_eq!(missing("Lunch?", &["Pizza", "pizza ", "soup"]), (false, true));
        assert_eq!(missing("", &[]), (true, true));

        let request = draft(" Lunch? ", &["Pizza ", "", "soup"]).build_request(24).expect("whole");
        let texts: Vec<_> = request.answers.iter().map(|answer| answer.poll_media.text.to_string()).collect();
        assert_eq!((request.question.text.as_str(), texts), ("Lunch?", vec!["Pizza".to_owned(), "soup".to_owned()]));
    }

    #[test]
    fn two_answers_always_stay() {
        let mut draft = draft("", &["a", "b", "c"]);
        draft.remove_answer(0);
        draft.remove_answer(1);
        assert_eq!(draft.answers.iter().map(|answer| answer.key).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn the_longest_allowed_time_when_a_day_is_too_long() {
        assert_eq!((default_duration(168.0), default_duration(10.0), default_duration(0.0)), (24, 8, 1));
    }
}
