// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/state/ActiveComposer.ts

use crate::navigation;
use base::Id;
use std::cell::{Cell, RefCell};

/// Which text field the shortcuts mean while a thread is open beside its channel.
#[derive(Default)]
pub struct ActiveComposerStore {
    /// In the order they came.
    mounted: RefCell<Vec<(Id, usize)>>,
    focused_channel_id: Cell<Option<Id>>,
}

impl ActiveComposerStore {
    /// Until the answer is called.
    pub fn register(&'static self, channel_id: Id) -> impl FnOnce() {
        let mut mounted = self.mounted.borrow_mut();
        match mounted.iter_mut().find(|(id, _)| *id == channel_id) {
            Some((_, count)) => *count += 1,
            None => mounted.push((channel_id, 1)),
        }
        move || self.unregister(channel_id)
    }

    fn unregister(&self, channel_id: Id) {
        let mut mounted = self.mounted.borrow_mut();
        let Some((_, count)) = mounted.iter_mut().find(|(id, _)| *id == channel_id) else { return };
        *count -= 1;
        if *count == 0 {
            mounted.retain(|(id, _)| *id != channel_id);
            if self.focused_channel_id.get() == Some(channel_id) {
                self.focused_channel_id.set(None);
            }
        }
    }

    pub fn focus(&self, channel_id: Id) {
        self.focused_channel_id.set(Some(channel_id));
    }

    pub fn accepts(&self, channel_id: Id) -> bool {
        self.mounted.borrow().len() <= 1 || self.target() == Some(channel_id)
    }

    pub fn resolve(&self, channel_id: Id) -> Id {
        if self.mounted.borrow().len() <= 1 {
            return channel_id;
        }
        self.target().unwrap_or(channel_id)
    }

    fn target(&self) -> Option<Id> {
        let mounted = self.mounted.borrow();
        [self.focused_channel_id.get(), navigation().channel_id(), navigation().thread_id()]
            .into_iter()
            .flatten()
            .find(|wanted| mounted.iter().any(|(id, _)| id == wanted))
            .or_else(|| mounted.last().map(|(id, _)| *id))
    }
}

rx::store!(pub fn active_composer() -> ActiveComposerStore = ActiveComposerStore::default(););
