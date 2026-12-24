// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/popouts/InboxPopout.tsx

use super::recent_mentions_content::{RecentMentionsContent, RecentMentionsFilterButton};
use super::saved_messages_content::SavedMessagesContent;
use super::unread_channels_content::UnreadChannelsContent;
use base::tr;
use css::InboxPopout as styles;
use host::storage::keys::UI_INBOX_POPOUT_SIZE;
use icons::{AtIcon, BellIcon, BookmarkSimpleIcon, CheckIcon, Weight};
use state::notification::inbox::InboxTab;
use state::notification::inbox_commands::{get_markable_unread_channels, mark_all_inbox_channels_as_read, set_tab};
use state::{inbox, read_states, user_guild_settings};
use ui::tabs::tab_keyboard_navigation::{get_next_tab_index, get_tab_navigation_direction, TabListOrientation};
use ui::theme::rem_from_px;
use ui::FocusRing;
use ui_base::focus_ring::FocusRingScope;
use ui_base::panes::{
    use_resizable_pane, PaneSize, ResizablePaneHandles, ResizeEdge, UseResizablePaneOptions,
    RESIZABLE_PANE_DEFAULT_VIEWPORT_PADDING,
};
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

const TABS: [InboxTab; 3] = [InboxTab::UnreadChannels, InboxTab::Bookmarks, InboxTab::Mentions];

fn key_of(tab: InboxTab) -> &'static str {
    match tab {
        InboxTab::UnreadChannels => "unreadChannels",
        InboxTab::Bookmarks => "bookmarks",
        InboxTab::Mentions => "mentions",
    }
}

fn label_of(tab: InboxTab) -> Str {
    match tab {
        InboxTab::UnreadChannels => tr!("Unread"),
        InboxTab::Bookmarks => tr!("Bookmarks"),
        InboxTab::Mentions => tr!("Mentions"),
    }
}

fn icon_of(tab: InboxTab) -> Node {
    match tab {
        InboxTab::UnreadChannels => jsx! {
            <BellIcon weight={Weight::Fill} className={styles::iconSmall} data-flx="messaging.inbox-popout.icon-small" />
        },
        InboxTab::Bookmarks => jsx! {
            <BookmarkSimpleIcon className={styles::iconSmall} data-flx="messaging.inbox-popout.icon-small--2" />
        },
        InboxTab::Mentions => jsx! {
            <AtIcon weight={Weight::Bold} className={styles::iconSmall} data-flx="messaging.inbox-popout.icon-small--3" />
        },
    }
}

fn resize_label(edge: ResizeEdge) -> Str {
    match edge {
        ResizeEdge::Top => tr!("Resize inbox from the top edge"),
        ResizeEdge::Bottom => tr!("Resize inbox from the bottom edge"),
        ResizeEdge::Left => tr!("Resize inbox from the left edge"),
        ResizeEdge::Right => tr!("Resize inbox from the right edge"),
        ResizeEdge::TopLeft => tr!("Resize inbox from top left"),
        ResizeEdge::TopRight => tr!("Resize inbox from top right"),
        ResizeEdge::BottomLeft => tr!("Resize inbox from bottom left"),
        ResizeEdge::BottomRight => tr!("Resize inbox from bottom right"),
    }
}

fn focus_tab(tab: InboxTab) {
    set_tab(tab);
    view::next_frame(move || {
        let element = dom::document().get_element_by_id(key_of(tab));
        if let Some(element) = element.and_then(|element| element.dyn_into::<HtmlElement>().ok()) {
            let _ = element.focus();
        }
    });
}

fn tab_button(index: usize, tab: InboxTab, active: InboxTab) -> Node {
    let is_active = tab == active;
    let on_key_down = move |event: KeyboardEvent| {
        let Some(direction) = get_tab_navigation_direction(&event.key(), TabListOrientation::Both) else { return };
        let Some(next) = get_next_tab_index(Some(index), TABS.len(), direction) else { return };
        event.prevent_default();
        event.stop_propagation();
        if let Some(next) = TABS.get(next) {
            focus_tab(*next);
        }
    };
    jsx! {
        <Tooltip key={key_of(tab)} text={label_of(tab)} position={TooltipPosition::Right}
            data-flx="messaging.inbox-popout.render-tab-button.tooltip">
            <FocusRing offset={-2} data-flx="messaging.inbox-popout.render-tab-button.focus-ring">
                <button id={key_of(tab)} role="tab" type="button" aria-label={label_of(tab)} aria-selected={is_active}
                    aria-controls={format!("inbox-panel-{}", key_of(tab))} tabIndex={if is_active { 0 } else { -1 }}
                    className={cx![styles::sidebarTab, if is_active { styles::tabActive } else { styles::tabInactive }]}
                    onClick={move || set_tab(tab)} onKeyDown={on_key_down}
                    data-flx="messaging.inbox-popout.render-tab-button.sidebar-tab.set-active-tab.button">
                    {icon_of(tab)}
                </button>
            </FocusRing>
        </Tooltip>
    }
}

