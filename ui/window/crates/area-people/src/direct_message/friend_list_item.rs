// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/friends/FriendListItem.tsx

use super::action_button::ActionButton;
use base::constants::user_constants::relationship_types;
use base::{tr, Id};
use css::FriendListItem as styles;
use host::log::Logger;
use icons::{ChatTeardropIcon, CheckIcon, DotsThreeVerticalIcon, XIcon};
use shared::avatars::StatusAwareAvatar;
use shared::confirm_modal::ConfirmModal;
use shared::use_context_menu_hover_state::use_context_menu_hover_state;
use state::app::app_constants::get_status_type_label;
use state::channel::private_channel_commands;
use state::presence::presence::is_offline_status;
use state::relationship::relationship_commands;
use state::slots::{self, ChangeRelationship, CustomStatusShown, MenuFor, RelationshipChange, UserMenuItem, UserMenuItemKind, UserProfileWindow};
use state::user::nickname_utils::{format_user_tag_for_streamer_mode, get_display_name, get_nickname, NameScope};
use state::{presence, runtime_config, users, User};
use std::rc::Rc;
use ui::action_menu::{use_context_menu_trigger, MenuGroup};
use ui::commands::{context_menu_commands, modal_commands};
use ui::utils::keyboard_utils::{is_keyboard_activation_key, stop_propagation_on_enter_space};
use shared::confirm_modal::Work;
use ui::ButtonVariant;
use ui_base::focus_ring::FocusRing;
use ui_base::theme::rem_from_px;
use view::prelude::*;

const LOGGER: Logger = Logger::new("FriendListItem");

pub fn open_profile(user: Id) {
    slots::USER_PROFILE.call(UserProfileWindow { user_id: user, guild_id: None, auto_focus_note: false });
}

/// Asks, then takes the request away: `title`, `description`, what the button says.
fn ask_to_remove(user: Id, title: Str, description: Str, action: Str) {
    let remove = Callback::new(move |_: bool| -> Option<Work> {
        Some(Box::pin(async move { relationship_commands::remove_relationship(user).await.is_ok() }))
    });
    modal_commands::push(move || jsx! {
        <ConfirmModal
            title={title.clone()}
            description={description.clone()}
            primaryText={action.clone()}
            primaryVariant={ButtonVariant::Danger}
            onPrimary={remove.clone()}
        />
    });
}

fn known(user: Id) -> Option<Rc<User>> {
    rx::untracked(|| users().get_user(user))
}

fn menu_row(kind: UserMenuItemKind, user: &Rc<User>, on_close: &Callback) -> Node {
    slots::USER_MENU_ITEM.call(UserMenuItem { kind, user: user.clone(), guild: None, on_close: on_close.clone() })
}

fn more_menu(user: Rc<User>) -> impl Fn(Callback) -> Node {
    move |on_close| jsx! {
        <>
            <MenuGroup data-flx="channel.friends.friend-list-item.handle-context-menu-click.menu-group">
                {menu_row(UserMenuItemKind::StartVoiceCall, &user, &on_close)}
                {menu_row(UserMenuItemKind::StartVideoCall, &user, &on_close)}
            </MenuGroup>
            <MenuGroup data-flx="channel.friends.friend-list-item.handle-context-menu-click.menu-group--2">
                {menu_row(UserMenuItemKind::RemoveFriend, &user, &on_close)}
            </MenuGroup>
        </>
    }
}

#[component]
fn FriendActions(user_id: Id, relationship_type: u32) -> Node {
    let trigger = use_context_menu_trigger();
    let size = rem_from_px(20.0);
    let message = Callback::new(move |_: MouseEvent| {
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(error) = private_channel_commands::open_dm_channel(user_id).await {
                LOGGER.error(format!("Failed to open DM channel: {error}"));
            }
        });
    });
    let more = Callback::new(move |event: MouseEvent| {
        let Some(user) = known(user_id) else { return };
        event.prevent_default();
        context_menu_commands::open_from_event(&event, more_menu(user), trigger.with_tracking(Default::default()));
    });
    let accept = Callback::new(move |event: MouseEvent| {
        let change = RelationshipChange::AcceptRequest;
        slots::CHANGE_RELATIONSHIP.call(ChangeRelationship { user: user_id, change, bypass_confirm: event.shift_key() });
    });
    let ignore = Callback::new(move |_: MouseEvent| {
        let Some(user) = known(user_id) else { return };
        let ask = tr!("Ignore the friend request from {displayName}?", displayName = get_display_name(&user));
        ask_to_remove(user_id, tr!("Ignore friend request"), ask, tr!("Ignore"));
    });
    let cancel = Callback::new(move |_: MouseEvent| {
        let Some(user) = known(user_id) else { return };
        let ask = tr!("Cancel your friend request to {displayName}?", displayName = get_display_name(&user));
        ask_to_remove(user_id, tr!("Cancel friend request"), ask, tr!("Cancel friend request"));
    });
    match relationship_type {
        relationship_types::FRIEND => jsx! {
            <>
                {(!runtime_config().direct_messages_disabled()).then(|| jsx! {
                    <ActionButton key="message" tooltip={tr!("Send message")} onClick={message} className={styles::actionButtonMessage}>
                        <ChatTeardropIcon weight="fill" className={styles::iconSize} data-flx="channel.friends.friend-list-item.get-friend-actions.icon-size" />
                    </ActionButton>
                })}
                <ActionButton key="more" tooltip={tr!("More")} onClick={more}
                    className={cx![styles::actionButtonMore, (trigger.is_open(), styles::contextMenuButtonActive)]}>
                    <DotsThreeVerticalIcon weight="bold" className={styles::iconSize} data-flx="channel.friends.friend-list-item.get-friend-actions.icon-size--2" />
                </ActionButton>
            </>
        },
        relationship_types::INCOMING_REQUEST => jsx! {
            <>
                <ActionButton key="accept" tooltip={tr!("Accept")} onClick={accept} className={styles::actionButtonAccept}>
                    <CheckIcon weight="bold" size={size.clone()} data-flx="channel.friends.friend-list-item.get-friend-actions.check-icon" />
                </ActionButton>
                <ActionButton key="ignore" tooltip={tr!("Ignore")} onClick={ignore} className={styles::actionButtonIgnore}>
                    <XIcon weight="bold" size={size} data-flx="channel.friends.friend-list-item.get-friend-actions.x-icon" />
                </ActionButton>
            </>
        },
        relationship_types::OUTGOING_REQUEST => jsx! {
            <ActionButton tooltip={tr!("Cancel")} onClick={cancel} className={styles::actionButtonCancel}>
                <XIcon weight="bold" size={size} data-flx="channel.friends.friend-list-item.get-friend-actions.x-icon--2" />
            </ActionButton>
        },
        _ => Node::Empty,
    }
}

