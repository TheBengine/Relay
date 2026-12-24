// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/relationship/components/modals/ChangeFriendNicknameModal.tsx

use shared::base_change_nickname_modal::{BaseChangeNicknameModal, Saving};
use state::relationship::relationship_commands;
use state::{relationships, User};
use std::rc::Rc;
use view::prelude::*;

#[component]
pub fn ChangeFriendNicknameModal(user: Rc<User>) -> Node {
    let user_id = user.id;
    let current_nick = relationships().get_relationship(user_id).and_then(|known| known.nickname.clone()).unwrap_or_default();
    let save = move |nick: Option<Str>| -> Saving {
        Box::pin(async move { relationship_commands::update_friend_nickname(user_id, nick.as_deref()).await })
    };
    jsx! { <BaseChangeNicknameModal currentNick={current_nick} displayName={user.display_name()} onSave={save} /> }
}
