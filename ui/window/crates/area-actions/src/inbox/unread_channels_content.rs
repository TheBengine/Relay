// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/floating/UnreadChannelsContent.tsx

//! `getMarkableUnreadChannels` is in `state::notification::inbox_commands`.

use super::is_near_end;
use super::recent_mentions_content::group_label;
use super::unread_channel_card::UnreadChannelCard;
use super::unread_channel_previews::use_bulk_channel_previews;
use base::{tr, Id};
use css::{MessagePreview as preview_styles, UnreadChannelsContent as styles};
use icons::SparkleIcon;
use indexmap::IndexMap;
use rustc_hash::FxHashMap;
use shared::messaging::use_message_list_keyboard_navigation::{
    use_message_list_keyboard_navigation, MessageListKeyboardNavigation,
};
use shared::messaging::use_message_selection_copy::message_selection_copy_of;
use shared::messaging::use_near_viewport::NEAR_VIEWPORT_SURFACE;
use state::notification::inbox_commands::get_markable_unread_channels;
use state::{read_states, user_guild_settings, Channel, Message};
use std::rc::Rc;
use ui::hooks_shared::Shared;
use ui::unread_indicators::unread_channel_order::{use_frozen_unread_order, FrozenUnreadOrder};
use ui_base::accessibility::accessibility;
use ui_base::scroller::{use_scroller, Scroller, ScrollerHandle};
use view::prelude::*;
use view::web::{Element, FocusOptions, ScrollBehavior, ScrollIntoViewOptions, ScrollLogicalPosition};

const INITIAL_VISIBLE_CHANNELS: usize = 10;
const LOAD_MORE_CHUNK: usize = 10;
const SECTION: &str = "[data-inbox-channel-section]";

pub fn get_unread_channels() -> Vec<Rc<Channel>> {
    get_markable_unread_channels().into_iter().filter(|channel| !channel.is_thread_only()).collect()
}

struct FrozenUnreadChannels {
    order: FxHashMap<Id, usize>,
    /// Mentions and unread messages.
    counts: FxHashMap<Id, (u32, u32)>,
}

impl FrozenUnreadOrder for FrozenUnreadChannels {
    fn order(&self) -> &FxHashMap<Id, usize> {
        &self.order
    }
}

fn freeze_unread_channels() -> FrozenUnreadChannels {
    untracked(|| {
        let channels = get_unread_channels();
        let count = |channel: &Rc<Channel>| {
            let store = read_states();
            (channel.id, (store.get_mention_count(channel.id), store.get_unread_count(channel.id)))
        };
        FrozenUnreadChannels {
            order: channels.iter().enumerate().map(|(index, channel)| (channel.id, index)).collect(),
            counts: channels.iter().map(count).collect(),
        }
    })
}

/// D goes to the next channel, Shift+D to the one before.
fn go_through_channels(scroller: ScrollerHandle, event: &web::KeyboardEvent) {
    if !matches!(&*event.key(), "d" | "D") || event.ctrl_key() || event.meta_key() || event.alt_key() {
        return;
    }
    let target = event.target().and_then(|target| target.dyn_into::<Element>().ok());
    if let Some(target) = &target {
        let is_field = target.is_instance_of::<web::HtmlTextAreaElement>() || target.is_instance_of::<web::HtmlInputElement>();
        if is_field || target.dyn_ref::<HtmlElement>().is_some_and(HtmlElement::is_content_editable) {
            return;
        }
    }
    let Some(node) = scroller.viewport() else { return };
    let is_body_active = dom::document().active_element().is_some_and(|active| *active == **dom::body());
    if target.as_ref().is_some_and(|target| !node.contains(Some(target))) && !is_body_active {
        return;
    }
    let Ok(found) = node.query_selector_all(SECTION) else { return };
    let sections: Vec<HtmlElement> = (0..found.length()).filter_map(|at| found.item(at)?.dyn_into().ok()).collect();
    if sections.is_empty() {
        return;
    }
    let active = target.and_then(|target| target.closest(SECTION).ok().flatten());
    let current = active.and_then(|active| sections.iter().position(|section| **section == active));
    let count = sections.len();
    let next = match (current, event.shift_key()) {
        (None, false) => 0,
        (None, true) => count - 1,
        (Some(index), false) => (index + 1) % count,
        (Some(index), true) => (index + count - 1) % count,
    };
    event.prevent_default();
    event.stop_propagation();
    let Some(section) = sections.get(next) else { return };
    let options = FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = section.focus_with_options(&options);
    let options = ScrollIntoViewOptions::new();
    options.set_block(ScrollLogicalPosition::Start);
    let is_smooth = untracked(|| accessibility().use_smooth_scrolling());
    options.set_behavior(if is_smooth { ScrollBehavior::Smooth } else { ScrollBehavior::Auto });
    section.scroll_into_view_with_scroll_into_view_options(&options);
}

