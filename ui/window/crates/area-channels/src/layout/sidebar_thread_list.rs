// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/components/SidebarThreadList.tsx

use super::channel_item_content::ChannelItemContent;
use super::generic_channel_item::GenericChannelItem;
use css::{ChannelItem as item_styles, ChannelItemSurface as surface_styles, SidebarThreadList as styles};
use shared::mention_badge::MentionBadge;
use state::slots::{self, MenuFor, SidebarThreads};
use state::threads::sidebar_thread_activity::{has_sidebar_thread_activity, is_sidebar_thread_unread};
use state::threads::thread_navigation::open_thread_full_view;
use state::threads::thread_notification_utils::is_thread_muted_in_sidebar;
use state::{channel_threads, navigation, read_states, thread_guilds, Channel};
use std::rc::Rc;
use ui::commands::context_menu_commands;
use view::prelude::*;

#[component]
fn SidebarThreadRow(thread: Rc<Channel>, is_last: bool, is_selected: bool) -> Node {
    let muted = is_thread_muted_in_sidebar(&thread);
    let mention_count = read_states().get_mention_count(thread.id);
    let is_unread = is_sidebar_thread_unread(&thread);
    let name = thread.name.clone().unwrap_or_default();
    let open = with!((thread) move || open_thread_full_view(&thread, None));
    let open_menu = move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        let menu = with!((thread) move |on_close: Callback| {
            slots::THREAD_CONTEXT_MENU.call(MenuFor { about: thread.clone(), on_close })
        });
        context_menu_commands::open_from_event(&event, menu, Default::default());
    };
    let actions = if mention_count > 0 {
        jsx! { <MentionBadge mentionCount={mention_count} size="small" /> }
    } else {
        Node::Empty
    };
    jsx! {
        <div className={styles::threadRow} data-flx="threads.sidebar-thread-list.sidebar-thread-row.thread-row">
            {(is_unread && !is_selected).then(|| jsx! {
                <div className={item_styles::unreadIndicator} data-flx="threads.sidebar-thread-list.sidebar-thread-row.unread-indicator" />
            })}
            <div className={styles::spine} aria-hidden={true} data-flx="threads.sidebar-thread-list.sidebar-thread-row.spine" />
            {(!is_last).then(|| jsx! {
                <div className={styles::spineContinuation} aria-hidden={true}
                    data-flx="threads.sidebar-thread-list.sidebar-thread-row.spine-continuation" />
            })}
            <GenericChannelItem
                containerClassName={item_styles::container}
                className={cx![
                    item_styles::channelItem,
                    item_styles::channelItemRegular,
                    styles::threadItem,
                    (is_selected, surface_styles::channelItemSurfaceSelected),
                    (is_selected, item_styles::channelItemSelected),
                    (!is_selected, item_styles::channelItemHoverable),
                    (!is_selected && (is_unread || mention_count > 0), item_styles::channelItemHighlight),
                    (!is_selected && !is_unread && mention_count == 0, item_styles::channelItemMuted),
                    (muted, item_styles::channelItemMutedState)
                ]}
                isSelected={is_selected}
                focus={Attrs::new().set("aria-current", is_selected.then_some("page")).set("aria-label", &name)}
                onClick={open}
                onContextMenu={open_menu}
                data-flx="threads.sidebar-thread-list.sidebar-thread-row.generic-channel-item.click"
            >
                <ChannelItemContent name={name} nameClassName={styles::threadName} actions={actions} />
            </GenericChannelItem>
        </div>
    }
}

#[component]
pub fn SidebarThreadList(shown: SidebarThreads) -> Node {
    let SidebarThreads { guild, parent, collapsed } = shown;
    if !thread_guilds().is_active(guild) {
        return Node::Empty;
    }
    let in_channel = || navigation().channel_id().filter(|id| channel_threads().has_thread(*id));
    let selected = navigation().thread_id().or_else(in_channel);
    let mut threads = channel_threads().get_sidebar_threads(parent, selected);
    if collapsed {
        threads.retain(|thread| Some(thread.id) == selected || has_sidebar_thread_activity(thread));
    }
    if threads.is_empty() {
        return Node::Empty;
    }
    let last = threads.len() - 1;
    let rows = threads.into_iter().enumerate().map(|(index, thread)| jsx! {
        <SidebarThreadRow key={thread.id.to_string()} isLast={index == last} isSelected={Some(thread.id) == selected} thread={&thread} />
    });
    jsx! {
        <div className={styles::threadList} role="group" data-flx="threads.sidebar-thread-list.thread-list">
            {rows.collect::<Vec<_>>()}
        </div>
    }
}
