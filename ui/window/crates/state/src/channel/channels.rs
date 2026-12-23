// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/Channels.ts

use crate::channel::channel::Channel;
use base::Id;
use std::rc::Rc;

#[derive(Default)]
pub struct ChannelsStore {}

impl ChannelsStore {
    pub fn get_channel(&self, _id: Id) -> Option<Rc<Channel>> {
        None
    }
}

rx::store!(pub fn channels() -> ChannelsStore = ChannelsStore::default(););
