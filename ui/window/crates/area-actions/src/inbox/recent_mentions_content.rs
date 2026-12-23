// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/popouts/RecentMentionsContent.tsx

use super::{is_near_end, jump_to_message, InboxMessageHeader};
use base::{tr, Id};
use css::{InboxMessageHeader as header_styles, MessagePreview as preview_styles, RecentMentionsContent as styles};
use icons::{CheckIcon, DotsThreeIcon, FlagCheckeredIcon, SparkleIcon, Weight, XIcon};
use indexmap::IndexMap;
use shared::messaging::use_message_list_keyboard_navigation::{
    use_message_list_keyboard_navigation, MessageListKeyboardNavigation,
};
use shared::messaging::use_message_selection_copy::message_selection_copy_of;
use shared::messaging::use_near_viewport::NEAR_VIEWPORT_SURFACE;
use state::app::i18n_display_constants::{EVERYONE_MENTION, RECENT_MENTIONS_RETENTION_DAYS, ROLE_MENTION};
use state::messaging::message_commands::ensure_members_for_messages;
use state::notification::mention_feed_filters::MentionFilters;
use state::notification::recent_mention_commands;
use state::slots::{self, MessagePreview, PreviewPlace};
use state::{channels, guilds, mention_feed, Channel, Message};
use std::rc::Rc;
use ui::action_menu::{use_context_menu_trigger, CheckboxItem, MenuGroup, MenuItem};
use ui::commands::context_menu_commands;
use ui::components::spinner::Spinner;
use ui::state::context_menu::context_menu;
use ui::{FocusRing, Trans};
use ui_base::scroller::{use_scroller, Scroller};
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

fn fetch() {
    view::spawn(async {
        let _ = recent_mention_commands::fetch().await;
    });
}

fn change_filters(change: impl FnOnce(&mut MentionFilters)) {
    let mut filters = untracked(|| mention_feed().get_filters());
    change(&mut filters);
    recent_mention_commands::update_filters(filters);
    fetch();
}

fn mark_loaded_as_read() {
    view::spawn(async {
        let _ = recent_mention_commands::mark_loaded_as_read().await;
    });
}

#[component]
fn FilterMenuContent() -> Node {
    let filters = mention_feed().get_filters();
    let has_none = mention_feed().get_accessible_mentions().is_empty();
    let include = |kind: &str| tr!("Include {mention_type} mentions", mention_type = kind);
    let check = jsx! {
        <CheckIcon weight={Weight::Bold} className={styles::iconMedium}
            data-flx="messaging.recent-mentions-content.filter-menu-content.check-icon" />
    };
    jsx! {
        <>
            <MenuGroup data-flx="messaging.recent-mentions-content.filter-menu-content.menu-group">
                <MenuItem disabled={has_none} icon={check} onClick={mark_loaded_as_read}
                    data-flx="messaging.recent-mentions-content.filter-menu-content.menu-item.mark-loaded-read">
                    {tr!("Mark as read")}
                </MenuItem>
            </MenuGroup>
            <MenuGroup data-flx="messaging.recent-mentions-content.filter-menu-content.menu-group--2">
                <CheckboxItem checked={filters.include_everyone}
                    onCheckedChange={|checked| change_filters(|filters| filters.include_everyone = checked)}
                    data-flx="messaging.recent-mentions-content.filter-menu-content.checkbox-item">
                    {include(EVERYONE_MENTION)}
                </CheckboxItem>
                <CheckboxItem checked={filters.include_roles}
                    onCheckedChange={|checked| change_filters(|filters| filters.include_roles = checked)}
                    data-flx="messaging.recent-mentions-content.filter-menu-content.checkbox-item--2">
                    {include(ROLE_MENTION)}
                </CheckboxItem>
                <CheckboxItem checked={filters.include_guilds}
                    onCheckedChange={|checked| change_filters(|filters| filters.include_guilds = checked)}
                    data-flx="messaging.recent-mentions-content.filter-menu-content.checkbox-item--3">
                    <Trans>{tr!("Include all community mentions")}</Trans>
                </CheckboxItem>
            </MenuGroup>
        </>
    }
}

