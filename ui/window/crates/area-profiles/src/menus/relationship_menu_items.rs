// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/RelationshipMenuItems.tsx

use crate::dm_action_utils::friend_request_gate_reason;
use crate::relationship::relationship_action_utils::{self as actions, Confirmation};
use crate::relationship::ChangeFriendNicknameModal;
use base::constants::account_tier_constants::tier_gated_actions;
use base::constants::user_constants::{public_user_flags, relationship_types};
use base::{tr, Id};
use state::user::account_gates::can_perform;
use state::{relationships, runtime_config, users, User};
use std::rc::Rc;
use ui::action_menu::context_menu_icons::*;
use ui::action_menu::MenuItem;
use ui::commands::modal_commands::{self, modal};
use ui::{Tooltip, TooltipMaxWidth};
use view::prelude::*;

pub fn relationship_type(user_id: Id) -> Option<u32> {
    relationships().get_relationship(user_id).map(|known| known.kind)
}

/// A bot anybody may add as a friend.
pub fn is_friendly_bot(user: &User) -> bool {
    user.bot && user.flags & u64::from(public_user_flags::FRIENDLY_BOT) != 0
}

type Ask = fn(&User, Confirmation);

/// Closes the menu, then asks; with Shift it is done at once.
fn asks(user: &Rc<User>, on_close: &Callback, ask: Ask) -> impl Fn(MouseEvent) + use<> {
    let (user, on_close) = (user.clone(), on_close.clone());
    move |event: MouseEvent| {
        let options = Confirmation::after(event.shift_key());
        on_close.run();
        ask(&user, options);
    }
}

#[component]
fn SendFriendRequestMenuItem(user: Rc<User>) -> Node {
    let user_id = user.id;
    let submitting = use_state(|| false);
    let is_sent = relationship_type(user_id) == Some(relationship_types::OUTGOING_REQUEST);
    let gate = can_perform(users().current_user().as_deref(), tier_gated_actions::FRIEND_REQUEST, false);
    let send = move || {
        if submitting.get() || is_sent {
            return;
        }
        submitting.set(true);
        view::spawn(async move {
            actions::send_friend_request(user_id).await;
            submitting.set(false);
        });
    };
    let label = if is_sent { tr!("Friend request sent") } else { tr!("Add friend") };
    let icon = jsx! { <SendFriendRequestIcon data-flx="ui.action-menu.items.relationship-menu-items.send-friend-request-menu-item.send-friend-request-icon--2" /> };
    if gate.allowed {
        return jsx! {
            <MenuItem icon={icon} onClick={send} disabled={submitting.get() || is_sent} closeOnSelect={false}>{label}</MenuItem>
        };
    }
    jsx! {
        <Tooltip text={friend_request_gate_reason(&gate)} maxWidth={TooltipMaxWidth::Xl}>
            <div data-flx="ui.action-menu.items.relationship-menu-items.send-friend-request-menu-item.div">
                <MenuItem icon={icon} onClick={send} disabled={true} closeOnSelect={false}>{label}</MenuItem>
            </div>
        </Tooltip>
    }
}

#[component]
fn AcceptFriendRequestMenuItem(user: Rc<User>, on_close: Callback) -> Node {
    let icon = jsx! { <AcceptFriendRequestIcon data-flx="ui.action-menu.items.relationship-menu-items.accept-friend-request-menu-item.accept-friend-request-icon" /> };
    let accept = asks(&user, &on_close, actions::show_accept_friend_request_confirmation);
    jsx! { <MenuItem icon={icon} onClick={accept}>{tr!("Accept friend request")}</MenuItem> }
}

#[component]
pub fn RemoveFriendMenuItem(user: Rc<User>, on_close: Callback, #[default(true)] danger: bool) -> Node {
    if runtime_config().friends_disabled() {
        return Node::Empty;
    }
    let icon = jsx! { <RemoveFriendIcon data-flx="ui.action-menu.items.relationship-menu-items.remove-friend-menu-item.remove-friend-icon" /> };
    let remove = asks(&user, &on_close, actions::show_remove_friend_confirmation);
    jsx! { <MenuItem icon={icon} onClick={remove} danger={danger}>{tr!("Remove friend")}</MenuItem> }
}

