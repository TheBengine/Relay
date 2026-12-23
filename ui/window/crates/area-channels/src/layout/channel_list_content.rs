// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/ChannelListContent.tsx, without stages (docs/STATUS.md)

use super::channel_groups::{resolve_group, ChannelListView, ResolvedChannelGroup};
use super::channel_item::ChannelItem;
use super::channel_item_content::ChannelItemContent;
use super::channel_move_operation::create_channel_move_operation;
use super::drop_indicator::NullSpaceDropIndicator;
use super::generic_channel_item::GenericChannelItem;
use super::guild_navbar::GuildDetachedBanner;
use crate::awaiting;
use crate::menus::channel_list_context_menu::ChannelListContextMenu;
use base::constants::limit_constants::MAX_CHANNELS_PER_CATEGORY;
use base::constants::api_error_codes::api_error_codes;
use base::{tr, Id, Permissions};
use css::{ChannelItem as item_styles, ChannelListContent as styles};
use host::log::Logger;
use icons::{Icon, IconRef, ShieldIcon, UsersIcon};
use shared::dnd_types::{DragItem, DragItemType, DropResult};
use shared::use_guild_banner_presentation::GuildBannerPresentation;
use state::channel::channel_organization::organize_channels;
use state::guild::guild_commands;
use state::guild::self_assignable_roles::should_show_self_assignable_roles_entry;
use state::input::keyboard_utils::is_keyboard_activation_key;
use state::navigation::routes;
use state::slots::{self, ErrorDialog, SidebarThreads, VoiceChannel};
use state::user::user_guild_settings_commands::toggle_channel_collapsed;
use state::{channels, permission, read_states, thread_guilds, user_guild_settings, Channel, Guild};
use ui::commands::context_menu_commands;
use ui::unread_indicators::ScrollIndicatorOverlay;
use ui_base::dnd::{use_drag_auto_scroll, use_drag_layer, use_stale_drag_recovery, DragAutoScrollAxis};
use ui_base::hooks::{use_roving_focus_list, RovingFocus};
use ui_base::motion::MotionValue;
use ui_base::scroller::{use_scroller, Scroller};
use ui_base::state::{dimension, keyboard_mode};
use ui_base::theme::rem_from_px;
use std::rc::Rc;
use view::prelude::*;

const LOG: Logger = Logger::new("ChannelListContent");

/// Who may do any of this sees "Members" above the channels.
const MEMBERS_PAGE_PERMISSIONS: [Permissions; 6] = [
    Permissions::MANAGE_GUILD,
    Permissions::MANAGE_ROLES,
    Permissions::MANAGE_NICKNAMES,
    Permissions::BAN_MEMBERS,
    Permissions::MODERATE_MEMBERS,
    Permissions::KICK_MEMBERS,
];

/// "Members" and "Roles", above the channels.
#[component]
fn GuildPageRow(icon: IconRef, name: Str, selected_label: Str, selected: bool, on_activate: Callback) -> Node {
    let key_down = with!((on_activate) move |event: KeyboardEvent| {
        if is_keyboard_activation_key(&event.key()) {
            event.prevent_default();
            on_activate.run();
        }
    });
    let focus = Attrs::new()
        .set("aria-label", if selected { selected_label } else { name.clone() })
        .set("aria-current", selected.then_some("page"));
    let shown = if selected { item_styles::channelItemIconSelected } else { item_styles::channelItemIconUnselected };
    jsx! {
        <div className={styles::membersSection} data-flx="app.channel-list-content.guild-page-row.members-section">
            <GenericChannelItem containerClassName={item_styles::container}
                className={cx![
                    item_styles::channelItem,
                    item_styles::channelItemRegular,
                    if selected { item_styles::channelItemSelected } else { item_styles::channelItemHoverable },
                ]}
                isSelected={selected} focus={focus} onClick={on_activate} onKeyDown={key_down}>
                <ChannelItemContent name={name}
                    icon={jsx! {
                        <Icon icon={icon} size={rem_from_px(20.0)} weight="fill" className={cx![item_styles::channelItemIcon, shown]}
                            data-flx="app.channel-list-content.guild-page-row.row-icon" />
                    }} />
            </GenericChannelItem>
        </div>
    }
}

