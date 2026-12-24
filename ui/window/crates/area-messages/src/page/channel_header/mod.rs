// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelHeader.tsx and channel_header/shared.ts

//! The bar above a channel. Left out: everything for phones, and the measures the loading picture remembers.

mod overflow;
mod title;
mod use_channel_header_data;

use crate::page::channel_header_components::{is_updater_icon_visible, InboxButton, UpdaterIcon};
use crate::thread_questions::{has_threads_button, is_thread_panel_open};
use shared::use_member_list_visible::use_can_fit_member_list;
use state::member_list;
use base::constants::user_constants::relationship_types;
use base::{texts, tr, Id};
use css::ChannelHeader as styles;
use icons::{DotsThreeIcon, EyeSlashIcon, ListIcon, MagnifyingGlassIcon, StarIcon, UserPlusIcon, UsersIcon, Weight};
use overflow::{Overflow, OverflowMenu, Slot, SlotElements};
use router::{transition_to, use_location};
use shared::confirm_modal::{ConfirmModal, Work};
use shared::{ChannelHeaderIcon, NativeDragRegion};
use state::channel::group_dm_utils::is_group_dm_full;
use state::component_bus::CHANNEL_MEMBER_LIST_TOGGLE;
use state::forum::forum_channel_utils::get_post_forum;
use state::input::keybind_commands::KeybindCommand;
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands::select_channel;
use state::navigation::routes;
use state::{favorites, guilds, relationships, runtime_config, slots, thread_memberships, Channel};
use std::rc::Rc;
use ui::action_menu::{use_context_menu_trigger, MenuGroup, MenuItem};
use ui::commands::context_menu_commands::{open_from_element_bottom_right, open_from_event};
use ui::commands::{modal_commands, toast_commands};
use ui::state::context_menu::context_menu;
use ui::ButtonVariant;
use ui_base::accessibility::{accessibility, AccessibilityPatch};
use ui_base::focus_ring::FocusRing;
use ui_base::state::popouts;
use ui_base::tooltip::{Tooltip, TooltipPosition};
use use_channel_header_data::{channel_header_data, ChannelHeaderData};
use view::prelude::*;

pub(super) fn favorite_label(is_favorited: bool) -> Str {
    if is_favorited { tr!("Remove from favourites") } else { tr!("Add to favourites") }
}

fn go_back(channel: Option<&Channel>, data: &ChannelHeaderData, pathname: &str) {
    let guild = channel.and_then(|channel| channel.guild_id);
    if data.is_dm || data.is_group_dm || data.is_personal_notes {
        transition_to(routes::ME);
    } else if pathname.starts_with(routes::FAVORITES) {
        transition_to(routes::FAVORITES);
    } else if guild.is_some() {
        let parent = channel.filter(|channel| channel.is_thread()).and_then(|thread| thread.parent_id);
        select_channel(guild, parent, None, NavigationMode::Push);
    } else {
        router::go_back_or(routes::ME);
    }
}

fn toggle_favorite(channel: &Channel, is_favorited: bool) {
    if is_favorited {
        favorites().remove_channel(channel.id);
        toast_commands::brief_success(tr!("Channel removed from favourites"));
    } else {
        favorites().add_channel(channel.id, channel.guild_id.unwrap_or(Id::ME), None);
        toast_commands::brief_success(tr!("Channel added to favourites"));
    }
}

/// features/messaging/commands/FavoritesCommands.tsx
fn confirm_hide_favorites() {
    modal_commands::push(|| {
        let path = [tr!("User settings"), tr!("Advanced"), tr!("Appearance"), tr!("Enable favourites")].join(" > ");
        jsx! {
            <ConfirmModal
                title={tr!("Hide favourites")}
                description={jsx! {
                    <div data-flx="messaging.favorites-commands.confirm-hide-favorites.div">
                        {tr!("This will hide all favourites-related UI elements including buttons and menu items. Your existing favourites will be preserved and can be re-enabled anytime from")}
                        {" "}<strong data-flx="messaging.favorites-commands.confirm-hide-favorites.strong">{path}</strong>{"."}
                    </div>
                }}
                primaryText={tr!("Hide favourites")}
                primaryVariant={ButtonVariant::Danger}
                onPrimary={Callback::new(|_: bool| {
                    accessibility().update_settings(AccessibilityPatch { show_favorites: Some(false), ..Default::default() });
                    None::<Work>
                })}
            />
        }
    });
}