fn panel(tab: InboxTab, data_flx: &'static str, content: Node) -> Node {
    jsx! {
        <div id={format!("inbox-panel-{}", key_of(tab))} className={styles::tabContent} role="tabpanel" tabIndex={-1}
            aria-labelledby={key_of(tab)} data-autofocus="" data-flx={data_flx}>
            {content}
        </div>
    }
}

#[component]
pub fn InboxPopout() -> Node {
    let active = inbox().selected_tab();
    let container = use_ref(|| None::<HtmlElement>);
    let pane = use_resizable_pane(container, UseResizablePaneOptions {
        storage_key: UI_INBOX_POPOUT_SIZE,
        default_size: PaneSize { width: 600.0, height: 900.0 },
        min_size: PaneSize { width: 440.0, height: 400.0 },
        width_snap: None,
        viewport_padding: RESIZABLE_PANE_DEFAULT_VIEWPORT_PADDING,
        resizing_class_name: "inbox-popout-resizing",
        cursor_property: "--inbox-popout-resize-cursor",
    });
    let size = pane.size();
    let versions = (read_states().version(), user_guild_settings().version());
    let has_markable = use_memo(versions, || !get_markable_unread_channels().is_empty());
    jsx! {
        <FocusRingScope containerRef={container}>
            <div className={styles::container} ref={container}
                style={style! { "width" => rem_from_px(size.width), "height" => rem_from_px(size.height) }}
                data-flx="messaging.inbox-popout.container">
                <div className={styles::body} data-flx="messaging.inbox-popout.body">
                    <nav className={styles::sidebar} aria-label={tr!("Inbox tabs")} data-flx="messaging.inbox-popout.sidebar">
                        <div className={styles::sidebarTabList} role="tablist" aria-label={tr!("Inbox tabs")}
                            aria-orientation="vertical" data-flx="messaging.inbox-popout.sidebar-tab-list">
                            {TABS.iter().enumerate().map(|(index, tab)| tab_button(index, *tab, active)).collect::<Vec<_>>()}
                        </div>
                        {(active == InboxTab::Mentions).then(|| jsx! {
                            <div className={styles::sidebarFooterActions} data-flx="messaging.inbox-popout.sidebar-footer-actions">
                                <RecentMentionsFilterButton />
                            </div>
                        })}
                        {(active == InboxTab::UnreadChannels).then(|| jsx! {
                            <div className={styles::sidebarFooterActions} data-flx="messaging.inbox-popout.sidebar-footer-actions--2">
                                <Tooltip text={tr!("Mark all as read")} position={TooltipPosition::Right}
                                    data-flx="messaging.inbox-popout.tooltip">
                                    <FocusRing offset={-2} data-flx="messaging.inbox-popout.focus-ring">
                                        <button type="button" className={styles::sidebarActionButton}
                                            onClick={mark_all_inbox_channels_as_read} disabled={!has_markable}
                                            aria-label={tr!("Mark all inbox channels as read")}
                                            data-flx="messaging.inbox-popout.sidebar-action-button.mark-all-read">
                                            <CheckIcon weight={Weight::Bold} className={styles::iconSmall}
                                                data-flx="messaging.inbox-popout.icon-small--5" />
                                        </button>
                                    </FocusRing>
                                </Tooltip>
                            </div>
                        })}
                    </nav>
                    <div className={styles::mainPanel} data-flx="messaging.inbox-popout.main-panel">
                        <div className={styles::content} data-flx="messaging.inbox-popout.content">
                            {(active == InboxTab::Bookmarks).then(|| {
                                panel(active, "messaging.inbox-popout.inbox-panel-bookmarks", jsx! { <SavedMessagesContent /> })
                            })}
                            {(active == InboxTab::UnreadChannels).then(|| {
                                panel(active, "messaging.inbox-popout.inbox-panel-unread-channels", jsx! { <UnreadChannelsContent /> })
                            })}
                            {(active == InboxTab::Mentions).then(|| {
                                panel(active, "messaging.inbox-popout.inbox-panel-mentions", jsx! { <RecentMentionsContent /> })
                            })}
                        </div>
                    </div>
                </div>
                <ResizablePaneHandles pane={pane} label={resize_label as fn(ResizeEdge) -> Str} />
            </div>
        </FocusRingScope>
    }
}
