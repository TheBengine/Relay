// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stand-ins for what other stores do not have yet, as in `channel::awaited`: a method of the store itself goes
//! before one of these, and then its lines here can go.

use crate::read_state::read_states::ReadStatesStore;
use base::Id;

// STUB
pub trait AwaitedReadStates {
    /// `ReadStateCommands.bulkAckChannels`
    fn bulk_ack_channels(&self, _channel_ids: &[Id]) {}
}
impl AwaitedReadStates for ReadStatesStore {}
