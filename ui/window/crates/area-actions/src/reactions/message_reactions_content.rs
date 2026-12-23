// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/shared/MessageReactionsContent.tsx

use super::reaction_utils::{get_emoji_name, get_emoji_name_with_colons, get_reaction_key, use_emoji_url};
use base::wire::{Reaction, ReactionEmoji};
use base::{tr, Id, Str};
use css::MessageReactions as reaction_styles;
use css::MessageReactionsContent as styles;
use icons::{Weight, XIcon};
use shared::avatars::Avatar;
use shared::use_hover::use_hover;
use state::user::nickname_utils::{format_user_tag_for_streamer_mode, get_nickname};
use state::User;
use std::rc::Rc;
use ui::components::spinner::{Spinner, SpinnerSize};
use ui_base::focus_ring::FocusRing;
use ui_base::scroller::Scroller;
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

#[derive(Clone, PartialEq)]
pub struct CountFilterItem {
    pub key: Str,
    pub count: u32,
    pub aria_label: Str,
    pub label: Str,
    /// Without one it has no tooltip.
    pub tooltip: Option<Str>,
    pub emoji: Option<ReactionEmoji>,
}

/// `Row` has the name of the thing beside its count.
#[derive(Clone, Copy, PartialEq)]
pub enum FilterAppearance {
    Pill,
    Row,
}

#[component]
fn CountFilterButton(
    item: CountFilterItem,
    appearance: FilterAppearance,
    is_selected: bool,
    on_select: Callback,
    on_context_menu: Option<Callback<MouseEvent>>,
) -> Node {
    let (hover_ref, is_hovering) = use_hover();
    let is_animated = item.emoji.as_ref().is_some_and(|emoji| emoji.animated.value() == Some(&true));
    let icon = item.emoji.map(|emoji| jsx! { <ReactionEmojiIcon emoji={emoji} isHovering={is_hovering} /> });
    let (class, shown) = match appearance {
        FilterAppearance::Pill => (
            cx![
                reaction_styles::reactionButton,
                styles::filterButton,
                if is_selected { styles::filterButtonSelected } else { styles::filterButtonIdle }
            ],
            jsx! {
                <div className={reaction_styles::reactionInner} data-flx="app.message-reactions-content.count-filter-button.div">
                    {icon}
                    <div className={reaction_styles::countWrapper} data-flx="app.message-reactions-content.count-filter-button.div--2">{item.count}</div>
                </div>
            },
        ),
        FilterAppearance::Row => (
            cx![styles::rowFilterButton, (is_selected, styles::rowFilterButtonSelected)],
            jsx! {
                <>
                    {icon}
                    <span className={styles::rowFilterLabel} data-flx="app.message-reactions-content.count-filter-button.label">{item.label}</span>
                    <span className={styles::rowFilterCount} data-flx="app.message-reactions-content.count-filter-button.count">{item.count}</span>
                </>
            },
        ),
    };
    let button = jsx! {
        <FocusRing offset={-2} data-flx="app.message-reactions-content.count-filter-button.focus-ring">
            <button type="button" aria-label={item.aria_label} aria-pressed={is_selected} onClick={on_select} onContextMenu={on_context_menu}
                ref={is_animated.then_some(hover_ref)} className={class}
                data-flx="app.message-reactions-content.count-filter-button.filter-button.select">{shown}</button>
        </FocusRing>
    };
    match item.tooltip {
        Some(text) => jsx! {
            <Tooltip text={text} position={TooltipPosition::Left} data-flx="app.message-reactions-content.count-filter-button.tooltip">{button}</Tooltip>
        },
        None => button,
    }
}

