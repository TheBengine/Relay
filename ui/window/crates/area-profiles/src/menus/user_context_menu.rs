// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/UserContextMenu.tsx

//! What a menu opened inside a call has besides (`isCallContext`, `privateCallContext`) is not here: the views of a
//! call have their own menus. Nor is what only the staff of a public instance sees.

use super::dm_menu_items::*;
use super::relationship_menu_items::*;
use super::user_menu_items::*;
use crate::dm_action_utils::has_active_direct_call_with_user;
use base::constants::user_constants::relationship_types;
use base::perm::Permissions;
use base::{tr, Id};
use serde_json::json;
use state::channel::{channel_commands, private_channel_commands};
use state::permissions::permission::On;
use state::slots::{self, UserMenuItem, UserMenuItemKind};
use state::user::nickname_utils::get_nickname;
use state::{channels, permission, user_settings, users, Message, User};
use std::rc::Rc;
use ui::action_menu::context_menu_icons::{ChangeNicknameIcon, CloseDMIcon, RemoveFromGroupIcon, TransferOwnershipIcon};
use ui::action_menu::{MenuGroup, MenuItem};
use ui::commands::modal_commands::{self, modal};
use ui::dialogs::ConfirmModal;
use ui::utils::work;
use ui::ButtonVariant;
use view::prelude::*;

/// Failures are said nowhere, as in the source.
fn ask_to_remove_from_group(channel_id: Id, user_id: Id, user_name: &Str) {
    let description = tr!("Remove {userName} from the group?", userName = user_name);
    let remove = move |_: bool| {
        work(async move {
            let _ = private_channel_commands::remove_recipient(channel_id, user_id).await;
        })
    };
    modal_commands::push(modal(move || jsx! {
        <ConfirmModal title={tr!("Remove from group")} description={&description} primaryText={tr!("Remove")}
            primaryVariant={ButtonVariant::Danger} onPrimary={remove} />
    }));
}

fn ask_to_make_group_owner(channel_id: Id, user_id: Id, user_name: &Str) {
    let description = tr!("Transfer group ownership to {userName}?", userName = user_name);
    let transfer = move |_: bool| {
        view::spawn(async move {
            let _ = channel_commands::update(channel_id, &json!({ "owner_id": user_id })).await;
        });
        work(async {})
    };
    modal_commands::push(modal(move || jsx! {
        <ConfirmModal title={tr!("Change owner")} description={&description} primaryText={tr!("Transfer ownership")}
            onPrimary={transfer} />
    }));
}