fn open_favorite_menu(event: MouseEvent) {
    event.prevent_default();
    event.stop_propagation();
    let menu = |on_close: Callback| jsx! {
        <MenuGroup>
            <MenuItem
                icon={jsx! { <EyeSlashIcon data-flx="channel.channel-header.handle-favorite-context-menu.eye-slash-icon" /> }}
                onClick={move || {
                    on_close.run();
                    confirm_hide_favorites();
                }}
                danger
                data-flx="channel.channel-header.handle-favorite-context-menu.menu-item.close"
            >
                {tr!("Hide favourites")}
            </MenuItem>
        </MenuGroup>
    };
    open_from_event(&event, menu, Default::default());
}

#[component]
fn FavoriteButton(channel: Rc<Channel>, is_favorited: bool) -> Node {
    let label = favorite_label(is_favorited);
    jsx! {
        <Tooltip text={label.clone()} position={TooltipPosition::Bottom}>
            <FocusRing offset={-2}>
                <button
                    type="button"
                    className={if is_favorited { styles::iconButtonSelected } else { styles::iconButtonDefault }}
                    aria-label={label}
                    aria-pressed={is_favorited}
                    onClick={move || toggle_favorite(&channel, is_favorited)}
                    onContextMenu={open_favorite_menu}
                    data-flx="channel.channel-header.icon-button.toggle-favorite"
                >
                    <StarIcon className={styles::buttonIcon} weight={if is_favorited { Weight::Fill } else { Weight::Bold }}
                        data-flx="channel.channel-header.button-icon" />
                </button>
            </FocusRing>
        </Tooltip>
    }
}

/// The search field, with the round button that stands for it in a narrow header.
#[component]
fn Search(channel: Rc<Channel>, classes: Str, high_contrast: bool) -> Node {
    let focus = use_ref(|| None::<Callback>);
    let search = slots::CHANNEL_SEARCH.call(Some(channel.clone()));
    let is_expanded = !search.query.is_empty() || search.is_active;
    let give_focus = move || {
        if let Some(focus) = focus.get() {
            focus.run();
        }
    };
    jsx! {
        <FocusRing offset={-2} within focusWithinClassName={styles::messageSearchFocused}>
            <div className={cx![styles::messageSearchFocusWrapper, classes, (is_expanded, styles::messageSearchExpanded)]}
                data-flx="channel.channel-header.message-search-focus-wrapper">
                {slots::MESSAGE_SEARCH_BAR.call(slots::MessageSearchBar { channel, high_contrast, focus })}
                <span className={styles::searchCompactButton} data-flx="channel.channel-header.search-compact-button">
                    <ChannelHeaderIcon
                        icon={MagnifyingGlassIcon::ICON}
                        iconWeight={Weight::Bold}
                        label={tr!("Search")}
                        tabIndex={-1}
                        aria-hidden={true}
                        onMouseDown={move |e: MouseEvent| {
                            e.prevent_default();
                            give_focus();
                        }}
                        onClick={give_focus}
                        data-flx="channel.channel-header.channel-header-icon.search-compact"
                    />
                </span>
            </div>
        </FocusRing>
    }
}

fn toggle_members(channel: Option<Id>, can_fit: bool, uses_channel_override: bool) {
    if !can_fit {
        return;
    }
    if uses_channel_override {
        member_list().toggle_default_hidden_channel_members(channel);
    } else {
        member_list().toggle_members();
    }
}

