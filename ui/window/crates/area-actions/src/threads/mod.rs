// SPDX-License-Identifier: AGPL-3.0-or-later

//! Threads: the chip below a message, the panel beside a channel, the list behind the header's button.
//! The rows of the channel list are in `area-channels`, the lines in the message list in `area-messages`.

mod message_thread_chip;
mod thread_browser;
mod thread_browser_items;
mod thread_composer_area;
mod thread_create_pane;
mod thread_header_buttons;
mod thread_menu;
mod thread_parent_crumb;
mod thread_settings_modal;
mod thread_side_panel;
mod thread_starter_send;
mod thread_welcome_section;
mod use_thread_search;

pub use thread_menu::{report_thread_action_error, thread_menu_data};
pub use thread_starter_send::{send_thread_starter, use_thread_create_cooldown_seconds, ThreadStarter};

use base::constants::channel_constants::channel_types;
use state::slots;
use state::threads::thread_navigation::open_create_thread;
use state::Channel;
use view::prelude::*;

pub(crate) fn register() {
    slots::MESSAGE_THREAD_CHIP.fill(|message| jsx! { <message_thread_chip::MessageThreadChip message={message} /> });
    slots::THREADS_BUTTON.fill(|channel| jsx! { <thread_header_buttons::ThreadsButton channel={channel} /> });
    slots::THREAD_NOTIFICATION_BUTTON.fill(|thread| jsx! { <thread_header_buttons::ThreadNotificationSettingsButton thread={thread} /> });
    slots::THREAD_CONTEXT_MENU.fill(|menu| jsx! { <thread_menu::ThreadContextMenu thread={menu.about} onClose={menu.on_close} /> });
    slots::THREAD_PARENT_CRUMB.fill(|(thread, icon)| jsx! { <thread_parent_crumb::ThreadParentCrumb thread={thread} iconClassName={icon} /> });
    slots::THREAD_SPLIT_VIEW.fill(|(parent, page)| jsx! { <thread_side_panel::ThreadSplitView parent={parent}>{page}</thread_side_panel::ThreadSplitView> });
    slots::THREAD_COMPOSER.fill(|thread| jsx! { <thread_composer_area::ThreadComposerArea thread={thread} /> });
    slots::THREAD_WELCOME_SECTION.fill(|thread| jsx! { <thread_welcome_section::ThreadWelcomeSection thread={thread} /> });
    slots::OPEN_CREATE_THREAD.fill(|(parent, message)| open_create_thread(&parent, message.map(|message| message.id)));
}

pub(crate) fn channel_icon(channel: &Channel, class_name: &str, data_flx: &'static str) -> Node {
    slots::CHANNEL_ICON.call(slots::ChannelIcon {
        channel: Some(channel.id),
        kind: channel.kind,
        class_name: class_name.to_owned().into(),
        data_flx: data_flx.into(),
        size: None,
    })
}

/// `<ChannelIcon channel={{type: ChannelTypes.PUBLIC_THREAD}} />`
fn thread_sign(class_name: &'static str, data_flx: &'static str) -> Node {
    slots::CHANNEL_ICON.call(slots::ChannelIcon {
        channel: None,
        kind: channel_types::PUBLIC_THREAD,
        class_name: class_name.into(),
        data_flx: data_flx.into(),
        size: None,
    })
}

/// `preventShiftSelection`: the mouse with Shift would select text.
pub(crate) fn prevent_shift_selection(event: MouseEvent) {
    if event.shift_key() {
        event.prevent_default();
    }
}