/// What the address says is open: a channel, or one of the pages.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct OpenPage {
    channel: Option<Id>,
    members: bool,
    roles: bool,
}
fn open_page(pathname: &str, guild: Id) -> OpenPage {
    let tail = pathname.strip_prefix(&format!("/channels/{guild}/"));
    match tail.and_then(|tail| tail.split('/').next()) {
        Some("members") => OpenPage { members: true, ..OpenPage::default() },
        Some("roles") => OpenPage { roles: true, ..OpenPage::default() },
        Some(segment) => OpenPage { channel: segment.parse().ok(), ..OpenPage::default() },
        None => OpenPage::default(),
    }
}

fn move_channel(guild: Id, item: DragItem, result: DropResult) {
    let Some(operation) = create_channel_move_operation(&channels().get_guild_channels(guild), &item, &result) else { return };
    view::spawn(async move {
        let Err(error) = guild_commands::move_channel(guild, &operation).await else { return };
        if error.has_code(api_error_codes::MAX_CATEGORY_CHANNELS) {
            return slots::ERROR_DIALOG.call(ErrorDialog {
                title: tr!("Category full"),
                message: tr!(
                    "This category already contains the maximum of {maxChannelsPerCategory} channels.",
                    maxChannelsPerCategory = MAX_CHANNELS_PER_CATEGORY
                ),
            });
        }
        LOG.error(format!("the channel was not moved: {error}"));
    });
}

