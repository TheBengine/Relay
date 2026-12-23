// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/state/MemberPendingEdits.ts

use crate::member::guild_members::later::{after, spawn};
use base::Id;
use host::http::Error;
use rustc_hash::FxHashMap;
use rx::ObsMap;
use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use view::Timer;

const ECHO_GRACE_MS: i32 = 5000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MemberEditField {
    Mute,
    Deaf,
    Role(Id),
}

/// Community and person.
type MemberKey = (Id, Id);
type Sending = Pin<Box<dyn Future<Output = Result<(), Error>>>>;

struct QueuedEdit {
    value: bool,
    send: Box<dyn Fn(bool) -> Sending>,
    on_failure: Box<dyn Fn(&Error)>,
}

#[derive(Default)]
struct MemberEditSession {
    /// In the order in which the fields were first changed.
    queue: Vec<(MemberEditField, QueuedEdit)>,
    fields: Vec<MemberEditField>,
    accepted: FxHashMap<MemberEditField, bool>,
    running: bool,
    confirmed: u32,
    echoes: u32,
    grace_timer: Option<Timer>,
}

type Session = Rc<RefCell<MemberEditSession>>;

/// What was changed on a member and is not confirmed by the server yet; shown in place of the member's own values.
#[derive(Default)]
pub struct MemberPendingEditsStore {
    desired: ObsMap<(MemberKey, MemberEditField), bool>,
    sessions: RefCell<FxHashMap<MemberKey, Session>>,
}

rx::store!(pub fn member_pending_edits() -> MemberPendingEditsStore = MemberPendingEditsStore::default(););

impl MemberPendingEditsStore {
    pub fn value(&self, guild_id: Id, user_id: Id, field: MemberEditField, confirmed: bool) -> bool {
        self.desired.get(&((guild_id, user_id), field)).unwrap_or(confirmed)
    }

    pub fn submit<F: Future<Output = Result<(), Error>> + 'static>(
        &self,
        guild_id: Id,
        user_id: Id,
        field: MemberEditField,
        value: bool,
        send: impl Fn(bool) -> F + 'static,
        on_failure: impl Fn(&Error) + 'static,
    ) {
        let key = (guild_id, user_id);
        let session = self.sessions.borrow_mut().entry(key).or_default().clone();
        let edit = QueuedEdit { value, send: Box::new(move |value| Box::pin(send(value))), on_failure: Box::new(on_failure) };
        let is_running = {
            let mut session = session.borrow_mut();
            session.grace_timer = None;
            if !session.fields.contains(&field) {
                session.fields.push(field);
            }
            match session.queue.iter_mut().find(|(queued, _)| *queued == field) {
                Some((_, queued)) => *queued = edit,
                None => session.queue.push((field, edit)),
            }
            std::mem::replace(&mut session.running, true)
        };
        self.desired.insert((key, field), value);
        if !is_running {
            spawn(member_pending_edits().drain(key, session));
        }
    }

    pub fn observe_echo(&self, guild_id: Id, user_id: Id) {
        let key = (guild_id, user_id);
        let Some(session) = self.sessions.borrow().get(&key).cloned() else { return };
        session.borrow_mut().echoes += 1;
        self.settle_if_idle(key, &session);
    }

    pub fn reset(&self) {
        let sessions = self.sessions.take();
        for session in sessions.values() {
            session.borrow_mut().grace_timer = None;
        }
        self.desired.clear();
    }

    fn is_current(&self, key: MemberKey, session: &Session) -> bool {
        self.sessions.borrow().get(&key).is_some_and(|known| Rc::ptr_eq(known, session))
    }

    async fn drain(&self, key: MemberKey, session: Session) {
        loop {
            let next = {
                let mut session = session.borrow_mut();
                if session.queue.is_empty() { None } else { Some(session.queue.remove(0)) }
            };
            let Some((field, edit)) = next else { break };
            let result = (edit.send)(edit.value).await;
            if !self.is_current(key, &session) {
                return;
            }
            match result {
                Ok(()) => {
                    let mut session = session.borrow_mut();
                    session.confirmed += 1;
                    session.accepted.insert(field, edit.value);
                }
                Err(error) => {
                    self.reject(key, &session, field);
                    (edit.on_failure)(&error);
                }
            }
        }
        session.borrow_mut().running = false;
        self.settle_if_idle(key, &session);
    }

    fn reject(&self, key: MemberKey, session: &Session, field: MemberEditField) {
        let accepted = {
            let session = session.borrow();
            if session.queue.iter().any(|(queued, _)| *queued == field) {
                return;
            }
            session.accepted.get(&field).copied()
        };
        match accepted {
            Some(value) => self.desired.insert((key, field), value),
            None => {
                self.desired.remove(&(key, field));
            }
        }
    }

    fn settle_if_idle(&self, key: MemberKey, session: &Session) {
        let is_settled = {
            let mut session = session.borrow_mut();
            if session.running || !session.queue.is_empty() {
                return;
            }
            session.grace_timer = None;
            session.echoes >= session.confirmed
        };
        if is_settled {
            self.finish(key, session);
            return;
        }
        let waiting = session.clone();
        let timer = after(ECHO_GRACE_MS, move || member_pending_edits().finish(key, &waiting));
        session.borrow_mut().grace_timer = timer;
    }

    fn finish(&self, key: MemberKey, session: &Session) {
        if !self.is_current(key, session) {
            return;
        }
        self.sessions.borrow_mut().remove(&key);
        let (timer, fields) = {
            let mut session = session.borrow_mut();
            (session.grace_timer.take(), std::mem::take(&mut session.fields))
        };
        drop(timer);
        rx::batch(|| {
            for field in fields {
                self.desired.remove(&(key, field));
            }
        });
    }
}

pub fn start() {
    crate::app::resettable_states::resettable_states().register("MemberPendingEdits", || member_pending_edits().reset());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn shows_what_was_asked_until_the_server_says_so() {
        let store = member_pending_edits();
        let (guild, user) = (Id(1), Id(2));
        let role = MemberEditField::Role(Id(3));
        store.submit(guild, user, role, true, |_| async { Ok(()) }, |_| {});
        assert!(store.value(guild, user, role, false), "sent, not told by the server yet");
        let failures = Rc::new(Cell::new(0));
        let failed = failures.clone();
        let fail = |_| async { Err(Error::default()) };
        store.submit(guild, user, role, false, fail, move |_| failed.set(failed.get() + 1));
        assert!(store.value(guild, user, role, false), "back to what was accepted");
        store.submit(guild, user, MemberEditField::Mute, true, fail, |_| {});
        assert!(!store.value(guild, user, MemberEditField::Mute, false));
        assert_eq!(failures.get(), 1);
        store.observe_echo(guild, user);
        assert!(!store.value(guild, user, role, false), "the member itself counts again");

        store.submit(guild, user, role, true, |_| std::future::pending(), |_| {});
        store.observe_echo(guild, user);
        assert!(store.value(guild, user, role, false), "still on its way");
        store.reset();
        assert!(!store.value(guild, user, role, false));
    }
}
