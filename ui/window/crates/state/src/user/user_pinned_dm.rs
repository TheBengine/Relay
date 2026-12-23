// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/UserPinnedDM.ts

use base::Id;
use host::log::Logger;
use rx::Obs;
use std::rc::Rc;

const LOGGER: Logger = Logger::new("UserPinnedDM");

#[derive(Default)]
pub struct UserPinnedDmStore {
    pinned_dms: Obs<Rc<[Id]>>,
}

impl UserPinnedDmStore {
    pub fn set_pinned_dms(&self, pinned_dms: &[Id]) {
        self.pinned_dms.set(pinned_dms.into());
        LOGGER.debug(format!("Set pinned DMs: {} channels", pinned_dms.len()));
    }

    pub fn pin_dm(&self, channel_id: Id) {
        let mut all = self.pinned_dms.get_untracked().to_vec();
        if !all.contains(&channel_id) {
            all.push(channel_id);
            self.pinned_dms.set(all.into());
            LOGGER.debug(format!("Pinned DM channel {channel_id}"));
        }
    }

    pub fn unpin_dm(&self, channel_id: Id) {
        let all = self.pinned_dms.get_untracked();
        if all.contains(&channel_id) {
            self.pinned_dms.set(all.iter().copied().filter(|id| *id != channel_id).collect());
            LOGGER.debug(format!("Unpinned DM channel {channel_id}"));
        }
    }

    /// In the order in which they were pinned.
    pub fn pinned_dms(&self) -> Rc<[Id]> {
        self.pinned_dms.get()
    }
}

rx::store!(pub fn user_pinned_dm() -> UserPinnedDmStore = UserPinnedDmStore::default(););