#[component]
pub fn CountFilterList(
    items: Vec<CountFilterItem>,
    selected_key: Option<Str>,
    on_select: Callback<Str>,
    #[default(FilterAppearance::Pill)] appearance: FilterAppearance,
    on_item_context_menu: Option<Callback<(Str, MouseEvent)>>,
) -> Node {
    if items.is_empty() {
        return Node::Empty;
    }
    let is_row = appearance == FilterAppearance::Row;
    let shown: Vec<Node> = items
        .into_iter()
        .map(|item| {
            let key = item.key.clone();
            let menu = on_item_context_menu.clone().map(|menu| {
                Callback::new(with!((key) move |event: MouseEvent| menu.call((key.clone(), event))))
            });
            let select = Callback::new(with!((on_select, key) move |()| on_select.call(key.clone())));
            let is_selected = selected_key.as_ref() == Some(&key);
            jsx! {
                <div key={key} className={cx![styles::filterItem, styles::filterItemVertical, (is_row, styles::filterItemRow)]}
                    data-flx="app.message-reactions-content.count-filter-list.div--2">
                    <CountFilterButton item={item} appearance={appearance} isSelected={is_selected} onSelect={select} onContextMenu={menu} />
                </div>
            }
        })
        .collect();
    jsx! {
        <Scroller key="message-reactions-filter-scroller" className={styles::filtersScroller}
            data-flx="app.message-reactions-content.count-filter-list.filters-scroller">
            <div className={cx![styles::filtersList, styles::filtersListVertical, (is_row, styles::filtersListRows)]}
                data-flx="app.message-reactions-content.count-filter-list.div">{shown}</div>
        </Scroller>
    }
}

#[component]
fn ReactionEmojiIcon(emoji: ReactionEmoji, is_hovering: bool) -> Node {
    let Some(url) = use_emoji_url(&emoji, is_hovering) else { return Node::Empty };
    jsx! {
        <img className={cx!["emoji", reaction_styles::emoji]} src={url} alt={get_emoji_name(&emoji)} loading="eager" aria-hidden={true}
            draggable={false} data-flx="app.message-reactions-content.reaction-emoji-icon.emoji" />
    }
}

#[component]
pub fn MessageReactionsFilters(
    message_id: Id,
    reactions: Rc<[Reaction]>,
    selected_reaction: Reaction,
    on_select_reaction: Callback<Reaction>,
    on_reaction_context_menu: Callback<(Reaction, MouseEvent)>,
) -> Node {
    let items = reactions
        .iter()
        .map(|reaction| CountFilterItem {
            key: get_reaction_key(message_id, &reaction.emoji),
            count: reaction.count,
            aria_label: tr!(
                "{emojiName}, {reactionCountText}",
                emojiName = get_emoji_name(&reaction.emoji),
                reactionCountText = tr!("{count, plural, one {# reaction} other {# reactions}}", count = reaction.count)
            ),
            label: Str::EMPTY,
            tooltip: Some(get_emoji_name_with_colons(&reaction.emoji)),
            emoji: Some(reaction.emoji.clone()),
        })
        .collect::<Vec<_>>();
    let find = move |key: &Str| reactions.iter().find(|reaction| get_reaction_key(message_id, &reaction.emoji) == *key).cloned();
    let select = with!((find) move |key: Str| {
        if let Some(reaction) = find(&key) {
            on_select_reaction.call(reaction);
        }
    });
    let menu = Callback::new(move |(key, event): (Str, MouseEvent)| {
        if let Some(reaction) = find(&key) {
            on_reaction_context_menu.call((reaction, event));
        }
    });
    jsx! {
        <CountFilterList items={items} selectedKey={get_reaction_key(message_id, &selected_reaction.emoji)} onSelect={select} onItemContextMenu={menu} />
    }
}

