// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/DMMenuData.tsx

//! What Relay does not offer (`relayOffers`) is not here: deleting all own messages and copying ids.
//! Nor is the line that opens the mute sheet, which phones have.

use crate::group::group_requests::{show_generic_error_modal, toast_success};
use crate::group::close_dm_confirmation::show_close_dm_confirmation;
use crate::group::edit_group_modal::open_edit_group;
use crate::group::group_invites_modal::GroupInvitesModal;
use crate::group::use_leave_group::leave_group;
use base::constants::account_tier_constants::tier_gated_actions;
use base::constants::user_constants::{public_user_flags, relationship_types};
use base::{tr, Id};
use host::log::Logger;
use state::read_state::read_state_commands;
use state::channel::private_channel_commands as commands;
use state::slots::{self, ChangeRelationship, InviteToCommunity, RecordDebug, RelationshipChange, UserProfileWindow};
use state::user::account_gates::can_perform;
use state::user::nickname_utils;
use state::{channels, favorites, read_states, relationships, runtime_config, user_settings, users, Channel, User};
use std::rc::Rc;
use ui::accessibility::accessibility_store::accessibility;
use ui::action_menu::context_menu_icons::*;
use ui::action_menu::{menu_group, MenuData, MenuEntry};
use ui::commands::modal_commands;
use view::prelude::*;

const LOGGER: Logger = Logger::new("DMMenuData");

/// voice/utils/PrivateCallMenuUtils.ts
pub fn has_active_direct_call_with_user(user_id: Id) -> bool {
    // Hides every "Start voice call" for people who are not friends, as in the present window.
    if !relationships().can_call(user_id) {
        return true;
    }
    let dms = channels().dm_channels();
    let calls = dms.iter().any(|channel| {
        channel.is_dm() && channel.recipient_ids.contains(&user_id) && slots::ACTIVE_CALL.call(channel.id)
    });
    calls
}

pub fn start_voice_call(user_id: Id) {
    view::spawn(async move {
        match commands::ensure_dm_channel(user_id).await {
            Ok(channel) => slots::START_CALL.call(channel),
            Err(error) => LOGGER.error(format!("Failed to start voice call: {error}")),
        }
    });
}

fn toggle_favorite(channel_id: Id, is_favorited: bool) {
    if is_favorited {
        favorites().remove_channel(channel_id);
        toast_success(tr!("Removed from favourites"));
    } else {
        favorites().add_channel(channel_id, Id::ME, None);
        toast_success(tr!("Added to favourites"));
    }
}

fn set_pinned(channel_id: Id, is_group: bool, pinned: bool) {
    view::spawn(async move {
        let done = if pinned { commands::pin_dm_channel(channel_id).await } else { commands::unpin_dm_channel(channel_id).await };
        let (said, failed) = match (pinned, is_group) {
            (true, true) => (tr!("Pinned group DM"), tr!("Failed to pin group DM")),
            (true, false) => (tr!("Pinned DM"), tr!("Failed to pin DM")),
            (false, true) => (tr!("Unpinned group DM"), tr!("Failed to unpin group DM")),
            (false, false) => (tr!("Unpinned DM"), tr!("Failed to unpin DM")),
        };
        match done {
            Ok(()) => toast_success(said),
            Err(error) => {
                LOGGER.error(format!("Failed to {}: {error}", if pinned { "pin" } else { "unpin" }));
                show_generic_error_modal(tr!("Something went wrong"), failed);
            }
        }
    });
}

