// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/{UserProfile,MentionUser,MessageUser,ReportUserProfile,ReportMessage}MenuItem.tsx
// and {UserNote,Call,Invite,Debug}MenuItems.tsx

use super::relationship_menu_items::relationship_type;
use crate::dm_action_utils::{
    ask_to_open_blocked_dm, has_active_direct_call_with_user, open_dm_channel_or_show_error, start_call_with_user,
};
use base::constants::user_constants::relationship_types;
use base::{tr, Id};
use state::component_bus::INSERT_MENTION;
use state::messaging::message_commands::can_report_message;
use state::slots::{self, InviteToCommunity, RecordDebug, ReportAbout, ReportMessage};
use state::user::nickname_utils::get_nickname;
use state::user::user_profile_commands::open_user_profile;
use state::{runtime_config, Message, User};
use std::rc::Rc;
use ui::action_menu::context_menu_icons::*;
use ui::action_menu::{MenuGroup, MenuItem, SubMenu};
use view::prelude::*;

#[component]
pub fn UserProfileMenuItem(user_id: Id, guild_id: Option<Id>, on_close: Callback) -> Node {
    let icon = jsx! { <ViewProfileIcon size={16} data-flx="ui.action-menu.items.user-profile-menu-item.view-profile-icon" /> };
    let view = move || {
        on_close.run();
        open_user_profile(user_id, guild_id, false);
    };
    jsx! { <MenuItem icon={icon} onClick={view}>{tr!("View profile")}</MenuItem> }
}

#[component]
pub fn MentionUserMenuItem(user_id: Id, on_close: Callback) -> Node {
    let icon = jsx! { <MentionUserIcon size={16} data-flx="ui.action-menu.items.mention-user-menu-item.mention-user-icon" /> };
    let mention = move || {
        on_close.run();
        INSERT_MENTION.dispatch(user_id);
    };
    jsx! { <MenuItem icon={icon} onClick={mention}>{tr!("Mention")}</MenuItem> }
}

#[component]
pub fn MessageUserMenuItem(user: Rc<User>, on_close: Callback) -> Node {
    if runtime_config().direct_messages_disabled() {
        return Node::Empty;
    }
    let user_id = user.id;
    let is_blocked = relationship_type(user_id) == Some(relationship_types::BLOCKED);
    let name = get_nickname(&user, None, None);
    let icon = jsx! { <MessageUserIcon size={16} data-flx="ui.action-menu.items.message-user-menu-item.message-user-icon" /> };
    let open = move || {
        on_close.run();
        if is_blocked {
            ask_to_open_blocked_dm(user_id, name.clone(), || {});
        } else {
            view::spawn(open_dm_channel_or_show_error(user_id));
        }
    };
    jsx! { <MenuItem icon={icon} onClick={open}>{if is_blocked { tr!("Open DM") } else { tr!("Message") }}</MenuItem> }
}

#[component]
pub fn AddNoteMenuItem(user_id: Id, on_close: Callback) -> Node {
    let icon = jsx! { <AddNoteIcon data-flx="ui.action-menu.items.user-note-menu-items.add-note-menu-item.add-note-icon" /> };
    let add = move || {
        open_user_profile(user_id, None, true);
        on_close.run();
    };
    jsx! { <MenuItem icon={icon} onClick={add}>{tr!("Add note")}</MenuItem> }
}

fn can_be_called(user: &User) -> bool {
    !runtime_config().direct_messages_disabled() && !user.bot && !has_active_direct_call_with_user(user.id)
}

#[component]
pub fn StartVoiceCallMenuItem(user: Rc<User>, on_close: Callback) -> Node {
    if !can_be_called(&user) {
        return Node::Empty;
    }
    let user_id = user.id;
    let icon = jsx! { <VoiceCallIcon data-flx="ui.action-menu.items.call-menu-items.start-voice-call-menu-item.voice-call-icon" /> };
    let start = move || {
        on_close.run();
        start_call_with_user(user_id);
    };
    jsx! { <MenuItem icon={icon} onClick={start}>{tr!("Start voice call")}</MenuItem> }
}

