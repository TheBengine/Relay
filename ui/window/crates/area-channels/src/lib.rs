// SPDX-License-Identifier: AGPL-3.0-or-later

//! P2: community sidebar and channel list.

mod from_slots;
mod channel;
mod favorites;
mod guild;
mod invite;
mod layout;
mod menus;

use state::slots;
use view::jsx;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    slots::GUILD_LAYOUT.fill(|page| {
        use layout::guild_layout::GuildLayout;
        jsx! { <GuildLayout>{page}</GuildLayout> }
    });
    slots::CHANNEL_ICON.fill(channel::channel_icon::channel_icon);
    slots::CHANNEL_ITEM_PREVIEW.fill(|shown| {
        jsx! { <layout::channel_item_core::ChannelItemCore name={shown.name} typingIndicator={shown.typing_indicator} className={shown.class_name} /> }
    });
    slots::GUILD_CONTEXT_MENU.fill(|slots::MenuFor { about, on_close }| {
        use menus::guild_context_menu::GuildContextMenu;
        jsx! { <GuildContextMenu guild={about} on_close={on_close} /> }
    });
    slots::GUILD_FOLDER_CONTEXT_MENU.fill(|slots::MenuFor { about: (folder, guilds), on_close }| {
        use menus::guild_folder_context_menu::GuildFolderContextMenu;
        jsx! { <GuildFolderContextMenu folder={folder} guilds={guilds} on_close={on_close} /> }
    });
    slots::BULK_GUILD_SETTINGS_MENU_ITEMS.fill(|slots::MenuFor { about, on_close }| {
        use menus::guild_folder_context_menu::BulkGuildSettingsMenuItems;
        jsx! { <BulkGuildSettingsMenuItems guilds={about} on_close={on_close} /> }
    });
    slots::FAVORITES_LAYOUT.fill(|page| {
        use favorites::favorites_layout::FavoritesLayout;
        jsx! { <FavoritesLayout>{page}</FavoritesLayout> }
    });
    slots::FAVORITES_CONTEXT_MENU.fill(|slots::MenuFor { on_close, .. }| {
        use favorites::favorites_menus::FavoritesGuildContextMenu;
        jsx! { <FavoritesGuildContextMenu on_close={on_close} /> }
    });
    slots::OPEN_CHANNEL_FOLLOW.fill(channel::channel_follow_modal::open);
    slots::OPEN_ADD_GUILD.fill(guild::add_guild_modal::open);
    slots::CONFIRM_HIDE_FAVORITES.fill(favorites::confirm_hide::open);
    slots::CHANNEL_MENU.fill(menus::channel_context_menu::open);
    slots::CHANNEL_CONTEXT_MENU.fill(|slots::MenuFor { about, on_close }| {
        use menus::channel_context_menu::ChannelContextMenu;
        jsx! { <ChannelContextMenu channel={about} on_close={on_close} /> }
    });
    slots::CHANNEL_NOTIFICATION_BUTTON.fill(|channel| {
        use menus::channel_notification_settings::ChannelNotificationSettingsButton;
        jsx! { <ChannelNotificationSettingsButton channel={channel} /> }
    });
    slots::CHANNEL_NOTIFICATION_SETTINGS.fill(|slots::MenuFor { about, on_close }| {
        use menus::channel_notification_settings::ChannelNotificationSettingsDropdown;
        jsx! { <ChannelNotificationSettingsDropdown channel={about} on_close={on_close} /> }
    });
    slots::INVITABLE_COMMUNITIES.fill(invite::invite_to_community::invitable_communities);
    slots::INVITE_TO_COMMUNITY.fill(invite::invite_to_community::invite_to_community);
    slots::SIDEBAR_THREADS.fill(|shown| {
        use layout::sidebar_thread_list::SidebarThreadList;
        jsx! { <SidebarThreadList shown={shown} /> }
    });
    slots::SIDEBAR_THREAD_ACTIVITY.fill(state::threads::sidebar_thread_activity::get_sidebar_thread_activity);
    slots::OPEN_INVITE.fill(invite::invite_modal::open);
}
