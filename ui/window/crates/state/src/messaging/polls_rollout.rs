// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/PollsRollout.ts and experiment/state/ExperimentAssignments.ts

use base::{tr, Id, Str};
use host::http;
use rx::Obs;
use serde::Deserialize;

/// Shown when the server refuses to send a poll.
pub fn polls_unavailable_descriptor() -> Str {
    tr!("Polls aren't available for your account.")
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Assignment {
    enabled: bool,
    experiment_enabled: bool,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Assignments {
    polls: Assignment,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Answer {
    assignments: Assignments,
}

pub struct PollsRolloutStore {
    enabled: Obs<bool>,
}

/// Making polls is an experiment of Fluxer's own service. Relay says yes to it for everyone, and to nothing else,
/// so it is asked once in each session: the asking again and again, and what the source remembers, are left out.
impl PollsRolloutStore {
    pub fn enabled(&self) -> bool {
        self.enabled.get()
    }
    /// The source lets a community have polls by itself, which Relay's never do.
    pub fn is_active_in(&self, _guild_id: Option<Id>) -> bool {
        self.enabled()
    }
    pub fn handle_unavailable(&'static self) {
        self.refresh();
    }
    pub(crate) fn refresh(&'static self) {
        crate::messaging::tasks::spawn(async move {
            // A Relay from before the polls does not know the address.
            let answer = http::get("/experiments").send::<Answer>().await.unwrap_or_default();
            self.enabled.set(answer.assignments.polls.enabled && answer.assignments.polls.experiment_enabled);
        });
    }
}

rx::store!(pub fn polls_rollout() -> PollsRolloutStore = PollsRolloutStore { enabled: Obs::new(false) };);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messaging::tasks::settle;
    use host::http::Reply;
    use serde_json::json;

    #[test]
    fn polls_are_offered_when_relay_says_so() {
        host::session::session().pretend(Id(1), "token");
        assert!(!polls_rollout().is_active_in(None));
        http::answer_with(|_| Reply::of(200, json!({"assignments": {"polls": {"enabled": true, "experiment_enabled": true}}})));
        polls_rollout().refresh();
        settle();
        assert!(polls_rollout().is_active_in(None));
        http::answer_with(|_| Reply::of(404, json!({})));
        polls_rollout().refresh();
        settle();
        assert!(!polls_rollout().is_active_in(None));
    }
}
