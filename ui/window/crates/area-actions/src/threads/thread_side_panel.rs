// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/components/ThreadSidePanel.tsx

//! Without the button for the members: a Relay thread is open to everyone in its channel.

use super::thread_composer_area::ThreadComposerArea;
use super::thread_create_pane::ThreadCreatePane;
use super::thread_menu::open_thread_menu;
use super::channel_icon;
use base::{texts, tr};
use css::{ChannelHeader as header_styles, ThreadSidePanel as styles};
use icons::{ArrowsOutSimpleIcon, DotsThreeIcon, Weight, XIcon};
use shared::{ChannelChatLayout, ChannelHeaderIcon};
use state::forum::forum_channel_utils::get_post_forum;
use state::slots;
use state::threads::thread_navigation::{close_thread_panel, open_thread_full_view, thread_panel_content, ThreadPanelContent};
use state::threads::thread_panel_width::{self, thread_panel_width};
use state::{thread_guilds, Channel};
use std::rc::Rc;
use ui::action_menu::context_menu_icons::PinIcon;
use ui::action_menu::data_menu_renderer::MenuEntry;
use ui::resizable_pane::SidePanelResizeHandle;
use ui_base::theme::rem_from_px;
use view::prelude::*;

/// `isOverflowSlotHidden` of HeaderOverflow.ts: there was no room for the button.
fn is_hidden(slot: &HtmlElement) -> bool {
    let style = dom::window().get_computed_style(slot).ok().flatten();
    style.and_then(|style| style.get_property_value("visibility").ok()).as_deref() == Some("hidden")
}

fn click_button_in(slot: HtmlElement) {
    view::next_frame(move || {
        if let Ok(Some(button)) = slot.query_selector("button:not([disabled])") {
            button.unchecked_ref::<HtmlElement>().click();
        }
    });
}

#[component]
fn PanelHeader(thread: Option<Rc<Channel>>, title: Str) -> Node {
    let pins_slot = use_ref(|| None::<HtmlElement>);
    let is_post = thread.as_ref().is_some_and(|thread| get_post_forum(thread).is_some());
    let actions = thread.clone().map(|thread| {
        let more = with!((thread) move |event: MouseEvent| {
            let hidden = pins_slot.get().filter(is_hidden);
            let pins = hidden.map(|slot| {
                MenuEntry::action(tr!("Pinned messages"), move || click_button_in(slot.clone())).icon(jsx! { <PinIcon /> })
            });
            open_thread_menu(&event, &thread, pins.into_iter().collect());
        });
        let first = if is_post {
            slots::JUMP_TO_ORIGINAL_POST_BUTTON.call(thread.clone())
        } else {
            jsx! {
                <span className={cx![styles::overflowSlot, styles::keepFullView]}
                    data-flx="threads.thread-side-panel.panel-header.overflow-slot.full-view">
                    <ChannelHeaderIcon
                        icon={ArrowsOutSimpleIcon::ICON}
                        label={tr!("Open in full view")}
                        onClick={with!((thread) move || open_thread_full_view(&thread, None))}
                        data-flx="threads.thread-side-panel.panel-header.channel-header-icon.full-view"
                    />
                </span>
            }
        };
        jsx! {
            <>
                {first}
                <span ref={pins_slot} className={cx![styles::overflowSlot, styles::keepPins]}
                    data-flx="threads.thread-side-panel.panel-header.overflow-slot.pins">
                    {slots::CHANNEL_PINS_BUTTON.call(thread.clone())}
                </span>
                <ChannelHeaderIcon
                    icon={DotsThreeIcon::ICON}
                    iconWeight={Weight::Bold}
                    label={tr!("Thread settings")}
                    onClick={more}
                    data-flx="threads.thread-side-panel.panel-header.channel-header-icon.more"
                />
            </>
        }
    });
    jsx! {
        <div className={styles::header} data-flx="threads.thread-side-panel.panel-header.header">
            {thread.as_ref().map(|thread| channel_icon(thread, styles::headerIcon, "threads.thread-side-panel.panel-header.icon"))}
            <span className={styles::headerTitle} data-flx="threads.thread-side-panel.panel-header.title">{title}</span>
            <div className={cx![styles::headerActions, styles::headerActionsWithClose]} data-flx="threads.thread-side-panel.panel-header.actions">
                {actions}
                <ChannelHeaderIcon
                    icon={XIcon::ICON}
                    iconWeight={Weight::Bold}
                    label={tr!(texts::CLOSE)}
                    onClick={close_thread_panel}
                    className={header_styles::iconButtonDefault}
                    data-flx="threads.thread-side-panel.panel-header.channel-header-icon.close"
                />
            </div>
        </div>
    }
}

#[component]
fn ThreadSidePanel(parent: Rc<Channel>, content: ThreadPanelContent) -> Node {
    use_memo((), thread_panel_width::start);
    let width = thread_panel_width().width();
    let thread = match &content {
        ThreadPanelContent::Thread(thread) => Some(thread.clone()),
        ThreadPanelContent::Create(_) => None,
    };
    let title = thread.as_ref().and_then(|thread| thread.name.clone()).unwrap_or_else(|| tr!("New thread"));
    let shown = match content {
        ThreadPanelContent::Thread(thread) => {
            let messages = slots::MESSAGE_LIST.call(thread.clone());
            jsx! {
                <ChannelChatLayout key={thread.id.to_string()} messages={messages}
                    textarea={jsx! { <ThreadComposerArea thread={&thread} /> }} jumpSections={false} />
            }
        }
        ThreadPanelContent::Create(message_id) => {
            let about = message_id.map(|id| id.to_string()).unwrap_or_default();
            jsx! { <ThreadCreatePane key={format!("{}:{about}", parent.id)} parent={&parent} messageId={message_id} /> }
        }
    };
    jsx! {
        <aside className={styles::panel} style={style! { "width" => rem_from_px(width) }} aria-label={&title}
            data-jump-section="side-panel" data-flx="threads.thread-side-panel.panel">
            <SidePanelResizeHandle width={width} onResize={|width: f64| thread_panel_width().set_width(width)}
                data-flx="threads.thread-side-panel.resize-handle" />
            <PanelHeader thread={thread} title={title} />
            <div className={styles::content} data-flx="threads.thread-side-panel.content">{shown}</div>
        </aside>
    }
}

/// The page of a channel, with the thread that is open beside it.
#[component]
pub fn ThreadSplitView(parent: Rc<Channel>, children: Node) -> Node {
    let content = thread_panel_content(&parent);
    if !thread_guilds().is_active(parent.guild_id) {
        return children;
    }
    jsx! {
        <div className={styles::split} data-flx="threads.thread-split-view.split">
            <div className={styles::splitMain} data-flx="threads.thread-split-view.split-main">{children}</div>
            {content.map(|content| jsx! { <ThreadSidePanel parent={parent} content={content} /> })}
        </div>
    }
}