#[component]
fn ReactorListItem(
    channel_id: Id,
    reactor: Rc<User>,
    guild_id: Option<Id>,
    is_first: bool,
    /// Only where this reaction may be taken away.
    on_remove: Option<Callback>,
) -> Node {
    let display_name = get_nickname(&reactor, guild_id, Some(channel_id));
    let remove_label = tr!("Remove reaction from {displayName}", displayName = display_name.clone());
    jsx! {
        <div className={cx![styles::reactorItem, (!is_first, styles::reactorItemBorder)]} data-user-id={reactor.id.to_string()}
            data-channel-id={channel_id.to_string()} data-flx="app.message-reactions-content.reactor-list-item.div">
            <Avatar user={reactor.clone()} size={24} guildId={guild_id} data-flx="app.message-reactions-content.reactor-list-item.avatar" />
            <div className={styles::reactorInfo} data-flx="app.message-reactions-content.reactor-list-item.reactor-info">
                <span className={styles::reactorName} data-flx="app.message-reactions-content.reactor-list-item.reactor-name">{display_name}</span>
                <span className={styles::reactorTag} data-flx="app.message-reactions-content.reactor-list-item.reactor-tag">
                    {format_user_tag_for_streamer_mode(&reactor)}
                </span>
            </div>
            {on_remove.map(|remove| jsx! {
                <FocusRing offset={-2} data-flx="app.message-reactions-content.reactor-list-item.focus-ring">
                    <button type="button" onClick={remove} className={styles::removeReactionButton} aria-label={remove_label}
                        data-flx="app.message-reactions-content.reactor-list-item.remove-reaction-button">
                        <XIcon weight={Weight::Bold} className={styles::removeReactionIcon}
                            data-flx="app.message-reactions-content.reactor-list-item.remove-reaction-icon" />
                    </button>
                </FocusRing>
            })}
        </div>
    }
}

/// People behind one item; asks for more near the end.
#[component]
pub fn MessageReactionsReactorsList(
    channel_id: Id,
    reactors: Rc<[Rc<User>]>,
    is_loading: bool,
    has_more: bool,
    on_load_more: Callback,
    can_manage_messages: bool,
    current_user_id: Option<Id>,
    guild_id: Option<Id>,
    scroller_key: Str,
    loading_label: Str,
    empty_label: Option<Str>,
    on_remove_reactor: Option<Callback<Rc<User>>>,
) -> Node {
    let scrolled = move |event: AnyEvent| {
        let Some(target) = event.current_target().dyn_into::<web::Element>().ok().filter(|_| has_more && !is_loading) else { return };
        let bottom = target.scroll_top() + target.client_height();
        if f64::from(bottom) / f64::from(target.scroll_height()) > 0.8 {
            on_load_more.call(());
        }
    };
    let is_empty = reactors.is_empty();
    let shown: Vec<Node> = reactors
        .iter()
        .enumerate()
        .map(|(index, reactor)| {
            let reactor = reactor.clone();
            let may_remove = can_manage_messages || current_user_id == Some(reactor.id);
            let remove = on_remove_reactor.clone().filter(|_| may_remove).map(|remove| {
                Callback::new(with!((reactor) move |()| remove.call(reactor.clone())))
            });
            jsx! {
                <ReactorListItem key={reactor.id.to_string()} channelId={channel_id} reactor={reactor.clone()} guildId={guild_id}
                    isFirst={index == 0} onRemove={remove} />
            }
        })
        .collect();
    jsx! {
        <div className={styles::reactionListPanel} data-flx="app.message-reactions-content.message-reactions-reactors-list.reaction-list-panel">
            <Scroller className={styles::reactorScroller} key={scroller_key} onScroll={scrolled}
                data-flx="app.message-reactions-content.message-reactions-reactors-list.reactor-scroller">
                {shown}
                {(is_loading && is_empty).then(|| jsx! {
                    <div className={styles::loadingContainer} data-flx="app.message-reactions-content.message-reactions-reactors-list.loading-container">
                        <Spinner />
                        <span className={styles::srOnly} data-flx="app.message-reactions-content.message-reactions-reactors-list.span">{loading_label}</span>
                    </div>
                })}
                {(is_loading && !is_empty).then(|| jsx! {
                    <div className={styles::loadingContainer} data-flx="app.message-reactions-content.message-reactions-reactors-list.loading-container--2">
                        <Spinner size={SpinnerSize::Small} />
                    </div>
                })}
                {empty_label.filter(|_| !is_loading && is_empty).map(|label| jsx! {
                    <div className={styles::emptyState} data-flx="app.message-reactions-content.message-reactions-reactors-list.empty-state">
                        <span className={styles::emptyStateText} data-flx="app.message-reactions-content.message-reactions-reactors-list.empty-state-text">{label}</span>
                    </div>
                })}
            </Scroller>
        </div>
    }
}
