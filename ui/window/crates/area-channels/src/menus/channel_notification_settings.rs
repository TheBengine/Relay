// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_header_components/ChannelNotificationSettingsButton.tsx
// and ChannelNotificationSettingsDropdown.tsx

use super::channel_context_menu::MuteChannelMenuItem;
use base::constants::notification_constants::message_notifications::{self, ALL_MESSAGES, INHERIT, NO_MESSAGES, NULL, ONLY_MENTIONS};
use base::{tr, Id};
use css::{MenuItem as item, MenuItems as items};
use icons::{BellIcon, BellSlashIcon};
use shared::channel_header_icon::ChannelHeaderIcon;
use shared::mute_options::get_notification_settings_label;
use state::user::user_guild_settings_commands::{update_message_notifications, update_unread_badges_level};
use state::{advanced_settings, user_guild_settings, Channel};
use std::rc::Rc;
use ui::action_menu::{use_context_menu_trigger, MenuGroup, MenuItemRadio, SubMenu};
use ui::commands::context_menu_commands;
use view::prelude::*;

/// What is set for the channel itself, and what holds when that is "default".
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct NotificationLevels {
    pub own: i64,
    pub usual: i64,
}

pub fn notification_levels(channel: &Channel) -> NotificationLevels {
    let settings = user_guild_settings();
    let Some(guild) = channel.guild_id else {
        let own = settings.get_channel_notification_level(None, channel.id);
        return NotificationLevels { own: if own == NULL { ALL_MESSAGES } else { own }, usual: ALL_MESSAGES };
    };
    let set_for = |id| match settings.get_channel_notification_level(Some(guild), id) {
        NULL => INHERIT,
        level => level,
    };
    let usual = match channel.parent_id.map(set_for) {
        None | Some(INHERIT) => settings.get_guild_message_notifications(Some(guild)),
        Some(level) => level,
    };
    NotificationLevels { own: set_for(channel.id), usual }
}

fn default_name(channel: &Channel) -> Str {
    if channel.parent_id.is_some() { tr!("Category default") } else { tr!("Community default") }
}

/// "Category default", and below it what that is now.
pub fn default_level_item(channel: &Channel, levels: NotificationLevels) -> Node {
    let (guild, id) = (channel.guild_id, channel.id);
    jsx! {
        <MenuItemRadio selected={levels.own == INHERIT} onSelect={move || update_message_notifications(guild, INHERIT, Some(id), true)}>
            <div className={items::flexColumn} data-flx="channel.channel-header-components.channel-notification-settings-dropdown.div">
                <span data-flx="channel.channel-header-components.channel-notification-settings-dropdown.span">{default_name(channel)}</span>
                {get_notification_settings_label(levels.usual).map(|label| jsx! {
                    <div className={item::subtext} data-flx="channel.channel-header-components.channel-notification-settings-dropdown.div--2">{label}</div>
                })}
            </div>
        </MenuItemRadio>
    }
}

fn level_items(current: i64, choose: impl Fn(i64) + Clone + 'static) -> Vec<Node> {
    let options = [(ALL_MESSAGES, tr!("All messages")), (ONLY_MENTIONS, tr!("Only mentions")), (NO_MESSAGES, tr!("Nothing"))];
    let row = |(level, label): (i64, Str)| {
        let choose = choose.clone();
        jsx! { <MenuItemRadio key={level} selected={current == level} onSelect={move || choose(level)}>{label}</MenuItemRadio> }
    };
    options.into_iter().map(row).collect()
}

pub fn notification_level_items(channel: &Channel, levels: NotificationLevels) -> Vec<Node> {
    let (guild, id) = (channel.guild_id, channel.id);
    level_items(levels.own, move |level| update_message_notifications(guild, level, Some(id), true))
}

fn unread_badges_group(channel: &Channel) -> Node {
    let (guild, id) = (channel.guild_id, channel.id);
    let usual = if guild.is_some() { INHERIT } else { ALL_MESSAGES };
    let level = user_guild_settings().get_channel_override(guild, id).and_then(|over| over.unread_badges).map_or(usual, i64::from);
    let choose = move |level: i64| update_unread_badges_level(guild, (level != message_notifications::INHERIT).then_some(level), Some(id), true);
    let hint = get_notification_settings_label(level);
    let default = guild.map(|_| jsx! {
        <MenuItemRadio selected={level == INHERIT} onSelect={move || choose(INHERIT)}>{default_name(channel)}</MenuItemRadio>
    });
    jsx! {
        <MenuGroup>
            <SubMenu label={tr!("Unread badges")} hint={hint}><MenuGroup>{default}{level_items(level, choose)}</MenuGroup></SubMenu>
        </MenuGroup>
    }
}

#[component]
pub fn ChannelNotificationSettingsDropdown(channel: Rc<Channel>, on_close: Callback) -> Node {
    let levels = notification_levels(&channel);
    jsx! {
        <>
            <MenuGroup><MuteChannelMenuItem channel={channel.id} guild={channel.guild_id} on_close={on_close} /></MenuGroup>
            {channel.guild_id.map(|_: Id| jsx! { <MenuGroup>{default_level_item(&channel, levels)}</MenuGroup> })}
            <MenuGroup>{notification_level_items(&channel, levels)}</MenuGroup>
            {advanced_settings().unread_badge_customization_enabled().then(|| unread_badges_group(&channel))}
        </>
    }
}

/// The bell in a channel's header.
#[component]
pub fn ChannelNotificationSettingsButton(channel: Rc<Channel>) -> Node {
    let trigger = use_context_menu_trigger();
    let is_open = trigger.is_open();
    let is_muted = user_guild_settings().get_channel_override(channel.guild_id, channel.id).is_some_and(|over| over.muted);
    let click = move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        let menu = with!((channel) move |on_close: Callback| jsx! { <ChannelNotificationSettingsDropdown channel={channel.clone()} on_close={on_close} /> });
        context_menu_commands::open_from_element_bottom_right(&event, menu, trigger.with_tracking(Default::default()));
    };
    let (icon, label) = if is_muted {
        (BellSlashIcon::ICON, tr!("Notification settings (muted)"))
    } else {
        (BellIcon::ICON, tr!("Notification settings"))
    };
    jsx! {
        <ChannelHeaderIcon icon={icon} label={label} isSelected={is_open || is_muted} aria-haspopup="menu" aria-expanded={is_open} onClick={click}
            data-flx="channel.channel-header-components.channel-notification-settings-button.channel-header-icon.click" />
    }
}