/// The channels of a community, by category, below its header.
#[component]
pub fn ChannelListContent(guild: Rc<Guild>, scroll_y: MotionValue, banner: GuildBannerPresentation) -> Node {
    let guild_id = guild.id;
    let threads_active = thread_guilds().is_active(guild_id);
    let all = channels().get_guild_channels(guild_id);
    let settings = user_guild_settings().get_settings_for_scope(Some(guild_id));
    let is_dragging_anything = use_drag_layer(|monitor| {
        let kinds = [DragItemType::Channel, DragItemType::Category, DragItemType::VoiceParticipant].map(DragItemType::as_str);
        monitor.is_dragging() && monitor.get_item_type().is_some_and(|kind| kinds.contains(&&*kind))
    });
    let active_drag_item = use_state(|| None::<DragItem>);
    use_stale_drag_recovery(is_dragging_anything);
    let scroller = use_scroller();
    let stick_to_bottom = use_ref(|| false);
    let pending_scroll_top = use_ref(|| None::<f64>);
    let persist_frame = use_ref(|| None::<Frame>);
    let navigation_ref = use_roving_focus_list(RovingFocus {
        enabled: keyboard_mode().enabled(),
        restore_focus_on_window_focus: false,
        ..RovingFocus::new("[data-channel-list-focus-item=\"true\"]")
    });
    let connected = awaiting::voice_connection().channel;
    let mine = permission().get_guild_permissions(guild_id).unwrap_or_default();
    let can_view_members = MEMBERS_PAGE_PERMISSIONS.into_iter().any(|one| mine.has(one));
    let can_view_roles = should_show_self_assignable_roles_entry(&guild);
    let open = open_page(&router::use_location().pathname(), guild_id);

    let get_scroll_container = use_callback((), move |()| scroller.viewport());
    use_drag_auto_scroll(is_dragging_anything, DragAutoScrollAxis::Vertical, get_scroll_container.clone());
    let on_drop = use_callback(guild_id, move |(item, result): (DragItem, DropResult)| move_channel(guild_id, item, result));
    let on_drag_state = use_callback((), move |item: Option<DragItem>| active_drag_item.set(item));

    let on_scroll = use_callback((scroll_y.clone(), guild_id), with!((scroll_y) move |_: AnyEvent| {
        let Some(list) = scroller.viewport() else { return };
        let top = f64::from(list.scroll_top());
        stick_to_bottom.set(f64::from(list.scroll_height()) - (top + f64::from(list.offset_height())) <= 8.0);
        scroll_y.set(top);
        pending_scroll_top.set(Some(top));
        if persist_frame.with(Option::is_some) {
            return;
        }
        persist_frame.set(Some(Frame::next(move |_| {
            // Not dropped here: this is its own call.
            view::queue_microtask(move || drop(persist_frame.take()));
            if let Some(top) = pending_scroll_top.get() {
                dimension().update_guild(guild_id, top);
            }
        })));
    }));
    use_effect(guild_id, move || move || {
        if persist_frame.take().is_some() {
            if let Some(top) = pending_scroll_top.get() {
                dimension().update_guild(guild_id, top);
            }
        }
    });
    use_layout_effect((guild_id, scroll_y.clone()), move || {
        if let Some(top) = rx::untracked(|| dimension().guild_scroll_top(guild_id)).filter(|top| *top > 0.0) {
            scroller.scroll_to(top, false);
        }
        scroll_y.set(scroller.viewport().map_or(0.0, |list| f64::from(list.scroll_top())));
    });
    let on_resize = use_callback((), move |_| {
        if stick_to_bottom.get() {
            scroller.jump_to_end_edge(false);
        }
    });
    let open_menu = with!((guild) move |event: MouseEvent| {
        context_menu_commands::open_from_event(&event, with!((guild) move |on_close: Callback| jsx! {
            <ChannelListContextMenu guild={guild.clone()} onClose={on_close} />
        }), Default::default());
    });

    let groups = organize_channels(&all);
    let shows_trailing_drop_zone = !groups.is_empty();
    let view = ChannelListView {
        guild: guild_id,
        selected: open.channel,
        connected,
        hide_muted_channels: settings.hide_muted_channels,
        threads_active,
    };
    let is_collapsed = |category: &Rc<Channel>| settings.channel_overrides.get(&category.id).is_some_and(|own| own.collapsed);
    let resolved: Vec<_> = groups
        .iter()
        .filter_map(|group| resolve_group(group, group.category.as_ref().is_some_and(is_collapsed), view))
        .collect();
    let rows = Rows {
        guild: guild.clone(),
        view,
        is_dragging_anything,
        active_drag_item: active_drag_item.get(),
        on_drop: on_drop.clone(),
        on_drag_state,
    };
    let dependencies = format!(
        "{} {} {} {}",
        all.len(),
        read_states().version(),
        user_guild_settings().version(),
        ui_base::accessibility::accessibility().show_faded_unread_on_muted_channels(),
    );
    let over_banner = banner.collapsible;
    let shows_pages = can_view_members || can_view_roles;
    jsx! {
        <div className={cx![styles::channelListScrollerWrapper, css::StageLiveCard::scope]}
            data-flx="app.channel-list-content.channel-list-scroller-wrapper">
            <div className={styles::channelListBody} data-flx="app.channel-list-content.channel-list-body">
                <Scroller handle={scroller} className={cx![styles::channelListScroller, (over_banner, styles::channelListScrollerOverBanner)]}
                    onScroll={on_scroll} onResize={on_resize} data-flx="app.channel-list-content.channel-list-scroller">
                    <div className={styles::navigationContainer} onContextMenu={open_menu} role="navigation"
                        aria-label={tr!("{guildName} channels", guildName = guild.name.clone())} ref={navigation_ref}
                        data-flx="app.channel-list-content.navigation-container.context-menu">
                        {over_banner.then(|| jsx! {
                            <div ref={banner.hover_ref.clone()} className={styles::bannerSpacer}
                                style={style! { "height" => px(banner.collapse_distance) }}
                                data-flx="app.channel-list-content.banner-spacer" />
                        })}
                        <GuildDetachedBanner guild={guild.clone()} />
                        <div className={styles::topDropZone} data-flx="app.channel-list-content.top-drop-zone">
                            <NullSpaceDropIndicator isDraggingAnything={is_dragging_anything} onChannelDrop={on_drop.clone()} />
                        </div>
                        {can_view_members.then(|| jsx! {
                            <GuildPageRow icon={UsersIcon::ICON} name={tr!("Members")} selectedLabel={tr!("Members, selected")}
                                selected={open.members} onActivate={move || router::transition_to(&routes::guild_members(guild_id))} />
                        })}
                        {can_view_roles.then(|| jsx! {
                            <GuildPageRow icon={ShieldIcon::ICON} name={tr!("Roles")} selectedLabel={tr!("Roles, selected")}
                                selected={open.roles} onActivate={move || slots::OPEN_ROLES_PAGE.call(guild_id)} />
                        })}
                        {shows_pages.then(|| jsx! {
                            <div className={styles::membersSeparator} data-flx="app.channel-list-content.members-separator" />
                        })}
                        <div className={styles::channelGroupsContainer} data-flx="app.channel-list-content.channel-groups-container">
                            {resolved.iter().map(|group| rows.group(group)).collect::<Vec<_>>()}
                        </div>
                        {shows_trailing_drop_zone.then(|| jsx! {
                            <div className={styles::bottomDropZone} data-flx="app.channel-list-content.bottom-drop-zone">
                                <NullSpaceDropIndicator isDraggingAnything={is_dragging_anything} onChannelDrop={on_drop} bottom />
                            </div>
                        })}
                        <div className={styles::bottomSpacer} data-flx="app.channel-list-content.bottom-spacer" />
                    </div>
                </Scroller>
                <ScrollIndicatorOverlay getScrollContainer={get_scroll_container} scrollContainerIdentity={guild_id.to_string()}
                    dependencies={dependencies} label={tr!("New messages")} />
            </div>
        </div>
    }
}

