// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/ChannelItem.tsx, without stages (docs/STATUS.md)

use super::channel_item_content::{ChannelItemContent, ChannelItemIcon};
use super::channel_unread_state::{get_channel_unread_state, ChannelUnreadState, ChannelUnreadStateInput};
use super::generic_channel_item::GenericChannelItem;
use super::use_channel_item_drag_and_drop::use_channel_item_drag_and_drop;
use crate::from_slots;
use crate::channel::channel_create_modal;
use crate::channel::channel_icon::ChannelIcon;
use crate::invite::{invite_modal, invite_utils};
use crate::menus::category_context_menu::CategoryContextMenu;
use crate::menus::channel_context_menu::ChannelContextMenu;
use base::constants::channel_constants::channel_types;
use base::{tr, Id, Permissions};
use css::{ChannelItem as styles, ChannelItemSurface as surface};
use icons::{CaretDownIcon, ChatTeardropIcon, GearIcon, PlusIcon, UserPlusIcon};
use shared::controls::{AvatarStack, SmallMentionBadge};
use shared::direct_selection_origin::{mark_direct_selection, peek_direct_selection, DirectSelectionSurface};
use shared::dnd_types::{DragItem, DragItemType, DropResult};
use shared::messaging::typing::Typing;
use shared::use_channel_hover_preload::use_channel_hover_preload;
use shared::use_context_menu_hover_state::use_context_menu_hover_state;
use state::user::user_guild_settings_commands::toggle_channel_collapsed;
use state::channel::channel_organization::is_text_channel;
use state::channel::link_channel_commands::open_link_channel;
use state::forum::forum_read_state::has_forum_unread;
use state::input::keyboard_utils::{is_keyboard_activation_key, stop_propagation_on_enter_space};
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands::select_channel;
use state::slots::{self, JoinVoice, VoiceChannel};
use state::{autocomplete, permission, read_states, user_guild_settings, Channel, Guild};
use ui::commands::context_menu_commands;
use ui_base::accessibility::{accessibility, ChannelTypingIndicatorMode};
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::state::keyboard_mode;
use ui_base::tooltip::Tooltip;
use std::rc::Rc;
use view::prelude::*;

/// What a row and the list say about unread messages.
pub fn unread_state_of(guild: Id, channel: &Channel) -> ChannelUnreadState {
    let settings = user_guild_settings();
    get_channel_unread_state(ChannelUnreadStateInput {
        has_unread: if channel.is_thread_only() { has_forum_unread(channel) } else { read_states().has_unread(channel.id) },
        mention_count: read_states().get_mention_count(channel.id),
        is_muted: settings.is_channel_directly_muted(Some(guild), channel.id),
        show_faded_unread_on_muted_channels: accessibility().show_faded_unread_on_muted_channels(),
        unread_badges_level: settings.resolved_unread_badges_level(channel),
    })
}

#[component]
fn TypingIndicator(users: Vec<Rc<state::User>>, channel: Rc<Channel>) -> Node {
    let avatars = accessibility().channel_typing_indicator_mode() == ChannelTypingIndicatorMode::Avatars;
    let text = with!((users, channel) move || jsx! {
        <span className={styles::typingTooltip} data-flx="app.channel-item.typing-tooltip">{slots::TYPING_TEXT.call((channel.id, users.clone()))}</span>
    });
    jsx! {
        <Tooltip text={text}>
            <div className={styles::channelTypingIndicator} data-flx="app.channel-item.channel-typing-indicator">
                <Typing className={styles::typingIndicatorIcon} size={20.0} />
                {avatars.then(|| jsx! {
                    <AvatarStack size={12} maxVisible={5} className={styles::typingAvatars} users={users}
                        guildId={channel.guild_id} channelId={channel.id} data-flx="app.channel-item.typing-avatars" />
                })}
            </div>
        </Tooltip>
    }
}

