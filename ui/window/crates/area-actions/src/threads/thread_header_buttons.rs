// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/components/ThreadHeaderButtons.tsx

use super::thread_browser::ThreadBrowser;
use super::thread_menu::{build_thread_notification_items, mute_label, toggle_mute};
use base::constants::thread_constants::TEXT_THREAD_PARENT_CHANNEL_TYPES;
use base::{texts, tr};
use icons::{BellIcon, BellSlashIcon, ThreadChannelIcon};
use shared::ChannelHeaderIcon;
use state::component_bus::THREAD_BROWSER_OPEN;
use state::{channels, thread_guilds, thread_memberships, Channel};
use std::rc::Rc;
use ui::action_menu::data_menu_renderer::{DataMenuRenderer, MenuEntry};
use ui::action_menu::use_context_menu_trigger;
use ui::commands::context_menu_commands;
use ui_base::floating::Placement;
use ui_base::popover::{use_popout, Popout, PopoutRender};
use view::prelude::*;
use view::IntoCleanup;

fn resolve_thread_browser_parent(channel: &Rc<Channel>) -> Option<Rc<Channel>> {
    let parent = match channel.parent_id.filter(|_| channel.is_thread()) {
        Some(id) => channels().get_channel(id)?,
        None => channel.clone(),
    };
    TEXT_THREAD_PARENT_CHANNEL_TYPES.contains(&parent.kind).then_some(parent)
}

#[component]
pub fn ThreadsButton(channel: Rc<Channel>) -> Node {
    let popout_id = Str::from(format!("thread-browser-{}", channel.id));
    let is_open = use_popout(popout_id.clone());
    let parent = resolve_thread_browser_parent(&channel).filter(|_| thread_guilds().is_active(channel.guild_id));
    let Some(parent) = parent else { return Node::Empty };
    let render = move |popout: PopoutRender| jsx! { <ThreadBrowser parent={&parent} onClose={popout.on_close} /> };
    let subscribe = |toggle: Callback| THREAD_BROWSER_OPEN.subscribe(move |()| toggle.run()).into_cleanup();
    jsx! {
        <Popout uniqueId={popout_id} position={Placement::BOTTOM_END} render={render} subscribe={subscribe}>
            <ChannelHeaderIcon
                icon={ThreadChannelIcon::ICON}
                label={tr!("Threads")}
                isSelected={is_open}
                aria-haspopup={true}
                aria-expanded={is_open}
                data-flx="threads.threads-button.channel-header-icon"
            />
        </Popout>
    }
}

#[component]
fn ThreadNotificationDropdown(thread: Rc<Channel>, on_close: Callback) -> Node {
    let muted = thread_memberships().is_muted(thread.id);
    let mute = with!((thread) move || {
        on_close.run();
        toggle_mute(&thread);
    });
    let groups = vec![vec![MenuEntry::action(mute_label(muted), mute)], build_thread_notification_items(&thread)];
    jsx! { <DataMenuRenderer groups={groups} /> }
}

#[component]
pub fn ThreadNotificationSettingsButton(thread: Rc<Channel>) -> Node {
    let trigger = use_context_menu_trigger();
    let muted = thread_memberships().is_muted(thread.id);
    let is_open = trigger.is_open();
    if !thread_memberships().is_member(thread.id) {
        return Node::Empty;
    }
    let open = move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        let menu = with!((thread) move |on_close: Callback| {
            jsx! { <ThreadNotificationDropdown thread={&thread} onClose={on_close} /> }
        });
        context_menu_commands::open_from_element_bottom_right(&event, menu, trigger.with_tracking(Default::default()));
    };
    jsx! {
        <ChannelHeaderIcon
            icon={if muted { BellSlashIcon::ICON } else { BellIcon::ICON }}
            label={tr!(texts::NOTIFICATION_SETTINGS)}
            isSelected={is_open || muted}
            aria-haspopup="menu"
            aria-expanded={is_open}
            onClick={open}
            data-flx="threads.thread-notification-settings-button.channel-header-icon"
        />
    }
}
