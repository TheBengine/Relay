// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/ChangeGroupDMNicknameModal.tsx

use shared::base_change_nickname_modal::{BaseChangeNicknameModal, Saving};
use base::Id;
use state::channel::channel_commands;
use state::{channels, users};
use ui::commands::modal_commands;
use view::prelude::*;

#[component]
pub fn ChangeGroupDMNicknameModal(channel_id: Id, user_id: Id) -> Node {
    let Some(user) = users().get_user(user_id) else { return Node::Empty };
    let current = channels().get_channel(channel_id).and_then(|channel| channel.nicks.get(&user_id).cloned()).unwrap_or_default();
    let save = Callback::new(move |nick: Option<Str>| -> Saving {
        Box::pin(async move { channel_commands::update_group_dm_nickname(channel_id, user_id, nick.as_deref()).await.map(|_| ()) })
    });
    jsx! { <BaseChangeNicknameModal currentNick={current} displayName={user.display_name()} onSave={save} /> }
}

pub fn open_change_group_dm_nickname(channel_id: Id, user_id: Id) {
    modal_commands::push(move || jsx! { <ChangeGroupDMNicknameModal channelId={channel_id} userId={user_id} /> });
}