#[component]
pub fn UnreadChannelsContent() -> Node {
    let scroller = use_scroller();
    let versions = (read_states().version(), user_guild_settings().version());
    let live = use_memo(versions, || Shared::new(get_unread_channels()));
    let (frozen, all) = use_frozen_unread_order(freeze_unread_channels, live, |channel| channel.id);
    let loaded_count = use_state(|| INITIAL_VISIBLE_CHANNELS);
    let loaded = loaded_count.get();
    let visible = use_memo((all.clone(), loaded), || Shared::new(all.iter().take(loaded).cloned().collect()));
    let (previews, _) = use_bulk_channel_previews(visible.clone());
    use_message_list_keyboard_navigation(MessageListKeyboardNavigation { container: Some(scroller), ..Default::default() });
    use_effect((), move || {
        Listener::with(&dom::window(), "keydown", Listen::CAPTURE, move |event: web::KeyboardEvent| {
            go_through_channels(scroller, &event);
        })
    });
    let count = all.len();
    if count == 0 {
        return jsx! {
            <div className={preview_styles::emptyState} data-flx="app.floating.unread-channels-content.div">
                <div className={preview_styles::emptyStateContent} data-flx="app.floating.unread-channels-content.div--2">
                    <SparkleIcon className={preview_styles::emptyStateIcon} data-flx="app.floating.unread-channels-content.sparkle-icon" />
                    <div className={preview_styles::emptyStateTextContainer} data-flx="app.floating.unread-channels-content.div--3">
                        <h3 className={preview_styles::emptyStateTitle} data-flx="app.floating.unread-channels-content.h3">
                            {tr!("No unread messages")}
                        </h3>
                        <p className={preview_styles::emptyStateDescription} data-flx="app.floating.unread-channels-content.p">
                            {tr!("You're all caught up.")}
                        </p>
                    </div>
                </div>
            </div>
        };
    }
    let copied: Vec<Rc<Message>> =
        visible.iter().filter_map(|channel| previews.get(&channel.id)).flat_map(|data| data.messages.iter().cloned()).collect();
    let mut groups: IndexMap<Option<Id>, Vec<Rc<Channel>>> = IndexMap::new();
    for channel in visible.iter() {
        if !previews.get(&channel.id).is_some_and(|data| data.messages.is_empty()) {
            groups.entry(channel.guild_id).or_default().push(channel.clone());
        }
    }
    let row_count: usize = groups.values().map(Vec::len).sum();
    let mut rows: Vec<Node> = Vec::with_capacity(row_count);
    for (guild_id, channels) in &groups {
        let label = group_label(*guild_id);
        for (index, channel) in channels.iter().enumerate() {
            let (mention_count, unread_count) = frozen.counts.get(&channel.id).copied().unwrap_or_default();
            let ends_group = index + 1 == channels.len();
            rows.push(jsx! {
                <div key={channel.id} className={cx![styles::row, (ends_group, styles::rowGroupEnd)]} role="listitem"
                    aria-posinset={rows.len() + 1} aria-setsize={row_count} data-flx="app.floating.unread-channels-content.row">
                    <section className={styles::guildGroup} aria-label={label.clone()}
                        data-flx="app.floating.unread-channels-content.guild-group">
                        <UnreadChannelCard channel={channel} headingId={format!("inbox-unread-channel-{}", channel.id)}
                            previewData={previews.get(&channel.id).cloned()} mentionCount={mention_count} unreadCount={unread_count} />
                    </section>
                </div>
            });
        }
    }
    let on_scroll = move |event: AnyEvent| {
        if loaded < count && is_near_end(&event) {
            loaded_count.update(|loaded| {
                if *loaded < count {
                    *loaded = (*loaded + LOAD_MORE_CHUNK).min(count);
                }
            });
        }
    };
    let list = jsx! {
        <Scroller key="unread-channels-scroller" className={styles::scroller} handle={scroller} onScroll={on_scroll}
            onCopy={message_selection_copy_of(&copied)} data-message-selection-root="true"
            data-flx="app.floating.unread-channels-content.scroller">
            <div className={styles::list} role="list" data-flx="app.floating.unread-channels-content.list">{rows}</div>
        </Scroller>
    };
    NEAR_VIEWPORT_SURFACE.provide(Some(Callback::new(move |()| scroller.viewport().map(Into::into))), list)
}
