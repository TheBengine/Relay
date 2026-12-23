// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/CreateDMModal.tsx

use base::Id;
use view::prelude::*;

#[component]
pub fn CreateDMModal(initial_selected_user_ids: Option<Vec<Id>>, duplicate_exclude_channel_id: Option<Id>) -> Node {
    let _ = (initial_selected_user_ids, duplicate_exclude_channel_id);
    Node::Empty
}
