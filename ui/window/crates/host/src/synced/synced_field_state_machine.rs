// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/SyncedFieldStateMachine.ts

use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub enum SyncedFieldCommand<M> {
    CompareRemote(Rc<M>),
    ApplyRemote(Rc<M>),
    PreparePush(Rc<M>),
    PushLocal(Rc<M>),
}

#[derive(Debug)]
pub enum SyncedFieldMachineEvent<M> {
    RemoteObserved { enabled: bool, snapshot: Option<Rc<M>> },
    RemoteMatched,
    RemoteNeedsApply,
    LocalObserved { enabled: bool, candidate: Option<Rc<M>> },
    LocalAlreadySynced,
    LocalReadyToPush,
    ApplyFinished,
    CommandHandled,
    /// The reason.
    Failed(&'static str),
    Reset,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SyncedFieldMachineState {
    #[default]
    Idle,
    ComparingRemote,
    ApplyingRemote,
    PreparingPush,
    Pushing,
    Suspended,
}

pub struct SyncedFieldMachine<M> {
    pub state: SyncedFieldMachineState,
    pub command: Option<SyncedFieldCommand<M>>,
    pub suppress_push: bool,
    pub failure: Option<&'static str>,
    pending_remote_snapshot: Option<Rc<M>>,
    pending_local_candidate: Option<Rc<M>>,
}

impl<M> Default for SyncedFieldMachine<M> {
    fn default() -> Self {
        Self {
            state: SyncedFieldMachineState::Idle,
            command: None,
            suppress_push: false,
            failure: None,
            pending_remote_snapshot: None,
            pending_local_candidate: None,
        }
    }
}

impl<M> SyncedFieldMachine<M> {
    pub fn is_active(&self) -> bool {
        self.state != SyncedFieldMachineState::Suspended
    }

    /// What does not fit the state is passed over.
    pub fn transition(&mut self, event: SyncedFieldMachineEvent<M>) {
        use {SyncedFieldCommand as Command, SyncedFieldMachineEvent as Event, SyncedFieldMachineState as State};
        match (self.state, event) {
            (_, Event::Failed(reason)) => *self = Self { state: State::Suspended, failure: Some(reason), ..Self::default() },
            (_, Event::Reset) => *self = Self::default(),
            (State::Idle, Event::RemoteObserved { enabled: true, snapshot: Some(snapshot) }) => {
                self.state = State::ComparingRemote;
                self.command = Some(Command::CompareRemote(snapshot.clone()));
                self.pending_remote_snapshot = Some(snapshot);
                self.failure = None;
            }
            (State::Idle, Event::LocalObserved { enabled: true, candidate: Some(candidate) }) if !self.suppress_push => {
                self.state = State::PreparingPush;
                self.command = Some(Command::PreparePush(candidate.clone()));
                self.pending_local_candidate = Some(candidate);
                self.failure = None;
            }
            (State::Idle, Event::RemoteObserved { .. } | Event::LocalObserved { .. }) => self.command = None,
            (State::ComparingRemote, Event::RemoteNeedsApply) => {
                self.state = State::ApplyingRemote;
                self.suppress_push = self.pending_remote_snapshot.is_some();
                self.command = self.pending_remote_snapshot.clone().map(Command::ApplyRemote);
            }
            (State::ComparingRemote, Event::RemoteMatched) | (State::ApplyingRemote, Event::ApplyFinished) => {
                self.state = State::Idle;
                self.command = None;
                self.pending_remote_snapshot = None;
                self.suppress_push = false;
            }
            (State::PreparingPush, Event::LocalReadyToPush) => {
                self.state = State::Pushing;
                self.command = self.pending_local_candidate.clone().map(Command::PushLocal);
            }
            (State::PreparingPush, Event::LocalAlreadySynced) | (State::Pushing, Event::CommandHandled) => {
                self.state = State::Idle;
                self.command = None;
                self.pending_local_candidate = None;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{SyncedFieldCommand as Command, SyncedFieldMachineEvent as Event, SyncedFieldMachineState as State, *};

    #[test]
    fn a_remote_change_is_compared_applied_and_done() {
        let mut machine = SyncedFieldMachine::default();
        machine.transition(Event::RemoteObserved { enabled: true, snapshot: Some(Rc::new(1)) });
        assert_eq!(machine.command, Some(Command::CompareRemote(Rc::new(1))));
        machine.transition(Event::RemoteNeedsApply);
        assert_eq!((machine.state, machine.suppress_push), (State::ApplyingRemote, true));
        machine.transition(Event::LocalObserved { enabled: true, candidate: Some(Rc::new(2)) });
        assert_eq!(machine.command, Some(Command::ApplyRemote(Rc::new(1))));
        machine.transition(Event::ApplyFinished);
        assert_eq!((machine.state, machine.suppress_push, machine.command), (State::Idle, false, None));
    }

    #[test]
    fn a_failure_ends_it() {
        let mut machine = SyncedFieldMachine::default();
        machine.transition(Event::LocalObserved { enabled: true, candidate: Some(Rc::new(1)) });
        machine.transition(Event::Failed("x"));
        machine.transition(Event::LocalObserved { enabled: true, candidate: Some(Rc::new(1)) });
        assert!(!machine.is_active() && machine.command.is_none());
    }
}