/// What all rows of the list are given.
struct Rows {
    guild: Rc<Guild>,
    view: ChannelListView,
    is_dragging_anything: bool,
    active_drag_item: Option<DragItem>,
    on_drop: Callback<(DragItem, DropResult)>,
    on_drag_state: Callback<Option<DragItem>>,
}

impl Rows {
    fn row(&self, channel: &Rc<Channel>, is_collapsed: bool, grouped: bool) -> Node {
        let (guild_id, id) = (self.guild.id, channel.id);
        let toggle = channel.is_guild_category().then(|| Callback::new(move |()| toggle_channel_collapsed(Some(guild_id), id)));
        jsx! {
            <ChannelItem key={id} guild={self.guild.clone()} channel={channel.clone()} isCollapsed={is_collapsed} onToggle={toggle}
                isDraggingAnything={self.is_dragging_anything} activeDragItem={self.active_drag_item}
                onChannelDrop={self.on_drop.clone()} onDragStateChange={self.on_drag_state.clone()}
                isSelectedByPath={self.view.selected == Some(id)} grouped={grouped} />
        }
    }

    fn text_row(&self, group: &ResolvedChannelGroup, channel: &Rc<Channel>) -> Node {
        let row = self.row(channel, false, false);
        if !self.view.threads_active {
            return row;
        }
        let threads = SidebarThreads { guild: self.guild.id, parent: channel.id, collapsed: group.is_collapsed };
        Node::keyed_fragment(Some(channel.id.to_string().into()), vec![row, awaiting::sidebar_threads(threads)])
    }

    fn voice_row(&self, group: &ResolvedChannelGroup, channel: &Rc<Channel>) -> Node {
        let row = self.row(channel, false, !group.is_collapsed);
        let at = VoiceChannel { guild: self.guild.id, channel: channel.id };
        if group.is_collapsed {
            if self.view.connected != Some(channel.id) {
                return row;
            }
            return Node::keyed_fragment(Some(channel.id.to_string().into()), vec![row, awaiting::collapsed_voice_avatars(at)]);
        }
        jsx! {
            <div key={channel.id} className={item_styles::voiceGroup} data-flx="app.channel-list-content.voice-group">
                <div className={item_styles::voiceGroupHead} data-flx="app.channel-list-content.voice-group-head">{row}</div>
                <div className={item_styles::voiceGroupBody} data-flx="app.channel-list-content.voice-group-body">
                    {(!channel.is_stage()).then(|| awaiting::voice_participants(at))}
                </div>
            </div>
        }
    }

    fn group(&self, group: &ResolvedChannelGroup) -> Node {
        let key: Str = group.category.as_ref().map_or("null-space".into(), |category| category.id.to_string().into());
        let shows_people = group.is_collapsed && group.category.is_some() && !group.connected_channel_in_group;
        let (text, voice) = (&group.visible_text_channels, &group.visible_voice_channels);
        jsx! {
            <div key={key} className={styles::channelGroup} data-flx="app.channel-list-content.channel-group">
                {group.category.as_ref().map(|category| self.row(category, group.is_collapsed, false))}
                {shows_people.then(|| {
                    let ids = group.filtered_voice_channels.iter().map(|channel| channel.id).collect();
                    awaiting::collapsed_voice_participants(self.guild.id, ids)
                })}
                {text.iter().map(|channel| self.text_row(group, channel)).collect::<Vec<_>>()}
                {(!text.is_empty() && !voice.is_empty()).then(|| jsx! {
                    <div className={styles::textVoiceSeparator} data-flx="app.channel-list-content.text-voice-separator" />
                })}
                {voice.iter().map(|channel| self.voice_row(group, channel)).collect::<Vec<_>>()}
            </div>
        }
    }
}
