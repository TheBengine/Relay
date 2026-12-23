// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stand-ins for what other stores do not have yet. A method of the store itself goes before one of these,
//! so each goes out of use when the store gets its own; then its lines here can go.

use crate::messaging::messaging_drafts::MessagingDraftsStore;
use base::Id;

// STUB
pub trait AwaitedDrafts {
    fn delete_channel_draft(&self, _channel_id: Id) {}
}
impl AwaitedDrafts for MessagingDraftsStore {}
