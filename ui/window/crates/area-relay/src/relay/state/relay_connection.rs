// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/state/RelayConnection.ts

//! Which of the person's communities Relay cannot reach right now, and why.
//! The core keeps every saved sign-in connected by itself and says on topic
//! `connection` when this list has changed.

use host::relay;
use rx::{Obs, ObsSet};
use serde::Deserialize;
use std::cell::Cell;
use view::Str;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProblemState {
    Away,
    Refused,
    SignIn,
    SignedOut,
    #[serde(other)]
    Connecting,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ConnectionProblem {
    pub url: Str,
    #[serde(default)]
    pub guild_id: Option<Str>,
    pub name: Str,
    /// The Friends service.
    #[serde(default)]
    pub friends: bool,
    #[serde(default)]
    pub guest: bool,
    pub state: ProblemState,
    #[serde(default)]
    pub reason: Option<Str>,
}

impl ConnectionProblem {
    fn key(&self) -> (ProblemKey, Str) {
        (self.state as ProblemKey, self.url.clone())
    }
}
type ProblemKey = u8;

pub struct RelayConnection {
    problems: Obs<Vec<ConnectionProblem>>,
    /// Notices the person closed; one comes back when the problem does.
    closed: ObsSet<(ProblemKey, Str)>,
    started: Cell<bool>,
    latest: Cell<u32>,
}

rx::store! {
    pub fn relay_connection() -> RelayConnection = RelayConnection {
        problems: Obs::new(Vec::new()),
        closed: ObsSet::new(),
        started: Cell::new(false),
        latest: Cell::new(0),
    };
}

impl RelayConnection {
    pub fn start(&'static self) {
        if self.started.get() || !relay::is_connected() {
            return;
        }
        self.started.set(true);
        std::mem::forget(relay::on_topic("connection", move |_| self.load()));
        self.load();
    }

    fn load(&'static self) {
        let mine = self.latest.get() + 1;
        self.latest.set(mine);
        view::spawn(async move {
            #[derive(Deserialize)]
            struct Answer {
                problems: Vec<ConnectionProblem>,
            }
            let answer = relay::invoke::<Answer>("communities.problems", &()).await;
            // A newer question has a newer answer.
            if let (Ok(answer), true) = (answer, mine == self.latest.get()) {
                self.receive(answer.problems);
            }
        });
    }

    fn receive(&self, list: Vec<ConnectionProblem>) {
        rx::batch(|| {
            let current: Vec<_> = list.iter().map(ConnectionProblem::key).collect();
            self.problems.set(list);
            for key in self.closed.values().iter().filter(|key| !current.contains(key)) {
                self.closed.remove(key);
            }
        });
        // TODO(state): the open conversation asks for its messages again when they had failed to load.
    }

    pub fn problems(&self) -> Vec<ConnectionProblem> {
        self.problems.get()
    }

    fn open(&self, states: &[ProblemState]) -> Vec<ConnectionProblem> {
        let open = |problem: &ConnectionProblem| states.contains(&problem.state) && !self.closed.contains(&problem.key());
        self.problems.get().into_iter().filter(open).collect()
    }

    /// Why this community shows no channels, if Relay cannot reach it.
    pub fn of_guild(&self, guild_id: &str) -> Option<ConnectionProblem> {
        self.problems.with(|all| all.iter().find(|problem| problem.guild_id.as_deref() == Some(guild_id)).cloned())
    }

    /// Relay keeps trying these.
    pub fn away(&self) -> Vec<ConnectionProblem> {
        self.open(&[ProblemState::Away, ProblemState::Refused])
    }

    /// Relay needs the person to sign in again.
    pub fn signed_out(&self) -> Vec<ConnectionProblem> {
        self.open(&[ProblemState::SignIn])
    }

    /// Rows above the window: one for all that are away, one per sign-in.
    pub fn rows(&self) -> usize {
        usize::from(!self.away().is_empty()) + self.signed_out().len()
    }

    pub fn close(&self, problems: &[ConnectionProblem]) {
        rx::batch(|| problems.iter().for_each(|problem| self.closed.insert(problem.key())));
    }
}
