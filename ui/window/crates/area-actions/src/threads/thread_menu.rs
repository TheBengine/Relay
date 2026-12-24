// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/hooks/useThreadMenuData.tsx and components/ThreadContextMenu.tsx

//! What Relay's servers cannot do is left out, as in the source: locking, deleting, copying a link and deleting
//! all one's messages. So are the developers' entries.

use super::thread_settings_modal::ThreadSettingsModal;
use base::{texts, tr};
use host::http::Error;
use icons::{ArchiveIcon, ArrowsOutSimpleIcon, SignInIcon};
use shared::confirm_modal::ConfirmModal;
use state::read_state::read_state_commands;
use state::threads::thread_action_rules::{
    can_join_thread_channel, can_leave_thread_channel, can_patch_thread, can_unarchive_thread, ThreadPatch,
};
use state::threads::thread_commands::{self, ThreadMemberSettingsBody, ThreadPatchBody};
use state::threads::thread_navigation::{open_thread, open_thread_full_view};
use state::threads::thread_notification_utils::{
    get_thread_notification_flag, get_thread_notification_setting, ThreadNotificationSetting,
};
use state::{navigation, read_states, thread_memberships, Channel};
use std::future::Future;
use std::rc::Rc;
use ui::action_menu::context_menu_icons::{
    EditIcon, LeaveIcon, MarkAsReadIcon, MuteIcon, NotificationSettingsIcon, OpenLinkIcon,
};
use ui::action_menu::data_menu_renderer::{DataMenuRenderer, MenuData, MenuEntry};
use ui::button::ButtonVariant;
use ui::commands::{context_menu_commands, modal_commands, toast_commands};
use ui::components::form::extract_error_message;
use ui::menu_group;
use view::prelude::*;

pub fn report_thread_action_error(error: &Error) {
    toast_commands::brief_error(tr!("Something went wrong: {detail}", detail = extract_error_message(error)));
}

fn run(action: impl Future<Output = Result<(), Error>> + 'static) {
    view::spawn(async move {
        if let Err(error) = action.await {
            report_thread_action_error(&error);
        }
    });
}

fn confirm_leave_private_thread(thread: Rc<Channel>) {
    modal_commands::push(move || {
        let name = thread.name.clone().unwrap_or_default();
        let leave = with!((thread) move |_: bool| {
            let thread = thread.clone();
            run(async move { thread_commands::leave_thread(&thread).await });
            None
        });
        jsx! {
            <ConfirmModal
                title={tr!("Leave private thread")}
                description={tr!("Leave {threadName}? It's private, so you can only come back if someone adds you again.", threadName = name)}
                primaryText={tr!("Leave thread")}
                primaryVariant={ButtonVariant::Danger}
                onPrimary={leave}
            />
        }
    });
}

pub fn toggle_mute(thread: &Rc<Channel>) {
    let thread = thread.clone();
    let muted = rx::untracked(|| thread_memberships().is_muted(thread.id));
    let body = ThreadMemberSettingsBody { muted: Some(!muted), mute_config: (!muted).then_some(None), ..Default::default() };
    run(async move { thread_commands::update_thread_member_settings(&thread, &body).await });
}

pub fn mute_label(muted: bool) -> Str {
    if muted { tr!("Unmute thread") } else { tr!("Mute thread") }
}

pub fn build_thread_notification_items(thread: &Rc<Channel>) -> Vec<MenuEntry> {
    let thread = thread.clone();
    let current = get_thread_notification_setting(thread.id);
    let options = [
        (ThreadNotificationSetting::Default, tr!("Use channel default")),
        (ThreadNotificationSetting::AllMessages, tr!(texts::NOTIFICATION_LEVEL_ALL_MESSAGES)),
        (ThreadNotificationSetting::OnlyMentions, tr!("Only @mentions")),
        (ThreadNotificationSetting::NoMessages, tr!(texts::NOTIFICATION_LEVEL_NOTHING)),
    ];
    let entry = |(setting, label)| {
        MenuEntry::radio(label, current == setting, with!((thread) move || {
            let thread = thread.clone();
            let body = ThreadMemberSettingsBody { flags: Some(get_thread_notification_flag(setting)), ..Default::default() };
            run(async move { thread_commands::update_thread_member_settings(&thread, &body).await });
        }))
    };
    options.into_iter().map(entry).collect()
}

