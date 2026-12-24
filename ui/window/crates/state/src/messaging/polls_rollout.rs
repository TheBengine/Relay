// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/{messaging/state/PollsRollout,experiment/state/ExperimentAssignments}.ts

use base::constants::guild_constants::guild_features;
use base::{tr, Id, Str};
use host::http;
use host::log::Logger;
use host::session::session;
use rx::Obs;
use serde::Deserialize;

const LOGGER: Logger = Logger::new("ExperimentAssignments");

/// Shown when the server refuses to send a poll.
pub fn polls_unavailable_descriptor() -> Str {
    tr!("Polls aren't available for your account.")
}

#[derive(Clone, Copy, Default, PartialEq, Deserialize)]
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
struct ExperimentAssignmentsResponse {
    assignments: Assignments,
}

/// Relay answers `/experiments` itself, always the same: polls are on, all others off. So it is asked once
/// for each account that becomes ready, where the source asks again every few minutes. A Relay older than 2.1.2
/// has no answer, which means no.
#[derive(Default)]
pub struct PollsRolloutStore {
    assignment: Obs<Option<(Id, Assignment)>>,
}

impl PollsRolloutStore {
    fn assigned(&self) -> Assignment {
        let user_id = session().user_id();
        self.assignment.get().filter(|(owner, _)| Some(*owner) == user_id).map(|(_, polls)| polls).unwrap_or_default()
    }

    pub fn enabled(&self) -> bool {
        self.assigned().enabled
    }

    /// `experimentActiveForUserOrGuild`.
    pub fn is_active_in(&self, guild_id: Option<Id>) -> bool {
        let polls = self.assigned();
        let in_guild = || guild_id.and_then(|id| crate::guilds().get_guild(id)).is_some_and(|guild| guild.has_feature(guild_features::POLLS));
        polls.experiment_enabled && (polls.enabled || in_guild())
    }

    pub fn handle_unavailable(&self) {
        start();
    }
}

rx::store!(pub fn polls_rollout() -> PollsRolloutStore = PollsRolloutStore::default(););

/// Asks which experiments the account that is signed in has.
pub fn start() {
    let Some(user_id) = session().user_id() else { return };
    view::spawn(async move {
        match http::get("/experiments").silent().reply().await {
            Ok(reply) if reply.is_ok() => match serde_json::from_str::<ExperimentAssignmentsResponse>(&reply.text) {
                Ok(answer) => polls_rollout().assignment.set(Some((user_id, answer.assignments.polls))),
                Err(error) => LOGGER.warn(format!("Discarding malformed experiment assignments: {error}")),
            },
            Ok(reply) => LOGGER.warn(format!("Experiment assignment request returned status: {}", reply.status)),
            Err(error) => LOGGER.warn(format!("Experiment assignment request failed: {}", error.text())),
        }
    });
}
