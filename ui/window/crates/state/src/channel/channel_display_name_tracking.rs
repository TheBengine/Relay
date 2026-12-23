// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/ChannelDisplayNameTracking.ts

use crate::channel::channel::Channel;
use crate::users;
use base::{Id, Str};
use std::rc::Rc;

/// Everything the names of these groups are made of; the source makes a text of it.
pub type TrackedRecipientNameKey = Vec<(Id, Str, Option<Str>, Option<Str>)>;

pub fn tracked_recipient_name_key(
    snapshots: &[Rc<Channel>],
    friend_nickname: impl Fn(Id) -> Option<Str>,
) -> TrackedRecipientNameKey {
    let people = snapshots.iter().flat_map(|snapshot| snapshot.recipient_ids.iter().copied());
    people
        .map(|id| {
            let user = users().get_user(id);
            let name = user.as_ref().map(|user| user.username.clone()).unwrap_or_default();
            (id, name, user.and_then(|user| user.global_name.clone()), friend_nickname(id))
        })
        .collect()
}
