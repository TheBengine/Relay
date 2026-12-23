// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/UserProfileModal.tsx: the buttons beside the picture and the menu
// behind the three dots. Relay has no ids to copy.

use crate::dm_action_utils::*;
use crate::menus::relationship_menu_items::{is_friendly_bot, relationship_type};
use crate::menus::{get_user_menu_avatar_url, get_user_menu_banner_url, UserImageMenuItems};
use crate::relationship::relationship_action_utils::{self as actions, Confirmation};
use base::constants::account_tier_constants::tier_gated_actions;
use base::constants::user_constants::relationship_types::{BLOCKED, FRIEND, INCOMING_REQUEST, OUTGOING_REQUEST};
use base::{tr, Id};
use css::UserProfileModal as styles;
use icons::*;
use state::slots::{self, ReportAbout};
use state::user::account_gates::can_perform;
use state::user::profile_display_utils::{ProfileDisplayContext, ProfilePreviewOverrides};
use state::user::profile_edit_access::can_open_profile_editor;
use state::{runtime_config, users, User};
use std::rc::Rc;
use ui::action_menu::{MenuGroup, MenuItem};
use ui::button::{Button, ButtonVariant};
use ui::commands::modal_commands;
use ui::commands::{context_menu_commands, text_copy_commands};
use ui::state::context_menu::context_menu;
use ui::{Tooltip, TooltipMaxWidth, Trans};
use view::prelude::*;

const FLX: &str = "user.user-profile-modal";

type Ask = fn(&User, Confirmation);

/// Everything the menu needs when it opens.
#[derive(Clone)]
struct More {
    user: Rc<User>,
    guild_id: Option<Id>,
    avatar_url: Option<Str>,
    banner_url: Option<Str>,
    shows_global: bool,
    on_toggle_view: Option<Callback>,
}

#[component]
fn MoreOptionsMenu(opened: Callback<(), Rc<More>>, on_close: Callback) -> Node {
    let more = opened.call(());
    let user = more.user.clone();
    let user_id = user.id;
    let is_current_user = users().current_user_id() == Some(user_id);
    let relationship = relationship_type(user_id);
    let config = runtime_config();
    let flx = |part: &str| format!("{FLX}.open-more-options-menu.{part}");
    let then_close = |run: Callback| with!((on_close) move || {
        run.run();
        on_close.run();
    });
    let asks = |ask: Ask| with!((user, on_close) move |event: MouseEvent| {
        ask(&user, Confirmation::after(event.shift_key()));
        on_close.run();
    });
    let calls = !is_current_user && !user.bot && relationship == Some(FRIEND) && !config.direct_messages_disabled()
        && !has_active_direct_call_with_user(user_id);
    let call = || then_close(Callback::new(move |()| start_call_with_user(user_id)));
    let tag = user.tag();
    let copy_tag = then_close(Callback::new(move |()| {
        let tag = tag.clone();
        view::spawn(async move {
            text_copy_commands::copy(&tag, true).await;
        });
    }));
    let guild_id = more.guild_id;
    let report = then_close(Callback::new(with!((user) move |()| slots::OPEN_REPORT.call(ReportAbout::User { user: user.clone(), guild: guild_id }))));
    let block = if relationship == Some(BLOCKED) {
        jsx! {
            <MenuItem icon={jsx! { <ProhibitIcon data-flx={format!("{FLX}.render-block-menu-item.prohibit-icon")} /> }}
                onClick={asks(actions::show_unblock_user_confirmation)}>
                {tr!("Unblock user")}
            </MenuItem>
        }
    } else {
        jsx! {
            <MenuItem icon={jsx! { <ProhibitIcon data-flx={format!("{FLX}.render-block-menu-item.prohibit-icon--2")} /> }}
                onClick={asks(actions::show_block_user_confirmation)} danger>
                {tr!("Block")}
            </MenuItem>
        }
    };
    let view_label = if more.shows_global { tr!("View community profile") } else { tr!("View global profile") };
    jsx! {
        <>
            {more.on_toggle_view.clone().map(|toggle| jsx! {
                <MenuGroup>
                    <MenuItem icon={jsx! { <GlobeIcon data-flx={flx("globe-icon")} /> }} onClick={then_close(toggle)}>{view_label}</MenuItem>
                </MenuGroup>
            })}
            {calls.then(|| jsx! {
                <MenuGroup>
                    <MenuItem icon={jsx! { <PhoneIcon data-flx={flx("phone-icon")} /> }} onClick={call()}>{tr!("Start voice call")}</MenuItem>
                    <MenuItem icon={jsx! { <VideoCameraIcon data-flx={flx("video-camera-icon")} /> }} onClick={call()}>{tr!("Start video call")}</MenuItem>
                </MenuGroup>
            })}
            <MenuGroup>
                <MenuItem icon={jsx! { <CopyIcon data-flx={flx("copy-icon")} /> }} onClick={copy_tag}>{tr!("Copy username")}</MenuItem>
            </MenuGroup>
            {(!is_current_user && relationship == Some(FRIEND) && !config.friends_disabled()).then(|| jsx! {
                <MenuGroup>
                    <MenuItem icon={jsx! { <UserMinusIcon className={styles::menuIcon} weight="fill" data-flx={flx("user-minus-icon")} /> }}
                        onClick={asks(actions::show_remove_friend_confirmation)} danger>
                        {tr!("Remove friend")}
                    </MenuItem>
                </MenuGroup>
            })}
            {(!is_current_user && !user.system).then(|| jsx! {
                <MenuGroup>
                    <MenuItem icon={jsx! { <FlagIcon data-flx={flx("flag-icon")} /> }} onClick={report} danger>{tr!("Report user profile")}</MenuItem>
                    {block}
                </MenuGroup>
            })}
            <UserImageMenuItems avatarUrl={&more.avatar_url} bannerUrl={&more.banner_url} onClose={&on_close} />
        </>
    }
}