/// `VoiceChannelUserCount`
#[component]
fn VoiceChannelUserCount(current_user_count: u32, user_limit: u32) -> Node {
    use css::VoiceChannelUserCount as count;
    jsx! {
        <div className={count::wrapper} data-flx="app.voice-channel-user-count.wrapper">
            <span className={count::users} data-flx="app.voice-channel-user-count.users">{format!("{current_user_count:02}")}</span>
            <span className={count::total} data-flx="app.voice-channel-user-count.total">{format!("{user_limit:02}")}</span>
        </div>
    }
}

#[derive(Clone, PartialEq)]
struct RowState {
    can_manage: bool,
    can_edit: bool,
    can_invite: bool,
    is_muted: bool,
    is_directly_muted: bool,
    mention_count: u32,
    unread: ChannelUnreadState,
}

/// A category, or a channel, in the list of a community.
#[component]
pub fn ChannelItem(
    guild: Rc<Guild>,
    channel: Rc<Channel>,
    is_collapsed: bool,
    is_dragging_anything: bool,
    active_drag_item: Option<DragItem>,
    on_channel_drop: Option<Callback<(DragItem, DropResult)>>,
    on_drag_state_change: Option<Callback<Option<DragItem>>>,
    is_selected_by_path: bool,
    grouped: bool,
) -> Node {
    let (guild_id, id) = (guild.id, channel.id);
    let element = use_ref(|| None::<HtmlElement>);
    let context_menu_open = use_context_menu_hover_state(element, true);
    let is_category = channel.is_guild_category();
    let is_voice = channel.is_voice_like();
    let preload = use_channel_hover_preload(Some(channel.clone()), Some(guild_id), !is_category);

    let voice_drag = active_drag_item.is_some_and(|item| {
        item.kind == DragItemType::Channel && base::rules::guild::is_voice_like(item.channel_type)
    });
    let dimmed = voice_drag && is_text_channel(&channel) && channel.parent_id.is_some();
    // These change with what is read in any channel; only an answer that is another one draws this row again.
    let known = use_computed(
        channel.clone(),
        with!((channel) move || {
            let settings = user_guild_settings();
            let can_manage = permission().can(Permissions::MANAGE_CHANNELS, &*channel);
            RowState {
                can_manage,
                can_edit: can_manage || is_voice && permission().can(Permissions::UPDATE_RTC_REGION, &*channel),
                can_invite: invite_utils::can_invite_to_channel(Some(id), channel.guild_id),
                is_muted: settings.is_guild_or_channel_muted(Some(guild_id), id),
                is_directly_muted: settings.is_channel_directly_muted(Some(guild_id), id),
                mention_count: read_states().get_mention_count(id),
                unread: unread_state_of(guild_id, &channel),
            }
        }),
    );
    let RowState { can_manage, can_edit, can_invite, is_muted, is_directly_muted, mention_count, unread } = known;
    let user_limit = channel.user_limit.filter(|limit| *limit > 0 && channel.kind == channel_types::GUILD_VOICE);

    let is_focused = use_state(|| false);
    // Its buttons stay reachable with Tab after a window they opened is gone.
    let action_modal_open = use_state(|| false);
    let is_pointer_hovered = use_state(|| false);
    let keyboard = keyboard_mode().enabled() && is_focused.get();
    let reveal_buttons = keyboard || action_modal_open.get();
    let button_tab_index = if reveal_buttons { 0 } else { -1 };

    let voice = if is_voice { from_slots::voice_connection() } else { Default::default() };
    let is_voice_selected = is_voice && voice.guild == Some(guild_id) && voice.channel == Some(id);
    let is_selected = is_voice_selected || is_selected_by_path;
    let shows_selected = !is_category && is_selected && (!is_voice || is_selected_by_path);
    let severity = match unread {
        _ if is_category => None,
        unread if unread.has_mentions => Some("mention"),
        unread if unread.should_show_unread_indicator => Some("unread"),
        _ => None,
    };
    let shows_typing = !is_category && accessibility().channel_typing_indicator_mode() != ChannelTypingIndicatorMode::Hidden;
    let typing_users = if shows_typing { from_slots::typing_users(id) } else { Vec::new() };
    let dnd = use_channel_item_drag_and_drop(guild_id, &channel, can_manage, on_channel_drop, on_drag_state_change);

    let double_click_joins = accessibility().voice_channel_join_requires_double_click();
    let join = move |skip_confirm: bool| {
        slots::JOIN_VOICE.call(JoinVoice { guild: guild_id, channel: id, skip_confirm });
    };
    let preload_now = preload.preload_channel_now.clone();
    let navigate = move || {
        preload_now.run();
        select_channel(Some(guild_id), Some(id), None, NavigationMode::Push);
    };
    let select = use_callback(Always, with!((channel, navigate) move |()| {
        mark_direct_selection(DirectSelectionSurface::ChannelList);
        if channel.is_guild_category() {
            return toggle_channel_collapsed(Some(guild_id), id);
        }
        if open_link_channel(&channel, Default::default()) {
            return;
        }
        let joins = is_voice && !double_click_joins && !is_voice_selected;
        if joins && permission().can(Permissions::CONNECT, &*channel) {
            return join(false);
        }
        navigate();
    }));
    let double_click = with!((channel) move || {
        if is_voice && !is_voice_selected && permission().can(Permissions::CONNECT, &*channel) {
            join(true);
        }
    });
    let open_menu = with!((channel) move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        context_menu_commands::open_from_event(&event, with!((channel) move |on_close: Callback| {
            if is_category {
                jsx! { <CategoryContextMenu category={channel.clone()} onClose={on_close} /> }
            } else {
                jsx! { <ChannelContextMenu channel={channel.clone()} onClose={on_close} /> }
            }
        }), Default::default());
    });
    let has_mounted = use_ref(|| false);
    use_effect(shows_selected, move || {
        let from_this_row = peek_direct_selection(DirectSelectionSurface::ChannelList);
        if shows_selected && has_mounted.get() && !from_this_row {
            if let Some(element) = element.get() {
                let nearest = web::ScrollIntoViewOptions::new();
                nearest.set_block(web::ScrollLogicalPosition::Nearest);
                element.scroll_into_view_with_scroll_into_view_options(&nearest);
            }
        }
        has_mounted.set(true);
    });

    let mut label = vec![channel.name.clone().unwrap_or_default()];
    label.push(match channel.kind {
        _ if is_category => tr!("category"),
        channel_types::GUILD_STAGE_VOICE => tr!("stage channel"),
        _ if is_voice => tr!("voice channel"),
        _ => tr!("channel"),
    });
    if shows_selected {
        label.push(tr!("selected"));
    }
    if is_category {
        label.push(if is_collapsed { tr!("collapsed") } else { tr!("expanded") });
    } else {
        if mention_count > 0 {
            label.push(tr!("{mentionCount, plural, one {# mention} other {# mentions}}", mentionCount = mention_count));
        } else if unread.has_unread_messages {
            label.push(tr!("unread"));
        }
        if is_muted {
            label.push(tr!("muted"));
        }
        if is_voice_selected {
            label.push(tr!("connected"));
        }
    }

    let hovering = context_menu_open || keyboard || shows_selected || is_pointer_hovered.get();
    let shows_chat = is_voice && !double_click_joins;
    let shows_invite = can_invite && !is_category;
    let has_buttons = !is_dragging_anything && !is_category && (shows_invite || can_edit || shows_chat);
    let shown_limit = user_limit.filter(|_| !(has_buttons && hovering));
    let highlight = unread.is_highlight;
    let class_name = cx![
        styles::channelItem,
        surface::channelItemSurface,
        (shows_selected, surface::channelItemSurfaceSelected),
        (autocomplete().highlight_channel_id() == Some(id), styles::channelItemAutocompleteHighlight),
        if is_category { styles::channelItemCategory } else { styles::channelItemRegular },
        (!is_category && highlight && !shows_selected, styles::channelItemHighlight),
        (!is_category && !(highlight || is_selected || is_voice_selected), styles::channelItemMuted),
        (shows_selected, styles::channelItemSelected),
        (shows_selected && highlight, styles::channelItemSelectedWithUnread),
        (!is_category && (!is_selected || is_voice && !is_selected_by_path), styles::channelItemHoverable),
        (dnd.is_over, styles::channelItemOver),
        (context_menu_open && !is_selected && !is_category, styles::channelItemContextMenu),
        (context_menu_open && is_category, styles::channelItemCategoryContextMenu),
        (dnd.is_dragging, styles::channelItemDragging),
        (dimmed && !is_selected, styles::channelItemDimmed),
        (is_directly_muted, styles::channelItemMutedState),
        (context_menu_open, styles::contextMenuOpen),
        (reveal_buttons, styles::keyboardFocus),
        (is_voice, styles::channelItemVoice),
        (hovering, styles::channelItemHoverAffordancesActive),
        (grouped, styles::channelItemGrouped),
    ];
    let icon_state = if shows_selected || highlight && is_selected {
        styles::channelItemIconSelected
    } else if is_voice_selected {
        styles::channelItemHighlight
    } else if highlight {
        styles::channelItemIconHighlight
    } else {
        styles::channelItemIconUnselected
    };
    let icon = (!is_category).then(|| jsx! {
        <ChannelIcon channel={channel.clone()} className={cx![styles::channelItemIcon, icon_state]} data_flx="app.channel-item.channel-item-icon" />
    });

    let arm = move || {
        if keyboard_mode().enabled() {
            action_modal_open.set(true);
        }
    };
    let open_chat = with!((navigate) move || {
        if slots::SHOW_CHAT_OF_CALL.is_filled() {
            slots::SHOW_CHAT_OF_CALL.call(id);
        }
        navigate();
    });
    let settings_label = if is_category { tr!("Edit category") } else { tr!("Channel settings") };
    let buttons = (!is_dragging_anything).then(|| jsx! {
        <>
            {(!is_category && !is_selected && unread.has_mentions && !hovering).then(|| jsx! { <SmallMentionBadge mentionCount={mention_count} /> })}
            {shown_limit.map(|limit| jsx! {
                <div className={styles::voiceUserCount} data-flx="app.channel-item.voice-user-count">
                    <VoiceChannelUserCount currentUserCount={from_slots::voice_user_count(VoiceChannel { guild: guild_id, channel: id })} userLimit={limit} />
                </div>
            })}
            {shows_chat.then(|| jsx! {
                <div className={styles::hoverAffordance} data-flx="app.channel-item.hover-affordance--chat">
                    <ChannelItemIcon icon={ChatTeardropIcon::ICON} label={tr!("Open chat")} selected={shows_selected} onClick={open_chat}
                        tabIndex={button_tab_index} />
                </div>
            })}
            {shows_invite.then(|| jsx! {
                <div className={styles::hoverAffordance} data-flx="app.channel-item.hover-affordance">
                    <ChannelItemIcon icon={UserPlusIcon::ICON} label={tr!("Invite members")} selected={shows_selected}
                        onClick={move || { arm(); invite_modal::open(id); }} tabIndex={button_tab_index} />
                </div>
            })}
            {(is_category && can_manage).then(|| jsx! {
                <div className={styles::hoverAffordance} data-flx="app.channel-item.hover-affordance--2">
                    <Tooltip text={tr!("Create channel")}>
                        <FocusRing offset={Offset::all(-2.0)}>
                            <button type="button" tabIndex={button_tab_index} className={styles::createChannelButton} aria-label={tr!("Create channel")}
                                onClick={move |event: MouseEvent| {
                                    event.stop_propagation();
                                    arm();
                                    channel_create_modal::open(guild_id, Some(id));
                                }}
                                onKeyDown={|event: KeyboardEvent| stop_propagation_on_enter_space(&event)}
                                data-flx="app.channel-item.create-channel-button.create-channel-click">
                                <PlusIcon weight="bold" className={styles::createChannelIcon} data-flx="app.channel-item.create-channel-icon" />
                            </button>
                        </FocusRing>
                    </Tooltip>
                </div>
            })}
            {can_edit.then(|| jsx! {
                <div className={styles::hoverAffordance} data-flx="app.channel-item.hover-affordance--3">
                    <ChannelItemIcon icon={GearIcon::ICON} label={settings_label} selected={shows_selected}
                        onClick={move || { arm(); slots::OPEN_CHANNEL_SETTINGS.call((id, None)); }} tabIndex={button_tab_index} />
                </div>
            })}
        </>
    });
    let typing = (!typing_users.is_empty() && !is_selected).then(|| jsx! { <TypingIndicator users={typing_users} channel={channel.clone()} /> });
    let caret = is_category.then(|| jsx! {
        <CaretDownIcon weight="bold" className={styles::categoryIcon}
            style={style! { "transform" => format!("rotate({}deg)", if is_collapsed { -90 } else { 0 }) }} aria-hidden="true"
            data-flx="app.channel-item.category-icon" />
    });
    let extra = unread.should_show_unread_indicator.then(|| jsx! {
        <div className={cx![styles::unreadIndicator, (unread.is_unread_indicator_muted, styles::unreadIndicatorMuted)]}
            data-flx="app.channel-item.unread-indicator" />
    });
    let drag_ref = dnd.drag_ref.clone();
    let inner_ref = use_callback(drag_ref.clone(), move |node: Option<web::Element>| {
        element.set(node.clone().map(JsCast::unchecked_into));
        drag_ref.call(node);
    });
    let focus = Attrs::new()
        .set("aria-label", label.join(", "))
        .set("aria-current", shows_selected.then_some("page"))
        .set("aria-expanded", is_category.then_some(if is_collapsed { "false" } else { "true" }));
    let press = with!((select) move |event: KeyboardEvent| {
        if is_keyboard_activation_key(&event.key()) {
            event.prevent_default();
            select.run();
        }
    });
    let (schedule, cancel) = (preload.schedule_channel_preload.clone(), preload.cancel_channel_preload.clone());
    jsx! {
        <GenericChannelItem innerRef={inner_ref} outerRef={dnd.drop_ref}
            containerClassName={cx![
                styles::container,
                styles::channelReorderTarget,
                (grouped, styles::containerGrouped),
                (is_category, styles::channelCategoryReorderTarget),
            ]}
            extraContent={extra} isOver={dnd.is_over} dropIndicator={dnd.drop_indicator} disabled className={class_name} focus={focus}
            onClick={select} onKeyDown={press} onDoubleClick={double_click} onContextMenu={open_menu}
            onFocus={move || { is_focused.set(true); action_modal_open.set(false); }}
            onBlur={move |event: FocusEvent| {
                let to = event.related_target().and_then(|to| to.dyn_into::<web::Node>().ok());
                if !element.get().is_some_and(|row| row.contains(to.as_ref())) {
                    is_focused.set(false);
                }
            }}
            onMouseEnter={move || { is_pointer_hovered.set(true); schedule.run(); }}
            onMouseLeave={move || { is_pointer_hovered.set(false); cancel.run(); }}
            data-dnd-name={channel.name.clone()} data-scroll-indicator={severity} data-scroll-id={format!("channel-{id}")}>
            <ChannelItemContent icon={icon.unwrap_or_default()} name={channel.name.clone().unwrap_or_default()} isCategory={is_category}
                actions={jsx! { <>{typing}{buttons}{caret}</> }} />
        </GenericChannelItem>
    }
}
