// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/GroupDMContextMenu.tsx

use super::dm_menu_data::{has_active_direct_call_with_user, use_dm_menu_data};
use super::dm_menu_items::MuteDMMenuItem;
use crate::group::group_requests::{show_error_modal_with, toast_success};
use crate::group::change_group_dm_nickname_modal::open_change_group_dm_nickname;
use base::constants::user_constants::relationship_types;
use base::{tr, Id};
use host::log::Logger;
use serde_json::json;
use shared::confirm_modal::{ConfirmModal, Work};
use state::channel::{channel_commands, private_channel_commands};
use state::slots::{self, UserMenuItem, UserMenuItemKind as Item};
use state::user::nickname_utils;
use state::{channels, relationships, user_settings, users, Channel};
use std::rc::Rc;
use ui::action_menu::context_menu_icons::{ChangeNicknameIcon, EditIcon, RemoveFromGroupIcon, TransferOwnershipIcon};
use ui::action_menu::{DataMenuRenderer, MenuGroup, MenuItem};
use ui::commands::modal_commands;
use ui::{ButtonVariant, Trans};
use view::prelude::*;

const LOGGER: Logger = Logger::new("GroupDMContextMenu");

#[component]
pub fn GroupDMContextMenu(channel: Rc<Channel>, on_close: Callback<()>) -> Node {
    let groups = use_dm_menu_data(&channel, None, &on_close);
    jsx! {
        <>
            <DataMenuRenderer groups={groups} />
            <MenuGroup><MuteDMMenuItem channel={channel} onClose={on_close} /></MenuGroup>
        </>
    }
}

fn ask_to_remove(channel_id: Id, user_id: Id, name: Str) {
    let run = with!((name) move |_: bool| -> Option<Work> {
        Some(Box::pin(with!((name) async move {
            match private_channel_commands::remove_recipient(channel_id, user_id).await {
                Ok(()) => toast_success(tr!("Removed from group")),
                Err(error) => {
                    LOGGER.error(format!("Failed to remove from group: {error}"));
                    let message = jsx! {
                        <>
                            <strong data-flx="app.group-remove-user-failed-modal.strong"><Trans>{name}</Trans></strong>
                            <Trans>" is still in the group. Try again in a moment."</Trans>
                        </>
                    };
                    view::set_timeout(0, move || show_error_modal_with(tr!("Couldn't remove from group"), message));
                }
            }
            true
        })))
    });
    let run = Callback::new(run);
    modal_commands::push(move || jsx! {
        <ConfirmModal title={tr!("Remove from group")} description={tr!("Remove {userName} from the group?", userName = name.clone())}
            primaryText={tr!("Remove")} primaryVariant={ButtonVariant::Danger} onPrimary={run.clone()} />
    });
}

/// `GroupOwnershipTransferFailedModal`
fn show_ownership_transfer_failed(name: Str) {
    let message = jsx! {
        <>
            <Trans>"Ownership could not be transferred to "</Trans>
            <strong data-flx="guild.group-ownership-transfer-failed-modal.strong">{name}</strong>
            <Trans>" at this time."</Trans>
        </>
    };
    view::set_timeout(0, move || show_error_modal_with(tr!("Failed to transfer ownership"), message));
}

fn ask_to_make_owner(channel_id: Id, user_id: Id, name: Str) {
    let run = with!((name) move |_: bool| -> Option<Work> {
        Some(Box::pin(with!((name) async move {
            match channel_commands::update(channel_id, &json!({ "owner_id": user_id })).await {
                Ok(_) => toast_success(tr!("Ownership transferred")),
                Err(error) => {
                    LOGGER.error(format!("Failed to transfer ownership: {error}"));
                    show_ownership_transfer_failed(name);
                }
            }
            true
        })))
    });
    let run = Callback::new(run);
    modal_commands::push(move || jsx! {
        <ConfirmModal title={tr!("Transfer ownership")} primaryText={tr!("Transfer ownership")} onPrimary={run.clone()}
            description={tr!("Make {userName} the group owner? You'll lose owner privileges.", userName = name.clone())} />
    });
}