/// `useDMMenuData` with `preserveInitialMarkAsReadVisibility`: "Mark as read" stays while the menu is open.
pub fn use_dm_menu_data(channel: &Rc<Channel>, recipient: Option<Rc<User>>, on_close: &Callback<()>) -> MenuData {
    let id = channel.id;
    let is_group = channel.is_group_dm();
    let has_unread = use_memo(id, || rx::untracked(|| read_states().has_unread(id)));
    let is_favorited = favorites().get_channel(id).is_some();
    let is_owner = is_group && channel.owner_id.is_some() && channel.owner_id == users().current_user_id();
    // Each line closes the menu first.
    let on_close = on_close.clone();
    let after_close = |run: Rc<dyn Fn()>| {
        with!((on_close) move || {
            on_close.call(());
            run();
        })
    };
    let mut menu: MenuData = Vec::new();
    if has_unread {
        let mark = with!((on_close) move || {
            read_state_commands::ack(id, true, true);
            on_close.call(());
        });
        menu.push(menu_group![MenuEntry::action(tr!("Mark as read"), mark).icon(jsx! { <MarkAsReadIcon size={20} /> })]);
    }
    if accessibility().show_favorites() {
        let label = if is_favorited { tr!("Remove from favourites") } else { tr!("Add to favourites") };
        menu.push(menu_group![MenuEntry::action(label, after_close(Rc::new(move || toggle_favorite(id, is_favorited))))
            .icon(jsx! { <FavoriteIcon size={20} filled={is_favorited} /> })]);
    }
    let person = recipient.as_ref().filter(|_| !is_group);
    if let Some(person) = person {
        menu.push(person_group(person, &after_close));
    }
    let is_pinned = channel.is_pinned();
    let pin_label = match (is_pinned, is_group) {
        (true, true) => tr!("Unpin group DM"),
        (true, false) => tr!("Unpin DM"),
        (false, true) => tr!("Pin group DM"),
        (false, false) => tr!("Pin DM"),
    };
    menu.push(menu_group![
        is_group.then(|| MenuEntry::action(tr!("Edit group"), after_close(Rc::new(move || open_edit_group(id))))
            .icon(jsx! { <EditGroupIcon size={20} /> })),
        is_owner.then(|| {
            let show = move || modal_commands::push(move || jsx! { <GroupInvitesModal channelId={id} /> });
            MenuEntry::action(tr!("Invites"), after_close(Rc::new(show))).icon(jsx! { <GroupInvitesIcon size={20} /> })
        }),
        MenuEntry::action(pin_label, after_close(Rc::new(move || set_pinned(id, is_group, !is_pinned))))
            .icon(jsx! { <PinIcon size={20} /> }),
    ]);
    if let Some(person) = person {
        let is_friendly_bot = person.bot && person.flags & u64::from(public_user_flags::FRIENDLY_BOT) != 0;
        if !person.system && (!person.bot || is_friendly_bot) {
            menu.push(relationship_group(person, &on_close));
        }
    }
    menu.push(if is_group {
        menu_group![MenuEntry::action(tr!("Leave group"), after_close(Rc::new(move || leave_group(id))))
            .icon(jsx! { <LeaveIcon size={20} /> })
            .danger()]
    } else {
        let name = recipient.as_ref().map(|person| nickname_utils::get_nickname(person, None, None)).unwrap_or_default();
        menu_group![MenuEntry::action(tr!("Close DM"), after_close(Rc::new(move || show_close_dm_confirmation(id, name.clone()))))
            .icon(jsx! { <CloseDMIcon size={20} /> })
            .danger()]
    });
    if user_settings().developer_mode() {
        let debug = |label: Str, title: Str, record: serde_json::Value| {
            after_close(Rc::new(move || {
                slots::RECORD_DEBUG.call(RecordDebug { label: label.clone(), title: title.clone(), record: record.clone() });
            }))
        };
        menu.push(menu_group![
            recipient.as_ref().map(|person| {
                let record = serde_json::to_value(person.to_wire()).unwrap_or_default();
                MenuEntry::action(tr!("Debug user"), debug(tr!("User record"), tr!("User debug"), record))
                    .icon(jsx! { <DebugIcon size={20} /> })
            }),
            MenuEntry::action(tr!("Debug channel"), {
                let record = serde_json::to_value(channel.to_wire()).unwrap_or_default();
                debug(tr!("Channel record"), tr!("Channel debug"), record)
            })
            .icon(jsx! { <DebugIcon size={20} /> }),
        ]);
    }
    menu
}

