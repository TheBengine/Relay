// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/FavoritesChannelListContent.tsx

use super::favorites_category_row::FavoriteCategoryRow;
use super::favorites_channel_row::FavoriteChannelRow;
use super::favorites_drag::{FavoriteDragItem, FAVORITES_CATEGORY, FAVORITES_CHANNEL};
use super::favorites_menus::FavoritesChannelListContextMenu;
use crate::layout::guild_sidebar_skeleton::GuildChannelListSkeleton;
use base::{tr, Id};
use css::{ChannelListContent as styles, FavoritesChannelListContent as own};
use state::messaging::favorites::{favorites, FavoriteCategory, FavoriteChannel};
use state::{channels, guilds, user_guild_settings, Channel, Guild};
use std::rc::Rc;
use ui::commands::context_menu_commands;
use ui_base::dnd::{use_drag_auto_scroll, use_drag_layer, use_drop, DragAutoScrollAxis, DropSpec};
use ui_base::scroller::{use_scroller, Scroller};
use view::prelude::*;

struct FavoriteChannelGroup {
    category: Option<FavoriteCategory>,
    channels: Vec<(FavoriteChannel, Rc<Channel>, Option<Rc<Guild>>)>,
}

/// Those in no category first, then the categories in their order.
fn channel_groups() -> Vec<FavoriteChannelGroup> {
    let hides_muted = favorites().hide_muted_channels();
    let mut groups = vec![FavoriteChannelGroup { category: None, channels: Vec::new() }];
    groups.extend(favorites().sorted_categories().into_iter().map(|one| FavoriteChannelGroup { category: Some(one), channels: Vec::new() }));
    for favorite in favorites().sorted_channels() {
        let Some(channel) = channels().get_channel(favorite.channel_id) else { continue };
        let is_muted = || user_guild_settings().is_category_or_channel_muted(channel.guild_id, channel.id);
        if hides_muted && channel.guild_id.is_some() && is_muted() {
            continue;
        }
        let guild = Some(favorite.guild_id).filter(|id| *id != Id::ME).and_then(|id| guilds().get_guild(id));
        let is_its = |group: &&mut FavoriteChannelGroup| group.category.as_ref().map(|one| &one.id) == favorite.parent_id.as_ref();
        if let Some(group) = groups.iter_mut().find(is_its) {
            group.channels.push((favorite, channel, guild));
        }
    }
    groups
}

/// A channel dropped here, but on no other row, leaves its category.
#[component]
fn UncategorizedGroup(children: Node) -> Node {
    let (is_over, connect) = use_drop((), || {
        DropSpec::<FavoriteDragItem>::new([FAVORITES_CHANNEL])
            .drop(|item, monitor| match &*item {
                FavoriteDragItem::Channel { id, parent: Some(_) } if !monitor.did_drop() => {
                    let behind_all = favorites().get_channels_in_category(None).len();
                    favorites().move_channel(*id, None, behind_all);
                }
                _ => {}
            })
            .collect(|monitor| monitor.is_over_shallow())
    });
    jsx! {
        <div ref={connect} className={cx![own::uncategorizedGroup, (is_over, own::favoriteItemOver)]}
            data-flx="app.favorites-channel-list-content.uncategorized-group.div">{children}</div>
    }
}

fn group_node(group: FavoriteChannelGroup) -> Node {
    let key = group.category.as_ref().map_or("uncategorized".into(), |category| category.id.clone());
    let is_collapsed = group.category.as_ref().is_some_and(|category| favorites().is_category_collapsed(&category.id));
    let shown = if is_collapsed { Vec::new() } else { group.channels };
    let rows: Vec<_> = shown
        .into_iter()
        .map(|(favorite, channel, guild)| jsx! { <FavoriteChannelRow key={channel.id} favorite={favorite} channel={channel.clone()} guild={guild} /> })
        .collect();
    let content = match group.category {
        Some(category) => jsx! { <><FavoriteCategoryRow category={category} isCollapsed={is_collapsed} />{rows}</> },
        None => jsx! { <UncategorizedGroup>{rows}</UncategorizedGroup> },
    };
    jsx! { <div key={key} className={styles::channelGroup} data-flx="app.favorites-channel-list-content.channel-group">{content}</div> }
}

#[component]
pub fn FavoritesChannelListContent() -> Node {
    let is_dragging = use_drag_layer(|monitor| {
        monitor.is_dragging() && monitor.get_item_type().is_some_and(|kind| kind == FAVORITES_CHANNEL || kind == FAVORITES_CATEGORY)
    });
    let scroller = use_scroller();
    let get_scroll_element = use_callback((), move |()| scroller.viewport());
    use_drag_auto_scroll(is_dragging, DragAutoScrollAxis::Vertical, get_scroll_element);
    let open_menu = |event: MouseEvent| {
        let menu = |on_close: Callback| jsx! { <FavoritesChannelListContextMenu onClose={on_close} /> };
        context_menu_commands::open_from_event(&event, menu, Default::default());
    };
    let groups = channel_groups();
    if groups.len() == 1 && groups.iter().all(|group| group.channels.is_empty()) {
        return jsx! {
            <Scroller handle={scroller} className={styles::channelListScroller} key="favorites-channel-list-empty-scroller"
                data-flx="app.favorites-channel-list-content.channel-list-scroller">
                <div onContextMenu={open_menu} role="region" aria-label={tr!("Empty favourites")}
                    data-flx="app.favorites-channel-list-content.region.context-menu">
                    <GuildChannelListSkeleton />
                    <div className={styles::bottomSpacer} data-flx="app.favorites-channel-list-content.bottom-spacer.empty" />
                </div>
            </Scroller>
        };
    }
    jsx! {
        <Scroller handle={scroller} className={styles::channelListScroller} key="favorites-channel-list-scroller"
            data-flx="app.favorites-channel-list-content.channel-list-scroller--2">
            <div className={own::navigationContainer} onContextMenu={open_menu} role="navigation"
                data-flx="app.favorites-channel-list-content.navigation.context-menu">
                <div className={own::channelGroupsContainer} data-flx="app.favorites-channel-list-content.div">
                    {groups.into_iter().map(group_node).collect::<Vec<_>>()}
                </div>
                <div className={styles::bottomSpacer} data-flx="app.favorites-channel-list-content.bottom-spacer" />
            </div>
        </Scroller>
    }
}