/// The three dots. Pressed while their menu is open, they close it.
#[component]
fn MoreOptionsButton(about: Rc<More>, number: &'static str) -> Node {
    let button = use_ref(|| None::<HtmlElement>);
    let latest = use_ref(|| about.clone());
    latest.set(about);
    let is_open = move || {
        let target = untracked(|| context_menu().current()).and_then(|menu| menu.target);
        target.is_some() && target == button.get()
    };
    let press = move |event: PointerEvent| {
        if is_open() {
            event.stop_propagation();
            event.prevent_default();
            context_menu_commands::close();
        }
    };
    let open = move |event: MouseEvent| {
        if is_open() {
            return;
        }
        let menu = move |on_close: Callback| jsx! { <MoreOptionsMenu opened={move |()| latest.get()} onClose={on_close} /> };
        context_menu_commands::open_from_element_bottom_right(&event, menu, Default::default());
    };
    let icon = jsx! {
        <DotsThreeIcon className={styles::buttonIcon} weight="bold" data-flx={format!("{FLX}.render-action-buttons.dots-three-icon{number}")} />
    };
    jsx! {
        <Button ref={button} small square variant={ButtonVariant::Secondary} icon={icon} aria-label={tr!("More actions")}
            onPointerDownCapture={press} onClick={open} data-flx={format!("{FLX}.render-action-buttons.button.open-more-options-menu{number}")} />
    }
}

struct Primary {
    icon: Node,
    label: Str,
    tip: Option<Str>,
    click: Callback<MouseEvent>,
    disabled: bool,
    name: &'static str,
    number: &'static str,
}

/// What can be done about being friends, as one button; nothing for the bots of others.
fn primary_action(user: &Rc<User>) -> Option<Primary> {
    let relationship = relationship_type(user.id);
    if (user.bot && !is_friendly_bot(user)) || (runtime_config().friends_disabled() && relationship != Some(BLOCKED)) {
        return None;
    }
    let (user, user_id) = (user.clone(), user.id);
    let asks = |ask: Ask| Callback::new(with!((user) move |event: MouseEvent| ask(&user, Confirmation::after(event.shift_key()))));
    let flx = |icon: &str| format!("{FLX}.render-primary-action-button.{icon}");
    let plain = |icon: Node, label: Str, click, name, number| Primary { icon, label, tip: None, click, disabled: false, name, number };
    Some(match relationship {
        Some(FRIEND) => plain(
            jsx! { <UserMinusIcon className={styles::buttonIcon} data-flx={flx("user-minus-icon")} /> },
            tr!("Remove friend"), asks(actions::show_remove_friend_confirmation), "remove-friend", "",
        ),
        Some(BLOCKED) => plain(
            jsx! { <ProhibitIcon className={styles::buttonIcon} data-flx={flx("prohibit-icon")} /> },
            tr!("Unblock user"), asks(actions::show_unblock_user_confirmation), "unblock-user", "--2",
        ),
        Some(INCOMING_REQUEST) => plain(
            jsx! { <CheckCircleIcon className={styles::buttonIcon} data-flx={flx("check-circle-icon")} /> },
            tr!("Accept friend request"), asks(actions::show_accept_friend_request_confirmation), "accept-friend-request", "--3",
        ),
        Some(OUTGOING_REQUEST) => plain(
            jsx! { <ClockCounterClockwiseIcon className={styles::buttonIcon} data-flx={flx("clock-counter-clockwise-icon")} /> },
            tr!("Cancel friend request"),
            Callback::new(move |_| view::spawn(actions::cancel_friend_request(user_id))), "cancel-friend-request", "--4",
        ),
        None => {
            let gate = can_perform(users().current_user().as_deref(), tier_gated_actions::FRIEND_REQUEST, false);
            Primary {
                icon: jsx! { <UserPlusIcon className={styles::buttonIcon} data-flx={flx("user-plus-icon")} /> },
                label: tr!("Send friend request"),
                tip: (!gate.allowed).then(|| friend_request_gate_reason(&gate)),
                click: Callback::new(move |_| view::spawn(actions::send_friend_request(user_id))),
                disabled: !gate.allowed,
                name: "send-friend-request",
                number: "--5",
            }
        }
        Some(_) => return None,
    })
}