fn manage_items(thread: &Rc<Channel>, joined: bool, on_close: &Callback) -> Vec<MenuEntry> {
    let (thread, on_close) = (thread.clone(), on_close.clone());
    let archived = thread.is_archived();
    let can_edit = can_patch_thread(&thread, ThreadPatch { name: true, ..Default::default() });
    let can_toggle = if archived {
        can_unarchive_thread(&thread)
    } else {
        can_patch_thread(&thread, ThreadPatch { archived: Some(true), ..Default::default() })
    };
    let edit = with!((thread, on_close) move || {
        let id = thread.id;
        modal_commands::push(move || jsx! { <ThreadSettingsModal threadId={id} /> });
        on_close.run();
    });
    let toggle = with!((thread, on_close) move || {
        let thread = thread.clone();
        let body = ThreadPatchBody { archived: Some(!archived), ..Default::default() };
        run(async move { thread_commands::update_thread(&thread, &body).await });
        on_close.run();
    });
    let join = with!((thread, on_close) move || {
        let thread = thread.clone();
        run(async move { thread_commands::join_thread(&thread).await });
        on_close.run();
    });
    let leave = with!((thread, on_close) move || {
        on_close.run();
        let thread = thread.clone();
        if thread.is_private_thread() {
            confirm_leave_private_thread(thread);
        } else {
            run(async move { thread_commands::leave_thread(&thread).await });
        }
    });
    menu_group![
        can_edit.then(|| MenuEntry::action(tr!("Edit thread"), edit).icon(jsx! { <EditIcon size={20} /> })),
        can_toggle.then(|| {
            let label = if archived { tr!("Open thread again") } else { tr!("Close thread") };
            MenuEntry::action(label, toggle)
                .icon(jsx! { <ArchiveIcon size={20} data-flx="threads.use-thread-menu-data.archive-icon" /> })
        }),
        (!joined && can_join_thread_channel(&thread)).then(|| {
            MenuEntry::action(tr!("Join thread"), join)
                .icon(jsx! { <SignInIcon size={20} data-flx="threads.use-thread-menu-data.join-icon" /> })
        }),
        (joined && can_leave_thread_channel(&thread)).then(|| {
            let entry = MenuEntry::action(tr!("Leave thread"), leave).icon(jsx! { <LeaveIcon size={20} /> });
            if thread.is_private_thread() { entry.danger() } else { entry }
        }),
    ]
}

/// `useThreadMenuData`. Followed while drawing.
pub fn thread_menu_data(thread: &Rc<Channel>, on_close: &Callback) -> MenuData {
    let (thread, on_close) = (thread.clone(), on_close.clone());
    let id = thread.id;
    let joined = thread_memberships().is_member(id);
    let muted = thread_memberships().is_muted(id);
    let has_news = read_states().has_unread(id) || read_states().get_mention_count(id) > 0;
    let is_page = navigation().channel_id() == Some(id);
    let is_open = navigation().thread_id() == Some(id) || is_page;
    let mark_read = with!((on_close) move || {
        read_state_commands::ack(id, true, true);
        on_close.run();
    });
    let open = with!((thread, on_close) move || {
        open_thread(&thread, None);
        on_close.run();
    });
    let open_full = with!((thread, on_close) move || {
        open_thread_full_view(&thread, None);
        on_close.run();
    });
    let mute = with!((thread, on_close) move || {
        toggle_mute(&thread);
        on_close.run();
    });
    let groups = vec![
        menu_group![has_news
            .then(|| MenuEntry::action(tr!(texts::MARK_AS_READ), mark_read).icon(jsx! { <MarkAsReadIcon size={20} /> }))],
        menu_group![
            (!is_open).then(|| MenuEntry::action(tr!("Open thread"), open).icon(jsx! { <OpenLinkIcon size={20} /> })),
            (!is_page).then(|| {
                MenuEntry::action(tr!("Open in full view"), open_full)
                    .icon(jsx! { <ArrowsOutSimpleIcon size={20} data-flx="threads.use-thread-menu-data.full-view-icon" /> })
            }),
        ],
        menu_group![
            joined.then(|| MenuEntry::action(mute_label(muted), mute).icon(jsx! { <MuteIcon size={20} /> })),
            joined.then(|| {
                MenuEntry::submenu(tr!(texts::NOTIFICATION_SETTINGS), build_thread_notification_items(&thread))
                    .icon(jsx! { <NotificationSettingsIcon size={20} /> })
            }),
        ],
        manage_items(&thread, joined, &on_close),
    ];
    groups.into_iter().filter(|group| !group.is_empty()).collect()
}

#[component]
pub fn ThreadContextMenu(thread: Rc<Channel>, on_close: Callback, #[default(Vec::new())] leading_items: Vec<MenuEntry>) -> Node {
    let mut groups = thread_menu_data(&thread, &on_close);
    if !leading_items.is_empty() {
        groups.insert(0, leading_items);
    }
    jsx! { <DataMenuRenderer groups={groups} /> }
}

/// Every menu closes itself when one of `leading_items` is picked.
pub fn open_thread_menu(event: &MouseEvent, thread: &Rc<Channel>, leading_items: Vec<MenuEntry>) {
    let thread = thread.clone();
    let menu = with!((thread) move |on_close: Callback| {
        let leading = leading_items.clone();
        jsx! { <ThreadContextMenu thread={&thread} onClose={on_close} leadingItems={leading} /> }
    });
    context_menu_commands::open_from_event(event, menu, Default::default());
}