#[component]
pub fn FriendListItem(user_id: Id, relationship_type: u32) -> Node {
    let item_ref = use_ref(|| None::<HtmlElement>);
    let status = use_state(|| presence().get_status(user_id));
    use_effect(user_id, move || {
        let subscription = presence().subscribe_to_user_status(user_id, move |_, new_status, _| status.set(new_status.clone()));
        Some(move || drop(subscription))
    });
    let context_menu_open = use_context_menu_hover_state(item_ref, true);
    let Some(user) = users().get_user(user_id) else { return Node::Empty };
    let status = status.get();
    let is_friend = relationship_type == relationship_types::FRIEND;
    let has_custom_status = is_friend && presence().get_custom_status(user_id).is_some() && slots::CUSTOM_STATUS.is_filled();
    let subtext = if has_custom_status {
        slots::CUSTOM_STATUS.call(CustomStatusShown {
            user: user_id,
            class_name: Some(styles::friendSubtext),
            show_tooltip: true,
            constrained: true,
            animate_on_parent_hover: true,
        })
    } else {
        let is_online = is_friend && !is_offline_status(&status);
        let text = match relationship_type {
            relationship_types::INCOMING_REQUEST => tr!("Incoming friend request"),
            relationship_types::OUTGOING_REQUEST => tr!("Friend request sent"),
            _ => get_status_type_label(&status),
        };
        jsx! {
            <span className={cx![styles::friendSubtext, if is_online { styles::friendStatusOnline } else { styles::friendStatusOffline }]}
                data-flx="channel.friends.friend-list-item.friend-subtext--2">
                {text}
            </span>
        }
    };
    let open_user_menu = move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        if let Some(user) = known(user_id).filter(|_| slots::USER_CONTEXT_MENU.is_filled()) {
            let menu = move |on_close: Callback| slots::USER_CONTEXT_MENU.call(MenuFor { about: user.clone(), on_close });
            context_menu_commands::open_from_event(&event, menu, Default::default());
        }
    };
    jsx! {
        <FocusRing>
            <div
                ref={item_ref}
                className={cx![styles::friendListItem, (context_menu_open, styles::contextMenuActive)]}
                onClick={move || open_profile(user_id)}
                onContextMenu={open_user_menu}
                role="button"
                tabIndex={0}
                onKeyDown={move |event: KeyboardEvent| {
                    if is_keyboard_activation_key(&event.key()) {
                        event.prevent_default();
                        open_profile(user_id);
                    }
                }}
                data-flx="channel.friends.friend-list-item.friend-list-item.open-profile"
            >
                <div className={styles::friendInfo} data-flx="channel.friends.friend-list-item.friend-info">
                    <StatusAwareAvatar user={user.clone()} size={36} status={status} />
                    <div className={styles::friendDetails} data-flx="channel.friends.friend-list-item.friend-details">
                        <div className={styles::friendNameRow} data-flx="channel.friends.friend-list-item.friend-name-row">
                            <span className={styles::friendName} data-flx="channel.friends.friend-list-item.friend-name">
                                {get_nickname(&user, NameScope::NoGuild, None)}
                            </span>
                            <span className={styles::friendTag} data-flx="channel.friends.friend-list-item.friend-tag">
                                {format_user_tag_for_streamer_mode(&user)}
                            </span>
                        </div>
                        {subtext}
                    </div>
                </div>
                <div className={styles::friendActions} role="group" onClick={|event: MouseEvent| event.stop_propagation()}
                    onKeyDown={stop_propagation_on_enter_space} data-flx="channel.friends.friend-list-item.friend-actions.stop-propagation">
                    <FriendActions userId={user_id} relationshipType={relationship_type} />
                </div>
            </div>
        </FocusRing>
    }
}