fn primary_button(user: &Rc<User>) -> Node {
    let Some(Primary { icon, label, tip, click, disabled, name, number }) = primary_action(user) else { return Node::Empty };
    jsx! {
        <Tooltip text={tip.unwrap_or_else(|| label.clone())} maxWidth={TooltipMaxWidth::Xl}>
            <div data-flx={format!("{FLX}.render-primary-action-button.div{number}")}>
                <Button variant={ButtonVariant::Secondary} small square icon={icon} aria-label={label} onClick={click} disabled={disabled}
                    data-flx={format!("{FLX}.render-primary-action-button.button.{name}")} />
            </div>
        </Tooltip>
    }
}

/// In the preview of the own profile: what others will see there, and cannot be pressed.
fn preview_buttons() -> Node {
    let flx = |part: &str| format!("{FLX}.render-action-buttons.{part}");
    let add = jsx! { <UserPlusIcon className={styles::buttonIcon} data-flx={flx("user-plus-icon")} /> };
    let message = jsx! { <ChatTeardropIcon className={styles::buttonIcon} data-flx={flx("chat-teardrop-icon")} /> };
    jsx! {
        <div className={styles::actionButtons} data-flx={flx("div")}>
            <Tooltip text={tr!("You can't befriend yourself")} maxWidth={TooltipMaxWidth::Xl}>
                <div data-flx={flx("div--2")}>
                    <Button variant={ButtonVariant::Secondary} small leftIcon={add} disabled data-flx={flx("button")}>{tr!("Add friend")}</Button>
                </div>
            </Tooltip>
            <Tooltip text={tr!("You can't message yourself")} maxWidth={TooltipMaxWidth::Xl}>
                <div data-flx={flx("div--3")}>
                    <Button small leftIcon={message} disabled data-flx={flx("button--2")}><Trans>"Message"</Trans></Button>
                </div>
            </Tooltip>
        </div>
    }
}

#[component]
pub fn ProfileActions(
    user: Rc<User>,
    guild_id: Option<Id>,
    display_name: Str,
    is_preview: bool,
    context: ProfileDisplayContext,
    overrides: ProfilePreviewOverrides,
    shows_global: bool,
    on_toggle_view: Option<Callback>,
) -> Node {
    let user_id = user.id;
    let is_current_user = users().current_user_id() == Some(user_id);
    let more = Rc::new(More {
        user: user.clone(),
        guild_id,
        avatar_url: get_user_menu_avatar_url(&context, &overrides),
        banner_url: get_user_menu_banner_url(&context, &overrides),
        shows_global,
        on_toggle_view,
    });
    let flx = |part: &str| format!("{FLX}.render-action-buttons.{part}");
    if is_current_user && is_preview {
        return preview_buttons();
    }
    if is_current_user {
        let pencil = jsx! { <PencilIcon className={styles::buttonIcon} data-flx={flx("pencil-icon")} /> };
        let edit = || {
            modal_commands::pop();
            slots::OPEN_USER_SETTINGS.call(Some("my_profile"));
        };
        return jsx! {
            <div className={styles::actionButtons} data-flx={flx("div--4")}>
                {can_open_profile_editor(users().current_user().as_deref()).then(|| jsx! {
                    <Button small leftIcon={pencil} onClick={edit} data-flx={flx("button.edit-profile")}><Trans>"Edit profile"</Trans></Button>
                })}
                <MoreOptionsButton about={more} number="" />
            </div>
        };
    }
    let is_blocked = relationship_type(user_id) == Some(BLOCKED);
    let message = move || {
        if is_blocked {
            ask_to_open_blocked_dm(user_id, display_name.clone(), || modal_commands::pop());
        } else {
            modal_commands::pop();
            view::spawn(open_dm_channel_or_show_error(user_id));
        }
    };
    let icon = jsx! { <ChatTeardropIcon className={styles::buttonIcon} data-flx={flx("chat-teardrop-icon--2")} /> };
    let label = if is_blocked { jsx! { <>{tr!("Open DM")}</> } } else { jsx! { <Trans>"Message"</Trans> } };
    jsx! {
        <div className={styles::actionButtons} data-flx={flx("div--5")}>
            {(!runtime_config().direct_messages_disabled()).then(|| jsx! {
                <Button small leftIcon={icon} onClick={message} data-flx={flx("button.open-blocked-dm")}>{label}</Button>
            })}
            {primary_button(&user)}
            <MoreOptionsButton about={more} number="--2" />
        </div>
    }
}
