// SPDX-License-Identifier: AGPL-3.0-or-later

mod change_friend_nickname_modal;
pub mod relationship_action_utils;
mod relationship_error_modal_utils;

pub use change_friend_nickname_modal::ChangeFriendNicknameModal;

use relationship_action_utils as actions;
use state::slots::{self, ChangeRelationship, RelationshipChange};
use state::users;
use ui::commands::modal_commands::{self, modal};
use view::prelude::*;

pub fn register() {
    slots::CHANGE_RELATIONSHIP.fill(|ChangeRelationship { user: user_id, change, bypass_confirm }| {
        if change == RelationshipChange::SendRequest {
            return view::spawn(actions::send_friend_request(user_id));
        }
        let Some(user) = untracked(|| users().get_user(user_id)) else { return };
        let options = actions::Confirmation { bypass_confirm, show_shift_bypass_confirmation_tip: true };
        match change {
            RelationshipChange::SendRequest => {}
            RelationshipChange::AcceptRequest => actions::show_accept_friend_request_confirmation(&user, options),
            RelationshipChange::CancelRequest => view::spawn(actions::cancel_friend_request(user_id)),
            RelationshipChange::IgnoreRequest => view::spawn(actions::ignore_friend_request(user_id)),
            RelationshipChange::RemoveFriend => actions::show_remove_friend_confirmation(&user, options),
            RelationshipChange::Block => actions::show_block_user_confirmation(&user, options),
            RelationshipChange::Unblock => actions::show_unblock_user_confirmation(&user, options),
        }
    });
    slots::UNBLOCK_USER.fill(|user_id| view::spawn(actions::unblock_user(user_id)));
    slots::CHANGE_FRIEND_NICKNAME.fill(|user_id| {
        let Some(user) = untracked(|| users().get_user(user_id)) else { return };
        modal_commands::push(modal(move || jsx! { <ChangeFriendNicknameModal user={&user} /> }));
    });
}