#[component]
pub fn ChangeFriendNicknameMenuItem(user: Rc<User>, on_close: Callback) -> Node {
    if runtime_config().friends_disabled() || relationship_type(user.id) != Some(relationship_types::FRIEND) {
        return Node::Empty;
    }
    let icon = jsx! { <ChangeNicknameIcon data-flx="ui.action-menu.items.relationship-menu-items.change-friend-nickname-menu-item.change-nickname-icon" /> };
    let change = move || {
        on_close.run();
        modal_commands::push(modal(with!((user) move || jsx! { <ChangeFriendNicknameModal user={&user} /> })));
    };
    jsx! { <MenuItem icon={icon} onClick={change}>{tr!("Change friend nickname")}</MenuItem> }
}

#[component]
fn IgnoreFriendRequestMenuItem(user_id: Id, on_close: Callback) -> Node {
    let icon = jsx! { <IgnoreFriendRequestIcon data-flx="ui.action-menu.items.relationship-menu-items.ignore-friend-request-menu-item.ignore-friend-request-icon" /> };
    let ignore = move || {
        on_close.run();
        view::spawn(actions::ignore_friend_request(user_id));
    };
    jsx! { <MenuItem icon={icon} onClick={ignore}>{tr!("Ignore friend request")}</MenuItem> }
}

#[component]
fn CancelFriendRequestMenuItem(user_id: Id, on_close: Callback) -> Node {
    let icon = jsx! { <CancelFriendRequestIcon data-flx="ui.action-menu.items.relationship-menu-items.cancel-friend-request-menu-item.cancel-friend-request-icon" /> };
    let cancel = move || {
        on_close.run();
        view::spawn(actions::cancel_friend_request(user_id));
    };
    jsx! { <MenuItem icon={icon} onClick={cancel}>{tr!("Cancel friend request")}</MenuItem> }
}

#[component]
pub fn BlockUserMenuItem(user: Rc<User>, on_close: Callback) -> Node {
    if user.system {
        return Node::Empty;
    }
    let icon = jsx! { <BlockUserIcon data-flx="ui.action-menu.items.relationship-menu-items.block-user-menu-item.block-user-icon" /> };
    let block = asks(&user, &on_close, actions::show_block_user_confirmation);
    jsx! { <MenuItem icon={icon} onClick={block} danger={true}>{tr!("Block")}</MenuItem> }
}

#[component]
pub fn UnblockUserMenuItem(user: Rc<User>, on_close: Callback) -> Node {
    if user.system {
        return Node::Empty;
    }
    let icon = jsx! { <BlockUserIcon data-flx="ui.action-menu.items.relationship-menu-items.unblock-user-menu-item.block-user-icon" /> };
    let unblock = asks(&user, &on_close, actions::show_unblock_user_confirmation);
    jsx! { <MenuItem icon={icon} onClick={unblock}>{tr!("Unblock")}</MenuItem> }
}

/// Add, accept, ignore or remove: what fits how one knows this person.
#[component]
pub fn RelationshipActionMenuItem(user: Rc<User>, on_close: Callback) -> Node {
    if runtime_config().friends_disabled() {
        return Node::Empty;
    }
    let user_id = user.id;
    let kind = relationship_type(user_id);
    let is_other_bot = user.bot && !is_friendly_bot(&user);
    match kind {
        Some(relationship_types::FRIEND) => jsx! { <RemoveFriendMenuItem user={user} onClose={on_close} danger={false} /> },
        Some(relationship_types::INCOMING_REQUEST) => jsx! {
            <>
                {(!is_other_bot).then(|| jsx! { <AcceptFriendRequestMenuItem user={&user} onClose={&on_close} /> })}
                <IgnoreFriendRequestMenuItem userId={user_id} onClose={&on_close} />
            </>
        },
        Some(relationship_types::OUTGOING_REQUEST) if is_other_bot => {
            jsx! { <CancelFriendRequestMenuItem userId={user_id} onClose={on_close} /> }
        }
        Some(relationship_types::OUTGOING_REQUEST) => {
            let icon = jsx! { <SendFriendRequestIcon data-flx="ui.action-menu.items.relationship-menu-items.relationship-action-menu-item.send-friend-request-icon" /> };
            jsx! { <MenuItem icon={icon} disabled={true} closeOnSelect={false}>{tr!("Friend request sent")}</MenuItem> }
        }
        Some(relationship_types::BLOCKED) => Node::Empty,
        _ if is_other_bot => Node::Empty,
        _ => jsx! { <SendFriendRequestMenuItem user={user} /> },
    }
}