/// Below the tabs. The source hands it up with `onHeaderActionsChange`.
#[component]
pub fn RecentMentionsFilterButton() -> Node {
    let button = use_ref(|| None::<HtmlElement>);
    let trigger = use_context_menu_trigger();
    let is_menu_here = move || {
        let target = untracked(|| context_menu().current()).and_then(|menu| menu.target);
        target.is_some() && target == button.get()
    };
    let on_pointer_down = move |event: PointerEvent| {
        if is_menu_here() {
            event.stop_propagation();
            event.prevent_default();
            context_menu_commands::close();
        }
    };
    let on_click = move |event: MouseEvent| {
        if !is_menu_here() {
            let tracked = trigger.with_tracking(Default::default());
            context_menu_commands::open_from_event(&event, || jsx! { <FilterMenuContent /> }, tracked);
        }
    };
    jsx! {
        <FocusRing offset={-2} data-flx="messaging.recent-mentions-content.focus-ring">
            <button ref={button} type="button" onPointerDownCapture={on_pointer_down} onClick={on_click}
                className={cx![styles::filterButton, (trigger.is_open(), styles::filterButtonActive)]}
                aria-label={tr!("Filter mentions")} data-flx="messaging.recent-mentions-content.filter-button.filter-click">
                <DotsThreeIcon weight={Weight::Bold} className={styles::iconMedium}
                    data-flx="messaging.recent-mentions-content.icon-medium" />
            </button>
        </FocusRing>
    }
}

fn remove_mention(message_id: Id) {
    view::spawn(async move {
        let _ = recent_mention_commands::remove(message_id).await;
    });
}

#[component]
fn MentionMessageCard(message: Rc<Message>, channel: Rc<Channel>) -> Node {
    let (channel_id, message_id) = (message.channel_id, message.id);
    let jump = Callback::new(move |()| jump_to_message(channel_id, message_id));
    let remove = jsx! {
        <Tooltip text={tr!("Remove mention")} position={TooltipPosition::Top} data-flx="messaging.recent-mentions-content.tooltip">
            <FocusRing offset={-2} data-flx="messaging.recent-mentions-content.focus-ring--2">
                <button type="button" className={header_styles::headerIconButton} onClick={move || remove_mention(message_id)}
                    aria-label={tr!("Remove mention")} data-flx="messaging.recent-mentions-content.button.remove">
                    <XIcon weight={Weight::Bold} className={header_styles::headerIcon}
                        data-flx="messaging.recent-mentions-content.x-icon" />
                </button>
            </FocusRing>
        </Tooltip>
    };
    jsx! {
        <div className={styles::messageCard} data-flx="messaging.recent-mentions-content.message-card">
            <InboxMessageHeader channel={&channel} onClick={jump.clone()} rightActions={remove} />
            <div className={preview_styles::previewCard} data-message-id={message_id.to_string()} data-is-group-start="true"
                data-flx="messaging.recent-mentions-content.div--5">
                {slots::MESSAGE_PREVIEW.call(MessagePreview { message, channel, place: PreviewPlace::Inbox(Some(jump.clone())) })}
                <div className={preview_styles::actionButtons} data-flx="messaging.recent-mentions-content.div--6">
                    <FocusRing offset={-2} data-flx="messaging.recent-mentions-content.focus-ring--3">
                        <button type="button" className={preview_styles::actionButton} onClick={move || jump.run()}
                            data-flx="messaging.recent-mentions-content.button.jump-to-message">
                            <Trans>{tr!("Jump")}</Trans>
                        </button>
                    </FocusRing>
                </div>
            </div>
        </div>
    }
}

/// By community, `None` for direct messages; in the order in which each comes first.
pub(crate) fn group_label(guild_id: Option<Id>) -> Str {
    match guild_id {
        Some(id) => guilds().get_guild(id).map_or_else(|| tr!("Unknown community"), |guild| guild.name.clone()),
        None => tr!("Direct messages"),
    }
}

type MentionGroups = IndexMap<Option<Id>, Vec<(Rc<Message>, Rc<Channel>)>>;

