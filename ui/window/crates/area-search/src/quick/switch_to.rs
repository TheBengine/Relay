// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/commands/QuickSwitcherCommands.tsx and handleContextMenu of
// search/utils/QuickSwitcherModalUtils.tsx

use super::entry::{Entry, Target};
use super::quick_switcher::quick_switcher;
use base::Id;
use shared::messaging::message_navigator::{go_to_message, parse_message_path, MessageJumpOptions};
use state::channel::private_channel_commands::ensure_dm_channel;
use state::messaging::channel_textarea_focus_utils::focus_channel_textarea_after_navigation;
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands::{select_channel, select_guild};
use state::slots::{self, MenuFor};
use state::{channels, selected_channel, users};
use ui::commands::context_menu_commands::open_from_event;
use view::prelude::*;

fn open(guild_id: Id, channel_id: Id) {
    select_channel(Some(guild_id), Some(channel_id), None, NavigationMode::Push);
    focus_channel_textarea_after_navigation(channel_id);
}

fn open_path(path: &str) {
    let place = parse_message_path(path).and_then(|(channel, message)| Some((Id::parse(channel)?, Id::parse(message)?)));
    let Some((channel_id, message_id)) = place else { return router::transition_to(path) };
    go_to_message(channel_id, message_id, MessageJumpOptions::default());
    focus_channel_textarea_after_navigation(channel_id);
}

pub fn switch_to(result: &Entry) {
    match &result.target {
        Target::User(user, None) => {
            let user_id = user.id;
            view::spawn(async move {
                if let Ok(channel_id) = ensure_dm_channel(user_id).await {
                    open(Id::ME, channel_id);
                }
                quick_switcher().hide();
            });
            return;
        }
        target => rx::untracked(|| go(target)),
    }
    quick_switcher().hide();
}

fn go(target: &Target) {
    match target {
        Target::Header | Target::User(_, None) => (),
        Target::User(_, Some(channel_id)) => open(Id::ME, *channel_id),
        Target::GroupDm(channel) => open(Id::ME, channel.id),
        Target::TextChannel(channel) => open(channel.guild_id.unwrap_or(Id::ME), channel.id),
        Target::VoiceChannel(channel) => {
            if channel.guild_id.is_some() {
                select_channel(channel.guild_id, Some(channel.id), None, NavigationMode::Push);
            }
        }
        Target::Guild(guild) => {
            select_guild(guild.id, selected_channel().selected_channel_ids().get(&guild.id), NavigationMode::Push);
        }
        Target::Home => select_guild(Id::ME, selected_channel().selected_channel_ids().get(&Id::ME), NavigationMode::Push),
        Target::Favorites => {
            select_guild(Id::FAVORITES, selected_channel().get_validated_favorites_channel(), NavigationMode::Push);
        }
        Target::Settings(tab, None) => slots::OPEN_USER_SETTINGS.call(Some(tab.kind)),
        Target::Settings(tab, Some(section)) => slots::OPEN_USER_SETTINGS_SECTION.call((tab.kind, (*section).into())),
        Target::Link(path) => open_path(path),
        Target::DeepLink(url) => slots::OPEN_DEEP_LINK.call(url.clone()),
    }
}

pub fn open_result_menu(event: &MouseEvent, result: &Entry) {
    event.prevent_default();
    event.stop_propagation();
    let how = Default::default();
    match &result.target {
        Target::User(user, _) => {
            if let Some(user) = users().get_user(user.id) {
                let menu = move |on_close| slots::USER_CONTEXT_MENU.call(MenuFor { about: user.clone(), on_close });
                open_from_event(event, menu, how);
            }
        }
        Target::GroupDm(channel) => {
            if let Some(channel) = channels().get_channel(channel.id) {
                let menu = move |on_close| slots::GROUP_DM_CONTEXT_MENU.call(MenuFor { about: channel.clone(), on_close });
                open_from_event(event, menu, how);
            }
        }
        Target::TextChannel(channel) | Target::VoiceChannel(channel) => {
            if let Some(channel) = channels().get_channel(channel.id) {
                let menu = move |on_close| slots::CHANNEL_CONTEXT_MENU.call(MenuFor { about: channel.clone(), on_close });
                open_from_event(event, menu, how);
            }
        }
        Target::Guild(guild) => {
            let guild = guild.clone();
            let menu = move |on_close| slots::GUILD_CONTEXT_MENU.call(MenuFor { about: guild.clone(), on_close });
            open_from_event(event, menu, how);
        }
        _ => (),
    }
}
