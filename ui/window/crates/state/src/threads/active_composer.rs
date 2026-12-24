// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/state/ActiveComposer.ts

use crate::messaging::composer_key::ComposerKey;
use crate::navigation;
use base::Id;
use std::cell::RefCell;

/// Which text field the shortcuts mean while a thread is open beside its channel.
#[derive(Default)]
pub struct ActiveComposerStore {
    /// In the order they came.
    mounted: RefCell<Vec<(ComposerKey, usize)>>,
    focused: RefCell<Option<ComposerKey>>,
}

impl ActiveComposerStore {
    /// Until the answer is called.
    pub fn register(&'static self, key: impl Into<ComposerKey>) -> impl FnOnce() + 'static {
        let key = key.into();
        let mut mounted = self.mounted.borrow_mut();
        match mounted.iter_mut().find(|(id, _)| *id == key) {
            Some((_, count)) => *count += 1,
            None => mounted.push((key.clone(), 1)),
        }
        drop(mounted);
        move || self.unregister(&key)
    }

    fn unregister(&self, key: &ComposerKey) {
        let mut mounted = self.mounted.borrow_mut();
        let Some((_, count)) = mounted.iter_mut().find(|(id, _)| id == key) else { return };
        *count -= 1;
        if *count == 0 {
            mounted.retain(|(id, _)| id != key);
            self.focused.borrow_mut().take_if(|focused| focused == key);
        }
    }

    pub fn focus(&self, key: impl Into<ComposerKey>) {
        self.focused.replace(Some(key.into()));
    }

    pub fn accepts(&self, key: impl Into<ComposerKey>) -> bool {
        self.mounted.borrow().len() <= 1 || self.target() == Some(key.into())
    }

    pub fn resolve(&self, channel_id: Id) -> Id {
        if self.mounted.borrow().len() <= 1 {
            return channel_id;
        }
        self.target().and_then(|key| key.channel()).unwrap_or(channel_id)
    }

    fn target(&self) -> Option<ComposerKey> {
        let mounted = self.mounted.borrow();
        let open = [navigation().channel_id(), navigation().thread_id()].map(|id| id.map(ComposerKey::from));
        std::iter::once(self.focused.borrow().clone())
            .chain(open)
            .flatten()
            .find(|wanted| mounted.iter().any(|(key, _)| key == wanted))
            .or_else(|| mounted.last().map(|(key, _)| key.clone()))
    }
}

rx::store!(pub fn active_composer() -> ActiveComposerStore = ActiveComposerStore::default(););