/// Is a menu or popout of the header open? It stays then, over a call.
fn use_chrome_pin(header: Ref<Option<HtmlElement>>, channel: Option<Id>, on_change: Option<Callback<bool>>) {
    let menu_target = context_menu().current().and_then(|menu| menu.target);
    let is_menu_open = header.get().zip(menu_target).is_some_and(|(header, target)| header.contains(Some(&target)));
    let is_pins_open = channel.is_some_and(|channel| popouts().is_open(&format!("channel-pins-{channel}")));
    let is_pinned = is_menu_open || popouts().is_open("inbox") || is_pins_open;
    use_effect((is_pinned, on_change.clone()), with!((on_change) move || {
        if let Some(on_change) = on_change {
            on_change.call(is_pinned);
        }
    }));
    use_effect(on_change.clone(), move || on_change.map(|on_change| move || on_change.call(false)));
}

#[component]
pub fn ChannelHeader(
    channel: Option<Rc<Channel>>,
    left_content: Node,
    voice_call_header_supplement: Node,
    show_members_toggle: bool,
    #[default(true)] show_pins: bool,
    force_voice_call_style: bool,
    member_list_default_hidden_for_channel: bool,
    on_voice_call_chrome_pin_change: Option<Callback<bool>>,
) -> Node {
    let pathname = use_location().pathname();
    let header = use_ref(|| None::<HtmlElement>);
    let elements = use_memo((), SlotElements::default);
    let overflow_menu = use_context_menu_trigger();
    let can_fit_member_list = use_can_fit_member_list();
    let channel_id = channel.as_ref().map(|channel| channel.id);
    use_chrome_pin(header, channel_id, on_voice_call_chrome_pin_change);

    let uses_channel_override = member_list_default_hidden_for_channel && channel_id.is_some();
    let is_members_toggle_open = if uses_channel_override {
        member_list().is_default_hidden_channel_members_open(channel_id)
    } else {
        member_list().is_members_open()
    };
    let on_toggle_members = move || toggle_members(channel_id, can_fit_member_list, uses_channel_override);
    use_effect((show_members_toggle, can_fit_member_list, channel_id, uses_channel_override), move || {
        show_members_toggle.then(|| CHANNEL_MEMBER_LIST_TOGGLE.subscribe(move |()| on_toggle_members()))
    });

    let data = channel_header_data(channel.as_deref());
    let ChannelHeaderData { is_dm, is_group_dm, is_personal_notes, is_guild_channel, recipient, .. } = data.clone();
    let is_bot_recipient = recipient.as_ref().is_some_and(|user| user.bot || user.system);
    let is_favorited = !is_personal_notes && channel_id.is_some_and(|id| favorites().get_channel(id).is_some());
    let guild = channel.as_ref().and_then(|channel| channel.guild_id).and_then(|id| guilds().get_guild(id));
    let is_visiting_guild = guild.is_some_and(|guild| guild.visiting);
    let is_thread = channel.as_ref().is_some_and(|channel| channel.is_thread());
    let is_thread_only = channel.as_ref().is_some_and(|channel| channel.is_thread_only());

    let is_voice_call_active = (is_dm || is_group_dm)
        && slots::VOICE_CONNECTION.call(()).channel == channel_id
        && channel_id.is_some_and(|id| slots::ACTIVE_CALL.call(id));
    let is_voice_header_active = is_voice_call_active || force_voice_call_style;

    let relationship = recipient.as_ref().and_then(|user| relationships().get_relationship(user.id));
    let is_friend_dm = !is_bot_recipient && relationship.is_some_and(|with| with.kind == relationship_types::FRIEND);
    let dm_picker_available = runtime_config().dm_picker_available();
    let show_create_group = dm_picker_available && is_friend_dm;
    let show_add_friends = dm_picker_available && is_group_dm && !is_group_dm_full(channel.as_deref());
    let show_call_buttons = is_group_dm || (is_dm && !is_bot_recipient);
    let show_search = channel.is_some() && !is_thread_only && !is_visiting_guild;
    let show_favorite = channel.is_some() && !is_personal_notes && !is_thread && !is_thread_only && accessibility().show_favorites();
    let show_notifications = !is_visiting_guild
        && channel.as_ref().is_some_and(|channel| if is_thread { thread_memberships().is_member(channel.id) } else { is_guild_channel });
    let is_post = channel.as_ref().is_some_and(|channel| get_post_forum(channel).is_some());
    let updater_visible = is_updater_icon_visible();

    let has = |slot, shown: bool| shown.then_some(slot);
    let overflow = Overflow {
        slots: [
            has(Slot::PostStart, is_post),
            has(Slot::Threads, channel.as_ref().is_some_and(|channel| has_threads_button(channel))),
            has(Slot::Pins, show_pins && channel.is_some()),
            has(Slot::Notifications, show_notifications),
            has(Slot::Members, show_members_toggle),
            has(Slot::Favorites, show_favorite),
        ]
        .into_iter()
        .flatten()
        .collect(),
        fixed: usize::from(show_call_buttons) * 2
            + usize::from(show_create_group)
            + usize::from(show_add_friends)
            + usize::from(updater_visible),
    };
    let members_label = if !can_fit_member_list {
        tr!("Member list unavailable at this screen width")
    } else if is_members_toggle_open {
        tr!("Hide members")
    } else {
        tr!("Show members")
    };
    let slot = |slot: Slot, name: &'static str, draw: &dyn Fn(&Rc<Channel>) -> Node| {
        let channel = channel.as_ref().filter(|_| overflow.slots.contains(&slot))?;
        Some(jsx! {
            <span ref={elements.refer(slot)} className={overflow.slot_class(slot)} data-flx={name}>{draw(channel)}</span>
        })
    };
    let open_overflow = with!((overflow, elements, members_label) move |e: MouseEvent| {
        let hidden: Vec<Slot> = overflow.slots.iter().copied().filter(|slot| elements.is_hidden(*slot)).collect();
        if hidden.is_empty() {
            return;
        }
        let menu = with!((elements, members_label) move |on_close: Callback| jsx! {
            <OverflowMenu hidden={hidden.clone()} elements={elements.clone()} membersLabel={members_label.clone()}
                canFitMemberList={can_fit_member_list} isFavorited={is_favorited} onClose={on_close} />
        });
        open_from_element_bottom_right(&e, menu, overflow_menu.with_tracking(Default::default()));
    });
    let header_title = if left_content.is_empty() {
        channel.as_ref().map(|channel| title::title(channel, &data)).unwrap_or_default()
    } else {
        left_content
    };
    let back = with!((channel, data) move || go_back(channel.as_deref(), &data, &pathname));
    jsx! {
        <header
            ref={header}
            className={cx![styles::headerWrapper, (is_voice_header_active, styles::headerWrapperCallActive)]}
            data-voice-call-channel-header={is_voice_header_active.then_some("true")}
            data-flx="channel.channel-header.header-wrapper"
        >
            <NativeDragRegion className={cx![
                styles::headerContainer, styles::headerContainerDesktop,
                (is_voice_header_active, styles::headerContainerCallActive),
                (is_thread_panel_open(channel.as_deref()), styles::headerContainerThreadPanelOpen)
            ]}>
                <div className={styles::headerLeftSection} data-flx="channel.channel-header.header-left-section">
                    <FocusRing offset={-2}>
                        <button type="button" className={styles::backButtonDesktop} aria-label={tr!("Show channel list")}
                            onClick={back} data-flx="channel.channel-header.back-button-desktop.back-click">
                            <ListIcon className={styles::backIcon} data-flx="channel.channel-header.back-icon" />
                        </button>
                    </FocusRing>
                    <div className={styles::leftContentContainer} data-flx="channel.channel-header.left-content-container">{header_title}</div>
                </div>
                <div className={styles::headerRightSection} role="group" aria-label={tr!("Channel actions")}
                    data-flx="channel.channel-header.header-right-section">
                    {(!voice_call_header_supplement.is_empty()).then(|| jsx! {
                        <div className={styles::voiceCallHeaderSupplement} data-flx="channel.channel-header.voice-call-header-supplement">
                            {voice_call_header_supplement}
                        </div>
                    })}
                    {slot(Slot::PostStart, "channel.channel-header.overflow-slot.post-start", &|channel| {
                        slots::JUMP_TO_ORIGINAL_POST_BUTTON.call(channel.clone())
                    })}
                    {slot(Slot::Notifications, "channel.channel-header.overflow-slot.notifications", &|channel| {
                        let channel = channel.clone();
                        if is_thread { slots::THREAD_NOTIFICATION_BUTTON.call(channel) } else { slots::CHANNEL_NOTIFICATION_BUTTON.call(channel) }
                    })}
                    {slot(Slot::Threads, "channel.channel-header.overflow-slot.threads", &|channel| slots::THREADS_BUTTON.call(channel.clone()))}
                    {channel.clone().filter(|_| show_call_buttons).map(|channel| slots::CALL_BUTTONS.call(channel))}
                    {slot(Slot::Pins, "channel.channel-header.overflow-slot.pins", &|channel| slots::CHANNEL_PINS_BUTTON.call(channel.clone()))}
                    {channel.clone().filter(|_| show_create_group).map(|channel| jsx! {
                        <ChannelHeaderIcon icon={UserPlusIcon::ICON} label={tr!("Create group DM")}
                            onClick={move || slots::OPEN_CREATE_GROUP_DM.call(channel.clone())}
                            data-flx="channel.channel-header.channel-header-icon.open-create-group-dm" />
                    })}
                    {channel_id.filter(|_| show_add_friends).map(|id| jsx! {
                        <ChannelHeaderIcon icon={UserPlusIcon::ICON} label={tr!("Add friends to group")}
                            onClick={move || slots::ADD_FRIENDS_TO_GROUP.call(id)}
                            data-flx="channel.channel-header.channel-header-icon.open-add-friends-to-group" />
                    })}
                    {slot(Slot::Favorites, "channel.channel-header.overflow-slot.favorites", &|channel| jsx! {
                        <FavoriteButton channel={channel} isFavorited={is_favorited} />
                    })}
                    {show_members_toggle.then(|| jsx! {
                        <span ref={elements.refer(Slot::Members)} className={overflow.slot_class(Slot::Members)}
                            data-flx="channel.channel-header.overflow-slot.members">
                            <ChannelHeaderIcon icon={UsersIcon::ICON} isSelected={is_members_toggle_open} label={&members_label}
                                onClick={on_toggle_members} disabled={!can_fit_member_list} aria-pressed={is_members_toggle_open}
                                keybindAction={KeybindCommand::ChatToggleMemberList}
                                data-flx="channel.channel-header.channel-header-icon.toggle-members" />
                        </span>
                    })}
                    {channel.clone().filter(|_| show_search).map(|channel| jsx! {
                        <Search channel={channel} classes={overflow.search_classes()} highContrast={is_voice_header_active} />
                    })}
                    <UpdaterIcon />
                    <InboxButton data-flx="channel.channel-header.inbox-button" />
                    {(!overflow.slots.is_empty()).then(|| jsx! {
                        <span className={overflow.more_class()} data-flx="channel.channel-header.overflow-more">
                            <ChannelHeaderIcon icon={DotsThreeIcon::ICON} iconWeight={Weight::Bold} label={tr!(texts::MORE_OPTIONS)}
                                isSelected={overflow_menu.is_open()} aria-haspopup="menu" aria-expanded={overflow_menu.is_open()}
                                onClick={open_overflow} data-flx="channel.channel-header.channel-header-icon.overflow-more" />
                        </span>
                    })}
                </div>
            </NativeDragRegion>
        </header>
    }
}