fn person_group<F: Fn() + 'static>(person: &Rc<User>, after_close: &impl Fn(Rc<dyn Fn()>) -> F) -> Vec<MenuEntry> {
    let id = person.id;
    let is_friend = relationships().get_relationship(id).is_some_and(|known| known.kind == relationship_types::FRIEND);
    let open_profile = move |auto_focus_note| {
        slots::USER_PROFILE.call(UserProfileWindow { user_id: id, guild_id: None, auto_focus_note });
    };
    menu_group![
        MenuEntry::action(tr!("View profile"), after_close(Rc::new(move || open_profile(false))))
            .icon(jsx! { <ViewProfileIcon size={20} /> }),
        (!person.system && !person.bot && !has_active_direct_call_with_user(id)).then(|| {
            MenuEntry::action(tr!("Voice call"), after_close(Rc::new(move || start_voice_call(id))))
                .icon(jsx! { <VoiceCallIcon size={20} /> })
        }),
        (!person.system).then(|| MenuEntry::action(tr!("Add note"), after_close(Rc::new(move || open_profile(true))))
            .icon(jsx! { <AddNoteIcon size={20} /> })),
        (!person.system && !runtime_config().friends_disabled() && is_friend).then(|| {
            MenuEntry::action(tr!("Change friend nickname"), after_close(Rc::new(move || slots::CHANGE_FRIEND_NICKNAME.call(id))))
                .icon(jsx! { <EditIcon size={20} /> })
        }),
    ]
}

fn relationship_group(person: &Rc<User>, on_close: &Callback<()>) -> Vec<MenuEntry> {
    let on_close = on_close.clone();
    let id = person.id;
    let kind = relationships().get_relationship(id).map(|known| known.kind);
    // Shift: without asking.
    let change = |change: RelationshipChange| {
        with!((on_close) move |event: MouseEvent| {
            let bypass_confirm = event.shift_key();
            on_close.call(());
            slots::CHANGE_RELATIONSHIP.call(ChangeRelationship { user: id, change, bypass_confirm });
        })
    };
    let communities = if person.bot { Vec::new() } else { slots::INVITABLE_COMMUNITIES.call(id) };
    let invite = (!communities.is_empty()).then(|| {
        let entries = communities.into_iter().map(|community| {
            MenuEntry::action(community.name.clone(), with!((on_close) move || {
                slots::INVITE_TO_COMMUNITY.call(InviteToCommunity {
                    user: id,
                    community: community.clone(),
                    on_begin: on_close.clone(),
                    on_done: Callback::new(|()| ()),
                });
            }))
            .icon(jsx! { <SendInviteToCommunityIcon size={20} /> })
        });
        MenuEntry::submenu(tr!("Invite to community"), entries.collect()).icon(jsx! { <InviteToCommunityIcon size={20} /> })
    });
    let me = users().current_user();
    let may_ask = || can_perform(me.as_deref(), tier_gated_actions::FRIEND_REQUEST, false).allowed;
    let friendship = if runtime_config().friends_disabled() {
        None
    } else {
        match kind {
            Some(relationship_types::FRIEND) => {
                let remove = MenuEntry::action(tr!("Remove friend"), change(RelationshipChange::RemoveFriend));
                Some(remove.icon(jsx! { <RemoveFriendIcon size={20} /> }).danger())
            }
            Some(relationship_types::INCOMING_REQUEST) => {
                let accept = MenuEntry::action(tr!("Accept friend request"), change(RelationshipChange::AcceptRequest));
                Some(accept.icon(jsx! { <AcceptFriendRequestIcon size={20} /> }))
            }
            Some(relationship_types::OUTGOING_REQUEST | relationship_types::BLOCKED) => None,
            _ => may_ask().then(|| {
                let ask = MenuEntry::action(tr!("Add friend"), change(RelationshipChange::SendRequest));
                ask.icon(jsx! { <SendFriendRequestIcon size={20} /> })
            }),
        }
    };
    let block = if kind == Some(relationship_types::BLOCKED) {
        MenuEntry::action(tr!("Unblock"), change(RelationshipChange::Unblock)).icon(jsx! { <BlockUserIcon size={20} /> })
    } else {
        MenuEntry::action(tr!("Block"), change(RelationshipChange::Block)).icon(jsx! { <BlockUserIcon size={20} /> }).danger()
    };
    menu_group![invite, friendship, block]
}