#[component]
fn CopyUserIdMenuItem() -> Node {
    Node::Empty
}

/// What can be done with a person in a group.
#[component]
pub fn GroupDMMemberContextMenu(user_id: Id, channel_id: Id, on_close: Callback<()>) -> Node {
    let me = users().current_user_id();
    let (Some(user), Some(channel)) = (users().get_user(user_id), channels().get_channel(channel_id)) else {
        return Node::Empty;
    };
    if !channel.is_group_dm() {
        return Node::Empty;
    }
    let name = nickname_utils::get_nickname(&user, None, Some(channel_id));
    let item = |kind: Item| {
        slots::USER_MENU_ITEM.call(UserMenuItem { kind, user: user.clone(), guild: None, on_close: on_close.clone() })
    };
    let change_nickname = with!((on_close) move || {
        on_close.call(());
        open_change_group_dm_nickname(channel_id, user_id);
    });
    // Relay does not offer to copy ids (`relayOffers('copy_ids')`), so `CopyUserIdMenuItem` draws nothing: often an empty group with its line.
    let advanced = jsx! {
        <MenuGroup>
            {user_settings().developer_mode().then(|| item(Item::DebugUser))}
            <CopyUserIdMenuItem />
        </MenuGroup>
    };
    if me == Some(user_id) {
        return jsx! {
            <>
                <MenuGroup>
                    {item(Item::UserProfile)}
                    {item(Item::MentionUser)}
                    <MenuItem icon={jsx! { <EditIcon /> }} onClick={change_nickname}>{tr!("Change my group nickname")}</MenuItem>
                </MenuGroup>
                {advanced}
            </>
        };
    }
    let is_owner = me.is_some() && channel.owner_id == me;
    let is_blocked = relationships().get_relationship(user_id).is_some_and(|known| known.kind == relationship_types::BLOCKED);
    let is_in_call = slots::CALL_PARTICIPANT.call((channel_id, user_id));
    let shows_call = !user.bot && !has_active_direct_call_with_user(user_id);
    let remove = with!((on_close, name) move || {
        on_close.call(());
        ask_to_remove(channel_id, user_id, name.clone());
    });
    let make_owner = with!((on_close, name) move || {
        on_close.call(());
        ask_to_make_owner(channel_id, user_id, name.clone());
    });
    let owner_items = is_owner.then(|| jsx! {
        <MenuGroup>
            <MenuItem icon={jsx! { <RemoveFromGroupIcon /> }} onClick={remove} danger={true}>{tr!("Remove from group")}</MenuItem>
            {(!user.bot).then(|| jsx! {
                <MenuItem icon={jsx! { <TransferOwnershipIcon /> }} onClick={make_owner} danger={true}>{tr!("Make group owner")}</MenuItem>
            })}
            <MenuItem icon={jsx! { <ChangeNicknameIcon /> }} onClick={change_nickname}>{tr!("Change group nickname")}</MenuItem>
        </MenuGroup>
    });
    jsx! {
        <>
            <MenuGroup>
                {item(Item::UserProfile)}
                {item(Item::MentionUser)}
                {item(Item::MessageUser)}
                {shows_call.then(|| item(Item::StartVoiceCall))}
                {item(Item::AddNote)}
                {item(Item::ChangeFriendNickname)}
            </MenuGroup>
            {is_in_call.then(|| jsx! { <MenuGroup>{item(Item::ParticipantVolumeSlider)}</MenuGroup> })}
            {owner_items}
            <MenuGroup>
                {item(Item::InviteToCommunity)}
                {item(Item::RelationshipAction)}
                {item(if is_blocked { Item::UnblockUser } else { Item::BlockUser })}
            </MenuGroup>
            {is_in_call.then(|| jsx! {
                <MenuGroup>
                    {item(Item::LocalMuteParticipant)}
                    {item(Item::EntranceSoundListener)}
                </MenuGroup>
            })}
            {advanced}
        </>
    }
}