#[component]
pub fn RecentMentionsContent() -> Node {
    let feed = mention_feed();
    let (fetched, has_more, is_loading_more) = (feed.fetched(), feed.get_has_more(), feed.get_is_loading_more());
    let scroller = use_scroller();
    let mentions = feed.get_accessible_mentions();
    use_effect(fetched, move || {
        if !fetched {
            fetch();
        }
    });
    let ids: Vec<Id> = mentions.iter().map(|message| message.id).collect();
    use_effect(ids, with!((mentions) move || {
        if !mentions.is_empty() {
            view::spawn(async move { ensure_members_for_messages(&mentions).await });
        }
    }));
    use_message_list_keyboard_navigation(MessageListKeyboardNavigation { container: Some(scroller), ..Default::default() });
    let on_scroll = move |event: AnyEvent| {
        if has_more && !is_loading_more && is_near_end(&event) {
            view::spawn(async {
                let _ = recent_mention_commands::load_more().await;
            });
        }
    };
    if !fetched {
        return jsx! {
            <div className={preview_styles::emptyState} data-flx="messaging.recent-mentions-content.div"><Spinner /></div>
        };
    }
    if mentions.is_empty() {
        let days = RECENT_MENTIONS_RETENTION_DAYS;
        return jsx! {
            <div className={preview_styles::emptyState} data-flx="messaging.recent-mentions-content.div--2">
                <div className={preview_styles::emptyStateContent} data-flx="messaging.recent-mentions-content.div--3">
                    <SparkleIcon className={preview_styles::emptyStateIcon} data-flx="messaging.recent-mentions-content.sparkle-icon" />
                    <div className={preview_styles::emptyStateTextContainer} data-flx="messaging.recent-mentions-content.div--4">
                        <h3 className={preview_styles::emptyStateTitle} data-flx="messaging.recent-mentions-content.h3">
                            <Trans>{tr!("No mentions yet")}</Trans>
                        </h3>
                        <p className={preview_styles::emptyStateDescription} data-flx="messaging.recent-mentions-content.p">
                            {tr!("Mentions of you show up here for {retention_days} days.", retention_days = days)}
                        </p>
                    </div>
                </div>
            </div>
        };
    }
    let mut groups = MentionGroups::new();
    for message in &mentions {
        if let Some(channel) = channels().get_channel(message.channel_id) {
            groups.entry(channel.guild_id).or_default().push((message.clone(), channel));
        }
    }
    let section = |(guild_id, mentions): (&Option<Id>, &Vec<(Rc<Message>, Rc<Channel>)>)| jsx! {
        <section key={guild_id.map_or_else(|| "__dm__".to_owned(), |id| id.to_string())} className={styles::guildGroup}
            aria-label={group_label(*guild_id)} data-flx="messaging.recent-mentions-content.guild-group">
            {mentions.iter().map(|(message, channel)| jsx! {
                <MentionMessageCard key={message.id} message={message} channel={channel} />
            }).collect::<Vec<_>>()}
        </section>
    };
    let list = jsx! {
        <Scroller key="recent-mentions-scroller" className={styles::scroller} onScroll={on_scroll} handle={scroller}
            onCopy={message_selection_copy_of(&mentions)} data-message-selection-root="true"
            data-flx="messaging.recent-mentions-content.scroller">
            {groups.iter().map(section).collect::<Vec<_>>()}
            {is_loading_more.then(|| jsx! {
                <div className={preview_styles::loadingState} data-flx="messaging.recent-mentions-content.div--7"><Spinner /></div>
            })}
            {(!has_more && !is_loading_more).then(|| jsx! {
                <div className={preview_styles::endState} data-flx="messaging.recent-mentions-content.div--8">
                    <div className={preview_styles::endStateContent} data-flx="messaging.recent-mentions-content.div--9">
                        <FlagCheckeredIcon className={preview_styles::endStateIcon}
                            data-flx="messaging.recent-mentions-content.flag-checkered-icon" />
                        <div className={preview_styles::endStateTextContainer} data-flx="messaging.recent-mentions-content.div--10">
                            <h3 className={preview_styles::endStateTitle} data-flx="messaging.recent-mentions-content.h3--2">
                                <Trans>{tr!("You're at the end")}</Trans>
                            </h3>
                            <p className={preview_styles::endStateDescription} data-flx="messaging.recent-mentions-content.p--2">
                                <Trans>{tr!("You've seen all your recent mentions. More will appear here soon.")}</Trans>
                            </p>
                        </div>
                    </div>
                </div>
            })}
        </Scroller>
    };
    NEAR_VIEWPORT_SURFACE.provide(Some(Callback::new(move |()| scroller.viewport().map(Into::into))), list)
}