#[component]
pub fn StartVideoCallMenuItem(user: Rc<User>, on_close: Callback) -> Node {
    if !can_be_called(&user) {
        return Node::Empty;
    }
    let user_id = user.id;
    let icon = jsx! { <VideoCallIcon data-flx="ui.action-menu.items.call-menu-items.start-video-call-menu-item.video-call-icon" /> };
    let start = move || {
        on_close.run();
        start_call_with_user(user_id);
    };
    jsx! { <MenuItem icon={icon} onClick={start}>{tr!("Start video call")}</MenuItem> }
}

/// The communities they are not in yet; what is sent is `INVITE_TO_COMMUNITY`'s.
#[component]
pub fn InviteToCommunityMenuItem(user: Rc<User>, on_close: Callback) -> Node {
    let user_id = user.id;
    let is_sending = use_state(|| false);
    let candidates = use_memo(user_id, || untracked(|| slots::INVITABLE_COMMUNITIES.call(user_id)));
    if runtime_config().direct_messages_disabled() || user.bot || candidates.is_empty() {
        return Node::Empty;
    }
    let list = move |()| {
        let items = candidates.iter().map(|candidate| {
            let icon = jsx! { <SendInviteToCommunityIcon data-flx="ui.action-menu.items.invite-menu-items.invite-to-community-menu-item.send-invite-to-community-icon" /> };
            let invitation = candidate.clone();
            let send = with!((on_close) move || {
                if is_sending.get() {
                    return;
                }
                slots::INVITE_TO_COMMUNITY.call(InviteToCommunity {
                    user: user_id,
                    community: invitation.clone(),
                    on_begin: Callback::new(move |()| is_sending.set(true)),
                    on_done: Callback::new(with!((on_close) move |()| {
                        is_sending.set(false);
                        on_close.run();
                    })),
                });
            });
            jsx! {
                <MenuItem key={candidate.guild} icon={icon} onClick={send} disabled={is_sending.get()} closeOnSelect={false}>
                    {&candidate.name}
                </MenuItem>
            }
        });
        jsx! { <MenuGroup>{items.collect::<Vec<_>>()}</MenuGroup> }
    };
    jsx! { <SubMenu label={tr!("Invite to community")} render={list} /> }
}

#[component]
pub fn ReportUserProfileMenuItem(user: Rc<User>, guild_id: Option<Id>, on_close: Callback) -> Node {
    if user.system {
        return Node::Empty;
    }
    let icon = jsx! { <ReportMessageIcon size={16} data-flx="ui.action-menu.items.report-user-profile-menu-item.report-message-icon" /> };
    let report = move || {
        on_close.run();
        slots::OPEN_REPORT.call(ReportAbout::User { user: user.clone(), guild: guild_id });
    };
    jsx! { <MenuItem icon={icon} onClick={report} danger={true}>{tr!("Report profile")}</MenuItem> }
}

#[component]
pub fn ReportMessageMenuItem(message: Rc<Message>, on_close: Callback) -> Node {
    if !can_report_message(&message) {
        return Node::Empty;
    }
    let icon = jsx! { <ReportMessageIcon size={16} data-flx="ui.action-menu.items.report-message-menu-item.report-message-icon" /> };
    let report = move || {
        on_close.run();
        slots::REPORT_MESSAGE.call(ReportMessage { message: message.clone(), on_finish: None });
    };
    jsx! { <MenuItem icon={icon} onClick={report} danger={true}>{tr!("Report message")}</MenuItem> }
}

/// In developer mode: the record as the window knows it.
#[component]
pub fn DebugMenuItem(text: Str, label: Str, title: Str, record: serde_json::Value, on_close: Callback) -> Node {
    let icon = jsx! { <DebugIcon size={16} /> };
    let show = move || {
        on_close.run();
        slots::RECORD_DEBUG.call(RecordDebug { label: label.clone(), title: title.clone(), record: record.clone() });
    };
    jsx! { <MenuItem icon={icon} onClick={show}>{text}</MenuItem> }
}

pub fn debug_user(user: &User, on_close: &Callback) -> Node {
    let record = serde_json::to_value(user.to_wire()).unwrap_or_default();
    jsx! {
        <DebugMenuItem text={tr!("Debug user")} label={tr!("User record")} title={tr!("User debug")} record={record} onClose={on_close} />
    }
}
