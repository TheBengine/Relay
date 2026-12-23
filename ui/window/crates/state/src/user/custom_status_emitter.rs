// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/CustomStatusEmitter.ts

use base::{Id, Str};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, PartialEq)]
enum Heard {
    Presence(Id),
    MemberList(Id, Str, Id),
}

#[derive(Default)]
pub struct CustomStatusEmitter {
    listeners: RefCell<Vec<(u64, Heard, Rc<dyn Fn()>)>>,
    next: Cell<u64>,
}

rx::store!(pub fn custom_status_emitter() -> CustomStatusEmitter = CustomStatusEmitter::default(););

/// Listens until it is dropped.
#[must_use]
pub struct Subscribed(u64);
impl Drop for Subscribed {
    fn drop(&mut self) {
        let gone = {
            let mut listeners = custom_status_emitter().listeners.borrow_mut();
            listeners.iter().position(|(id, ..)| *id == self.0).map(|at| listeners.remove(at))
        };
        drop(gone);
    }
}

impl CustomStatusEmitter {
    fn on(&self, what: Heard, callback: impl Fn() + 'static) -> Subscribed {
        let id = self.next.get();
        self.next.set(id + 1);
        self.listeners.borrow_mut().push((id, what, Rc::new(callback)));
        Subscribed(id)
    }
    fn emit(&self, what: Heard) {
        let run: Vec<_> = self.listeners.borrow().iter().filter(|(_, heard, _)| *heard == what).map(|(.., run)| run.clone()).collect();
        run.iter().for_each(|run| run());
    }

    pub fn emit_presence_change(&self, user_id: Id) {
        self.emit(Heard::Presence(user_id));
    }
    pub fn emit_member_list_change(&self, guild_id: Id, list_id: &str, user_id: Id) {
        self.emit(Heard::MemberList(guild_id, list_id.to_owned().into(), user_id));
    }
    pub fn subscribe_to_presence(&self, user_id: Id, callback: impl Fn() + 'static) -> Subscribed {
        self.on(Heard::Presence(user_id), callback)
    }
    pub fn subscribe_to_member_list(&self, guild_id: Id, list_id: &str, user_id: Id, callback: impl Fn() + 'static) -> Subscribed {
        self.on(Heard::MemberList(guild_id, list_id.to_owned().into(), user_id), callback)
    }
}