#[component]
pub fn UserContextMenu(
    user: Rc<User>,
    guild_id: Option<Id>,
    channel_id: Option<Id>,
    /// The one that was clicked, to report it.
    message: Option<Rc<Message>>,
    on_close: Callback,
) -> Node {
    let user_id = user.id;
    let me = users().current_user_id();
    let is_current_user = me == Some(user_id);
    let channel = channel_id.and_then(|id| channels().get_channel(id));
    let can_mention = channel.as_ref().is_some_and(|channel| {
        channel.is_private() || permission().can(Permissions::SEND_MESSAGES, On::either(channel_id, guild_id))
    });
    let user = &user;
    let profile = || jsx! { <UserProfileMenuItem userId={user_id} guildId={guild_id} onClose={&on_close} /> };
    // `CopyUserIdMenuItem` is not offered in Relay, so this is mostly an empty group.
    let advanced = jsx! { <MenuGroup>{user_settings().developer_mode().then(|| debug_user(user, &on_close))}<super::LeftOut /></MenuGroup> };
    let report = (!user.system && !is_current_user).then(|| {
        let is_blocked = relationship_type(user_id) == Some(relationship_types::BLOCKED);
        jsx! {
            <MenuGroup>
                {message.as_ref().map(|message| jsx! { <ReportMessageMenuItem message={message} onClose={&on_close} /> })}
                <ReportUserProfileMenuItem user={user} guildId={guild_id} onClose={&on_close} />
                {if is_blocked {
                    jsx! { <UnblockUserMenuItem user={user} onClose={&on_close} /> }
                } else {
                    jsx! { <BlockUserMenuItem user={user} onClose={&on_close} /> }
                }}
            </MenuGroup>
        }
    });
    let can_be_called = !is_current_user && !user.bot && !has_active_direct_call_with_user(user_id);

    if let Some(channel) = channel.as_ref().filter(|channel| channel.is_dm()) {
        let id = channel.id;
        let partner = channel.recipient_ids.iter().find(|id| Some(**id) != me).or(channel.recipient_ids.first());
        let partner = partner.and_then(|id| users().get_user(*id));
        let name = get_nickname(partner.as_ref().unwrap_or(user), None, None);
        let close_icon = if is_current_user {
            "ui.action-menu.user-context-menu.render-dm-self-menu.close-dm-icon"
        } else {
            "ui.action-menu.user-context-menu.render-dm-other-menu.close-dm-icon"
        };
        let close = jsx! {
            <MenuItem icon={jsx! { <CloseDMIcon data-flx={close_icon} /> }}
                onClick={with!((on_close) move || {
                    on_close.run();
                    slots::CLOSE_DM.call((id, name.clone()));
                })}>
                {tr!("Close DM")}
            </MenuItem>
        };
        let of_channel = jsx! {
            <>
                <MenuGroup><MarkDMAsReadMenuItem channelId={id} onClose={&on_close} /></MenuGroup>
                <MenuGroup><FavoriteDMMenuItem channelId={id} onClose={&on_close} /></MenuGroup>
            </>
        };
        if is_current_user {
            return jsx! { <>{of_channel}<MenuGroup>{profile()}{close}</MenuGroup>{advanced}</> };
        }
        let is_in_call = !user.system && slots::CALL_PARTICIPANT.call((id, user_id));
        let voice = |kind: UserMenuItemKind| {
            slots::VOICE_PARTICIPANT_MENU_ITEM.call(UserMenuItem { kind, user: user.clone(), guild: None, on_close: on_close.clone() })
        };
        return jsx! {
            <>
                {of_channel}
                <MenuGroup>
                    {profile()}
                    {(!user.system && can_be_called).then(|| jsx! { <StartVoiceCallMenuItem user={user} onClose={&on_close} /> })}
                    {(!user.system).then(|| jsx! { <AddNoteMenuItem userId={user_id} onClose={&on_close} /> })}
                    {(!user.system).then(|| jsx! { <ChangeFriendNicknameMenuItem user={user} onClose={&on_close} /> })}
                    {close}
                </MenuGroup>
                {is_in_call.then(|| jsx! { <MenuGroup>{voice(UserMenuItemKind::ParticipantVolumeSlider)}</MenuGroup> })}
                {is_in_call.then(|| jsx! {
                    <MenuGroup>
                        {voice(UserMenuItemKind::LocalMuteParticipant)}
                        {voice(UserMenuItemKind::EntranceSoundListener)}
                    </MenuGroup>
                })}
                {(!user.system).then(|| jsx! {
                    <MenuGroup>
                        {(!user.bot).then(|| jsx! { <InviteToCommunityMenuItem user={user} onClose={&on_close} /> })}
                        {(!user.bot).then(|| jsx! { <RelationshipActionMenuItem user={user} onClose={&on_close} /> })}
                    </MenuGroup>
                })}
                {report}
                {advanced}
            </>
        };
    }
    if user.system {
        return jsx! { <><MenuGroup>{profile()}</MenuGroup>{advanced}</> };
    }
    let group = channel.as_ref().filter(|channel| channel.is_group_dm());
    let user_name = get_nickname(user, channel.as_ref().and_then(|channel| channel.guild_id), channel_id);
    let change_group_nickname = |channel_id: Id, flx: &'static str| jsx! {
        <MenuItem icon={jsx! { <ChangeNicknameIcon data-flx={flx} /> }}
            onClick={with!((on_close) move || {
                on_close.run();
                slots::CHANGE_GROUP_NICKNAME.call((channel_id, user_id));
            })}>
            {tr!("Change group nickname")}
        </MenuItem>
    };
    let owned = group.filter(|group| group.owner_id == me && me.is_some() && !is_current_user && group.recipient_ids.contains(&user_id));
    let of_owner = owned.map(|group| {
        let id = group.id;
        let remove = with!((on_close, user_name) move || {
            on_close.run();
            ask_to_remove_from_group(id, user_id, &user_name);
        });
        let make_owner = with!((on_close, user_name) move || {
            on_close.run();
            ask_to_make_group_owner(id, user_id, &user_name);
        });
        let remove_icon = jsx! { <RemoveFromGroupIcon data-flx="ui.action-menu.user-context-menu.render-default-menu.remove-from-group-icon" /> };
        let owner_icon = jsx! { <TransferOwnershipIcon data-flx="ui.action-menu.user-context-menu.render-default-menu.transfer-ownership-icon" /> };
        jsx! {
            <MenuGroup>
                <MenuItem icon={remove_icon} onClick={remove} danger={true}>{tr!("Remove from group")}</MenuItem>
                {(!user.bot).then(|| jsx! {
                    <MenuItem icon={owner_icon} onClick={make_owner} danger={true}>{tr!("Make group owner")}</MenuItem>
                })}
                {change_group_nickname(id, "ui.action-menu.user-context-menu.render-default-menu.change-nickname-icon--2")}
            </MenuGroup>
        }
    });
    let is_other_person = !is_current_user && !user.bot;
    jsx! {
        <>
            <MenuGroup>
                {profile()}
                {group.filter(|_| is_current_user).map(|group| {
                    change_group_nickname(group.id, "ui.action-menu.user-context-menu.render-default-menu.change-nickname-icon")
                })}
                {can_mention.then(|| jsx! { <MentionUserMenuItem userId={user_id} onClose={&on_close} /> })}
                {(!is_current_user).then(|| jsx! { <MessageUserMenuItem user={user} onClose={&on_close} /> })}
                {can_be_called.then(|| jsx! { <StartVoiceCallMenuItem user={user} onClose={&on_close} /> })}
                {(!is_current_user).then(|| jsx! { <AddNoteMenuItem userId={user_id} onClose={&on_close} /> })}
                <ChangeFriendNicknameMenuItem user={user} onClose={&on_close} />
            </MenuGroup>
            {of_owner}
            <MenuGroup>
                {is_other_person.then(|| jsx! { <InviteToCommunityMenuItem user={user} onClose={&on_close} /> })}
                {is_other_person.then(|| jsx! { <RelationshipActionMenuItem user={user} onClose={&on_close} /> })}
            </MenuGroup>
            {report}
            {advanced}
        </>
    }
}
