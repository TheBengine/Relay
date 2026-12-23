// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/components/ThreadComposerArea.tsx

use super::channel_icon;
use super::thread_menu::report_thread_action_error;
use base::tr;
use css::ThreadComposerArea as styles;
use icons::{ArchiveIcon, LockSimpleIcon};
use state::forum::forum_channel_utils::get_post_forum;
use state::slots::{self, BarrierShown};
use state::threads::thread_action_rules::{can_join_thread_channel, can_unarchive_thread, can_write_in_thread, ThreadWriteAction};
use state::threads::thread_commands::{join_thread, update_thread, ThreadPatchBody};
use state::{thread_memberships, Channel};
use std::rc::Rc;
use ui::button::Button;
use view::prelude::*;

#[component]
pub fn ThreadComposerArea(thread: Rc<Channel>) -> Node {
    let joining = use_state(|| false);
    let joined = thread_memberships().is_member(thread.id);
    let is_post = get_post_forum(&thread).is_some();
    if thread.is_locked() && !can_write_in_thread(&thread, ThreadWriteAction::Send) {
        return slots::BARRIER_BASE.call(BarrierShown {
            icon: jsx! { <LockSimpleIcon className={styles::lockedIcon} data-flx="threads.thread-composer-area.locked-icon" /> },
            message: tr!("This thread is locked. Only moderators can send messages.").into_node(),
            action: Node::Empty,
        });
    }
    if thread.is_archived() {
        let reopen = with!((thread) move || {
            let thread = thread.clone();
            view::spawn(async move {
                let body = ThreadPatchBody { archived: Some(false), ..Default::default() };
                if let Err(error) = update_thread(&thread, &body).await {
                    report_thread_action_error(&error);
                }
            });
        });
        let action = can_unarchive_thread(&thread).then(|| jsx! {
            <Button small={true} fitContent={true} onClick={reopen} data-flx="threads.thread-composer-area.button.reopen">
                {tr!("Open thread again")}
            </Button>
        });
        return slots::BARRIER_BASE.call(BarrierShown {
            icon: jsx! { <ArchiveIcon className={styles::lockedIcon} data-flx="threads.thread-composer-area.closed-icon" /> },
            message: Str::from("This thread is closed.").into_node(),
            action: action.unwrap_or_default(),
        });
    }
    let join = with!((thread) move || {
        let thread = thread.clone();
        joining.set(true);
        view::spawn(async move {
            if let Err(error) = join_thread(&thread).await {
                report_thread_action_error(&error);
            }
            joining.set(false);
        });
    });
    let notice = (!is_post && !joined && can_join_thread_channel(&thread)).then(|| jsx! {
        <div className={styles::notice} data-flx="threads.thread-composer-area.notice.join">
            {channel_icon(&thread, styles::noticeIcon, "threads.thread-composer-area.join-icon")}
            <span className={styles::noticeText} data-flx="threads.thread-composer-area.notice-text.join">
                {tr!("Join this thread to follow it in your channel list and get notifications.")}
            </span>
            <Button small={true} fitContent={true} submitting={joining.get()} onClick={join} data-flx="threads.thread-composer-area.button.join">
                {tr!("Join thread")}
            </Button>
        </div>
    });
    jsx! { <>{notice}{slots::CHANNEL_TEXTAREA.call((thread, false))}</> }
}
