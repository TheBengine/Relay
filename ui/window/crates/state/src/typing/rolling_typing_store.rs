// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/typing/rolling/RollingTypingStore.ts

use super::typing_send_throttle::TYPING_ROLLING_EXPIRY_MS;
use crate::live::{on_news, News};
use crate::member::guild_members::later::after;
use crate::{relationships, users};
use base::Id;
use rx::{Computed, ObsMap};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use view::Timer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypingOrigin {
    Local,
    Gateway,
}

/// In the order they began; `true`: the server has told of it.
type Typists = Rc<Vec<(Id, bool)>>;

/// Who is writing where. Every entry ends by itself after ten seconds.
#[derive(Default)]
pub struct RollingTypingStore {
    entries: ObsMap<Id, Typists>,
    timers: RefCell<HashMap<(Id, Id), Option<Timer>>>,
    typing_user_ids_by_channel: RefCell<HashMap<Id, Rc<Computed<Rc<Vec<Id>>>>>>,
}

rx::store!(pub fn rolling_typing() -> RollingTypingStore = RollingTypingStore::default(););

impl RollingTypingStore {
    fn typists(&self, channel_id: Id) -> Typists {
        self.entries.get(&channel_id).unwrap_or_default()
    }

    pub fn start(&'static self, channel_id: Id, user_id: Id, origin: TypingOrigin) {
        let timer = after(TYPING_ROLLING_EXPIRY_MS, move || self.remove(channel_id, user_id));
        self.timers.borrow_mut().insert((channel_id, user_id), timer);
        let confirmed = origin == TypingOrigin::Gateway;
        rx::untracked(|| {
            let mut typists = self.typists(channel_id);
            match Rc::make_mut(&mut typists).iter_mut().find(|(user, _)| *user == user_id) {
                Some((_, known)) if *known || !confirmed => return,
                Some((_, known)) => *known = true,
                None => Rc::make_mut(&mut typists).push((user_id, confirmed)),
            }
            self.entries.insert(channel_id, typists);
        });
    }

    pub fn remove(&self, channel_id: Id, user_id: Id) {
        self.timers.borrow_mut().remove(&(channel_id, user_id));
        rx::untracked(|| {
            let mut typists = self.typists(channel_id);
            if !typists.iter().any(|(user, _)| *user == user_id) {
                return;
            }
            Rc::make_mut(&mut typists).retain(|(user, _)| *user != user_id);
            if typists.is_empty() {
                self.entries.remove(&channel_id);
            } else {
                self.entries.insert(channel_id, typists);
            }
        });
    }

    pub fn reset(&self) {
        self.timers.borrow_mut().clear();
        self.entries.clear();
        self.typing_user_ids_by_channel.borrow_mut().clear();
    }

    pub fn count_typists(&self, channel_id: Id) -> usize {
        self.typists(channel_id).len()
    }

    /// Without the present user, those they blocked, and strangers.
    pub fn get_typing_user_ids(&'static self, channel_id: Id) -> Rc<Vec<Id>> {
        let ids = self.typing_user_ids_by_channel.borrow_mut().entry(channel_id).or_insert_with(|| {
            Rc::new(Computed::new(move || Rc::new(self.collect_typing_user_ids(channel_id))))
        }).clone();
        ids.get()
    }

    pub fn is_typing(&self, channel_id: Id, user_id: Id) -> bool {
        self.typists(channel_id).iter().any(|(user, _)| *user == user_id)
    }

    /// Oneself only once the server has told of it.
    pub fn is_member_list_typing(&self, channel_id: Id, user_id: Id, current_user_id: Option<Id>) -> bool {
        if current_user_id == Some(user_id) {
            return self.is_confirmed_typing(channel_id, user_id);
        }
        self.is_typing(channel_id, user_id)
    }

    pub fn is_confirmed_typing(&self, channel_id: Id, user_id: Id) -> bool {
        self.typists(channel_id).contains(&(user_id, true))
    }

    fn collect_typing_user_ids(&self, channel_id: Id) -> Vec<Id> {
        let typists = self.typists(channel_id);
        let current_user_id = users().current_user_id();
        let shown = typists.iter().map(|(user, _)| *user).filter(|user| {
            Some(*user) != current_user_id && !relationships().is_blocked(*user) && users().get_user(*user).is_some()
        });
        shown.collect()
    }
}

pub(crate) fn start() {
    on_news(|news| match news {
        News::TypingStarted { channel_id, user_id } => {
            rolling_typing().start(*channel_id, *user_id, TypingOrigin::Gateway);
        }
        News::TypingStopped { channel_id, user_id } => rolling_typing().remove(*channel_id, *user_id),
        News::TypingReset => rolling_typing().reset(),
        _ => {}
    });
}
